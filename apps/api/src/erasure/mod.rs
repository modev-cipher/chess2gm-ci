use crate::{
    identity::random_hex,
    storage::{StorageError, truncate_error_msg},
};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgConnection, PgPool, Postgres, Row, pool::PoolConnection};

const ERASURE_LOCK_SEED: i64 = 1_163_018_579;

struct ErasureLockGuard {
    conn: Option<PoolConnection<Postgres>>,
}

impl ErasureLockGuard {
    async fn unlock(mut self, erasure_id: &str) {
        if let Some(mut conn) = self.conn.take() {
            let released = sqlx::query_scalar::<_, bool>(
                "SELECT pg_advisory_unlock(hashtextextended($1, $2))",
            )
            .bind(erasure_id)
            .bind(ERASURE_LOCK_SEED)
            .fetch_one(&mut *conn)
            .await
            .unwrap_or(false);
            if !released {
                let _ = conn.close().await;
            }
        }
    }
}

impl Drop for ErasureLockGuard {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.take()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            // Close session on cancel/panic instead of returning an active lock to the pool.
            handle.spawn(async move {
                let _ = conn.close().await;
            });
        }
    }
}

pub const ERASURE_CONFIRMATION_PHRASE: &str = "ERASE MY DATA";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErasureStartResult {
    pub erasure_id: String,
    pub state: &'static str,
    pub target_principals: Vec<String>,
}

pub async fn initiate_account_erasure(
    pool: &PgPool,
    account_id: &str,
) -> Result<ErasureStartResult, StorageError> {
    let mut tx = pool.begin().await?;
    let active: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    if active.is_none() {
        return Err(StorageError::NotFound);
    }

    // Lock only account-linked principals (`PRIMARY` and `CLAIMED`); never touch separate parked guests (`T-037-09`).
    let principals: Vec<String> = sqlx::query_scalar(
        "SELECT p.principal_id::text
         FROM c2gm.account_principals ap
         JOIN c2gm.principals p USING(principal_id)
         WHERE ap.account_id = $1
         ORDER BY p.principal_id
         FOR UPDATE OF p",
    )
    .bind(account_id)
    .fetch_all(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE c2gm.accounts SET erased_at = clock_timestamp() WHERE account_id = $1 AND erased_at IS NULL",
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE c2gm.sessions SET revoked_at = clock_timestamp()
         WHERE account_id = $1 AND revoked_at IS NULL",
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    for principal_id in &principals {
        sqlx::query(
            "INSERT INTO c2gm.erasure_tombstones(principal_id, generation)
             VALUES ($1, 1)
             ON CONFLICT (principal_id) DO NOTHING",
        )
        .bind(principal_id)
        .execute(&mut *tx)
        .await?;
    }

    let erasure_id = format!(
        "erase-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    sqlx::query(
        "INSERT INTO c2gm.erasure_jobs(
           erasure_id, owner_kind, owner_id, target_account_id, target_principals, state
         ) VALUES ($1, 'ACCOUNT', $2, $2, $3, 'PENDING_DELETE')",
    )
    .bind(&erasure_id)
    .bind(account_id)
    .bind(serde_json::to_value(&principals).map_err(|_| StorageError::Invalid("ERASURE_PAYLOAD"))?)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(ErasureStartResult {
        erasure_id,
        state: "PENDING_DELETE",
        target_principals: principals,
    })
}

pub async fn initiate_guest_erasure(
    pool: &PgPool,
    guest_principal_id: &str,
) -> Result<ErasureStartResult, StorageError> {
    let mut tx = pool.begin().await?;
    let ok: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.principals p
         WHERE p.principal_id = $1
           AND p.erased_at IS NULL
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
           AND NOT EXISTS(SELECT FROM c2gm.account_principals ap WHERE ap.principal_id = p.principal_id)
         FOR UPDATE OF p",
    )
    .bind(guest_principal_id)
    .fetch_optional(&mut *tx)
    .await?;
    if ok.is_none() {
        return Err(StorageError::NotFound);
    }

    sqlx::query(
        "INSERT INTO c2gm.erasure_tombstones(principal_id, generation)
         VALUES ($1, 1)
         ON CONFLICT (principal_id) DO NOTHING",
    )
    .bind(guest_principal_id)
    .execute(&mut *tx)
    .await?;

    let principals = vec![guest_principal_id.to_owned()];
    let erasure_id = format!(
        "erase-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    sqlx::query(
        "INSERT INTO c2gm.erasure_jobs(
           erasure_id, owner_kind, owner_id, target_account_id, target_principals, state
         ) VALUES ($1, 'GUEST', $2, NULL, $3, 'PENDING_DELETE')",
    )
    .bind(&erasure_id)
    .bind(guest_principal_id)
    .bind(serde_json::to_value(&principals).map_err(|_| StorageError::Invalid("ERASURE_PAYLOAD"))?)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(ErasureStartResult {
        erasure_id,
        state: "PENDING_DELETE",
        target_principals: principals,
    })
}

