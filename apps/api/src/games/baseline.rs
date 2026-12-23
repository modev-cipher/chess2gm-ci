use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    games::{TimeControlClass, classify_time_control, measures::GameMeasures},
    identity::random_hex,
    settings::{self, BaselineRuleConfig},
    storage::StorageError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BaselineStatus {
    Ready,
    NotEnoughData,
    PeriodIncomplete,
    AnalysisPending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineFigures {
    pub total_player_moves: u64,
    pub opening_exact_rate: Option<f64>,
    pub opening_moves: u64,
    pub middlegame_exact_rate: Option<f64>,
    pub middlegame_moves: u64,
    pub endgame_exact_rate: Option<f64>,
    pub endgame_moves: u64,
    pub conversion_opportunities: u64,
    pub conversions_held: u64,
    pub latest_rating: Option<i32>,
    pub earliest_rating_in_period: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBaselineView {
    pub baseline_id: Option<String>,
    pub platform: String,
    pub handle: String,
    pub time_control_class: TimeControlClass,
    pub rule_version: String,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub game_count: usize,
    pub config_version: String,
    pub status: BaselineStatus,
    pub figures: Option<BaselineFigures>,
    pub recomputing_config_version: bool,
}

/// Prevents comparing across different engine/analysis configuration versions (`T-033-04`).
pub fn comparable(baseline: &GameBaselineView, figure_config_version: &str) -> bool {
    baseline.status == BaselineStatus::Ready && baseline.config_version == figure_config_version
}

/// Computes and returns per `(platform, timeControlClass)` baselines strictly across `principal_scope`.
/// Inserts an immutable `c2gm.game_baselines` row once all games in the period are analyzed under `config_version`.
pub async fn compute_or_fetch_baselines(
    pool: &PgPool,
    principal_id: &str,
    config_version: &str,
) -> Result<Vec<GameBaselineView>, StorageError> {
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let rule =
        BaselineRuleConfig::from_settings_value(spec.baseline_rule.as_ref(), spec.import_max_games)
            .map_err(|_| StorageError::Invalid("INVALID_BASELINE_RULE"))?;

    let mut tx = pool.begin().await?;
    crate::storage::lock_active_principal(&mut tx, principal_id).await?;

    let handles: BTreeMap<String, String> = sqlx::query(
        "SELECT DISTINCT ON (platform) platform, username
         FROM c2gm.import_jobs
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY platform, created_at DESC NULLS LAST",
    )
    .bind(principal_id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|r| (r.get("platform"), r.get("username")))
    .collect();

    // Determine if any platform import was truncated by import_max_games.
    let truncated_platforms: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT platform
         FROM c2gm.import_jobs
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND COALESCE((counts->>'stored')::bigint, 0) >= max_games",
    )
    .bind(principal_id)
    .fetch_all(&mut *tx)
    .await?;

    let recomputing_any: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.game_analysis_jobs j
           WHERE j.principal_id IN (SELECT c2gm.principal_scope($1))
             AND j.config_version = $2
             AND j.state IN ('QUEUED', 'WAITING_FOR_BUDGET', 'RUNNING')
         )",
    )
    .bind(principal_id)
    .bind(config_version)
    .fetch_one(&mut *tx)
    .await?;

    let rows = sqlx::query(
        "SELECT sg.source_game_id::text, sg.platform, sg.time_control,
                sg.player_rating,
                to_char(sg.played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS played_at_iso,
                (sg.played_at IS NOT NULL AND sg.played_at >= clock_timestamp() - make_interval(days => $3)) AS in_window,
                gm.measures
         FROM c2gm.source_games sg
         LEFT JOIN c2gm.game_measures gm
           ON gm.source_game_id = sg.source_game_id AND gm.config_version = $2
         WHERE sg.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY sg.played_at DESC NULLS LAST, sg.source_game_id DESC",
    )
    .bind(principal_id)
    .bind(config_version)
    .bind(i32::try_from(rule.window_days).unwrap_or(90))
    .fetch_all(&mut *tx)
    .await?;

    #[derive(Clone)]
    struct RowItem {
        played_at_iso: String,
        player_rating: Option<i32>,
        measures: Option<Value>,
    }

    let mut groups: BTreeMap<(String, TimeControlClass), Vec<RowItem>> = BTreeMap::new();
    for r in rows {
        let in_window: bool = r.get("in_window");
        if !in_window {
            continue;
        }
        let Some(played_at_iso) = r.get::<Option<String>, _>("played_at_iso") else {
            continue;
        };
        let platform: String = r.get("platform");
        let tc = classify_time_control(r.get::<Option<String>, _>("time_control").as_deref());
        groups.entry((platform, tc)).or_default().push(RowItem {
            played_at_iso,
            player_rating: r.get("player_rating"),
            measures: r.get("measures"),
        });
    }

    let mut views = Vec::new();
    for ((platform, tc), mut games) in groups {
        let handle = handles
            .get(&platform)
            .cloned()
            .unwrap_or_else(|| "imported-player".to_owned());

        let platform_truncated = truncated_platforms.contains(&platform);
        let limit = rule.recent_games as usize;
        if games.len() > limit {
            games.truncate(limit);
        }

        let count = games.len();
        if platform_truncated && count < rule.recent_games as usize {
            views.push(GameBaselineView {
                baseline_id: None,
                platform,
                handle,
                time_control_class: tc,
                rule_version: rule.rule_version.clone(),
                period_start: games.last().map(|g| g.played_at_iso.clone()),
                period_end: games.first().map(|g| g.played_at_iso.clone()),
                game_count: count,
                config_version: config_version.to_owned(),
                status: BaselineStatus::PeriodIncomplete,
                figures: None,
                recomputing_config_version: recomputing_any,
            });
            continue;
        }

        if count < rule.min_games as usize {
            views.push(GameBaselineView {
                baseline_id: None,
                platform,
                handle,
                time_control_class: tc,
                rule_version: rule.rule_version.clone(),
                period_start: games.last().map(|g| g.played_at_iso.clone()),
                period_end: games.first().map(|g| g.played_at_iso.clone()),
                game_count: count,
                config_version: config_version.to_owned(),
                status: BaselineStatus::NotEnoughData,
                figures: None,
                recomputing_config_version: recomputing_any,
            });
            continue;
        }

        let period_start = games.last().expect("non-empty").played_at_iso.clone();
        let period_end = games.first().expect("non-empty").played_at_iso.clone();

        if games.iter().any(|g| g.measures.is_none()) {
            views.push(GameBaselineView {
                baseline_id: None,
                platform,
                handle,
                time_control_class: tc,
                rule_version: rule.rule_version.clone(),
                period_start: Some(period_start),
                period_end: Some(period_end),
                game_count: count,
                config_version: config_version.to_owned(),
                status: BaselineStatus::AnalysisPending,
                figures: None,
                recomputing_config_version: recomputing_any,
            });
            continue;
        }

        // All window games analyzed under config_version -> build figures and persist immutable baseline.
        let mut op_moves = 0u64;
        let mut op_exact = 0u64;
        let mut mg_moves = 0u64;
        let mut mg_exact = 0u64;
        let mut eg_moves = 0u64;
        let mut eg_exact = 0u64;
        let mut total_moves = 0u64;
        let mut conv_opp = 0u64;
        let mut conv_held = 0u64;

        for g in &games {
            let parsed: GameMeasures = serde_json::from_value(g.measures.clone().unwrap())
                .map_err(|_| StorageError::Invalid("INVALID_GAME_MEASURES"))?;
            total_moves += u64::from(parsed.total_player_moves);
            op_moves += u64::from(parsed.move_quality_by_phase.opening.moves);
            op_exact += u64::from(parsed.move_quality_by_phase.opening.exact);
            mg_moves += u64::from(parsed.move_quality_by_phase.middlegame.moves);
            mg_exact += u64::from(parsed.move_quality_by_phase.middlegame.exact);
            eg_moves += u64::from(parsed.move_quality_by_phase.endgame.moves);
            eg_exact += u64::from(parsed.move_quality_by_phase.endgame.exact);
            if let Some(conv) = parsed.conversion {
                conv_opp += 1;
                if conv.held_win {
                    conv_held += 1;
                }
            }
        }

        let figures = BaselineFigures {
            total_player_moves: total_moves,
            opening_exact_rate: ratio(op_exact, op_moves),
            opening_moves: op_moves,
            middlegame_exact_rate: ratio(mg_exact, mg_moves),
            middlegame_moves: mg_moves,
            endgame_exact_rate: ratio(eg_exact, eg_moves),
            endgame_moves: eg_moves,
            conversion_opportunities: conv_opp,
            conversions_held: conv_held,
            latest_rating: games.first().and_then(|g| g.player_rating),
            earliest_rating_in_period: games.last().and_then(|g| g.player_rating),
        };

        let existing_id: Option<String> = sqlx::query_scalar(
            "SELECT baseline_id::text
             FROM c2gm.game_baselines
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND platform = $2 AND handle = $3
               AND time_control_class = $4 AND rule_version = $5
               AND period_start = $6::timestamptz AND period_end = $7::timestamptz
               AND config_version = $8
             ORDER BY created_at ASC, baseline_id ASC
             LIMIT 1",
        )
        .bind(principal_id)
        .bind(&platform)
        .bind(&handle)
        .bind(tc.as_str())
        .bind(&rule.rule_version)
        .bind(&period_start)
        .bind(&period_end)
        .bind(config_version)
        .fetch_optional(&mut *tx)
        .await?;

        let baseline_id = match existing_id {
            Some(id) => id,
            None => {
                let new_id = format!(
                    "gbl-{}",
                    random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
                );
                let inserted: Option<String> = sqlx::query_scalar(
                    "INSERT INTO c2gm.game_baselines(
                       baseline_id, principal_id, time_control_class, handle, platform,
                       rule_version, period_start, period_end, game_count, config_version, figures
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7::timestamptz, $8::timestamptz, $9, $10, $11)
                     ON CONFLICT DO NOTHING
                     RETURNING baseline_id::text",
                )
                .bind(&new_id)
                .bind(principal_id)
                .bind(tc.as_str())
                .bind(&handle)
                .bind(&platform)
                .bind(&rule.rule_version)
                .bind(&period_start)
                .bind(&period_end)
                .bind(count as i32)
                .bind(config_version)
                .bind(json!(&figures))
                .fetch_optional(&mut *tx)
                .await?;
                match inserted {
                    Some(id) => id,
                    None => {
                        sqlx::query_scalar(
                            "SELECT baseline_id::text
                         FROM c2gm.game_baselines
                         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                           AND time_control_class = $2
                           AND rule_version = $3
                           AND period_start = $4::timestamptz
                           AND period_end = $5::timestamptz
                           AND config_version = $6
                           AND platform = $7
                         ORDER BY created_at ASC, baseline_id ASC
                         LIMIT 1",
                        )
                        .bind(principal_id)
                        .bind(tc.as_str())
                        .bind(&rule.rule_version)
                        .bind(&period_start)
                        .bind(&period_end)
                        .bind(config_version)
                        .bind(&platform)
                        .fetch_one(&mut *tx)
                        .await?
                    }
                }
            }
        };

        views.push(GameBaselineView {
            baseline_id: Some(baseline_id),
            platform,
            handle,
            time_control_class: tc,
            rule_version: rule.rule_version.clone(),
            period_start: Some(period_start),
            period_end: Some(period_end),
            game_count: count,
            config_version: config_version.to_owned(),
            status: BaselineStatus::Ready,
            figures: Some(figures),
            recomputing_config_version: recomputing_any,
        });
    }

    tx.commit().await?;
    Ok(views)
}

