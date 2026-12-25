use sqlx::PgPool;

use crate::{
    settings,
    storage::{
        StorageError,
        resolutions::{
            ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution,
        },
        review::insert_abandoned_review_event,
    },
};

#[derive(sqlx::FromRow)]
struct AbandonEvidence {
    initial_submission_id: Option<String>,
    initial_audit_id: Option<String>,
    final_submission_id: Option<String>,
}

const ELIGIBLE_PREDICATE: &str = "
  r.state <> 'RESOLVED'
  AND NOT EXISTS (SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id)
  AND (
    EXISTS (SELECT FROM c2gm.submissions s1 WHERE s1.run_id = r.run_id AND s1.attempt_index = 1)
    OR EXISTS (SELECT FROM c2gm.line_moves lm WHERE lm.run_id = r.run_id)
  )
  AND NOT EXISTS (
    SELECT FROM c2gm.audit_jobs j
    JOIN c2gm.submissions s USING(submission_id)
    WHERE s.run_id = r.run_id AND j.state IN ('QUEUED', 'RUNNING')
  )
  AND (
    r.block_id IS NULL
    OR EXISTS (
      SELECT FROM c2gm.training_blocks b
      WHERE b.block_id = r.block_id AND b.closed_at IS NOT NULL
    )
  )
  AND p.erased_at IS NULL
  AND NOT EXISTS (
    SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id
  )
  AND GREATEST(
    COALESCE((SELECT max(s.created_at) FROM c2gm.submissions s WHERE s.run_id = r.run_id), '-infinity'::timestamptz),
    COALESCE((SELECT max(lm.recorded_at) FROM c2gm.line_moves lm WHERE lm.run_id = r.run_id), '-infinity'::timestamptz),
    COALESCE((SELECT max(hc.authorized_at) FROM c2gm.help_commands hc WHERE hc.run_id = r.run_id), '-infinity'::timestamptz),
    COALESCE((SELECT max(re.created_at) FROM c2gm.review_events re WHERE re.run_id = r.run_id), '-infinity'::timestamptz),
    COALESCE(
      (SELECT max(ca.entered_at)
       FROM c2gm.challenge_attempts ca
       JOIN c2gm.challenges c USING(challenge_id)
       WHERE c.run_id = r.run_id),
      '-infinity'::timestamptz
    )
  ) < (COALESCE(to_timestamp($1::double precision / 1000.0), clock_timestamp()) - make_interval(days => $2))
";

/// Closes runs idle beyond `settings.runAbandonAfterDays` under per-run locks.
pub async fn close_abandoned(
    pool: &PgPool,
    now_ms: impl Into<Option<i64>>,
    limit: i64,
) -> Result<u64, StorageError> {
    if limit <= 0 {
        return Ok(0);
    }
    let now_ms = now_ms.into();
    let mut conn = pool.acquire().await?;
    let current_settings = settings::current(&mut conn).await?;
    let abandon_days: i32 = current_settings
        .settings
        .get("runAbandonAfterDays")
        .and_then(|value| value.as_i64())
        .filter(|&days| days > 0)
        .and_then(|days| i32::try_from(days).ok())
        .ok_or(StorageError::Invalid("MISSING_ABANDON_SETTING"))?;
    drop(conn);

    let select_sql = format!(
        "SELECT r.run_id::text
         FROM c2gm.runs r
         JOIN c2gm.principals p USING(principal_id)
         WHERE {ELIGIBLE_PREDICATE}
         ORDER BY r.created_at, r.run_id
         LIMIT $3"
    );
    let candidate_ids: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(select_sql))
        .bind(now_ms.map(|ms| ms as f64))
        .bind(abandon_days)
        .bind(limit)
        .fetch_all(pool)
        .await?;

    let recheck_sql = format!(
        "SELECT
           (SELECT s1.submission_id::text FROM c2gm.submissions s1
            WHERE s1.run_id = r.run_id AND s1.attempt_index = 1) AS initial_submission_id,
           (SELECT a.audit_id::text
            FROM c2gm.submissions s1
            JOIN c2gm.audit_baselines b ON b.submission_id = s1.submission_id
            JOIN c2gm.audits a ON a.audit_id = b.audit_id
            WHERE s1.run_id = r.run_id AND s1.attempt_index = 1 AND a.status = 'COMPLETE') AS initial_audit_id,
           (SELECT sl.submission_id::text FROM c2gm.submissions sl
            WHERE sl.run_id = r.run_id ORDER BY sl.attempt_index DESC LIMIT 1) AS final_submission_id
         FROM c2gm.runs r
         JOIN c2gm.principals p USING(principal_id)
         WHERE r.run_id = $3 AND {ELIGIBLE_PREDICATE}
         FOR UPDATE OF r SKIP LOCKED"
    );

    let mut closed = 0u64;
    for run_id in candidate_ids {
        let mut tx = pool.begin().await?;
        let Some(evidence) =
            sqlx::query_as::<_, AbandonEvidence>(sqlx::AssertSqlSafe(recheck_sql.clone()))
                .bind(now_ms.map(|ms| ms as f64))
                .bind(abandon_days)
                .bind(&run_id)
                .fetch_optional(&mut *tx)
                .await?
        else {
            continue;
        };

        insert_abandoned_review_event(
            &mut tx,
            &run_id,
            evidence.final_submission_id.as_deref(),
            &current_settings.settings_version_id,
        )
        .await?;

        insert_resolution(
            &mut tx,
            &ResolutionInput {
                run_id: &run_id,
                initial_submission_id: evidence.initial_submission_id.as_deref(),
                initial_audit_id: evidence.initial_audit_id.as_deref(),
                final_submission_id: evidence.final_submission_id.as_deref(),
                outcome: ResolutionOutcome::Abandoned,
                verification: ResolutionVerification::Expiry,
            },
        )
        .await?;

        tx.commit().await?;
        closed += 1;
    }

    Ok(closed)
}
