use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::progress::{
    BenchmarkProgressArea, ProgressMeasureValue, ProgressResultKind, ProgressSummaryResponse,
    ProgressValueKind, RealGameProgressArea, ReliableChangeVerdict, TimeSpentEntry,
    TrainingModeSummary, TrainingPracticeArea,
};
use serde_json::Value;
use sqlx::{PgPool, Row};

use crate::{
    games::{
        TimeControlClass,
        baseline::{BaselineStatus, GameBaselineView, compute_or_fetch_baselines},
        classify_time_control,
        measures::GameMeasures,
    },
    progress::reliable::{
        MeasureKind, MeasureSample, RateObservation, RatingObservation, ReliableChangeCriteria,
        verdict,
    },
    progression::PROJECTION_VERSION,
    settings::{self, BaselineRuleConfig, GameAnalysisConfig},
    storage::StorageError,
};

const MODES: &[&str] = &["GUIDED", "STANDARD", "STRICT_OTB"];
const PRACTICE_LABEL: &str = "Practice activity and short-term performance only";

#[derive(Debug)]
struct BenchmarkEntry {
    result_id: String,
    kind: String,
    conditions: Value,
    figures: Value,
    created_at: String,
    has_public_item: bool,
}

/// Builds the unmerged dashboard progress summary from projections, game baselines/measures,
/// benchmark results, and closed-block-safe activity logs (`T-034-02`).
pub async fn build_progress_summary(
    pool: &PgPool,
    principal_id: &str,
) -> Result<ProgressSummaryResponse, StorageError> {
    build_progress_summary_for_manifest(pool, principal_id, None).await
}

pub async fn build_progress_summary_for_manifest(
    pool: &PgPool,
    principal_id: &str,
    default_manifest_sha256: Option<&str>,
) -> Result<ProgressSummaryResponse, StorageError> {
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let mut criteria =
        ReliableChangeCriteria::from_settings_value(spec.reliable_change_criteria.as_ref())
            .map_err(StorageError::Invalid)?;
    if spec.reliable_change_criteria.is_none()
        && let Some(z) = spec.reliable_change
        && (1.0..=5.0).contains(&z)
    {
        criteria.rate_confidence_z = z;
        criteria.rating_uncertainty_multiple = z;
    }

    let real_games = build_real_game_areas(
        pool,
        principal_id,
        &spec,
        &criteria,
        default_manifest_sha256,
    )
    .await?;
    let benchmarks = build_benchmark_areas(pool, principal_id, &criteria).await?;
    let training = build_training_summary(pool, principal_id, spec.rate_min_sample).await?;
    let time_spent = build_time_spent(pool, principal_id).await?;

    Ok(ProgressSummaryResponse {
        projection_version: PROJECTION_VERSION.to_owned(),
        reliable_change_version: criteria.version,
        real_games,
        benchmarks,
        training,
        time_spent,
    })
}