/// Enqueues low-priority analysis under `new_config_version` for games belonging to older baselines
/// without deleting or modifying any historical baseline rows (`T-033-04`).
pub async fn enqueue_baseline_recomputation(
    pool: &PgPool,
    principal_id: &str,
    new_manifest_sha256: &str,
) -> Result<(String, usize), StorageError> {
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = settings::GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let new_config = cfg.config_version(new_manifest_sha256);

    let baseline_games: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT sg.source_game_id::text
         FROM c2gm.game_baselines gb
         JOIN c2gm.source_games sg
           ON sg.principal_id IN (SELECT c2gm.principal_scope(gb.principal_id))
          AND sg.platform = gb.platform
          AND sg.played_at BETWEEN gb.period_start AND gb.period_end
         WHERE gb.principal_id IN (SELECT c2gm.principal_scope($1))
           AND gb.config_version <> $2
           AND NOT EXISTS(
             SELECT FROM c2gm.game_measures gm
             WHERE gm.source_game_id = sg.source_game_id AND gm.config_version = $2
           )",
    )
    .bind(principal_id)
    .bind(&new_config)
    .fetch_all(pool)
    .await?;

    let mut queued = 0usize;
    for chunk in baseline_games.chunks(50) {
        let mut tx = pool.begin().await?;
        crate::storage::lock_active_principal(&mut tx, principal_id).await?;
        for game_id in chunk {
            let game_owner: Option<String> = sqlx::query_scalar(
                "SELECT principal_id::text FROM c2gm.source_games WHERE source_game_id = $1",
            )
            .bind(game_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(owner) = game_owner else {
                continue;
            };
            let job_id = format!(
                "gaj-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            let res = sqlx::query(
                "INSERT INTO c2gm.game_analysis_jobs(
                   job_id, principal_id, source_game_id, config_version, manifest_sha256, state, priority
                 ) VALUES ($1, $2, $3, $4, $5, 'QUEUED', 100)
                 ON CONFLICT (source_game_id, config_version) DO NOTHING",
            )
            .bind(&job_id)
            .bind(&owner)
            .bind(game_id)
            .bind(&new_config)
            .bind(new_manifest_sha256)
            .execute(&mut *tx)
            .await?;
            queued += usize::try_from(res.rows_affected()).unwrap_or(0);
        }
        tx.commit().await?;
    }

    Ok((new_config, queued))
}

fn ratio(num: u64, den: u64) -> Option<f64> {
    if den == 0 {
        None
    } else {
        Some(num as f64 / den as f64)
    }
}