/// Runs Step 2 deletion strictly as a `pg_database_owner` maintenance role (`T-037-07`).
pub async fn process_pending_erasures(pool: &PgPool, batch_size: i64) -> Result<u64, StorageError> {
    let is_owner: bool =
        sqlx::query_scalar("SELECT pg_has_role(current_user, 'pg_database_owner', 'USAGE')")
            .fetch_one(pool)
            .await?;
    if !is_owner {
        return Err(StorageError::Forbidden);
    }

    let mut completed = 0u64;
    let mut first_error: Option<StorageError> = None;
    loop {
        let candidates: Vec<String> = sqlx::query_scalar(
            "SELECT erasure_id::text
             FROM c2gm.erasure_jobs
             WHERE state IN ('PENDING_DELETE', 'RUNNING')
             ORDER BY created_at, erasure_id
             LIMIT 256",
        )
        .fetch_all(pool)
        .await?;
        if candidates.is_empty() {
            break;
        }

        let mut progressed = false;
        for erasure_id in candidates {
            let mut lock_conn = pool.acquire().await?;
            let locked: bool =
                sqlx::query_scalar("SELECT pg_try_advisory_lock(hashtextextended($1, $2))")
                    .bind(&erasure_id)
                    .bind(ERASURE_LOCK_SEED)
                    .fetch_one(&mut *lock_conn)
                    .await?;
            if !locked {
                continue;
            }
            let guard = ErasureLockGuard {
                conn: Some(lock_conn),
            };
            match run_claimed_erasure(pool, &erasure_id, batch_size).await {
                Ok(ran) => {
                    guard.unlock(&erasure_id).await;
                    if ran {
                        progressed = true;
                        completed += 1;
                    }
                }
                Err(err) => {
                    let msg = format!("{err:?}");
                    let update_res = sqlx::query(
                        "UPDATE c2gm.erasure_jobs
                         SET state = 'FAILED', last_error = $2
                         WHERE erasure_id = $1",
                    )
                    .bind(&erasure_id)
                    .bind(truncate_error_msg(&msg, 512))
                    .execute(pool)
                    .await;
                    guard.unlock(&erasure_id).await;
                    if let Err(update_err) = update_res {
                        if first_error.is_none() {
                            first_error = Some(update_err.into());
                        }
                    } else if first_error.is_none() {
                        first_error = Some(err);
                    }
                }
            }
        }
        if !progressed {
            break;
        }
    }

    if let Some(err) = first_error {
        return Err(err);
    }
    Ok(completed)
}

