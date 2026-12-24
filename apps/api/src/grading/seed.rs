//! Idempotent curated-content seeding: import as DRAFT, verify with the pinned engine, then
//! admit through the single admission gate. Re-running changes nothing for unchanged content.
use std::{collections::BTreeMap, time::Duration};

use chess2gm_contracts::exercise::{ReviewPolicy, TruthSourceType};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Row};

use crate::{
    engine::{
        manifest::VerifiedEngine,
        verification::{VerificationSearch, analyze_position},
    },
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ItemDefinitionFile, import_item_file},
        verify::{
            RecordedTranscriptSet, VerificationVerdict, plan_verification_searches,
            policy_for_truth_type, record_verification_and_run, should_skip_search,
        },
        win_chance,
    },
    storage::StorageError,
};

pub struct SeedOptions {
    pub min_depth: u32,
    pub default_margin_cp: i64,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedItemReport {
    pub item_id: String,
    pub status: &'static str,
    pub exercise_version_id: Option<String>,
    pub reason: Option<String>,
    pub details: Option<Value>,
}

impl SeedItemReport {
    fn new(item: &ItemDefinitionFile, status: &'static str) -> Self {
        Self {
            item_id: item.item_id.clone(),
            status,
            exercise_version_id: None,
            reason: None,
            details: None,
        }
    }
}

const SEED_LOCK: &str = "SELECT pg_advisory_lock(hashtextextended('c2gm.content-seed', 0))";

pub async fn seed_items(
    pool: &PgPool,
    engine: Option<&VerifiedEngine>,
    items: &[ItemDefinitionFile],
    options: &SeedOptions,
) -> Result<Vec<SeedItemReport>, StorageError> {
    let mut lock = pool.acquire().await?.detach();
    sqlx::query(SEED_LOCK).execute(&mut lock).await?;
    if let Some(engine) = engine {
        register_manifest(pool, engine).await?;
    }
    let mut reports = Vec::with_capacity(items.len());
    for item in items {
        reports.push(seed_one(pool, engine, item, options).await?);
    }
    sqlx::query("SELECT pg_advisory_unlock(hashtextextended('c2gm.content-seed', 0))")
        .execute(&mut lock)
        .await?;
    Ok(reports)
}

async fn seed_one(
    pool: &PgPool,
    engine: Option<&VerifiedEngine>,
    item: &ItemDefinitionFile,
    options: &SeedOptions,
) -> Result<SeedItemReport, StorageError> {
    if staged_without_authored_grade(item) {
        let mut report = SeedItemReport::new(item, "NOT_ADMITTED");
        report.reason = Some("STAGED_NEEDS_AUTHORED_RUBRIC".into());
        return Ok(report);
    }
    import_item_file(pool, item).await?;
    let content_sha = item.content_digest().map_err(StorageError::Invalid)?;
    let current = sqlx::query(
        "SELECT cv.exercise_version_id::text AS version_id,
                cv.status,
                ev.content_sha256::text AS sha,
                COALESCE(prev.content_sha256::text = ev.content_sha256::text, false) AS prev_same_sha
         FROM c2gm.current_exercise_versions cv
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
         LEFT JOIN c2gm.exercise_versions prev
           ON prev.item_id = cv.item_id
          AND prev.version_number = cv.version_number - 1
         WHERE cv.item_id = $1",
    )
    .bind(&item.item_id)
    .fetch_one(pool)
    .await?;
    let version_id: String = current.get("version_id");
    let status: String = current.get("status");
    let sha: Option<String> = current.get("sha");
    let prev_same_sha: bool = current.get("prev_same_sha");
    let mut report = SeedItemReport::new(item, "CURRENT");
    report.exercise_version_id = Some(version_id.clone());
    if sha.as_deref() != Some(content_sha.as_str()) {
        report.status = "NOT_ADMITTED";
        report.reason = Some("CURRENT_VERSION_DIFFERS".into());
        return Ok(report);
    }
    if status == "VALIDATED" {
        return Ok(report);
    }
    if prev_same_sha {
        report.status = "NOT_ADMITTED";
        report.reason = Some("ADMISSION_REFUSED_EARLIER".into());
        return Ok(report);
    }
    let Some(engine) = engine else {
        report.status = "IMPORTED_DRAFT";
        report.reason = Some("ENGINE_UNAVAILABLE".into());
        return Ok(report);
    };

    let manifest = engine.manifest_sha256();
    let (depth, margin_cp) = authored_search(item, options);
    let depth_i32 = i32::try_from(depth.max(1)).unwrap_or(20);
    let margin_i32 = i32::try_from(margin_cp.max(0)).unwrap_or(100);
    let policy = policy_for_truth_type(item.truth_source_type);
    let prior = sqlx::query(
        "SELECT kv.result, kv.details
         FROM c2gm.key_verifications kv
         JOIN c2gm.exercise_versions ev USING(exercise_version_id)
         WHERE ev.item_id = $1
           AND ev.content_sha256 = $2
           AND kv.manifest_sha256 = $3
           AND kv.depth = $4
           AND kv.margin_cp = $5
           AND kv.policy = $6
           AND kv.result <> 'INCONCLUSIVE'
         ORDER BY kv.created_at DESC
         LIMIT 1",
    )
    .bind(&item.item_id)
    .bind(&content_sha)
    .bind(manifest)
    .bind(depth_i32)
    .bind(margin_i32)
    .bind(policy)
    .fetch_optional(pool)
    .await?;
    let (verdict, details) = if let Some(row) = prior {
        let result: String = row.get("result");
        let verdict = match result.as_str() {
            "PASS" => VerificationVerdict::Pass,
            "FAIL" => VerificationVerdict::Fail,
            _ => VerificationVerdict::Inconclusive,
        };
        (verdict, row.get::<Value, _>("details"))
    } else {
        let plan = plan_verification_searches(
            &item.position.root_fen,
            item.truth_source_type,
            &item.truth,
            depth,
            required_lines(item),
        );
        let mut searches = BTreeMap::new();
        if plan.early_verdict.is_none() {
            for planned in &plan.searches {
                if should_skip_search(planned, &searches) {
                    continue;
                }
                let search = VerificationSearch {
                    depth: planned.depth,
                    multi_pv: planned.multi_pv,
                    timeout: options.timeout,
                };
                let analysis = match analyze_position(
                    engine,
                    &planned.key.root_fen,
                    &planned.key.moves,
                    planned.key.search_move.as_deref(),
                    &search,
                )
                .await
                {
                    Ok(analysis) => analysis,
                    Err(err) => {
                        eprintln!("engine analysis failed for {}: {err}", item.item_id);
                        return Err(StorageError::EvaluatorUnavailable);
                    }
                };
                searches.insert(planned.label.clone(), analysis);
            }
        }
        let recorded = RecordedTranscriptSet { searches };
        let outcome = record_verification_and_run(
            pool,
            &recorded,
            item,
            &version_id,
            manifest,
            depth,
            margin_cp,
        )
        .await?;
        (outcome.result, outcome.details)
    };
    if verdict != VerificationVerdict::Pass {
        report.status = "VERIFICATION_FAILED";
        report.reason = Some(verdict.as_str().into());
        report.details = Some(details);
        return Ok(report);
    }
    if item.truth_source_type == TruthSourceType::PreparedLine {
        report.status = "NOT_ADMITTED";
        report.reason = Some("LINE_PLAY_UNAVAILABLE".into());
        report.details = Some(details);
        return Ok(report);
    }

    let mut tx = pool.begin().await?;
    let next: i64 = sqlx::query_scalar(
        "SELECT COALESCE(max(version_number), 0) + 1 FROM c2gm.exercise_versions WHERE item_id = $1",
    )
    .bind(&item.item_id)
    .fetch_one(&mut *tx)
    .await?;
    let target = format!("{}-v{next}", item.item_id);
    let admitted = admit(
        &mut tx,
        AdmissionCandidate {
            item,
            target_version_id: &target,
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await?;
    tx.commit().await?;
    report.exercise_version_id = Some(admitted.exercise_version_id);
    if admitted.status == "VALIDATED" {
        report.status = "ADMITTED";
        report.reason = admitted.admission_route.map(str::to_owned);
    } else {
        report.status = "NOT_ADMITTED";
        report.reason = admitted.reason.map(str::to_owned);
    }
    report.details = Some(details);
    Ok(report)
}

async fn register_manifest(pool: &PgPool, engine: &VerifiedEngine) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, $2)
         ON CONFLICT (manifest_sha256) DO NOTHING",
    )
    .bind(engine.manifest_sha256())
    .bind(engine.descriptor())
    .execute(pool)
    .await?;
    let matches: bool = sqlx::query_scalar(
        "SELECT descriptor = $2 FROM c2gm.evaluator_manifests WHERE manifest_sha256 = $1",
    )
    .bind(engine.manifest_sha256())
    .bind(engine.descriptor())
    .fetch_one(pool)
    .await?;
    if matches {
        Ok(())
    } else {
        Err(StorageError::Invalid("EVALUATOR_MANIFEST_MISMATCH"))
    }
}

