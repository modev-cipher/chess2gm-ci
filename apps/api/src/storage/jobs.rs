use crate::{audit::stage::apply_job_ending, review::controller::classify};
use serde_json::{Value, json};

use super::{
    Repository, StorageError,
    commands::{command_digest, with_receipt},
    lock_active_principal, reserve_coverage,
};

#[derive(sqlx::FromRow)]
struct JobTarget {
    run_id: String,
    submission_id: String,
    principal_id: String,
    kind: String,
    run_state: String,
    staged: bool,
}

impl Repository {
    pub(crate) async fn cancel_audit_job(
        &self,
        principal: &str,
        job: &str,
    ) -> Result<String, StorageError> {
        let mut tx = self.pool.begin().await?;
        lock_active_principal(&mut tx, principal).await?;
        let target = sqlx::query_as::<_, JobTarget>(
            "SELECT p.run_id::text,j.submission_id::text,p.principal_id::text,j.kind,r.state AS run_state,
                    (r.review_policy='STAGED') IS TRUE AS staged
             FROM c2gm.job_progress p
             JOIN c2gm.runs r USING(run_id)
             JOIN c2gm.audit_jobs j USING(job_id)
             WHERE p.job_id=$2 AND p.principal_id=$1
             FOR UPDATE OF r",
        )
        .bind(principal)
        .bind(job)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StorageError::NotFound)?;
        if target.run_state == "BLIND_CHECK" {
            return Err(StorageError::BlindCheckPending);
        }
        if target.staged && target.kind != "REPROCESS" && target.run_state != "RESOLVED" {
            let audit_required: bool = sqlx::query_scalar(
                "SELECT NOT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)
                   AND NOT EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=$2)
                   AND EXISTS(SELECT FROM c2gm.submissions s WHERE s.submission_id=$2
                          AND (s.attempt_index=1 OR NOT EXISTS(SELECT FROM c2gm.submissions next
                                WHERE next.run_id=s.run_id AND next.attempt_index>s.attempt_index)))",
            )
            .bind(&target.run_id)
            .bind(&target.submission_id)
            .fetch_one(&mut *tx)
            .await?;
            if audit_required {
                return Err(StorageError::AuditRequired);
            }
        }
        let cancelled: bool = sqlx::query_scalar("SELECT c2gm.cancel_job($1,$2)")
            .bind(job)
            .bind(&target.principal_id)
            .fetch_one(&mut *tx)
            .await?;
        if cancelled && target.kind != "REPROCESS" {
            apply_job_ending(
                &mut tx,
                &target.run_id,
                Some(&target.submission_id),
                self.recovery_limit,
            )
            .await?;
        }
        let state = sqlx::query_scalar("SELECT state FROM c2gm.job_progress WHERE job_id=$1")
            .bind(job)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(state)
    }
}

#[derive(sqlx::FromRow)]
struct RecoveryTarget {
    run_id: String,
    principal_id: String,
    manifest_sha256: String,
    snapshot_sha256: String,
    staged: bool,
    blind_pending: bool,
}

impl Repository {
    pub(crate) async fn recover_audit_job(
        &self,
        principal: &str,
        submission: &str,
        command_key: &str,
    ) -> Result<Value, StorageError> {
        let digest = command_digest(json!({"submissionId":submission}))?;
        with_receipt(&self.pool, principal, "RECOVER_AUDIT", command_key, &digest, async |connection| {
            let target = sqlx::query_as::<_, RecoveryTarget>(
                "SELECT s.run_id::text,s.principal_id::text,s.manifest_sha256::text,s.snapshot_sha256::text,
                        (r.review_policy='STAGED') IS TRUE AS staged,r.state='BLIND_CHECK' AS blind_pending
                 FROM c2gm.submissions s JOIN c2gm.runs r USING(run_id)
                 WHERE s.submission_id=$2 AND s.principal_id=$1
                 FOR UPDATE OF r",
            )
            .bind(principal)
            .bind(submission)
            .fetch_optional(&mut **connection)
            .await?
            .ok_or(StorageError::NotFound)?;
            if target.blind_pending {
                return Err(StorageError::BlindCheckPending);
            }

            sqlx::query("SELECT 1 FROM c2gm.submissions WHERE submission_id=$1 FOR UPDATE")
                .bind(submission).execute(&mut **connection).await?;
            let available: bool = sqlx::query_scalar(
                "SELECT NOT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$2)
                 AND NOT EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=$1)
                 AND NOT EXISTS(SELECT FROM c2gm.audit_jobs WHERE submission_id=$1 AND state IN ('QUEUED','RUNNING'))
                 AND (SELECT count(*) FROM c2gm.audit_jobs WHERE submission_id=$1 AND kind='RECOVERY') < $3",
            )
            .bind(submission)
            .bind(&target.run_id)
            .bind(i64::from(self.recovery_limit))
            .fetch_one(&mut **connection)
            .await?;
            if !available {
                return Err(StorageError::RecoveryUnavailable);
            }
            self.admit_pending_job(connection, &target.principal_id, 1).await?;
            let job: String = sqlx::query_scalar(
                "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind)
                 VALUES(gen_random_uuid()::text,$1,$2,$3,'RECOVERY')
                 ON CONFLICT (submission_id) WHERE kind IN ('INITIAL','RECOVERY') AND state IN ('QUEUED','RUNNING')
                 DO NOTHING RETURNING job_id::text",
            )
            .bind(submission)
            .bind(&target.manifest_sha256)
            .bind(&target.snapshot_sha256)
            .fetch_optional(&mut **connection)
            .await?
            .ok_or(StorageError::RecoveryUnavailable)?;
            reserve_coverage(connection, &job, &target.snapshot_sha256, &target.manifest_sha256).await?;
            if target.staged {
                classify(connection, &target.run_id).await?;
            } else {
                sqlx::query(
                    "UPDATE c2gm.runs SET state='AUDITING',revision=revision+1
                     WHERE run_id=$1 AND state='RECOVERABLE_ERROR' AND $2=(
                       SELECT submission_id FROM c2gm.submissions WHERE run_id=$1 ORDER BY attempt_index DESC LIMIT 1
                     )",
                )
                .bind(&target.run_id)
                .bind(submission)
                .execute(&mut **connection)
                .await?;
            }
            Ok(json!({"jobId":job,"state":"QUEUED"}))
        }).await
    }
}
