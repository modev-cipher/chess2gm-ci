use sqlx::{PgPool, Postgres, Transaction};

use super::{dependency_failure, retryable};
use crate::{
    review::controller::classify,
    storage::{
        Repository, StorageError,
        outcomes::{record_rubric_outcomes, runs_requiring_reconciliation},
    },
};

pub async fn on_job_ended(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<bool, sqlx::Error> {
    apply_job_ending(tx, run_id, None, Repository::DEFAULT_RECOVERY_LIMIT).await
}

pub(crate) async fn apply_job_ending(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    ended_submission: Option<&str>,
    recovery_limit: u32,
) -> Result<bool, sqlx::Error> {
    let recorded =
        record_rubric_outcomes(tx, run_id, ended_submission, Some(recovery_limit)).await?;
    let classified = classify(tx, run_id).await.map_err(|error| match error {
        StorageError::Database(error) => error,
        _ => sqlx::Error::Protocol(error.to_string()),
    })?;
    let benchmark_advanced =
        crate::storage::benchmarks::advance_benchmark_run(tx, run_id, recovery_limit).await?;
    let legacy_advanced = advance_legacy_stage(tx, run_id, ended_submission).await?;
    Ok(recorded || classified || benchmark_advanced || legacy_advanced)
}

async fn advance_legacy_stage(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    ended_submission: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE c2gm.runs r SET state='RECOVERABLE_ERROR',revision=revision+1
         FROM c2gm.recoverable_audit_runs candidate
         WHERE r.run_id=$1 AND r.review_policy IS NULL AND candidate.run_id=r.run_id
           AND ($2::text IS NULL OR candidate.submission_id=$2)",
    )
    .bind(run_id)
    .bind(ended_submission)
    .execute(&mut **tx)
    .await?;
    Ok(updated.rows_affected() == 1)
}

#[derive(sqlx::FromRow)]
struct ExhaustedJob {
    run_id: String,
    submission_id: String,
    job_id: String,
    kind: String,
}

pub async fn cancel_inactive_jobs(pool: &PgPool, limit: i32) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar("SELECT c2gm.cancel_inactive_jobs($1)")
        .bind(limit)
        .fetch_one(pool)
        .await
}

pub async fn end_exhausted_jobs(pool: &PgPool, limit: i64) -> Result<usize, sqlx::Error> {
    end_exhausted_jobs_with_limit(pool, limit, Repository::DEFAULT_RECOVERY_LIMIT).await
}

pub async fn end_exhausted_jobs_with_limit(
    pool: &PgPool,
    limit: i64,
    recovery_limit: u32,
) -> Result<usize, sqlx::Error> {
    let candidates = sqlx::query_as::<_, ExhaustedJob>(
        "SELECT s.run_id::text,s.submission_id::text,j.job_id::text,j.kind
         FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
         WHERE j.state='RUNNING' AND j.lease_until<=clock_timestamp() AND j.attempts>=j.max_attempts
         ORDER BY j.lease_until,j.job_id LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    let mut ended = 0;
    let mut failure = None;
    for candidate in candidates {
        let mut result = end_one(pool, &candidate, recovery_limit).await;
        if result.as_ref().is_err_and(retryable) {
            result = end_one(pool, &candidate, recovery_limit).await;
        }
        match result {
            Ok(changed) => ended += usize::from(changed),
            Err(error) if dependency_failure(&error) => return Err(error),
            Err(error) => record_item_failure(&mut failure, error),
        }
    }
    failure.map_or(Ok(ended), Err)
}

async fn end_one(
    pool: &PgPool,
    target: &ExhaustedJob,
    recovery_limit: u32,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if !lock_run(&mut tx, &target.run_id).await? {
        return Ok(false);
    }
    let result = end_locked(&mut tx, target, recovery_limit).await;
    finish_transaction(tx, result).await
}

async fn end_locked(
    tx: &mut Transaction<'_, Postgres>,
    target: &ExhaustedJob,
    recovery_limit: u32,
) -> Result<bool, sqlx::Error> {
    sqlx::query("SELECT 1 FROM c2gm.submissions WHERE submission_id=$1 FOR UPDATE")
        .bind(&target.submission_id)
        .execute(&mut **tx)
        .await?;
    let ended: bool = sqlx::query_scalar("SELECT c2gm.end_exhausted_job($1)")
        .bind(&target.job_id)
        .fetch_one(&mut **tx)
        .await?;
    if ended && target.kind != "REPROCESS" {
        apply_job_ending(
            tx,
            &target.run_id,
            Some(&target.submission_id),
            recovery_limit,
        )
        .await?;
    }
    Ok(ended)
}

pub async fn reconcile_ended_jobs(pool: &PgPool, limit: i64) -> Result<usize, sqlx::Error> {
    reconcile_ended_jobs_with_limit(pool, limit, Repository::DEFAULT_RECOVERY_LIMIT).await
}

pub async fn reconcile_ended_jobs_with_limit(
    pool: &PgPool,
    limit: i64,
    recovery_limit: u32,
) -> Result<usize, sqlx::Error> {
    let runs = runs_requiring_reconciliation(pool, recovery_limit, limit).await?;
    let mut changed = 0;
    let mut failure = None;
    for run in runs {
        let mut result = reconcile_one(pool, &run, recovery_limit).await;
        if result.as_ref().is_err_and(retryable) {
            result = reconcile_one(pool, &run, recovery_limit).await;
        }
        match result {
            Ok(advanced) => changed += usize::from(advanced),
            Err(error) if dependency_failure(&error) => return Err(error),
            Err(error) => record_item_failure(&mut failure, error),
        }
    }
    failure.map_or(Ok(changed), Err)
}

async fn reconcile_one(pool: &PgPool, run: &str, recovery_limit: u32) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if !lock_run(&mut tx, run).await? {
        return Ok(false);
    }
    let result = apply_job_ending(&mut tx, run, None, recovery_limit).await;
    finish_transaction(tx, result).await
}

async fn lock_run(tx: &mut Transaction<'_, Postgres>, run_id: &str) -> Result<bool, sqlx::Error> {
    let locked: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM c2gm.runs WHERE run_id=$1 FOR UPDATE SKIP LOCKED")
            .bind(run_id)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(locked.is_some())
}

async fn finish_transaction(
    tx: Transaction<'_, Postgres>,
    result: Result<bool, sqlx::Error>,
) -> Result<bool, sqlx::Error> {
    match result {
        Ok(changed) => {
            tx.commit().await?;
            Ok(changed)
        }
        Err(error) => {
            tx.rollback().await?;
            Err(error)
        }
    }
}

fn record_item_failure(failure: &mut Option<sqlx::Error>, error: sqlx::Error) {
    if failure.is_none() {
        *failure = Some(error);
        return;
    }
    let code = error.as_database_error().and_then(|db| db.code());
    eprintln!(
        "Audit maintenance item failed ({})",
        code.as_deref().unwrap_or("connection")
    );
}