fn authored_search(item: &ItemDefinitionFile, options: &SeedOptions) -> (u32, i64) {
    let verification = &item.truth["verification"];
    let mut depth = verification["depth"]
        .as_u64()
        .and_then(|d| u32::try_from(d).ok())
        .unwrap_or(options.min_depth)
        .max(options.min_depth);
    if item.truth_source_type == TruthSourceType::SoundMoves {
        depth = depth.max(win_chance::SOUND_MIN_DEPTH);
    }
    let margin = verification["marginCp"]
        .as_i64()
        .filter(|m| *m > 0)
        .unwrap_or(options.default_margin_cp);
    (depth, margin)
}

fn required_lines(item: &ItemDefinitionFile) -> usize {
    let names_moves = item.truth["members"]
        .as_array()
        .is_some_and(|m| !m.is_empty())
        || !item.tempting_non_members.is_empty();
    if !names_moves {
        return 4;
    }
    chess2gm_domain::legal_uci_moves(&item.position.root_fen)
        .map_or(4, |moves| moves.len())
        .clamp(4, 64)
}

/// Staged review advances only on a COMPLETE audit, which needs an authored rubric or a
/// tablebase; key-truth items would stall in a recoverable error.
fn staged_without_authored_grade(item: &ItemDefinitionFile) -> bool {
    item.default_review_policy == ReviewPolicy::Staged
        && !matches!(
            item.truth_source_type,
            TruthSourceType::Rubric | TruthSourceType::Tablebase
        )
}