async fn run_claimed_erasure(
    pool: &PgPool,
    erasure_id: &str,
    batch_size: i64,
) -> Result<bool, StorageError> {
    let mut tx = pool.begin().await?;
    let claimed = sqlx::query_as::<_, (String, Option<String>, Value)>(
        "UPDATE c2gm.erasure_jobs
         SET state = 'RUNNING', started_at = COALESCE(started_at, clock_timestamp())
         WHERE erasure_id = $1 AND state IN ('PENDING_DELETE', 'RUNNING')
         RETURNING owner_kind, target_account_id::text, target_principals",
    )
    .bind(erasure_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let Some((owner_kind, account_id, principals_val)) = claimed else {
        return Ok(false);
    };
    let principals: Vec<String> = serde_json::from_value(principals_val)
        .map_err(|_| StorageError::Invalid("INVALID_ERASURE_JOB"))?;
    execute_erasure_job(
        pool,
        erasure_id,
        &owner_kind,
        account_id.as_deref(),
        &principals,
        batch_size.clamp(10, 5_000),
        true,
    )
    .await?;
    Ok(true)
}

async fn execute_erasure_job(
    pool: &PgPool,
    erasure_id: &str,
    owner_kind: &str,
    account_id: Option<&str>,
    principals: &[String],
    batch_size: i64,
    write_ledger: bool,
) -> Result<(), StorageError> {
    // 1. Cancel any live audit or import jobs before removing children.
    sqlx::query(
        "UPDATE c2gm.audit_jobs
         SET state = 'CANCELLED', lease_owner = NULL, lease_until = NULL
         WHERE state IN ('QUEUED', 'RUNNING')
           AND submission_id IN (SELECT submission_id FROM c2gm.submissions WHERE principal_id = ANY($1))",
    )
    .bind(principals)
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE c2gm.import_jobs
         SET state = 'CANCELLED'
         WHERE state IN ('QUEUED', 'RUNNING') AND principal_id = ANY($1)",
    )
    .bind(principals)
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE c2gm.game_analysis_jobs
         SET state = 'CANCELLED', lease_owner = NULL, lease_until = NULL, updated_at = clock_timestamp()
         WHERE state IN ('QUEUED', 'WAITING_FOR_BUDGET', 'RUNNING') AND principal_id = ANY($1)",
    )
    .bind(principals)
    .execute(pool)
    .await?;

    // 2. Fail loudly if any private version/position is referenced by another principal before deleting anything (`T-037-07`).
    let external_ref: bool = sqlx::query_scalar(
        "WITH owned_positions AS (
           SELECT position_id FROM c2gm.positions WHERE owner_principal_id = ANY($1)
         ),
         owned_versions AS (
           SELECT ev.exercise_version_id
           FROM c2gm.exercise_versions ev
           LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
           WHERE ev.position_id IN (SELECT position_id FROM owned_positions)
              OR i.owner_principal_id = ANY($1)
         )
         SELECT EXISTS(
           SELECT FROM c2gm.runs r
           WHERE NOT (r.principal_id = ANY($1))
             AND (r.position_id IN (SELECT position_id FROM owned_positions)
                  OR r.exercise_version_id IN (SELECT exercise_version_id FROM owned_versions))
         ) OR EXISTS(
           SELECT FROM c2gm.outcome_records o
           WHERE NOT (o.principal_id = ANY($1))
             AND o.exercise_version_id IN (SELECT exercise_version_id FROM owned_versions)
         ) OR EXISTS(
           SELECT FROM c2gm.activity_events a
           WHERE NOT (a.principal_id = ANY($1))
             AND a.exercise_version_id IN (SELECT exercise_version_id FROM owned_versions)
         )",
    )
    .bind(principals)
    .fetch_one(pool)
    .await?;
    if external_ref {
        return Err(StorageError::Invalid(
            "PRIVATE_CONTENT_REFERENCED_EXTERNALLY",
        ));
    }

    // 3. Delete owned tables in strict child-before-parent order in bounded batches, tracking checkpoints.
    let steps: &[(&str, &str)] = &[
        (
            "activity_events",
            "WITH batch AS (SELECT ctid FROM c2gm.activity_events WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.activity_events t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "outcome_records",
            "WITH batch AS (SELECT ctid FROM c2gm.outcome_records WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.outcome_records t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "recall_soundness",
            "WITH batch AS (SELECT ctid FROM c2gm.recall_soundness WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.recall_soundness t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "resolutions",
            "WITH batch AS (
               SELECT res.ctid FROM c2gm.resolutions res
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.resolutions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "challenge_verifications",
            "WITH batch AS (
               SELECT cv.ctid FROM c2gm.challenge_verifications cv
               JOIN c2gm.challenges c USING(challenge_id)
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.challenge_verifications t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "challenge_attempts",
            "WITH batch AS (
               SELECT ca.ctid FROM c2gm.challenge_attempts ca
               JOIN c2gm.challenges c USING(challenge_id)
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.challenge_attempts t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "challenges",
            "WITH batch AS (
               SELECT c.ctid FROM c2gm.challenges c
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.challenges t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "help_acknowledgements",
            "WITH batch AS (
               SELECT ha.ctid FROM c2gm.help_acknowledgements ha
               JOIN c2gm.help_commands hc USING(event_id)
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.help_acknowledgements t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "help_commands",
            "WITH batch AS (
               SELECT hc.ctid FROM c2gm.help_commands hc
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.help_commands t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "playout_moves",
            "WITH batch AS (
               SELECT pm.ctid FROM c2gm.playout_moves pm
               JOIN c2gm.playout_attempts pa USING(attempt_id)
               WHERE pa.principal_id = ANY($1)
               LIMIT $3
             ) DELETE FROM c2gm.playout_moves t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "playout_attempts",
            "WITH batch AS (
               SELECT ctid FROM c2gm.playout_attempts WHERE principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.playout_attempts t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "review_events",
            "WITH batch AS (
               SELECT re.ctid FROM c2gm.review_events re
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.review_events t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "audit_baselines",
            "WITH batch AS (
               SELECT ab.ctid FROM c2gm.audit_baselines ab
               JOIN c2gm.submissions s USING(submission_id)
               WHERE s.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.audit_baselines t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "audits",
            // Delete per-submission to respect self-referencing `supersedes_audit_id` cleanly.
            "WITH batch AS (
               SELECT DISTINCT s.submission_id FROM c2gm.audits a
               JOIN c2gm.submissions s USING(submission_id)
               WHERE s.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.audits a USING batch b WHERE a.submission_id = b.submission_id",
        ),
        (
            "work_units",
            "WITH batch AS (
               SELECT wu.ctid FROM c2gm.work_units wu
               JOIN c2gm.audit_jobs j USING(job_id)
               JOIN c2gm.submissions s USING(submission_id)
               WHERE s.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.work_units t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "audit_jobs",
            "WITH batch AS (
               SELECT j.ctid FROM c2gm.audit_jobs j
               JOIN c2gm.submissions s USING(submission_id)
               WHERE s.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.audit_jobs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "checkpoint_assessments",
            "WITH batch AS (
               SELECT ca.ctid FROM c2gm.checkpoint_assessments ca
               JOIN c2gm.checkpoint_inputs ci USING(checkpoint_id)
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.checkpoint_assessments t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "checkpoint_inputs",
            "WITH batch AS (
               SELECT ci.ctid FROM c2gm.checkpoint_inputs ci
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.checkpoint_inputs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "submission_legality",
            "WITH batch AS (
               SELECT sl.ctid FROM c2gm.submission_legality sl
               JOIN c2gm.submissions s USING(submission_id)
               WHERE s.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.submission_legality t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "drafts",
            // Delete per-run to respect `conflict_of` self-FK cleanly.
            "WITH batch AS (
               SELECT DISTINCT d.run_id FROM c2gm.drafts d
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.drafts d USING batch b WHERE d.run_id = b.run_id",
        ),
        (
            "submissions",
            // Delete per-run to respect `initial_submission_id` / `previous_submission_id` / `blind_revision_of` cleanly.
            "WITH batch AS (
               SELECT DISTINCT run_id FROM c2gm.submissions WHERE principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.submissions s USING batch b WHERE s.run_id = b.run_id",
        ),
        (
            "command_receipts",
            "WITH batch AS (SELECT ctid FROM c2gm.command_receipts WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.command_receipts t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "exposures",
            "WITH batch AS (SELECT ctid FROM c2gm.exposures WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.exposures t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "progression_run_state",
            "WITH batch AS (SELECT ctid FROM c2gm.progression_run_state WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.progression_run_state t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "evidence_projection",
            "WITH batch AS (SELECT ctid FROM c2gm.evidence_projection WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.evidence_projection t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "resolution_metrics",
            "WITH batch AS (SELECT ctid FROM c2gm.resolution_metrics WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.resolution_metrics t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "fault_family_metrics",
            "WITH batch AS (SELECT ctid FROM c2gm.fault_family_metrics WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.fault_family_metrics t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "review_schedule",
            "WITH batch AS (SELECT ctid FROM c2gm.review_schedule WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.review_schedule t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "goals",
            "WITH batch AS (SELECT ctid FROM c2gm.goals WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.goals t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "weekly_targets",
            "WITH batch AS (SELECT ctid FROM c2gm.weekly_targets WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.weekly_targets t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "kept_positions",
            "WITH batch AS (SELECT ctid FROM c2gm.kept_positions WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.kept_positions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "practice_servings",
            "WITH batch AS (
               SELECT ctid FROM c2gm.practice_servings
               WHERE principal_id = ANY($1)
                 OR bag_principal_id = ANY($1)
                 OR (plan_id IS NOT NULL AND plan_id IN (
                   SELECT plan_id FROM c2gm.session_plans WHERE principal_id = ANY($1)
                 ))
               LIMIT $3
             ) DELETE FROM c2gm.practice_servings t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "practice_bags",
            "WITH batch AS (SELECT ctid FROM c2gm.practice_bags WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.practice_bags t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "practice_levels",
            "WITH batch AS (SELECT ctid FROM c2gm.practice_levels WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.practice_levels t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "line_moves",
            "WITH batch AS (
               SELECT lm.ctid FROM c2gm.line_moves lm
               JOIN c2gm.runs r USING(run_id)
               WHERE r.principal_id = ANY($1)
               LIMIT $3
             ) DELETE FROM c2gm.line_moves t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "runs",
            // Delete leaf runs first (`NOT EXISTS child linked_run_id`) to satisfy `linked_run_owner`.
            "WITH batch AS (
               SELECT r.ctid FROM c2gm.runs r
               WHERE r.principal_id = ANY($1)
                 AND NOT EXISTS(SELECT FROM c2gm.runs child WHERE child.linked_run_id = r.run_id)
               LIMIT $3
             ) DELETE FROM c2gm.runs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "practice_sessions",
            "WITH batch AS (SELECT ctid FROM c2gm.practice_sessions WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.practice_sessions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "session_plans",
            "WITH batch AS (
               SELECT sp.ctid FROM c2gm.session_plans sp
               WHERE sp.principal_id = ANY($1)
                 AND NOT EXISTS(SELECT FROM c2gm.session_plans child WHERE child.parent_plan_id = sp.plan_id)
               LIMIT $3
             ) DELETE FROM c2gm.session_plans t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "benchmark_results",
            "WITH batch AS (SELECT ctid FROM c2gm.benchmark_results WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.benchmark_results t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "benchmark_close_requests",
            "WITH batch AS (SELECT ctid FROM c2gm.benchmark_close_requests WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.benchmark_close_requests t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "benchmark_sessions",
            "WITH batch AS (SELECT ctid FROM c2gm.benchmark_sessions WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.benchmark_sessions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "training_blocks",
            "WITH batch AS (SELECT ctid FROM c2gm.training_blocks WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.training_blocks t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "position_sources",
            "WITH batch AS (SELECT ctid FROM c2gm.position_sources WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.position_sources t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "repertoire_moves",
            "WITH batch AS (SELECT ctid FROM c2gm.repertoire_moves WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.repertoire_moves t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "game_measures",
            "WITH batch AS (
               SELECT gm.ctid FROM c2gm.game_measures gm
               JOIN c2gm.source_games sg USING(source_game_id)
               WHERE sg.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.game_measures t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "game_move_evals",
            "WITH batch AS (
               SELECT gme.ctid FROM c2gm.game_move_evals gme
               JOIN c2gm.source_games sg USING(source_game_id)
               WHERE sg.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.game_move_evals t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "game_analysis_jobs",
            "WITH batch AS (SELECT ctid FROM c2gm.game_analysis_jobs WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.game_analysis_jobs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "game_baselines",
            "WITH batch AS (SELECT ctid FROM c2gm.game_baselines WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.game_baselines t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "source_game_revisions",
            "WITH batch AS (
               SELECT sgr.ctid FROM c2gm.source_game_revisions sgr
               JOIN c2gm.source_games sg USING(source_game_id)
               WHERE sg.principal_id = ANY($1) LIMIT $3
             ) DELETE FROM c2gm.source_game_revisions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "source_games",
            "WITH batch AS (SELECT ctid FROM c2gm.source_games WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.source_games t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "import_watermarks",
            "WITH batch AS (SELECT ctid FROM c2gm.import_watermarks WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.import_watermarks t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "import_jobs",
            "WITH batch AS (SELECT ctid FROM c2gm.import_jobs WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.import_jobs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "sync_acknowledgements",
            "WITH batch AS (SELECT ctid FROM c2gm.sync_acknowledgements WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.sync_acknowledgements t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "guest_handoffs",
            "WITH batch AS (
               SELECT gh.ctid FROM c2gm.guest_handoffs gh
               LEFT JOIN c2gm.sessions s ON s.session_sha256 = gh.initiating_session_sha256
               WHERE gh.principal_id = ANY($1) OR ($2::text IS NOT NULL AND s.account_id = $2)
               LIMIT $3
             ) DELETE FROM c2gm.guest_handoffs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "export_jobs",
            "WITH batch AS (
               SELECT ej.ctid FROM c2gm.export_jobs ej
               WHERE ej.acting_principal_id = ANY($1) OR ($2::text IS NOT NULL AND ej.owner_kind = 'ACCOUNT' AND ej.owner_id = $2)
               LIMIT $3
             ) DELETE FROM c2gm.export_jobs t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "credentials",
            "WITH batch AS (SELECT ctid FROM c2gm.credentials WHERE principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.credentials t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "sessions",
            "WITH batch AS (SELECT ctid FROM c2gm.sessions WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.sessions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "billing_refunds",
            "WITH batch AS (
               SELECT br.ctid FROM c2gm.billing_refunds br
               JOIN c2gm.billing_orders bo USING(polar_order_id)
               WHERE $2::text IS NOT NULL AND bo.account_id = $2 LIMIT $3
             ) DELETE FROM c2gm.billing_refunds t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "billing_orders",
            "WITH batch AS (SELECT ctid FROM c2gm.billing_orders WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.billing_orders t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "polar_subscriptions",
            "WITH batch AS (SELECT ctid FROM c2gm.polar_subscriptions WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.polar_subscriptions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "billing_checkouts",
            "WITH batch AS (SELECT ctid FROM c2gm.billing_checkouts WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.billing_checkouts t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "access_grants",
            "WITH batch AS (SELECT ctid FROM c2gm.access_grants WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.access_grants t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "account_entitlements",
            "WITH batch AS (SELECT ctid FROM c2gm.account_entitlements WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.account_entitlements t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "billing_customers",
            "WITH batch AS (SELECT ctid FROM c2gm.billing_customers WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.billing_customers t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "account_principals",
            "WITH batch AS (SELECT ctid FROM c2gm.account_principals WHERE principal_id = ANY($1) OR ($2::text IS NOT NULL AND account_id = $2) LIMIT $3)
             DELETE FROM c2gm.account_principals t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "email_magic_tokens",
            "WITH batch AS (
               SELECT mt.ctid FROM c2gm.email_magic_tokens mt
               WHERE $2::text IS NOT NULL
                 AND (
                   mt.email_normalized IN (
                     SELECT email_normalized FROM c2gm.auth_subjects
                     WHERE account_id = $2 AND email_normalized IS NOT NULL
                   )
                   OR mt.subject_sha256 IN (
                     SELECT subject_sha256 FROM c2gm.auth_subjects WHERE account_id = $2
                     UNION
                     SELECT substring(subject FROM 7)
                     FROM c2gm.auth_subjects
                     WHERE account_id = $2 AND provider = 'MAGIC_LINK' AND subject LIKE 'email:%'
                     UNION
                     SELECT encode(pg_catalog.sha256(pg_catalog.convert_to('email:' || email_normalized, 'UTF8')), 'hex')
                     FROM c2gm.auth_subjects
                     WHERE account_id = $2 AND email_normalized IS NOT NULL
                   )
                 )
               LIMIT $3
             ) DELETE FROM c2gm.email_magic_tokens t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "sign_in_challenges",
            "WITH batch AS (
               SELECT sc.ctid FROM c2gm.sign_in_challenges sc
               WHERE $2::text IS NOT NULL
                 AND sc.subject_sha256 IN (
                   SELECT subject_sha256 FROM c2gm.auth_subjects WHERE account_id = $2
                   UNION
                   SELECT substring(subject FROM 7)
                   FROM c2gm.auth_subjects
                   WHERE account_id = $2 AND provider = 'MAGIC_LINK' AND subject LIKE 'email:%'
                   UNION
                   SELECT encode(pg_catalog.sha256(pg_catalog.convert_to('email:' || email_normalized, 'UTF8')), 'hex')
                   FROM c2gm.auth_subjects
                   WHERE account_id = $2 AND email_normalized IS NOT NULL
                 )
               LIMIT $3
             ) DELETE FROM c2gm.sign_in_challenges t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "auth_subjects",
            "WITH batch AS (SELECT ctid FROM c2gm.auth_subjects WHERE $2::text IS NOT NULL AND account_id = $2 LIMIT $3)
             DELETE FROM c2gm.auth_subjects t USING batch b WHERE t.ctid = b.ctid",
        ),
        // Private exercise content last, children first (`T-037-07`).
        (
            "item_statistics",
            "WITH batch AS (
               SELECT st.ctid FROM c2gm.item_statistics st
               JOIN c2gm.items i USING(item_id)
               WHERE i.owner_principal_id = ANY($1)
               LIMIT $3
             ) DELETE FROM c2gm.item_statistics t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "key_verifications",
            "WITH batch AS (
               SELECT kv.ctid FROM c2gm.key_verifications kv
               JOIN c2gm.exercise_versions ev USING(exercise_version_id)
               JOIN c2gm.positions p USING(position_id)
               LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
               WHERE p.owner_principal_id = ANY($1) OR i.owner_principal_id = ANY($1)
               LIMIT $3
             ) DELETE FROM c2gm.key_verifications t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "exercise_versions",
            "WITH batch AS (
               SELECT ev.ctid FROM c2gm.exercise_versions ev
               JOIN c2gm.positions p USING(position_id)
               LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
               WHERE (p.owner_principal_id = ANY($1) OR i.owner_principal_id = ANY($1))
                 AND NOT EXISTS(SELECT FROM c2gm.exercise_versions child WHERE child.withdrawn_from = ev.exercise_version_id)
               LIMIT $3
             ) DELETE FROM c2gm.exercise_versions t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "items",
            "WITH batch AS (SELECT ctid FROM c2gm.items WHERE owner_principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.items t USING batch b WHERE t.ctid = b.ctid",
        ),
        (
            "positions",
            "WITH batch AS (SELECT ctid FROM c2gm.positions WHERE owner_principal_id = ANY($1) LIMIT $3)
             DELETE FROM c2gm.positions t USING batch b WHERE t.ctid = b.ctid",
        ),
    ];

    for (table_name, sql) in steps {
        delete_in_batches(
            pool, erasure_id, table_name, sql, principals, account_id, batch_size,
        )
        .await?;
    }

    let mut tx = pool.begin().await?;
    if write_ledger {
        let ledger_id = format!(
            "led-{}",
            random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        sqlx::query(
            "INSERT INTO c2gm.erasure_ledger(
               ledger_id, erasure_id, owner_kind, owner_id, target_account_id, target_principals
             ) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&ledger_id)
        .bind(erasure_id)
        .bind(owner_kind)
        .bind(if owner_kind == "ACCOUNT" {
            account_id.unwrap_or_default()
        } else {
            principals.first().map(String::as_str).unwrap_or_default()
        })
        .bind(account_id)
        .bind(
            serde_json::to_value(principals)
                .map_err(|_| StorageError::Invalid("ERASURE_PAYLOAD"))?,
        )
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE c2gm.erasure_jobs
         SET state = 'COMPLETE', completed_at = clock_timestamp(), last_error = NULL
         WHERE erasure_id = $1",
    )
    .bind(erasure_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn delete_in_batches(
    pool: &PgPool,
    erasure_id: &str,
    table_name: &str,
    sql: &'static str,
    principals: &[String],
    account_id: Option<&str>,
    batch_size: i64,
) -> Result<(), StorageError> {
    loop {
        let res = sqlx::query(sql)
            .bind(principals)
            .bind(account_id)
            .bind(batch_size)
            .execute(pool)
            .await?;
        if res.rows_affected() == 0 {
            break;
        }
    }
    sqlx::query(
        "UPDATE c2gm.erasure_jobs
         SET completed_tables = completed_tables || to_jsonb($2::text)
         WHERE erasure_id = $1 AND NOT (completed_tables ? $2)",
    )
    .bind(erasure_id)
    .bind(table_name)
    .execute(pool)
    .await?;
    Ok(())
}

/// Reapplies recorded ledger erasures after restoring an older database snapshot (`T-037-07`).
pub async fn reapply_erasure_ledger(pool: &PgPool, batch_size: i64) -> Result<u64, StorageError> {
    let is_owner: bool =
        sqlx::query_scalar("SELECT pg_has_role(current_user, 'pg_database_owner', 'USAGE')")
            .fetch_one(pool)
            .await?;
    if !is_owner {
        return Err(StorageError::Forbidden);
    }

    let entries = sqlx::query(
        "SELECT ledger_id::text, erasure_id::text, owner_kind, target_account_id::text, target_principals
         FROM c2gm.erasure_ledger
         ORDER BY erased_at, ledger_id",
    )
    .fetch_all(pool)
    .await?;

    let mut applied = 0u64;
    for r in entries {
        let owner_kind: String = r.get("owner_kind");
        let erasure_id: String = r.get("erasure_id");
        let account_id: Option<String> = r.get("target_account_id");
        let principals: Vec<String> = serde_json::from_value(r.get("target_principals"))
            .map_err(|_| StorageError::Invalid("INVALID_LEDGER"))?;

        // Re-assert tombstones and account markers in case backup pre-dated step 1.
        if let Some(ref acct) = account_id {
            sqlx::query("UPDATE c2gm.accounts SET erased_at = COALESCE(erased_at, clock_timestamp()) WHERE account_id = $1")
                .bind(acct)
                .execute(pool)
                .await?;
        }
        for p in &principals {
            sqlx::query(
                "INSERT INTO c2gm.erasure_tombstones(principal_id, generation)
                 VALUES ($1, 1)
                 ON CONFLICT (principal_id) DO NOTHING",
            )
            .bind(p)
            .execute(pool)
            .await?;
        }
        let exists_job: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM c2gm.erasure_jobs WHERE erasure_id = $1)",
        )
        .bind(&erasure_id)
        .fetch_one(pool)
        .await?;
        if !exists_job {
            sqlx::query(
                "INSERT INTO c2gm.erasure_jobs(
                   erasure_id, owner_kind, owner_id, target_account_id, target_principals, state
                 ) VALUES ($1, $2, $3, $4, $5, 'RUNNING')
                 ON CONFLICT DO NOTHING",
            )
            .bind(&erasure_id)
            .bind(&owner_kind)
            .bind(
                account_id
                    .as_deref()
                    .or_else(|| principals.first().map(String::as_str))
                    .unwrap_or_default(),
            )
            .bind(account_id.as_deref())
            .bind(
                serde_json::to_value(&principals)
                    .map_err(|_| StorageError::Invalid("ERASURE_PAYLOAD"))?,
            )
            .execute(pool)
            .await?;
        }

        // Reuse cleanup logic without inserting a duplicate ledger entry: run deletions directly if any rows remain.
        let has_remaining_data: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM c2gm.runs WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.practice_servings WHERE principal_id = ANY($1) OR bag_principal_id = ANY($1) OR (plan_id IS NOT NULL AND plan_id IN (SELECT plan_id FROM c2gm.session_plans WHERE principal_id = ANY($1))))
                 OR EXISTS(SELECT FROM c2gm.practice_bags WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.practice_levels WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.practice_sessions WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.submissions WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.credentials WHERE principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.positions WHERE owner_principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.items WHERE owner_principal_id = ANY($1))
                 OR EXISTS(SELECT FROM c2gm.source_games WHERE principal_id = ANY($1))
                 OR EXISTS(
                      SELECT FROM c2gm.source_game_revisions sgr
                      JOIN c2gm.source_games sg USING(source_game_id)
                      WHERE sg.principal_id = ANY($1)
                    )
                 OR EXISTS(SELECT FROM c2gm.import_watermarks WHERE principal_id = ANY($1))
                 OR ($2::text IS NOT NULL AND (
                      EXISTS(SELECT FROM c2gm.auth_subjects WHERE account_id = $2)
                      OR EXISTS(SELECT FROM c2gm.sessions WHERE account_id = $2)
                      OR EXISTS(SELECT FROM c2gm.billing_customers WHERE account_id = $2)
                    ))",
        )
        .bind(&principals)
        .bind(account_id.as_deref())
        .fetch_one(pool)
        .await?;

        if has_remaining_data {
            execute_erasure_job(
                pool,
                &format!("reapply-{}", r.get::<String, _>("ledger_id")),
                &owner_kind,
                account_id.as_deref(),
                &principals,
                batch_size.clamp(10, 5_000),
                false,
            )
            .await?;
            applied += 1;
        }
    }
    Ok(applied)
}