async fn build_real_game_areas(
    pool: &PgPool,
    principal_id: &str,
    spec: &settings::SettingsSpec,
    criteria: &ReliableChangeCriteria,
    default_manifest_sha256: Option<&str>,
) -> Result<Vec<RealGameProgressArea>, StorageError> {
    let manifest_sha = match default_manifest_sha256 {
        Some(sha) => sha.to_owned(),
        None => sqlx::query_scalar(
            "SELECT manifest_sha256::text
             FROM c2gm.evaluator_manifests
             ORDER BY created_at DESC, manifest_sha256 DESC
             LIMIT 1",
        )
        .fetch_optional(pool)
        .await?
        .unwrap_or_else(|| "0".repeat(64)),
    };

    let analysis_cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let current_config = analysis_cfg.config_version(&manifest_sha);
    let rule =
        BaselineRuleConfig::from_settings_value(spec.baseline_rule.as_ref(), spec.import_max_games)
            .map_err(|_| StorageError::Invalid("INVALID_BASELINE_RULE"))?;

    let stored_rows = sqlx::query(
        "SELECT DISTINCT ON (platform, time_control_class)
                baseline_id::text, platform, handle, time_control_class, rule_version,
                to_char(period_start AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS period_start,
                to_char(period_end AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS period_end,
                game_count, config_version::text, figures
         FROM c2gm.game_baselines
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY platform, time_control_class, (config_version = $2) DESC, created_at ASC, baseline_id ASC",
    )
    .bind(principal_id)
    .bind(&current_config)
    .fetch_all(pool)
    .await?;

    let mut baselines: Vec<GameBaselineView> = Vec::new();
    let mut seen_keys: BTreeMap<(String, String), usize> = BTreeMap::new();
    for r in stored_rows {
        let platform: String = r.get("platform");
        let tc_str: String = r.get("time_control_class");
        let tc = match tc_str.as_str() {
            "BULLET" => TimeControlClass::Bullet,
            "BLITZ" => TimeControlClass::Blitz,
            "RAPID" => TimeControlClass::Rapid,
            "CLASSICAL" => TimeControlClass::Classical,
            _ => TimeControlClass::Unknown,
        };
        let cfg_ver: String = r.get("config_version");
        let figs: Option<crate::games::baseline::BaselineFigures> = r
            .get::<Option<Value>, _>("figures")
            .and_then(|v| serde_json::from_value(v).ok());
        seen_keys.insert((platform.clone(), tc_str), baselines.len());
        let recomputing = cfg_ver != current_config;
        baselines.push(GameBaselineView {
            baseline_id: Some(r.get("baseline_id")),
            platform,
            handle: r.get("handle"),
            time_control_class: tc,
            rule_version: r.get("rule_version"),
            period_start: r.get("period_start"),
            period_end: r.get("period_end"),
            game_count: usize::try_from(r.get::<i32, _>("game_count").max(0)).unwrap_or(0),
            config_version: cfg_ver,
            status: if recomputing {
                BaselineStatus::AnalysisPending
            } else {
                BaselineStatus::Ready
            },
            figures: figs,
            recomputing_config_version: recomputing,
        });
    }
    let computed_baselines =
        compute_or_fetch_baselines(pool, principal_id, &current_config).await?;
    for b in computed_baselines {
        let key = (
            b.platform.clone(),
            tc_enum_str(b.time_control_class).to_owned(),
        );
        match seen_keys.get(&key).copied() {
            Some(idx)
                if baselines[idx].status != BaselineStatus::Ready
                    && b.status == BaselineStatus::Ready =>
            {
                baselines[idx] = b;
            }
            Some(_) => {}
            None => {
                seen_keys.insert(key, baselines.len());
                baselines.push(b);
            }
        }
    }
    if baselines.is_empty() {
        return Ok(vec![RealGameProgressArea {
            platform: "ALL".into(),
            time_control_class: "ALL".into(),
            area: "OVERALL".into(),
            value_kind: ProgressValueKind::Rate,
            kind_of_result: ProgressResultKind::RealGames,
            config_version: current_config,
            recomputing_config_version: false,
            verdict: ReliableChangeVerdict::NotEnoughData,
            reason: Some("NO_BASELINE".into()),
            criteria_name: criteria.version.clone(),
            baseline_period_start: None,
            baseline_period_end: None,
            before: None,
            after: None,
            change: None,
        }]);
    }

    let mut out = Vec::new();
    for baseline in baselines {
        if baseline.status != BaselineStatus::Ready || baseline.figures.is_none() {
            let reason = match baseline.status {
                BaselineStatus::NotEnoughData => "NOT_ENOUGH_BASELINE_GAMES",
                BaselineStatus::PeriodIncomplete => "BASELINE_PERIOD_INCOMPLETE",
                BaselineStatus::AnalysisPending => {
                    if baseline.recomputing_config_version {
                        "CONFIG_RECOMPUTING"
                    } else {
                        "BASELINE_ANALYSIS_PENDING"
                    }
                }
                BaselineStatus::Ready => "NOT_ENOUGH_DATA",
            };
            out.push(RealGameProgressArea {
                platform: baseline.platform,
                time_control_class: format!("{:?}", baseline.time_control_class).to_uppercase(),
                area: "OVERALL".into(),
                value_kind: ProgressValueKind::Rate,
                kind_of_result: ProgressResultKind::RealGames,
                config_version: baseline.config_version,
                recomputing_config_version: baseline.recomputing_config_version,
                verdict: ReliableChangeVerdict::NotEnoughData,
                reason: Some(reason.into()),
                criteria_name: criteria.version.clone(),
                baseline_period_start: baseline.period_start,
                baseline_period_end: baseline.period_end,
                before: None,
                after: None,
                change: None,
            });
            continue;
        }
        append_post_baseline_areas(pool, principal_id, &baseline, &rule, criteria, &mut out)
            .await?;
    }
    Ok(out)
}

fn tc_enum_str(tc: TimeControlClass) -> &'static str {
    match tc {
        TimeControlClass::Bullet => "BULLET",
        TimeControlClass::Blitz => "BLITZ",
        TimeControlClass::Rapid => "RAPID",
        TimeControlClass::Classical => "CLASSICAL",
        TimeControlClass::Unknown => "UNKNOWN",
    }
}

async fn append_post_baseline_areas(
    pool: &PgPool,
    principal_id: &str,
    baseline: &GameBaselineView,
    rule: &BaselineRuleConfig,
    criteria: &ReliableChangeCriteria,
    out: &mut Vec<RealGameProgressArea>,
) -> Result<(), StorageError> {
    let figs = baseline.figures.as_ref().expect("checked");
    let Some(ref p_end) = baseline.period_end else {
        return Ok(());
    };
    let tc_str = tc_enum_str(baseline.time_control_class);

    let rows = sqlx::query(
        "SELECT sg.time_control,
                sg.player_rating,
                to_char(sg.played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS played_at_iso,
                gm.measures
         FROM c2gm.source_games sg
         LEFT JOIN c2gm.game_measures gm
           ON gm.source_game_id = sg.source_game_id
          AND gm.config_version = $3
         WHERE sg.principal_id IN (SELECT c2gm.principal_scope($1))
           AND sg.platform = $2
           AND sg.played_at IS NOT NULL
           AND sg.played_at > $4::timestamptz
         ORDER BY sg.played_at DESC, sg.source_game_id DESC",
    )
    .bind(principal_id)
    .bind(&baseline.platform)
    .bind(&baseline.config_version)
    .bind(p_end)
    .fetch_all(pool)
    .await?;

    struct PostGame {
        played_at_iso: String,
        rating: Option<i32>,
        measures: Option<Value>,
    }

    let mut post: Vec<PostGame> = Vec::new();
    for r in rows {
        let tc = classify_time_control(r.get::<Option<String>, _>("time_control").as_deref());
        if tc == baseline.time_control_class {
            post.push(PostGame {
                played_at_iso: r.get("played_at_iso"),
                rating: r.get("player_rating"),
                measures: r.get("measures"),
            });
            if post.len() >= rule.recent_games as usize {
                break;
            }
        }
    }

    let analyzed: Vec<&PostGame> = post.iter().filter(|g| g.measures.is_some()).collect();
    if analyzed.is_empty() {
        let pending_recomp = baseline.recomputing_config_version || !post.is_empty();
        out.push(RealGameProgressArea {
            platform: baseline.platform.clone(),
            time_control_class: tc_str.into(),
            area: "OVERALL".into(),
            value_kind: ProgressValueKind::Rate,
            kind_of_result: ProgressResultKind::RealGames,
            config_version: baseline.config_version.clone(),
            recomputing_config_version: pending_recomp,
            verdict: ReliableChangeVerdict::NotEnoughData,
            reason: Some(
                if pending_recomp {
                    "POST_BASELINE_ANALYSIS_PENDING"
                } else {
                    "NO_POST_BASELINE_GAMES"
                }
                .into(),
            ),
            criteria_name: criteria.version.clone(),
            baseline_period_start: baseline.period_start.clone(),
            baseline_period_end: baseline.period_end.clone(),
            before: Some(ProgressMeasureValue {
                value: figs.middlegame_exact_rate,
                interval_low: None,
                interval_high: None,
                sample_size: baseline.game_count as u64,
                period_start: baseline.period_start.clone(),
                period_end: baseline.period_end.clone(),
            }),
            after: None,
            change: None,
        });
        return Ok(());
    }

    let after_start = analyzed.last().map(|g| g.played_at_iso.clone());
    let after_end = analyzed.first().map(|g| g.played_at_iso.clone());
    let mut op_m = 0u64;
    let mut op_e = 0u64;
    let mut mg_m = 0u64;
    let mut mg_e = 0u64;
    let mut eg_m = 0u64;
    let mut eg_e = 0u64;
    let mut conv_o = 0u64;
    let mut conv_h = 0u64;
    let mut ratings = Vec::new();

    for g in &analyzed {
        if let Some(r) = g.rating {
            ratings.push(r);
        }
        let parsed: GameMeasures = serde_json::from_value(g.measures.clone().expect("some"))
            .map_err(|_| StorageError::Invalid("INVALID_GAME_MEASURES"))?;
        op_m += u64::from(parsed.move_quality_by_phase.opening.moves);
        op_e += u64::from(parsed.move_quality_by_phase.opening.exact);
        mg_m += u64::from(parsed.move_quality_by_phase.middlegame.moves);
        mg_e += u64::from(parsed.move_quality_by_phase.middlegame.exact);
        eg_m += u64::from(parsed.move_quality_by_phase.endgame.moves);
        eg_e += u64::from(parsed.move_quality_by_phase.endgame.exact);
        if let Some(c) = parsed.conversion {
            conv_o += 1;
            if c.held_win {
                conv_h += 1;
            }
        }
    }

    if let (Some(b_r), Some(a_r)) = (figs.latest_rating, ratings.first().copied()) {
        let out_v = verdict(
            MeasureKind::Rating,
            MeasureSample::Rating(RatingObservation {
                rating: f64::from(b_r),
                uncertainty: None,
                game_count: baseline.game_count as u64,
            }),
            MeasureSample::Rating(RatingObservation {
                rating: f64::from(a_r),
                uncertainty: None,
                game_count: ratings.len() as u64,
            }),
            criteria,
        );
        out.push(RealGameProgressArea {
            platform: baseline.platform.clone(),
            time_control_class: tc_str.into(),
            area: "RATING".into(),
            value_kind: ProgressValueKind::Rating,
            kind_of_result: ProgressResultKind::RealGames,
            config_version: baseline.config_version.clone(),
            recomputing_config_version: baseline.recomputing_config_version,
            verdict: out_v.verdict,
            reason: out_v.reason,
            criteria_name: out_v.criteria_name,
            baseline_period_start: baseline.period_start.clone(),
            baseline_period_end: baseline.period_end.clone(),
            before: Some(ProgressMeasureValue {
                value: Some(f64::from(b_r)),
                interval_low: Some(f64::from(b_r) - criteria.rating_default_uncertainty),
                interval_high: Some(f64::from(b_r) + criteria.rating_default_uncertainty),
                sample_size: baseline.game_count as u64,
                period_start: baseline.period_start.clone(),
                period_end: baseline.period_end.clone(),
            }),
            after: Some(ProgressMeasureValue {
                value: Some(f64::from(a_r)),
                interval_low: Some(f64::from(a_r) - criteria.rating_default_uncertainty),
                interval_high: Some(f64::from(a_r) + criteria.rating_default_uncertainty),
                sample_size: ratings.len() as u64,
                period_start: after_start.clone(),
                period_end: after_end.clone(),
            }),
            change: out_v.change,
        });
    }

    let base_op_e = rate_num(figs.opening_exact_rate, figs.opening_moves);
    let base_mg_e = rate_num(figs.middlegame_exact_rate, figs.middlegame_moves);
    let base_eg_e = rate_num(figs.endgame_exact_rate, figs.endgame_moves);

    for (area, b_num, b_den, a_num, a_den) in [
        ("OPENING_EXACT", base_op_e, figs.opening_moves, op_e, op_m),
        (
            "MIDDLEGAME_EXACT",
            base_mg_e,
            figs.middlegame_moves,
            mg_e,
            mg_m,
        ),
        ("ENDGAME_EXACT", base_eg_e, figs.endgame_moves, eg_e, eg_m),
        (
            "CONVERSION",
            figs.conversions_held,
            figs.conversion_opportunities,
            conv_h,
            conv_o,
        ),
    ] {
        let out_v = verdict(
            MeasureKind::Rate,
            MeasureSample::Rate(RateObservation {
                numerator: b_num,
                denominator: b_den,
            }),
            MeasureSample::Rate(RateObservation {
                numerator: a_num,
                denominator: a_den,
            }),
            criteria,
        );
        out.push(RealGameProgressArea {
            platform: baseline.platform.clone(),
            time_control_class: tc_str.into(),
            area: area.into(),
            value_kind: ProgressValueKind::Rate,
            kind_of_result: ProgressResultKind::RealGames,
            config_version: baseline.config_version.clone(),
            recomputing_config_version: baseline.recomputing_config_version,
            verdict: out_v.verdict,
            reason: out_v.reason,
            criteria_name: out_v.criteria_name,
            baseline_period_start: baseline.period_start.clone(),
            baseline_period_end: baseline.period_end.clone(),
            before: Some(ProgressMeasureValue {
                value: ratio(b_num, b_den),
                interval_low: None,
                interval_high: None,
                sample_size: b_den,
                period_start: baseline.period_start.clone(),
                period_end: baseline.period_end.clone(),
            }),
            after: Some(ProgressMeasureValue {
                value: ratio(a_num, a_den),
                interval_low: None,
                interval_high: None,
                sample_size: a_den,
                period_start: after_start.clone(),
                period_end: after_end.clone(),
            }),
            change: out_v.change,
        });
    }
    Ok(())
}

async fn build_benchmark_areas(
    pool: &PgPool,
    principal_id: &str,
    criteria: &ReliableChangeCriteria,
) -> Result<Vec<BenchmarkProgressArea>, StorageError> {
    let has_tbl: bool =
        sqlx::query_scalar("SELECT pg_catalog.to_regclass('c2gm.benchmark_results') IS NOT NULL")
            .fetch_one(pool)
            .await?;
    if !has_tbl {
        return Ok(vec![empty_benchmark_entry(&criteria.version)]);
    }

    let rows = sqlx::query(
        "SELECT br.result_id::text, br.kind, br.conditions, br.figures,
                to_char(br.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS created_at,
                EXISTS(
                  SELECT FROM c2gm.benchmark_form_items bfi
                  JOIN c2gm.items i ON i.item_id = bfi.item_id
                  WHERE bfi.form_id = br.form_id
                    AND (i.rights_tag <> 'SYNTHETIC' OR i.source->>'kind' = 'PUBLIC')
                ) AS has_public_item
         FROM c2gm.benchmark_results br
         WHERE br.principal_id IN (SELECT c2gm.principal_scope($1))
           AND br.kind IN ('BASELINE', 'RETEST')
           AND br.figures IS NOT NULL
         ORDER BY br.created_at ASC, br.result_id ASC",
    )
    .bind(principal_id)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(vec![empty_benchmark_entry(&criteria.version)]);
    }

    let mut by_condition: BTreeMap<(String, String, String), Vec<BenchmarkEntry>> = BTreeMap::new();
    for r in rows {
        let cond: Value = r.get("conditions");
        let key = (
            cond.get("mode")
                .and_then(Value::as_str)
                .unwrap_or("UNKNOWN")
                .to_owned(),
            cond.get("timeLimits")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            cond.get("deviceClass")
                .and_then(Value::as_str)
                .unwrap_or("UNKNOWN")
                .to_owned(),
        );
        by_condition.entry(key).or_default().push(BenchmarkEntry {
            result_id: r.get("result_id"),
            kind: r.get("kind"),
            conditions: cond,
            figures: r.get("figures"),
            created_at: r.get("created_at"),
            has_public_item: r.get("has_public_item"),
        });
    }

    let mut out = Vec::new();
    for (_, group) in by_condition {
        let first = group.first().expect("non-empty");
        let mut labels = vec!["positions not shown before on chess2gm".to_owned()];
        if group.iter().any(|e| e.has_public_item) {
            labels.push("public-set positions may have been met elsewhere".into());
        }

        let b_assessed = first.figures["assessed"].as_u64().unwrap_or(0);
        let b_score = first.figures["score"]
            .as_f64()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, b_assessed as f64) as u64;
        let _ = (&first.result_id, &first.kind);

        if group.len() < 2 {
            out.push(BenchmarkProgressArea {
                conditions: first.conditions.clone(),
                area: "OVERALL".into(),
                kind_of_result: ProgressResultKind::BenchmarkTests,
                verdict: ReliableChangeVerdict::NotEnoughData,
                reason: Some("NO_COMPARABLE_RETEST".into()),
                criteria_name: criteria.version.clone(),
                labels: labels.clone(),
                before: Some(ProgressMeasureValue {
                    value: ratio(b_score, b_assessed),
                    interval_low: None,
                    interval_high: None,
                    sample_size: b_assessed,
                    period_start: Some(first.created_at.clone()),
                    period_end: Some(first.created_at.clone()),
                }),
                after: None,
                change: None,
            });
            continue;
        }

        let latest = group.last().expect("len >= 2");
        let a_assessed = latest.figures["assessed"].as_u64().unwrap_or(0);
        let a_score = latest.figures["score"]
            .as_f64()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, a_assessed as f64) as u64;

        let out_overall = verdict(
            MeasureKind::Rate,
            MeasureSample::Rate(RateObservation {
                numerator: b_score,
                denominator: b_assessed,
            }),
            MeasureSample::Rate(RateObservation {
                numerator: a_score,
                denominator: a_assessed,
            }),
            criteria,
        );
        out.push(BenchmarkProgressArea {
            conditions: first.conditions.clone(),
            area: "OVERALL".into(),
            kind_of_result: ProgressResultKind::BenchmarkTests,
            verdict: out_overall.verdict,
            reason: out_overall.reason,
            criteria_name: out_overall.criteria_name,
            labels: labels.clone(),
            before: Some(ProgressMeasureValue {
                value: ratio(b_score, b_assessed),
                interval_low: None,
                interval_high: None,
                sample_size: b_assessed,
                period_start: Some(first.created_at.clone()),
                period_end: Some(first.created_at.clone()),
            }),
            after: Some(ProgressMeasureValue {
                value: ratio(a_score, a_assessed),
                interval_low: None,
                interval_high: None,
                sample_size: a_assessed,
                period_start: Some(latest.created_at.clone()),
                period_end: Some(latest.created_at.clone()),
            }),
            change: out_overall.change,
        });

        let b_skills = first.figures["perSkill"].as_object();
        let a_skills = latest.figures["perSkill"].as_object();
        if let (Some(bm), Some(am)) = (b_skills, a_skills) {
            let mut all_skills: BTreeSet<&str> = BTreeSet::new();
            for k in bm.keys() {
                all_skills.insert(k.as_str());
            }
            for k in am.keys() {
                all_skills.insert(k.as_str());
            }
            for skill in all_skills {
                let (bn, bd) = extract_skill_counts(bm.get(skill));
                let (an, ad) = extract_skill_counts(am.get(skill));
                let ov = verdict(
                    MeasureKind::Rate,
                    MeasureSample::Rate(RateObservation {
                        numerator: bn,
                        denominator: bd,
                    }),
                    MeasureSample::Rate(RateObservation {
                        numerator: an,
                        denominator: ad,
                    }),
                    criteria,
                );
                out.push(BenchmarkProgressArea {
                    conditions: first.conditions.clone(),
                    area: skill.to_owned(),
                    kind_of_result: ProgressResultKind::BenchmarkTests,
                    verdict: ov.verdict,
                    reason: ov.reason,
                    criteria_name: ov.criteria_name,
                    labels: labels.clone(),
                    before: Some(ProgressMeasureValue {
                        value: ratio(bn, bd),
                        interval_low: None,
                        interval_high: None,
                        sample_size: bd,
                        period_start: Some(first.created_at.clone()),
                        period_end: Some(first.created_at.clone()),
                    }),
                    after: Some(ProgressMeasureValue {
                        value: ratio(an, ad),
                        interval_low: None,
                        interval_high: None,
                        sample_size: ad,
                        period_start: Some(latest.created_at.clone()),
                        period_end: Some(latest.created_at.clone()),
                    }),
                    change: ov.change,
                });
            }
        }
    }

    Ok(out)
}

