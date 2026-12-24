//! Release-floor audit report (`items floor-report`) across all six skills.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::Path,
};

use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Row};

use crate::{
    allocation::engine::SKILLS,
    engine::manifest::manifest_digest,
    grading::{verify::DEFAULT_POLICY, win_chance},
    storage::StorageError,
};

const ENGINE_LOCK: &str = include_str!("../../engine.lock.json");
const VALID_ADMISSION_ROUTES: &[&str] = &[
    "PUBLISHED_ANNOTATION",
    "SECOND_REVIEWER",
    "SELF_REKEY",
    "ENGINE_ONLY",
    "ENGINE_TOLERANCE",
    "TABLEBASE_ONLY",
    "REPERTOIRE_OWNER",
];
const VALID_REVIEW_FORMS: &[&str] = &["EXACT_POSITION", "SAME_THEME"];

#[derive(Debug, Clone)]
pub struct FloorReportOptions {
    pub min_training: usize,
    pub min_benchmark_forms: usize,
    pub min_themes_per_skill: usize,
    pub manifest_sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloorThresholds {
    pub min_training: usize,
    pub min_benchmark_forms: usize,
    pub min_themes_per_skill: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalBenchmarkIntegrity {
    pub pass: bool,
    pub total_form_item_rows: i64,
    pub distinct_form_item_ids: i64,
    pub disjoint_items_ok: bool,
    pub training_overlap_position_keys: Vec<String>,
    pub teaching_board_overlap_position_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleLessonLink {
    pub lesson_version_id: String,
    pub ordinal: i32,
    pub linked_exercise_version_id: Option<String>,
    pub current_exercise_version_id: Option<String>,
    pub current_status: Option<String>,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeachCheck {
    pub pass: bool,
    pub published_lessons: usize,
    pub teaching_boards: usize,
    pub matching_practice_links: usize,
    pub stale_links: Vec<StaleLessonLink>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PractiseCheck {
    pub pass: bool,
    pub validated_training_items: usize,
    pub required_training_items: usize,
    pub deep_analysis_items: usize,
    pub requires_deep_analysis: bool,
    pub white_to_move: usize,
    pub black_to_move: usize,
    pub invalid_fen_items: usize,
    pub side_balance_checked: bool,
    pub side_balance_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessFailureItem {
    pub item_id: String,
    pub exercise_version_id: String,
    pub reason: &'static str,
    pub required_depth: i64,
    pub max_passing_depth: Option<i64>,
    pub admission_route: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftItemReport {
    pub item_id: String,
    pub exercise_version_id: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessCheck {
    pub pass: bool,
    pub verified_items: usize,
    pub total_items: usize,
    pub failures: Vec<AssessFailureItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetainCheck {
    pub pass: bool,
    pub valid_review_form_items: usize,
    pub total_items: usize,
    pub invalid_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferCheck {
    pub pass: bool,
    pub servable_benchmark_forms: usize,
    pub required_benchmark_forms: usize,
    pub form_ids: Vec<String>,
    pub disjoint_items_ok: bool,
    pub zero_overlap_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeFloorReport {
    pub theme: String,
    pub pass: bool,
    pub teach: TeachCheck,
    pub practise: PractiseCheck,
    pub assess: AssessCheck,
    pub retain: RetainCheck,
    pub transfer: TransferCheck,
    pub draft_items: Vec<DraftItemReport>,
    pub failure_reasons: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillFloorReport {
    pub skill: String,
    pub pass: bool,
    pub passing_themes: usize,
    pub required_themes: usize,
    pub themes: Vec<ThemeFloorReport>,
    pub failure_reasons: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloorReport {
    pub overall_pass: bool,
    pub manifest_sha256: String,
    pub thresholds: FloorThresholds,
    pub global_integrity: GlobalBenchmarkIntegrity,
    pub skills: Vec<SkillFloorReport>,
}

struct TrainingRow {
    item_id: String,
    exercise_version_id: String,
    skill: String,
    theme: String,
    status: String,
    depth: String,
    admission_route: Option<String>,
    review_form: String,
    root_fen: String,
    withdrawn: bool,
    required_depth: i64,
    has_passing_verification: bool,
    max_passing_depth: Option<i64>,
    latest_verification_result: Option<String>,
}

fn verification_failure_reason(r: &TrainingRow) -> &'static str {
    if r.max_passing_depth.is_some() {
        "LOW_VERIFICATION_DEPTH"
    } else if matches!(
        r.latest_verification_result.as_deref(),
        Some("FAIL" | "INCONCLUSIVE")
    ) {
        "LATEST_VERIFICATION_FAILED"
    } else {
        "MISSING_OR_STALE_MANIFEST_VERIFICATION"
    }
}

struct LessonSummary {
    teaching_boards: i64,
    matching_links: usize,
}

pub fn default_manifest_sha256() -> Result<String, StorageError> {
    let descriptor: Value =
        serde_json::from_str(ENGINE_LOCK).map_err(|_| StorageError::Invalid("INVALID_MANIFEST"))?;
    manifest_digest(&descriptor).map_err(|_| StorageError::Invalid("INVALID_MANIFEST"))
}

pub fn manifest_sha256_from_path(path: Option<&Path>) -> Result<String, StorageError> {
    let Some(path) = path else {
        return default_manifest_sha256();
    };
    let raw =
        fs::read_to_string(path).map_err(|_| StorageError::Invalid("MANIFEST_PATH_UNREADABLE"))?;
    let descriptor: Value =
        serde_json::from_str(&raw).map_err(|_| StorageError::Invalid("INVALID_MANIFEST"))?;
    manifest_digest(&descriptor).map_err(|_| StorageError::Invalid("INVALID_MANIFEST"))
}

pub async fn build_floor_report(
    pool: &PgPool,
    options: &FloorReportOptions,
) -> Result<FloorReport, StorageError> {
    let training_rows = fetch_training_rows(pool, &options.manifest_sha256).await?;
    let (lesson_map, stale_links_map) = fetch_lesson_data(pool).await?;
    let benchmark_forms_map =
        fetch_servable_benchmark_forms(pool, &options.manifest_sha256).await?;
    let global_integrity = fetch_global_benchmark_integrity(pool).await?;

    let mut themes_by_skill: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for &skill in SKILLS {
        themes_by_skill.insert(skill.to_owned(), BTreeSet::new());
    }

    let mut training_by_key: BTreeMap<(String, String), Vec<TrainingRow>> = BTreeMap::new();
    for row in training_rows {
        themes_by_skill
            .entry(row.skill.clone())
            .or_default()
            .insert(row.theme.clone());
        training_by_key
            .entry((row.skill.clone(), row.theme.clone()))
            .or_default()
            .push(row);
    }
    for (skill, theme) in lesson_map.keys() {
        themes_by_skill
            .entry(skill.clone())
            .or_default()
            .insert(theme.clone());
    }
    for (skill, theme) in benchmark_forms_map.keys() {
        themes_by_skill
            .entry(skill.clone())
            .or_default()
            .insert(theme.clone());
    }

    let zero_overlap_ok = global_integrity.training_overlap_position_keys.is_empty()
        && global_integrity
            .teaching_board_overlap_position_keys
            .is_empty();

    let mut skill_reports = Vec::with_capacity(SKILLS.len());
    for &skill in SKILLS {
        let themes = themes_by_skill.remove(skill).unwrap_or_default();
        let mut theme_reports = Vec::with_capacity(themes.len());
        let mut passing_themes = 0usize;

        for theme in themes {
            let key = (skill.to_owned(), theme.clone());
            let items = training_by_key.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let lessons = lesson_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let stale_links = stale_links_map.get(&key).cloned().unwrap_or_default();
            let form_ids = benchmark_forms_map.get(&key).cloned().unwrap_or_default();

            let report = evaluate_theme(
                skill,
                theme,
                items,
                lessons,
                stale_links,
                form_ids,
                options,
                global_integrity.disjoint_items_ok,
                zero_overlap_ok,
            );
            if report.pass {
                passing_themes += 1;
            }
            theme_reports.push(report);
        }

        let mut failure_reasons = Vec::new();
        if theme_reports.is_empty() {
            failure_reasons.push("MISSING_SKILL_THEMES");
        } else if passing_themes < options.min_themes_per_skill {
            failure_reasons.push("INSUFFICIENT_PASSING_THEMES");
        }
        let skill_pass = passing_themes >= options.min_themes_per_skill;
        skill_reports.push(SkillFloorReport {
            skill: skill.to_owned(),
            pass: skill_pass,
            passing_themes,
            required_themes: options.min_themes_per_skill,
            themes: theme_reports,
            failure_reasons,
        });
    }

    let overall_pass = global_integrity.pass && skill_reports.iter().all(|s| s.pass);
    Ok(FloorReport {
        overall_pass,
        manifest_sha256: options.manifest_sha256.clone(),
        thresholds: FloorThresholds {
            min_training: options.min_training,
            min_benchmark_forms: options.min_benchmark_forms,
            min_themes_per_skill: options.min_themes_per_skill,
        },
        global_integrity,
        skills: skill_reports,
    })
}

#[allow(clippy::too_many_arguments)]
fn evaluate_theme(
    skill: &str,
    theme: String,
    rows: &[TrainingRow],
    lessons: &[LessonSummary],
    stale_links: Vec<StaleLessonLink>,
    form_ids: Vec<String>,
    options: &FloorReportOptions,
    disjoint_items_ok: bool,
    zero_overlap_ok: bool,
) -> ThemeFloorReport {
    let mut failure_reasons = Vec::new();

    // Teach
    let teaching_boards: usize = lessons
        .iter()
        .map(|l| usize::try_from(l.teaching_boards.max(0)).unwrap_or(0))
        .sum();
    let matching_practice_links: usize = lessons.iter().map(|l| l.matching_links).sum();
    let has_complete_lesson = lessons
        .iter()
        .any(|l| l.teaching_boards >= 1 && l.matching_links >= 1);
    let teach_pass = has_complete_lesson && stale_links.is_empty();
    if lessons.is_empty() {
        failure_reasons.push("MISSING_PUBLISHED_LESSON");
    } else if !has_complete_lesson {
        failure_reasons.push("LESSON_MISSING_BOARDS_OR_MATCHING_PRACTICE_ITEM");
    }
    if !stale_links.is_empty() {
        failure_reasons.push("STALE_OR_INVALID_LESSON_LINK");
    }
    let teach = TeachCheck {
        pass: teach_pass,
        published_lessons: lessons.len(),
        teaching_boards,
        matching_practice_links,
        stale_links,
    };

    // Split current VALIDATED vs DRAFT items.
    let validated: Vec<&TrainingRow> = rows.iter().filter(|r| r.status == "VALIDATED").collect();
    let draft_items: Vec<DraftItemReport> = rows
        .iter()
        .filter(|r| r.status != "VALIDATED")
        .map(|r| {
            let reason = if r.withdrawn {
                "WITHDRAWN"
            } else if !r.has_passing_verification {
                verification_failure_reason(r)
            } else {
                "PENDING_ADMISSION_OR_READINGS"
            };
            DraftItemReport {
                item_id: r.item_id.clone(),
                exercise_version_id: r.exercise_version_id.clone(),
                reason,
            }
        })
        .collect();

    // Practise
    let deep_analysis_items = validated
        .iter()
        .filter(|r| r.depth == "DEEP_ANALYSIS")
        .count();
    let requires_deep_analysis = matches!(
        skill,
        "TACTICS" | "CALCULATION" | "ENDGAME" | "POSITIONAL" | "STRATEGY"
    );
    let depth_ok = !requires_deep_analysis || deep_analysis_items >= 1;
    let mut white_to_move = 0usize;
    let mut black_to_move = 0usize;
    let mut invalid_fen_items = 0usize;
    for r in &validated {
        match r.root_fen.split_whitespace().nth(1) {
            Some("w") => white_to_move += 1,
            Some("b") => black_to_move += 1,
            _ => invalid_fen_items += 1,
        }
    }
    let total_validated = validated.len();
    let side_balance_checked = total_validated >= 6;
    let side_balance_ok = !side_balance_checked
        || (invalid_fen_items == 0
            && white_to_move.saturating_mul(10) <= total_validated.saturating_mul(7)
            && black_to_move.saturating_mul(10) <= total_validated.saturating_mul(7));
    let count_ok = total_validated >= options.min_training;
    if !count_ok {
        failure_reasons.push("INSUFFICIENT_TRAINING_ITEMS");
    }
    if !depth_ok {
        let code = if matches!(skill, "POSITIONAL" | "STRATEGY") {
            "MISSING_CRITICAL_MOMENT_DEEP_ANALYSIS"
        } else {
            "MISSING_DEEP_ANALYSIS"
        };
        failure_reasons.push(code);
    }
    if !side_balance_ok {
        failure_reasons.push("SIDE_TO_MOVE_IMBALANCE");
    }
    let practise = PractiseCheck {
        pass: count_ok && depth_ok && side_balance_ok,
        validated_training_items: total_validated,
        required_training_items: options.min_training,
        deep_analysis_items,
        requires_deep_analysis,
        white_to_move,
        black_to_move,
        invalid_fen_items,
        side_balance_checked,
        side_balance_ok,
    };

    // Assess
    let mut assess_failures = Vec::new();
    let mut verified_items = 0usize;
    for r in &validated {
        let route_ok = r
            .admission_route
            .as_deref()
            .is_some_and(|route| VALID_ADMISSION_ROUTES.contains(&route));
        if !r.has_passing_verification {
            let reason = verification_failure_reason(r);
            assess_failures.push(AssessFailureItem {
                item_id: r.item_id.clone(),
                exercise_version_id: r.exercise_version_id.clone(),
                reason,
                required_depth: r.required_depth,
                max_passing_depth: r.max_passing_depth,
                admission_route: r.admission_route.clone(),
            });
        } else if !route_ok {
            assess_failures.push(AssessFailureItem {
                item_id: r.item_id.clone(),
                exercise_version_id: r.exercise_version_id.clone(),
                reason: "INVALID_ADMISSION_ROUTE",
                required_depth: r.required_depth,
                max_passing_depth: r.max_passing_depth,
                admission_route: r.admission_route.clone(),
            });
        } else {
            verified_items += 1;
        }
    }
    let assess_pass = total_validated > 0 && assess_failures.is_empty();
    if total_validated == 0 || !assess_failures.is_empty() {
        failure_reasons.push("ASSESS_VERIFICATION_FAILED");
    }
    let assess = AssessCheck {
        pass: assess_pass,
        verified_items,
        total_items: total_validated,
        failures: assess_failures,
    };

    // Retain
    let mut invalid_retain = Vec::new();
    let mut valid_retain = 0usize;
    for r in &validated {
        if VALID_REVIEW_FORMS.contains(&r.review_form.as_str()) {
            valid_retain += 1;
        } else {
            invalid_retain.push(r.item_id.clone());
        }
    }
    let retain_pass = total_validated > 0 && invalid_retain.is_empty();
    if !retain_pass {
        failure_reasons.push("INVALID_REVIEW_FORM");
    }
    let retain = RetainCheck {
        pass: retain_pass,
        valid_review_form_items: valid_retain,
        total_items: total_validated,
        invalid_items: invalid_retain,
    };

    // Transfer
    let form_count = form_ids.len();
    let forms_ok = form_count >= options.min_benchmark_forms;
    if !forms_ok {
        failure_reasons.push("INSUFFICIENT_BENCHMARK_FORMS");
    }
    if !disjoint_items_ok {
        failure_reasons.push("BENCHMARK_ITEM_REUSE");
    }
    if !zero_overlap_ok {
        failure_reasons.push("BENCHMARK_POSITION_OVERLAP");
    }
    let transfer = TransferCheck {
        pass: forms_ok && disjoint_items_ok && zero_overlap_ok,
        servable_benchmark_forms: form_count,
        required_benchmark_forms: options.min_benchmark_forms,
        form_ids,
        disjoint_items_ok,
        zero_overlap_ok,
    };

    let pass = teach.pass && practise.pass && assess.pass && retain.pass && transfer.pass;
    ThemeFloorReport {
        theme,
        pass,
        teach,
        practise,
        assess,
        retain,
        transfer,
        draft_items,
        failure_reasons,
    }
}

async fn fetch_training_rows(
    pool: &PgPool,
    manifest_sha256: &str,
) -> Result<Vec<TrainingRow>, StorageError> {
    let rows = sqlx::query(
        "SELECT cv.item_id::text AS item_id,
                cv.exercise_version_id::text AS exercise_version_id,
                ev.skill,
                ev.theme::text AS theme,
                cv.status,
                ev.depth,
                ev.admission_route,
                ev.review_form,
                p.root_fen,
                ev.withdrawn_from IS NOT NULL AS withdrawn,
                CASE
                  WHEN jsonb_typeof(ev.rubric->'verification'->'depth') = 'number'
                       AND (ev.rubric->'verification'->>'depth') ~ '^[0-9]+$'
                    THEN GREATEST(1, (ev.rubric->'verification'->>'depth')::bigint)
                  ELSE 1::bigint
                END AS required_depth,
                COALESCE(
                  latest_kv.result = 'PASS'
                  AND latest_kv.depth >= CASE
                    WHEN jsonb_typeof(ev.rubric->'verification'->'depth') = 'number'
                         AND (ev.rubric->'verification'->>'depth') ~ '^[0-9]+$'
                      THEN GREATEST(1, (ev.rubric->'verification'->>'depth')::bigint)
                    ELSE 1::bigint
                  END,
                  false
                ) AS has_passing_verification,
                CASE
                  WHEN latest_kv.result = 'PASS' THEN latest_kv.depth::bigint
                  ELSE NULL
                END AS max_passing_depth,
                latest_kv.result AS latest_verification_result
         FROM c2gm.current_exercise_versions cv
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         LEFT JOIN LATERAL (
           SELECT kv.result, kv.depth
           FROM c2gm.key_verifications kv
           WHERE kv.exercise_version_id = cv.exercise_version_id
             AND kv.manifest_sha256 = $1
             AND kv.policy = CASE
               WHEN ev.truth_source_type IN ('SOUND_MOVES', 'PREPARED_LINE') THEN $2
               ELSE $3
             END
           ORDER BY kv.created_at DESC, kv.verification_id DESC
           LIMIT 1
         ) latest_kv ON true
         WHERE i.pool = 'TRAINING'
           AND i.owner_principal_id IS NULL
           AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
         ORDER BY ev.skill ASC, ev.theme ASC, cv.item_id ASC",
    )
    .bind(manifest_sha256)
    .bind(win_chance::POLICY)
    .bind(DEFAULT_POLICY)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| TrainingRow {
            item_id: r.get("item_id"),
            exercise_version_id: r.get("exercise_version_id"),
            skill: r.get("skill"),
            theme: r.get("theme"),
            status: r.get("status"),
            depth: r.get("depth"),
            admission_route: r.get("admission_route"),
            review_form: r.get("review_form"),
            root_fen: r.get("root_fen"),
            withdrawn: r.get("withdrawn"),
            required_depth: r.get("required_depth"),
            has_passing_verification: r.get("has_passing_verification"),
            max_passing_depth: r.get("max_passing_depth"),
            latest_verification_result: r.get("latest_verification_result"),
        })
        .collect())
}

async fn fetch_lesson_data(
    pool: &PgPool,
) -> Result<
    (
        BTreeMap<(String, String), Vec<LessonSummary>>,
        BTreeMap<(String, String), Vec<StaleLessonLink>>,
    ),
    StorageError,
> {
    let lesson_rows = sqlx::query(
        "SELECT l.skill,
                l.theme::text AS theme,
                lv.lesson_version_id::text AS lesson_version_id,
                (SELECT count(*)::bigint
                 FROM c2gm.lesson_positions lp
                 WHERE lp.lesson_version_id = lv.lesson_version_id
                   AND lp.role = 'TEACHING_BOARD') AS teaching_boards
         FROM c2gm.lessons l
         JOIN LATERAL (
           SELECT v.lesson_version_id
           FROM c2gm.lesson_versions v
           WHERE v.lesson_id = l.lesson_id
             AND v.status = 'PUBLISHED'
           ORDER BY v.version_number DESC
           LIMIT 1
         ) lv ON true
         WHERE l.rights_tag IN ('SYNTHETIC', 'USABLE')
         ORDER BY l.skill ASC, l.theme ASC, l.lesson_id ASC",
    )
    .fetch_all(pool)
    .await?;

    let link_rows = sqlx::query(
        "SELECT l.skill,
                l.theme::text AS theme,
                lv.lesson_version_id::text AS lesson_version_id,
                lp.ordinal,
                lp.exercise_version_id::text AS linked_exercise_version_id,
                ev.skill AS item_skill,
                ev.theme::text AS item_theme,
                cv.exercise_version_id::text AS current_exercise_version_id,
                cv.status AS current_status,
                i.pool AS item_pool,
                i.owner_principal_id::text AS item_owner,
                i.rights_tag AS item_rights_tag
         FROM c2gm.lessons l
         JOIN LATERAL (
           SELECT v.lesson_version_id
           FROM c2gm.lesson_versions v
           WHERE v.lesson_id = l.lesson_id
             AND v.status = 'PUBLISHED'
           ORDER BY v.version_number DESC
           LIMIT 1
         ) lv ON true
         JOIN c2gm.lesson_positions lp
           ON lp.lesson_version_id = lv.lesson_version_id
          AND lp.role = 'PRACTICE_ITEM'
         LEFT JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = lp.exercise_version_id
         LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = ev.item_id
         LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
         WHERE l.rights_tag IN ('SYNTHETIC', 'USABLE')
         ORDER BY l.skill ASC, l.theme ASC, lv.lesson_version_id ASC, lp.ordinal ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut matching_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut stale_links: BTreeMap<(String, String), Vec<StaleLessonLink>> = BTreeMap::new();

    for r in link_rows {
        let skill: String = r.get("skill");
        let theme: String = r.get("theme");
        let lv_id: String = r.get("lesson_version_id");
        let ordinal: i32 = r.get("ordinal");
        let linked_ev: Option<String> = r.get("linked_exercise_version_id");
        let item_skill: Option<String> = r.get("item_skill");
        let item_theme: Option<String> = r.get("item_theme");
        let current_ev: Option<String> = r.get("current_exercise_version_id");
        let current_status: Option<String> = r.get("current_status");
        let item_pool: Option<String> = r.get("item_pool");
        let item_owner: Option<String> = r.get("item_owner");
        let item_rights_tag: Option<String> = r.get("item_rights_tag");
        let rights_ok = matches!(item_rights_tag.as_deref(), Some("SYNTHETIC" | "USABLE"));

        let is_current_validated = linked_ev.is_some()
            && current_ev == linked_ev
            && current_status.as_deref() == Some("VALIDATED")
            && item_pool.as_deref() == Some("TRAINING")
            && item_owner.is_none()
            && rights_ok;

        if !is_current_validated {
            let reason = if item_pool.as_deref() != Some("TRAINING") || item_owner.is_some() {
                "INVALID_ITEM_POOL_OR_OWNER"
            } else if !rights_ok {
                "INVALID_ITEM_RIGHTS_TAG"
            } else if current_ev != linked_ev {
                "STALE_EXERCISE_VERSION"
            } else {
                "LINKED_ITEM_NOT_VALIDATED"
            };
            stale_links
                .entry((skill, theme))
                .or_default()
                .push(StaleLessonLink {
                    lesson_version_id: lv_id,
                    ordinal,
                    linked_exercise_version_id: linked_ev,
                    current_exercise_version_id: current_ev,
                    current_status,
                    reason,
                });
            continue;
        }

        if item_skill.as_deref() == Some(skill.as_str())
            && item_theme.as_deref() == Some(theme.as_str())
        {
            *matching_counts.entry(lv_id).or_default() += 1;
        }
    }

    let mut lesson_map: BTreeMap<(String, String), Vec<LessonSummary>> = BTreeMap::new();
    for r in lesson_rows {
        let skill: String = r.get("skill");
        let theme: String = r.get("theme");
        let lv_id: String = r.get("lesson_version_id");
        let teaching_boards: i64 = r.get("teaching_boards");
        let matching_links = matching_counts.get(&lv_id).copied().unwrap_or(0);
        lesson_map
            .entry((skill, theme))
            .or_default()
            .push(LessonSummary {
                teaching_boards,
                matching_links,
            });
    }

    Ok((lesson_map, stale_links))
}

async fn fetch_servable_benchmark_forms(
    pool: &PgPool,
    manifest_sha256: &str,
) -> Result<BTreeMap<(String, String), Vec<String>>, StorageError> {
    let rows = sqlx::query(
        "WITH servable_forms AS (
           SELECT f.form_id
           FROM c2gm.benchmark_forms f
           WHERE EXISTS (SELECT 1 FROM c2gm.benchmark_form_items bfi WHERE bfi.form_id = f.form_id)
             AND NOT EXISTS (
               SELECT 1
               FROM c2gm.benchmark_form_items bfi
               JOIN c2gm.items i ON i.item_id = bfi.item_id
               JOIN c2gm.exercise_versions bev ON bev.exercise_version_id = bfi.exercise_version_id
               LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = bfi.item_id
               LEFT JOIN LATERAL (
                 SELECT kv.result, kv.depth
                 FROM c2gm.key_verifications kv
                 WHERE kv.exercise_version_id = cv.exercise_version_id
                   AND kv.manifest_sha256 = $1
                   AND kv.policy = CASE
                     WHEN bev.truth_source_type IN ('SOUND_MOVES', 'PREPARED_LINE') THEN $3
                     ELSE $4
                   END
                 ORDER BY kv.created_at DESC, kv.verification_id DESC
                 LIMIT 1
               ) latest_kv ON true
               WHERE bfi.form_id = f.form_id
                 AND (i.pool IS DISTINCT FROM 'BENCHMARK'
                      OR i.owner_principal_id IS NOT NULL
                      OR NOT COALESCE(i.rights_tag IN ('SYNTHETIC', 'USABLE'), false)
                      OR cv.exercise_version_id IS DISTINCT FROM bfi.exercise_version_id
                      OR cv.status IS DISTINCT FROM 'VALIDATED'
                      OR NOT COALESCE(bev.admission_route = ANY($2), false)
                      OR latest_kv.result IS DISTINCT FROM 'PASS'
                      OR COALESCE(latest_kv.depth, 0) < CASE
                        WHEN jsonb_typeof(bev.rubric->'verification'->'depth') = 'number'
                             AND (bev.rubric->'verification'->>'depth') ~ '^[0-9]+$'
                          THEN GREATEST(1, (bev.rubric->'verification'->>'depth')::bigint)
                        ELSE 1::bigint
                      END)
             )
         )
         SELECT ev.skill,
                ev.theme::text AS theme,
                sf.form_id::text AS form_id
         FROM servable_forms sf
         JOIN c2gm.benchmark_form_items bfi ON bfi.form_id = sf.form_id
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
         GROUP BY ev.skill, ev.theme, sf.form_id
         ORDER BY ev.skill ASC, ev.theme ASC, sf.form_id ASC",
    )
    .bind(manifest_sha256)
    .bind(VALID_ADMISSION_ROUTES)
    .bind(win_chance::POLICY)
    .bind(DEFAULT_POLICY)
    .fetch_all(pool)
    .await?;

    let mut out: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for r in rows {
        let skill: String = r.get("skill");
        let theme: String = r.get("theme");
        let form_id: String = r.get("form_id");
        out.entry((skill, theme)).or_default().push(form_id);
    }
    Ok(out)
}

async fn fetch_global_benchmark_integrity(
    pool: &PgPool,
) -> Result<GlobalBenchmarkIntegrity, StorageError> {
    let (total_form_item_rows, distinct_form_item_ids): (i64, i64) = sqlx::query_as(
        "SELECT count(*)::bigint, count(DISTINCT item_id)::bigint
         FROM c2gm.benchmark_form_items",
    )
    .fetch_one(pool)
    .await?;

    let training_overlap_position_keys: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT bp.position_key
         FROM c2gm.benchmark_form_items bfi
         JOIN c2gm.exercise_versions bev ON bev.exercise_version_id = bfi.exercise_version_id
         JOIN c2gm.positions bp ON bp.position_id = bev.position_id
         WHERE EXISTS (
           SELECT 1
           FROM c2gm.exercise_versions tev
           JOIN c2gm.items ti ON ti.item_id = tev.item_id
           JOIN c2gm.positions tp ON tp.position_id = tev.position_id
           WHERE ti.pool = 'TRAINING'
             AND ti.owner_principal_id IS NULL
             AND tp.position_key = bp.position_key
         )
         ORDER BY bp.position_key ASC",
    )
    .fetch_all(pool)
    .await?;

    let teaching_board_overlap_position_keys: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT bp.position_key
         FROM c2gm.benchmark_form_items bfi
         JOIN c2gm.exercise_versions bev ON bev.exercise_version_id = bfi.exercise_version_id
         JOIN c2gm.positions bp ON bp.position_id = bev.position_id
         WHERE EXISTS (
           SELECT 1
           FROM c2gm.lesson_positions lp
           WHERE lp.role = 'TEACHING_BOARD'
             AND lp.position_key = bp.position_key
         )
         ORDER BY bp.position_key ASC",
    )
    .fetch_all(pool)
    .await?;

    let disjoint_items_ok = total_form_item_rows == distinct_form_item_ids;
    let pass = disjoint_items_ok
        && training_overlap_position_keys.is_empty()
        && teaching_board_overlap_position_keys.is_empty();

    Ok(GlobalBenchmarkIntegrity {
        pass,
        total_form_item_rows,
        distinct_form_item_ids,
        disjoint_items_ok,
        training_overlap_position_keys,
        teaching_board_overlap_position_keys,
    })
}

pub fn format_table(report: &FloorReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Release Floor Report: {} (manifest {})",
        if report.overall_pass { "PASS" } else { "FAIL" },
        report.manifest_sha256
    );
    let _ = writeln!(
        out,
        "Thresholds: min_training={} min_benchmark_forms={} min_themes_per_skill={}",
        report.thresholds.min_training,
        report.thresholds.min_benchmark_forms,
        report.thresholds.min_themes_per_skill
    );
    let _ = writeln!(
        out,
        "Global Benchmark Integrity: {} (rows={} distinct={} training_overlaps={} teaching_overlaps={})",
        if report.global_integrity.pass {
            "PASS"
        } else {
            "FAIL"
        },
        report.global_integrity.total_form_item_rows,
        report.global_integrity.distinct_form_item_ids,
        report.global_integrity.training_overlap_position_keys.len(),
        report
            .global_integrity
            .teaching_board_overlap_position_keys
            .len()
    );
    let _ = writeln!(
        out,
        "{:<12} {:<24} {:<6} {:<5} {:<8} {:<6} {:<6} {:<6} {:<6} NOTES",
        "SKILL", "THEME", "STATUS", "T/P/A", "R/X", "TRAIN", "W/B", "VER", "FORMS"
    );
    for skill in &report.skills {
        if skill.themes.is_empty() {
            let _ = writeln!(
                out,
                "{:<12} {:<24} {:<6} {:<5} {:<8} {:<6} {:<6} {:<6} {:<6} {}",
                skill.skill,
                "(none)",
                "FAIL",
                "-/-/-",
                "-/-",
                0,
                "0/0",
                0,
                0,
                skill.failure_reasons.join(",")
            );
            continue;
        }
        for t in &skill.themes {
            let tpa = format!(
                "{}/{}/{}",
                mark(t.teach.pass),
                mark(t.practise.pass),
                mark(t.assess.pass)
            );
            let rx = format!("{}/{}", mark(t.retain.pass), mark(t.transfer.pass));
            let wb = format!("{}/{}", t.practise.white_to_move, t.practise.black_to_move);
            let mut notes = t.failure_reasons.join(",");
            if !t.draft_items.is_empty() {
                if !notes.is_empty() {
                    notes.push(';');
                }
                let _ = write!(notes, "draft={}", t.draft_items.len());
            }
            let _ = writeln!(
                out,
                "{:<12} {:<24} {:<6} {:<5} {:<8} {:<6} {:<6} {:<6} {:<6} {}",
                skill.skill,
                t.theme,
                if t.pass { "PASS" } else { "FAIL" },
                tpa,
                rx,
                t.practise.validated_training_items,
                wb,
                t.assess.verified_items,
                t.transfer.servable_benchmark_forms,
                notes
            );
        }
    }
    out
}

const fn mark(ok: bool) -> &'static str {
    if ok { "P" } else { "F" }
}