/// Revokes and tombstones genuinely expired guests while strictly skipping held principals (`T-037-09`).
pub async fn sweep_expired_guests(pool: &PgPool, batch_size: i64) -> Result<u64, StorageError> {
    let is_owner: bool =
        sqlx::query_scalar("SELECT pg_has_role(current_user, 'pg_database_owner', 'USAGE')")
            .fetch_one(pool)
            .await?;
    if !is_owner {
        return Err(StorageError::Forbidden);
    }

    let mut swept = 0u64;
    let expired: Vec<String> = sqlx::query_scalar(
        "SELECT p.principal_id::text
         FROM c2gm.principals p
         WHERE p.kind = 'GUEST'
           AND p.erased_at IS NULL
           AND p.retention_hold_at IS NULL
           AND p.expires_at <= clock_timestamp()
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
           AND NOT EXISTS(SELECT FROM c2gm.account_principals ap WHERE ap.principal_id = p.principal_id)
         ORDER BY p.expires_at, p.principal_id
         LIMIT $1",
    )
    .bind(batch_size.clamp(1, 1_000))
    .fetch_all(pool)
    .await?;

    let mut first_err: Option<StorageError> = None;
    for guest_id in expired {
        match initiate_guest_erasure(pool, &guest_id).await {
            Ok(_) => swept += 1,
            Err(StorageError::NotFound) => {}
            Err(err) => {
                first_err = Some(err);
                break;
            }
        }
    }
    if swept > 0 {
        process_pending_erasures(pool, batch_size).await?;
    }
    if let Some(err) = first_err {
        return Err(err);
    }
    Ok(swept)
}

pub fn serialize_principal_list_check(_conn: &mut PgConnection) {}