async fn build_training_summary(
    pool: &PgPool,
    principal_id: &str,
    min_sample: u32,
) -> Result<Vec<TrainingModeSummary>, StorageError> {
    let mut modes = Vec::with_capacity(MODES.len());
    for &mode in MODES {
        let counts_row = sqlx::query(
            "SELECT COALESCE(sum(unresolved + assessment_pending), 0)::bigint AS pending_runs,
                    COALESCE(sum(abandoned), 0)::bigint AS abandoned_runs
             FROM c2gm.resolution_metrics
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND mode = $2
               AND projection_version = $3",
        )
        .bind(principal_id)
        .bind(mode)
        .bind(PROJECTION_VERSION)
        .fetch_one(pool)
        .await?;

        let pending_runs =
            u64::try_from(counts_row.get::<i64, _>("pending_runs").max(0)).unwrap_or(0);
        let abandoned_runs =
            u64::try_from(counts_row.get::<i64, _>("abandoned_runs").max(0)).unwrap_or(0);

        let rows = sqlx::query(
            "SELECT skill,
                    purpose,
                    sum(GREATEST(0, n - not_assessed_n))::bigint AS total_sample,
                    sum(CASE WHEN exposure = 'FIRST_EXPOSURE' THEN GREATEST(0, n - not_assessed_n) ELSE 0 END)::bigint AS first_sample,
                    sum(CASE WHEN exposure = 'FIRST_EXPOSURE' THEN (decision_counts->>'FULL')::bigint ELSE 0 END)::bigint AS first_full,
                    to_char(min(last_outcome_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS period_start,
                    to_char(max(last_outcome_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS period_end
             FROM c2gm.evidence_projection
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND mode = $2
               AND projection_version = $3
               AND purpose <> 'BENCHMARK'
             GROUP BY skill, purpose
             ORDER BY skill, purpose",
        )
        .bind(principal_id)
        .bind(mode)
        .bind(PROJECTION_VERSION)
        .fetch_all(pool)
        .await?;

        let areas: Vec<TrainingPracticeArea> = rows
            .into_iter()
            .map(|r| {
                let sample = u64::try_from(r.get::<i64, _>("total_sample").max(0)).unwrap_or(0);
                let first_sample =
                    u64::try_from(r.get::<i64, _>("first_sample").max(0)).unwrap_or(0);
                let first_full = u64::try_from(r.get::<i64, _>("first_full").max(0)).unwrap_or(0);
                let full_rate = if first_sample >= u64::from(min_sample) {
                    ratio(first_full, first_sample)
                } else {
                    None
                };
                TrainingPracticeArea {
                    skill: r.get("skill"),
                    purpose: r.get("purpose"),
                    verdict: ReliableChangeVerdict::NotEnoughData,
                    reason: "PRACTICE_ACTIVITY_ONLY".into(),
                    kind_of_result: ProgressResultKind::TrainingPractice,
                    practice_label: PRACTICE_LABEL.into(),
                    sample_size: sample,
                    first_exposure_sample: first_sample,
                    full_rate,
                    period_start: r.get("period_start"),
                    period_end: r.get("period_end"),
                }
            })
            .collect();

        modes.push(TrainingModeSummary {
            mode: mode.to_owned(),
            kind_of_result: ProgressResultKind::TrainingPractice,
            practice_label: PRACTICE_LABEL.into(),
            pending_runs,
            abandoned_runs,
            areas,
        });
    }
    Ok(modes)
}

async fn build_time_spent(
    pool: &PgPool,
    principal_id: &str,
) -> Result<Vec<TimeSpentEntry>, StorageError> {
    let rows = sqlx::query(
        "SELECT COALESCE(ae.skill, 'UNASSIGNED') AS skill,
                COALESCE(ae.depth, 'UNASSIGNED') AS depth,
                sum(ae.duration_ms)::bigint AS total_ms,
                count(*)::bigint AS event_count
         FROM c2gm.activity_events ae
         LEFT JOIN c2gm.runs r ON r.run_id = ae.run_id
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE ae.principal_id IN (SELECT c2gm.principal_scope($1))
           AND (ae.run_id IS NULL OR r.block_id IS NULL OR b.closed_at IS NOT NULL)
         GROUP BY 1, 2
         ORDER BY 1, 2",
    )
    .bind(principal_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| TimeSpentEntry {
            skill: r.get("skill"),
            depth: r.get("depth"),
            total_ms: u64::try_from(r.get::<i64, _>("total_ms").max(0)).unwrap_or(0),
            event_count: u64::try_from(r.get::<i64, _>("event_count").max(0)).unwrap_or(0),
        })
        .collect())
}

fn empty_benchmark_entry(criteria_name: &str) -> BenchmarkProgressArea {
    BenchmarkProgressArea {
        conditions: Value::Null,
        area: "OVERALL".into(),
        kind_of_result: ProgressResultKind::BenchmarkTests,
        verdict: ReliableChangeVerdict::NotEnoughData,
        reason: Some("NO_BASELINE".into()),
        criteria_name: criteria_name.to_owned(),
        labels: vec!["positions not shown before on chess2gm".into()],
        before: None,
        after: None,
        change: None,
    }
}

fn extract_skill_counts(val: Option<&Value>) -> (u64, u64) {
    let Some(obj) = val else {
        return (0, 0);
    };
    let den = obj["assessed"].as_u64().unwrap_or(0);
    let score = obj["score"]
        .as_f64()
        .unwrap_or(0.0)
        .round()
        .clamp(0.0, den as f64) as u64;
    (score, den)
}

fn rate_num(rate: Option<f64>, den: u64) -> u64 {
    let Some(r) = rate else {
        return 0;
    };
    (r * den as f64).round().clamp(0.0, den as f64) as u64
}

fn ratio(num: u64, den: u64) -> Option<f64> {
    if den == 0 {
        None
    } else {
        Some(num as f64 / den as f64)
    }
}
