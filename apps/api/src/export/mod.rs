pub mod registry;

use crate::{
    identity::{random_hex, sha256_hex},
    storage::StorageError,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool, Row};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportJobView {
    pub export_id: String,
    pub state: String,
    pub expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WithheldEntry {
    kind: &'static str,
    id: String,
    reason: &'static str,
}

pub async fn create_export_job(
    pool: &PgPool,
    owner_kind: &str,
    owner_id: &str,
    acting_principal_id: &str,
) -> Result<ExportJobView, StorageError> {
    let mut tx = pool.begin().await?;
    if owner_kind == "ACCOUNT" {
        // Lock account before principals to match the global accounts -> principals lock order.
        let account_active: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
        )
        .bind(owner_id)
        .fetch_optional(&mut *tx)
        .await?;
        if account_active.is_none() {
            return Err(StorageError::NotFound);
        }
        crate::storage::lock_active_principal(&mut tx, acting_principal_id).await?;
    } else if owner_id != acting_principal_id {
        return Err(StorageError::NotFound);
    } else {
        crate::storage::lock_active_principal(&mut tx, acting_principal_id).await?;
    }
    let principals = resolve_export_principals(&mut tx, owner_kind, owner_id).await?;
    let (archive, manifest) = build_archive(&mut tx, owner_kind, owner_id, &principals).await?;

    let export_id = format!(
        "exp-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let expires_at: String = sqlx::query_scalar(
        "INSERT INTO c2gm.export_jobs(
           export_id, owner_kind, owner_id, acting_principal_id,
           state, manifest, archive, expires_at
         ) VALUES ($1, $2, $3, $4, 'READY', $5, $6, clock_timestamp() + interval '24 hours')
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&export_id)
    .bind(owner_kind)
    .bind(owner_id)
    .bind(acting_principal_id)
    .bind(&manifest)
    .bind(&archive)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ExportJobView {
        export_id,
        state: "READY".to_owned(),
        expires_at,
        downloaded_at: None,
        manifest: Some(manifest),
        archive: None,
    })
}

pub async fn get_export_one_time(
    pool: &PgPool,
    owner_kind: &str,
    owner_id: &str,
    export_id: &str,
) -> Result<ExportJobView, StorageError> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "SELECT export_id::text,
                owner_kind,
                owner_id::text,
                state,
                manifest,
                archive,
                expires_at <= clock_timestamp() AS expired,
                to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                to_char(downloaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS downloaded_at
         FROM c2gm.export_jobs
         WHERE export_id = $1
         FOR UPDATE",
    )
    .bind(export_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(r) = row else {
        return Err(StorageError::NotFound);
    };
    let row_owner_kind: String = r.get("owner_kind");
    let row_owner_id: String = r.get("owner_id");
    if row_owner_kind != owner_kind || row_owner_id != owner_id {
        return Err(StorageError::NotFound);
    }

    let state: String = r.get("state");
    let expired: bool = r.get("expired");
    let expires_at: String = r.get("expires_at");
    let manifest: Option<Value> = r.get("manifest");

    if state == "READY" && expired {
        sqlx::query(
            "UPDATE c2gm.export_jobs SET state = 'EXPIRED', archive = NULL WHERE export_id = $1",
        )
        .bind(export_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Err(StorageError::Gone("EXPORT_EXPIRED"));
    }

    if state == "READY" {
        let archive: Option<Value> = r.get("archive");
        let downloaded_at: String = sqlx::query_scalar(
            "UPDATE c2gm.export_jobs
             SET state = 'DOWNLOADED',
                 downloaded_at = clock_timestamp(),
                 archive = NULL
             WHERE export_id = $1 AND state = 'READY'
             RETURNING to_char(downloaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
        )
        .bind(export_id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(ExportJobView {
            export_id: export_id.to_owned(),
            state: "DOWNLOADED".to_owned(),
            expires_at,
            downloaded_at: Some(downloaded_at),
            manifest,
            archive,
        });
    }

    tx.commit().await?;
    Ok(ExportJobView {
        export_id: export_id.to_owned(),
        state,
        expires_at,
        downloaded_at: r.get("downloaded_at"),
        manifest,
        archive: None,
    })
}

async fn resolve_export_principals(
    tx: &mut PgConnection,
    owner_kind: &str,
    owner_id: &str,
) -> Result<Vec<String>, StorageError> {
    if owner_kind == "ACCOUNT" {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT ap.principal_id::text
             FROM c2gm.account_principals ap
             JOIN c2gm.principals p USING(principal_id)
             WHERE ap.account_id = $1
               AND p.erased_at IS NULL
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
             ORDER BY ap.claimed_at, ap.principal_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        if ids.is_empty() {
            return Err(StorageError::NotFound);
        }
        Ok(ids)
    } else {
        Ok(vec![owner_id.to_owned()])
    }
}

async fn build_archive(
    tx: &mut PgConnection,
    owner_kind: &str,
    owner_id: &str,
    principals: &[String],
) -> Result<(Value, Value), StorageError> {
    let mut records: Map<String, Value> = Map::new();
    let mut withheld: Vec<WithheldEntry> = Vec::new();

    // 1. Account & principals metadata (never raw secrets/hashes).
    let principals_rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', p.principal_id,
           'kind', p.kind,
           'expiresAt', to_char(p.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'retentionHoldAt', to_char(p.retention_hold_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'createdAt', to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.principals p
         WHERE p.principal_id = ANY($1)
         ORDER BY p.created_at, p.principal_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("principals".into(), Value::Array(principals_rows));

    if owner_kind == "ACCOUNT" {
        let accounts_rows: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'accountId', a.account_id,
               'createdAt', to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.accounts a
             WHERE a.account_id = $1 AND a.erased_at IS NULL",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("accounts".into(), Value::Array(accounts_rows));

        let links: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'accountId', account_id,
               'principalId', principal_id,
               'role', role,
               'claimedAt', to_char(claimed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.account_principals
             WHERE account_id = $1
             ORDER BY claimed_at, principal_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("accountPrincipals".into(), Value::Array(links));

        let subjects: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'provider', provider,
               'emailNormalized', email_normalized,
               'emailVerified', email_verified,
               'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.auth_subjects
             WHERE account_id = $1
             ORDER BY created_at, provider",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("authSubjects".into(), Value::Array(subjects));

        // Redact session token hashes completely.
        let sessions_meta: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'expiresAt', to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'lastSeenAt', to_char(last_seen_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'revoked', revoked_at IS NOT NULL
             )
             FROM c2gm.sessions
             WHERE account_id = $1
             ORDER BY created_at",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("sessions".into(), Value::Array(sessions_meta));

        let subs: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'polarSubscriptionId', polar_subscription_id,
               'planKey', plan_key,
               'status', status,
               'cancelAtPeriodEnd', cancel_at_period_end,
               'currentPeriodEnd', to_char(current_period_end AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.polar_subscriptions
             WHERE account_id = $1
             ORDER BY created_at",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("subscriptions".into(), Value::Array(subs));

        let orders: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'polarOrderId', polar_order_id,
               'status', status,
               'amountCents', amount_cents,
               'currency', currency,
               'refundedCents', refunded_cents,
               'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.billing_orders
             WHERE account_id = $1
             ORDER BY created_at",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("billingOrders".into(), Value::Array(orders));

        let billing_customers: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'polarCustomerId', polar_customer_id,
               'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.billing_customers
             WHERE account_id = $1",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("billingCustomers".into(), Value::Array(billing_customers));

        let billing_checkouts: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'checkoutId', checkout_id,
               'planKey', plan_key,
               'state', state,
               'expiresAt', to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.billing_checkouts
             WHERE account_id = $1
             ORDER BY created_at, checkout_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("billingCheckouts".into(), Value::Array(billing_checkouts));

        let billing_refunds: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'polarRefundId', br.polar_refund_id,
               'polarOrderId', br.polar_order_id,
               'status', br.status,
               'amountCents', br.amount_cents,
               'revokedAccess', br.revoked_access,
               'createdAt', to_char(br.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.billing_refunds br
             JOIN c2gm.billing_orders bo USING(polar_order_id)
             WHERE bo.account_id = $1
             ORDER BY br.created_at, br.polar_refund_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("billingRefunds".into(), Value::Array(billing_refunds));

        let access_grants: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'grantId', grant_id,
               'tier', tier,
               'reason', reason,
               'startsAt', to_char(starts_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'expiresAt', to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
               'revokedAt', CASE WHEN revoked_at IS NULL THEN NULL ELSE to_char(revoked_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') END
             )
             FROM c2gm.access_grants
             WHERE account_id = $1
             ORDER BY created_at, grant_id",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("accessGrants".into(), Value::Array(access_grants));

        let entitlements: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object(
               'tier', tier,
               'source', source,
               'validUntil', CASE WHEN valid_until IS NULL THEN NULL ELSE to_char(valid_until AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') END,
               'updatedAt', to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             )
             FROM c2gm.account_entitlements
             WHERE account_id = $1",
        )
        .bind(owner_id)
        .fetch_all(&mut *tx)
        .await?;
        records.insert("accountEntitlements".into(), Value::Array(entitlements));
    }

    let cred_meta: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id,
           'scope', scope,
           'expiresAt', to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'revoked', revoked_at IS NOT NULL
         )
         FROM c2gm.credentials
         WHERE principal_id = ANY($1)
         ORDER BY principal_id, expires_at",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("credentials".into(), Value::Array(cred_meta));

    // 2. Runs, drafts, submissions, help, challenges, resolutions, review_events, exposures, activity.
    let runs: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'runId', run_id, 'principalId', principal_id, 'positionId', position_id,
           'exerciseVersionId', exercise_version_id, 'mode', mode, 'drill', drill,
           'purpose', purpose, 'reviewPolicy', review_policy, 'countsTowardMastery', counts_toward_mastery,
           'analysisOrigin', analysis_origin, 'linkedRunId', linked_run_id, 'blockId', block_id,
           'sessionId', session_id, 'sessionOrdinal', session_ordinal,
           'state', state, 'revision', revision,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.runs WHERE principal_id = ANY($1) ORDER BY created_at, run_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("runs".into(), Value::Array(runs));

    let drafts: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'draftId', d.draft_id, 'runId', d.run_id, 'revision', d.revision,
           'snapshot', d.snapshot,
           'updatedAt', to_char(d.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.drafts d JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1) ORDER BY d.updated_at, d.draft_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("drafts".into(), Value::Array(drafts));

    let submissions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'submissionId', submission_id, 'runId', run_id, 'principalId', principal_id,
           'mode', mode, 'attemptIndex', attempt_index,
           'snapshot', snapshot, 'snapshotSha256', snapshot_sha256,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.submissions WHERE principal_id = ANY($1) ORDER BY created_at, submission_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("submissions".into(), Value::Array(submissions));

    // Audits & outcomes: include ONLY for resolved runs; withhold unresolved runs (`T-037-06`).
    let mut included_audits = Vec::new();
    let audit_rows = sqlx::query(
        "SELECT a.audit_id::text, a.submission_id::text, s.run_id::text,
                a.status, a.faults, a.grade, a.evidence,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = s.run_id) AS resolved
         FROM c2gm.audits a
         JOIN c2gm.submissions s USING(submission_id)
         WHERE s.principal_id = ANY($1)
         ORDER BY a.sequence, a.audit_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in audit_rows {
        let audit_id: String = r.get("audit_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_audits.push(json!({
                "auditId": audit_id,
                "submissionId": r.get::<String, _>("submission_id"),
                "runId": r.get::<String, _>("run_id"),
                "status": r.get::<String, _>("status"),
                "faults": r.get::<Value, _>("faults"),
                "grade": r.get::<Option<Value>, _>("grade"),
                "evidence": r.get::<Value, _>("evidence"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "audit",
                id: audit_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("audits".into(), Value::Array(included_audits));

    let mut included_work_units = Vec::new();
    let wu_rows = sqlx::query(
        "SELECT wu.work_unit_id::text, wu.job_id::text, wu.coverage_key::text, wu.kind,
                wu.input, wu.required, wu.state, wu.result, wu.accepted_lease_token,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = s.run_id) AS resolved
         FROM c2gm.work_units wu
         JOIN c2gm.audit_jobs j USING(job_id)
         JOIN c2gm.submissions s USING(submission_id)
         WHERE s.principal_id = ANY($1)
         ORDER BY j.created_at, wu.job_id, wu.coverage_key, wu.work_unit_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in wu_rows {
        let wu_id: String = r.get("work_unit_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_work_units.push(json!({
                "workUnitId": wu_id,
                "jobId": r.get::<String, _>("job_id"),
                "coverageKey": r.get::<String, _>("coverage_key"),
                "kind": r.get::<String, _>("kind"),
                "input": r.get::<Value, _>("input"),
                "required": r.get::<bool, _>("required"),
                "state": r.get::<String, _>("state"),
                "result": r.get::<Option<Value>, _>("result"),
                "acceptedLeaseToken": r.get::<Option<i64>, _>("accepted_lease_token"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "workUnit",
                id: wu_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("workUnits".into(), Value::Array(included_work_units));

    let mut included_baselines = Vec::new();
    let ab_rows = sqlx::query(
        "SELECT ab.submission_id::text, ab.audit_id::text, s.run_id::text,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = s.run_id) AS resolved
         FROM c2gm.audit_baselines ab
         JOIN c2gm.submissions s USING(submission_id)
         WHERE s.principal_id = ANY($1)
         ORDER BY s.created_at, ab.submission_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in ab_rows {
        let sub_id: String = r.get("submission_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_baselines.push(json!({
                "submissionId": sub_id,
                "auditId": r.get::<String, _>("audit_id"),
                "runId": r.get::<String, _>("run_id"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "auditBaseline",
                id: sub_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("auditBaselines".into(), Value::Array(included_baselines));

    let mut included_outcomes = Vec::new();
    let outcome_rows = sqlx::query(
        "SELECT o.submission_id::text, o.run_id::text, o.decision, o.justification,
                o.fault_families, o.purpose, o.review_policy, o.counts_toward_mastery,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = o.run_id) AS resolved
         FROM c2gm.outcome_records o
         WHERE o.principal_id = ANY($1)
         ORDER BY o.created_at, o.submission_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in outcome_rows {
        let sub_id: String = r.get("submission_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_outcomes.push(json!({
                "submissionId": sub_id,
                "runId": r.get::<String, _>("run_id"),
                "decision": r.get::<String, _>("decision"),
                "justification": r.get::<Option<String>, _>("justification"),
                "faultFamilies": r.get::<Value, _>("fault_families"),
                "purpose": r.get::<String, _>("purpose"),
                "reviewPolicy": r.get::<String, _>("review_policy"),
                "countsTowardMastery": r.get::<bool, _>("counts_toward_mastery"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "outcome",
                id: sub_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("outcomes".into(), Value::Array(included_outcomes));

    let resolutions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'runId', res.run_id, 'outcome', res.outcome, 'verificationKind', res.verification_kind,
           'challengeIds', res.challenge_ids,
           'resolvedAt', to_char(res.resolved_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.resolutions res JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1) ORDER BY res.resolved_at, res.run_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("resolutions".into(), Value::Array(resolutions));

    let help_cmds: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'eventId', h.event_id, 'runId', h.run_id, 'submissionId', h.submission_id, 'tier', h.tier,
           'authorizedAt', to_char(h.authorized_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.help_commands h JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1) ORDER BY h.authorized_at, h.event_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("helpCommands".into(), Value::Array(help_cmds));

    let challenges: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'challengeId', c.challenge_id, 'runId', c.run_id, 'sourceAuditId', c.source_audit_id,
           'faultIds', c.fault_ids, 'legalAncestorFen', c.legal_ancestor_fen
         )
         FROM c2gm.challenges c JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1) ORDER BY c.challenge_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("challenges".into(), Value::Array(challenges));

    let exposures: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'exposureId', exposure_id, 'principalId', principal_id, 'positionKey', position_key,
           'source', source, 'runId', run_id, 'purpose', purpose,
           'shownAt', to_char(shown_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.exposures WHERE principal_id = ANY($1) ORDER BY shown_at, exposure_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("exposures".into(), Value::Array(exposures));

    let activity: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'eventId', event_id, 'principalId', principal_id, 'kind', kind,
           'purpose', purpose, 'skill', skill, 'theme', theme, 'depth', depth,
           'runId', run_id, 'exerciseVersionId', exercise_version_id,
           'durationMs', duration_ms, 'capped', capped,
           'startedAt', to_char(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.activity_events WHERE principal_id = ANY($1) ORDER BY started_at, event_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("activityEvents".into(), Value::Array(activity));

    let games: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'sourceGameId', source_game_id, 'principalId', principal_id,
           'platform', platform, 'upstreamGameId', upstream_game_id,
           'rootFen', root_fen, 'moves', moves, 'playerColor', player_color,
           'gameResult', game_result, 'variant', variant
         )
         FROM c2gm.source_games WHERE principal_id = ANY($1) ORDER BY source_game_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("sourceGames".into(), Value::Array(games));

    let source_game_revisions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'revisionId', r.revision_id, 'sourceGameId', r.source_game_id,
           'contentSha256', r.content_sha256, 'moves', r.moves,
           'clocksSeconds', r.clocks_seconds,
           'observedAt', to_char(r.observed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.source_game_revisions r
         JOIN c2gm.source_games sg USING(source_game_id)
         WHERE sg.principal_id = ANY($1)
         ORDER BY r.observed_at, r.revision_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "sourceGameRevisions".into(),
        Value::Array(source_game_revisions),
    );

    let position_sources: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'positionId', position_id, 'principalId', principal_id,
           'sourceGameId', source_game_id, 'ply', ply,
           'sourceSha256', source_sha256,
           'miningVersion', mining_version, 'revisionId', revision_id
         )
         FROM c2gm.position_sources WHERE principal_id = ANY($1)
         ORDER BY source_game_id, ply, position_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("positionSources".into(), Value::Array(position_sources));

    let game_analysis_jobs: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'jobId', job_id, 'principalId', principal_id, 'sourceGameId', source_game_id,
           'configVersion', config_version, 'state', state, 'pliesDone', plies_done
         )
         FROM c2gm.game_analysis_jobs WHERE principal_id = ANY($1) ORDER BY created_at, job_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("gameAnalysisJobs".into(), Value::Array(game_analysis_jobs));

    let game_measures: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'sourceGameId', gm.source_game_id, 'configVersion', gm.config_version,
           'measures', gm.measures,
           'computedAt', to_char(gm.computed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.game_measures gm
         JOIN c2gm.source_games sg USING(source_game_id)
         WHERE sg.principal_id = ANY($1)
         ORDER BY gm.source_game_id, gm.config_version",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("gameMeasures".into(), Value::Array(game_measures));

    let game_baselines: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'baselineId', baseline_id, 'principalId', principal_id,
           'timeControlClass', time_control_class, 'handle', handle,
           'platform', platform, 'ruleVersion', rule_version,
           'periodStart', to_char(period_start AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'periodEnd', to_char(period_end AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'gameCount', game_count, 'configVersion', config_version, 'figures', figures
         )
         FROM c2gm.game_baselines WHERE principal_id = ANY($1) ORDER BY created_at, baseline_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("gameBaselines".into(), Value::Array(game_baselines));

    let evidence_projection: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'mode', mode, 'skill', skill, 'theme', theme,
           'depth', depth, 'purpose', purpose, 'truthSourceType', truth_source_type,
           'exposure', exposure, 'difficultyBand', difficulty_band,
           'projectionVersion', projection_version, 'n', n,
           'notAssessedN', not_assessed_n, 'decisionCounts', decision_counts,
           'justificationCounts', justification_counts
         )
         FROM c2gm.evidence_projection WHERE principal_id = ANY($1)
         ORDER BY mode, skill, theme, depth, purpose, exposure, difficulty_band",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "evidenceProjection".into(),
        Value::Array(evidence_projection),
    );

    let resolution_metrics: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'mode', mode, 'drill', drill,
           'assessedFirstAttempts', assessed_first_attempts, 'initiallyFlawed', initially_flawed,
           'unassistedCorrections', unassisted_corrections, 'correctedAtBlindCheck', corrected_at_blind_check,
           'assistedCorrections', assisted_corrections, 'closedWithoutCorrection', closed_without_correction,
           'givenUp', given_up, 'abandoned', abandoned, 'unresolved', unresolved,
           'assessmentPending', assessment_pending, 'skipped', skipped
         )
         FROM c2gm.resolution_metrics WHERE principal_id = ANY($1) ORDER BY mode, drill",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("resolutionMetrics".into(), Value::Array(resolution_metrics));

    let fault_family_metrics: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'mode', mode, 'drill', drill,
           'family', family, 'exposure', exposure, 'difficultyBand', difficulty_band,
           'assessedN', assessed_n, 'presentN', present_n
         )
         FROM c2gm.fault_family_metrics WHERE principal_id = ANY($1)
         ORDER BY mode, drill, family, exposure, difficulty_band",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "faultFamilyMetrics".into(),
        Value::Array(fault_family_metrics),
    );

    let review_schedule: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'itemId', item_id, 'kind', kind,
           'dueAt', to_char(due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'intervalIndex', interval_index, 'settingsVersionId', settings_version_id
         )
         FROM c2gm.review_schedule WHERE principal_id = ANY($1) ORDER BY due_at, item_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("reviewSchedule".into(), Value::Array(review_schedule));

    let goals: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'goalId', goal_id, 'principalId', principal_id, 'kind', kind,
           'detail', detail, 'weightingEnabled', weighting_enabled
         )
         FROM c2gm.goals WHERE principal_id = ANY($1) ORDER BY created_at, goal_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("goals".into(), Value::Array(goals));

    let weekly_targets: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'weekStart', to_char(week_start, 'YYYY-MM-DD'),
           'targetDays', target_days, 'timezone', timezone, 'enabled', enabled
         )
         FROM c2gm.weekly_targets WHERE principal_id = ANY($1) ORDER BY week_start",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("weeklyTargets".into(), Value::Array(weekly_targets));

    let kept_positions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'itemId', item_id,
           'keptAt', to_char(kept_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'removedAt', to_char(removed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.kept_positions WHERE principal_id = ANY($1) ORDER BY kept_at, item_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("keptPositions".into(), Value::Array(kept_positions));

    let benchmark_sessions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'blockId', block_id, 'principalId', principal_id, 'formId', form_id,
           'conditions', conditions,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.benchmark_sessions WHERE principal_id = ANY($1) ORDER BY created_at, block_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("benchmarkSessions".into(), Value::Array(benchmark_sessions));

    let benchmark_close_requests: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'blockId', block_id, 'principalId', principal_id, 'abandoned', abandoned,
           'requestedAt', to_char(requested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.benchmark_close_requests WHERE principal_id = ANY($1) ORDER BY requested_at, block_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "benchmarkCloseRequests".into(),
        Value::Array(benchmark_close_requests),
    );

    let benchmark_results: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'resultId', result_id, 'principalId', principal_id, 'blockId', block_id,
           'formId', form_id, 'kind', kind, 'conditions', conditions, 'figures', figures,
           'servedMembers', served_members,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.benchmark_results WHERE principal_id = ANY($1) ORDER BY created_at, result_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("benchmarkResults".into(), Value::Array(benchmark_results));

    let session_plans: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'planId', plan_id, 'principalId', principal_id,
           'settingsVersionId', settings_version_id, 'parentPlanId', parent_plan_id,
           'minutes', minutes,
           'items', COALESCE(
             (SELECT jsonb_agg(jsonb_build_object('ordinal', (slot->>'ordinal')::bigint)
                               ORDER BY (slot->>'ordinal')::bigint)
              FROM jsonb_array_elements(items) slot),
             '[]'::jsonb
           ),
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.session_plans WHERE principal_id = ANY($1) ORDER BY created_at, plan_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("sessionPlans".into(), Value::Array(session_plans));

    let practice_sessions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'sessionId', session_id, 'principalId', principal_id,
           'planId', plan_id, 'kind', kind, 'mode', mode,
           'startedAt', to_char(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'endedAt', CASE WHEN ended_at IS NULL THEN NULL ELSE to_char(ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') END
         )
         FROM c2gm.practice_sessions WHERE principal_id = ANY($1) ORDER BY started_at, session_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("practiceSessions".into(), Value::Array(practice_sessions));

    let practice_levels: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'levelNumber', level_number, 'principalId', principal_id,
           'level', level, 'source', source,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.practice_levels WHERE principal_id = ANY($1)
         ORDER BY level_number",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("practiceLevels".into(), Value::Array(practice_levels));

    // A bag holds a fixed number of each role, so its order or its past servings would tell the
    // player what is left in it.
    let mut practice_bags = Vec::new();
    let bag_rows: Vec<(Value, String, bool)> = sqlx::query_as(
        "SELECT jsonb_build_object(
           'principalId', b.principal_id, 'bagNumber', b.bag_number,
           'roles', b.roles, 'settingsVersionId', b.settings_version_id,
           'createdAt', to_char(b.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         ),
         b.principal_id || ':' || b.bag_number,
         (SELECT count(*) = 20 FROM c2gm.practice_servings ps
          JOIN c2gm.resolutions res USING(run_id)
          WHERE ps.bag_principal_id = b.principal_id AND ps.bag_number = b.bag_number)
         FROM c2gm.practice_bags b WHERE b.principal_id = ANY($1)
         ORDER BY b.bag_number, b.principal_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for (bag, id, finished) in bag_rows {
        if finished {
            practice_bags.push(bag);
        } else {
            withheld.push(WithheldEntry {
                kind: "practiceBag",
                id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("practiceBags".into(), Value::Array(practice_bags));

    let mut included_servings = Vec::new();
    let serving_rows = sqlx::query(
        "SELECT ps.run_id::text, ps.principal_id::text, ps.bag_principal_id::text,
                ps.bag_number, ps.slot, ps.level, ps.requested_role, ps.served_role,
                ps.difficulty_band, ps.theme::text, ps.fallback,
                to_char(ps.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                (SELECT count(*) = 20 FROM c2gm.practice_servings same
                 JOIN c2gm.resolutions res USING(run_id)
                 WHERE same.bag_principal_id = ps.bag_principal_id
                   AND same.bag_number = ps.bag_number) AS bag_finished
         FROM c2gm.practice_servings ps
         WHERE ps.principal_id = ANY($1)
         ORDER BY ps.bag_number, ps.slot, ps.run_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in serving_rows {
        let run_id: String = r.get("run_id");
        let bag_finished: bool = r.get("bag_finished");
        if bag_finished {
            included_servings.push(json!({
                "runId": run_id,
                "principalId": r.get::<String, _>("principal_id"),
                "bagPrincipalId": r.get::<String, _>("bag_principal_id"),
                "bagNumber": r.get::<i32, _>("bag_number"),
                "slot": r.get::<i16, _>("slot"),
                "level": r.get::<String, _>("level"),
                "requestedRole": r.get::<String, _>("requested_role"),
                "servedRole": r.get::<String, _>("served_role"),
                "difficultyBand": r.get::<i16, _>("difficulty_band"),
                "theme": r.get::<String, _>("theme"),
                "fallback": r.get::<Option<String>, _>("fallback"),
                "createdAt": r.get::<String, _>("created_at"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "practiceServing",
                id: run_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert("practiceServings".into(), Value::Array(included_servings));

    let playout_attempts: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'attemptId', attempt_id, 'runId', run_id, 'principalId', principal_id,
           'attemptNumber', attempt_number, 'purpose', purpose, 'state', state,
           'stopReason', stop_reason, 'startingFen', starting_fen, 'currentFen', current_fen,
           'targetBand', target_band, 'currentPly', current_ply, 'finalBand', final_band,
           'engineBanded', engine_banded, 'submissionId', submission_id,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.playout_attempts WHERE principal_id = ANY($1) ORDER BY created_at, attempt_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("playoutAttempts".into(), Value::Array(playout_attempts));

    let playout_moves: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'attemptId', pm.attempt_id, 'ply', pm.ply, 'actor', pm.actor,
           'uci', pm.uci, 'resultingFen', pm.resulting_fen, 'band', pm.band,
           'mark', pm.mark, 'engineBanded', pm.engine_banded, 'inTablebase', pm.in_tablebase
         )
         FROM c2gm.playout_moves pm
         JOIN c2gm.playout_attempts pa USING(attempt_id)
         WHERE pa.principal_id = ANY($1)
         ORDER BY pm.attempt_id, pm.ply",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("playoutMoves".into(), Value::Array(playout_moves));

    let line_moves: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'runId', lm.run_id, 'sequence', lm.sequence, 'step', lm.step,
           'uci', lm.uci, 'verdict', lm.verdict, 'reply', lm.reply,
           'recordedAt', to_char(lm.recorded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.line_moves lm
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY lm.run_id, lm.sequence",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("lineMoves".into(), Value::Array(line_moves));

    let repertoire_moves: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'moveId', move_id, 'principalId', principal_id, 'side', side,
           'positionKey', position_key, 'rootFen', root_fen, 'moveUci', move_uci,
           'source', source, 'active', active,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'removedAt', CASE WHEN removed_at IS NULL THEN NULL ELSE to_char(removed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') END
         )
         FROM c2gm.repertoire_moves WHERE principal_id = ANY($1) ORDER BY created_at, move_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("repertoireMoves".into(), Value::Array(repertoire_moves));

    let recall_soundness: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'runId', run_id, 'principalId', principal_id,
           'evaluatedMoveUci', evaluated_move_uci, 'assessment', assessment,
           'cpLoss', cp_loss, 'manifestSha256', manifest_sha256,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.recall_soundness WHERE principal_id = ANY($1) ORDER BY created_at, run_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("recallSoundness".into(), Value::Array(recall_soundness));

    let imports: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'importId', import_id, 'principalId', principal_id,
           'platform', platform, 'username', username, 'state', state
         )
         FROM c2gm.import_jobs WHERE principal_id = ANY($1) ORDER BY import_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("importJobs".into(), Value::Array(imports));

    let import_watermarks: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'platform', platform, 'username', username,
           'newestPlayedAt', to_char(newest_played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'updatedAt', to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.import_watermarks
         WHERE principal_id = ANY($1)
         ORDER BY platform, username, principal_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("importWatermarks".into(), Value::Array(import_watermarks));

    let training_blocks: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'blockId', block_id, 'principalId', principal_id, 'kind', kind,
           'durationMs', duration_ms, 'abandoned', abandoned,
           'startedAt', to_char(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
           'closedAt', CASE WHEN closed_at IS NULL THEN NULL ELSE to_char(closed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') END
         )
         FROM c2gm.training_blocks WHERE principal_id = ANY($1) ORDER BY started_at, block_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("trainingBlocks".into(), Value::Array(training_blocks));

    let submission_legality: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'submissionId', sl.submission_id, 'rulesVersion', sl.rules_version, 'facts', sl.facts
         )
         FROM c2gm.submission_legality sl
         JOIN c2gm.submissions s USING(submission_id)
         WHERE s.principal_id = ANY($1)
         ORDER BY s.created_at, sl.submission_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "submissionLegality".into(),
        Value::Array(submission_legality),
    );

    let audit_jobs: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'jobId', j.job_id, 'submissionId', j.submission_id, 'manifestSha256', j.manifest_sha256,
           'kind', j.kind, 'state', j.state, 'attempts', j.attempts,
           'createdAt', to_char(j.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.audit_jobs j
         JOIN c2gm.submissions s USING(submission_id)
         WHERE s.principal_id = ANY($1)
         ORDER BY j.created_at, j.job_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("auditJobs".into(), Value::Array(audit_jobs));

    let help_acks: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'eventId', ha.event_id,
           'acknowledgedAt', to_char(ha.acknowledged_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.help_acknowledgements ha
         JOIN c2gm.help_commands h USING(event_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY ha.acknowledged_at, ha.event_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("helpAcknowledgements".into(), Value::Array(help_acks));

    let challenge_attempts: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'attemptId', ca.attempt_id, 'challengeId', ca.challenge_id, 'moves', ca.moves,
           'enteredAt', to_char(ca.entered_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.challenge_attempts ca
         JOIN c2gm.challenges c USING(challenge_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY ca.entered_at, ca.attempt_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("challengeAttempts".into(), Value::Array(challenge_attempts));

    let mut included_challenge_verifications = Vec::new();
    let cv_rows = sqlx::query(
        "SELECT cv.verification_id::text, cv.challenge_id::text, cv.accepted_attempt_id::text,
                cv.manifest_sha256::text, cv.remaining_fault_ids, cv.evidence,
                to_char(cv.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = c.run_id) AS resolved
         FROM c2gm.challenge_verifications cv
         JOIN c2gm.challenges c USING(challenge_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY cv.completed_at, cv.verification_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in cv_rows {
        let ver_id: String = r.get("verification_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_challenge_verifications.push(json!({
                "verificationId": ver_id,
                "challengeId": r.get::<String, _>("challenge_id"),
                "acceptedAttemptId": r.get::<String, _>("accepted_attempt_id"),
                "manifestSha256": r.get::<String, _>("manifest_sha256"),
                "remainingFaultIds": r.get::<Value, _>("remaining_fault_ids"),
                "evidence": r.get::<Value, _>("evidence"),
                "completedAt": r.get::<String, _>("completed_at"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "challengeVerification",
                id: ver_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert(
        "challengeVerifications".into(),
        Value::Array(included_challenge_verifications),
    );

    let checkpoint_inputs: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'checkpointId', ci.checkpoint_id, 'runId', ci.run_id, 'nodeId', ci.node_id,
           'declaredDelta', ci.declared_delta, 'draftRevision', ci.draft_revision,
           'provisionalSnapshot', ci.provisional_snapshot,
           'declaredAt', to_char(ci.declared_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.checkpoint_inputs ci
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY ci.declared_at, ci.checkpoint_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("checkpointInputs".into(), Value::Array(checkpoint_inputs));

    let mut included_checkpoint_assessments = Vec::new();
    let ca_rows = sqlx::query(
        "SELECT ca.assessment_id::text, ca.checkpoint_id::text, ca.manifest_sha256::text,
                ca.passed,
                to_char(ca.assessed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS assessed_at,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = ci.run_id) AS resolved
         FROM c2gm.checkpoint_assessments ca
         JOIN c2gm.checkpoint_inputs ci USING(checkpoint_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY ca.assessed_at, ca.assessment_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in ca_rows {
        let assessment_id: String = r.get("assessment_id");
        let resolved: bool = r.get("resolved");
        if resolved {
            included_checkpoint_assessments.push(json!({
                "assessmentId": assessment_id,
                "checkpointId": r.get::<String, _>("checkpoint_id"),
                "manifestSha256": r.get::<String, _>("manifest_sha256"),
                "passed": r.get::<bool, _>("passed"),
                "assessedAt": r.get::<String, _>("assessed_at"),
            }));
        } else {
            withheld.push(WithheldEntry {
                kind: "checkpointAssessment",
                id: assessment_id,
                reason: "UNRESOLVED_RUN",
            });
        }
    }
    records.insert(
        "checkpointAssessments".into(),
        Value::Array(included_checkpoint_assessments),
    );

    let review_events: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'eventId', re.event_id, 'runId', re.run_id, 'submissionId', re.submission_id,
           'kind', re.kind, 'sequence', re.sequence,
           'createdAt', to_char(re.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.review_events re
         JOIN c2gm.runs r USING(run_id)
         WHERE r.principal_id = ANY($1)
         ORDER BY re.sequence, re.event_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("reviewEvents".into(), Value::Array(review_events));

    let command_receipts: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'operation', operation, 'commandKey', command_key,
           'requestSha256', request_sha256, 'result', result,
           'createdAt', to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.command_receipts
         WHERE principal_id = ANY($1)
         ORDER BY created_at, operation, command_key",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("commandReceipts".into(), Value::Array(command_receipts));

    let sync_acks: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'principalId', principal_id, 'deviceId', device_id, 'recordKind', record_kind,
           'clientRecordId', client_record_id, 'checksum', checksum,
           'serverRecordId', server_record_id, 'verificationStatus', verification_status,
           'acknowledgedAt', to_char(acknowledged_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.sync_acknowledgements
         WHERE principal_id = ANY($1)
         ORDER BY acknowledged_at, device_id, record_kind, client_record_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("syncAcknowledgements".into(), Value::Array(sync_acks));

    // 3. Private exercise content (`MIXED` tables, strictly filtered by owner_principal_id = ANY($1)).
    let private_positions: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'positionId', position_id, 'ownerPrincipalId', owner_principal_id,
           'rootFen', root_fen, 'history', history, 'provenance', provenance,
           'rightsStatus', rights_status, 'positionKey', position_key
         )
         FROM c2gm.positions
         WHERE owner_principal_id = ANY($1)
         ORDER BY position_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("privatePositions".into(), Value::Array(private_positions));

    let private_items: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'itemId', item_id, 'ownerPrincipalId', owner_principal_id,
           'pool', pool, 'source', source, 'rightsTag', rights_tag
         )
         FROM c2gm.items
         WHERE owner_principal_id = ANY($1)
         ORDER BY created_at, item_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert("privateItems".into(), Value::Array(private_items));

    let mut private_versions = Vec::new();
    let pv_rows = sqlx::query(
        "SELECT ev.exercise_version_id::text, ev.position_id::text, ev.item_id::text,
                ev.skill, ev.theme::text, ev.depth, ev.truth_source_type,
                ev.prompt, ev.rubric,
                EXISTS(
                  SELECT FROM c2gm.runs r
                  WHERE r.exercise_version_id = ev.exercise_version_id
                    AND NOT EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id)
                ) AS has_unresolved_run
         FROM c2gm.exercise_versions ev
         JOIN c2gm.positions p USING(position_id)
         LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
         WHERE p.owner_principal_id = ANY($1) OR i.owner_principal_id = ANY($1)
         ORDER BY ev.exercise_version_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    for r in pv_rows {
        let ver_id: String = r.get("exercise_version_id");
        let withheld_truth: bool = r.get("has_unresolved_run");
        if withheld_truth {
            withheld.push(WithheldEntry {
                kind: "exerciseVersionTruth",
                id: ver_id.clone(),
                reason: "UNRESOLVED_RUN",
            });
        }
        private_versions.push(json!({
            "exerciseVersionId": ver_id,
            "positionId": r.get::<String, _>("position_id"),
            "itemId": r.get::<Option<String>, _>("item_id"),
            "skill": r.get::<Option<String>, _>("skill"),
            "theme": r.get::<Option<String>, _>("theme"),
            "depth": r.get::<Option<String>, _>("depth"),
            "truthSourceType": r.get::<Option<String>, _>("truth_source_type"),
            "prompt": r.get::<Option<Value>, _>("prompt"),
            "truthSourceWithheld": withheld_truth,
            "rubric": if withheld_truth { Value::Null } else { r.get::<Value, _>("rubric") },
        }));
    }
    records.insert(
        "privateExerciseVersions".into(),
        Value::Array(private_versions),
    );

    let private_verifications: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
           'verificationId', kv.verification_id,
           'exerciseVersionId', kv.exercise_version_id,
           'manifestSha256', kv.manifest_sha256,
           'depth', kv.depth,
           'marginCp', kv.margin_cp,
           'result', kv.result,
           'createdAt', to_char(kv.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         )
         FROM c2gm.key_verifications kv
         JOIN c2gm.exercise_versions ev USING(exercise_version_id)
         JOIN c2gm.positions p USING(position_id)
         LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
         WHERE p.owner_principal_id = ANY($1) OR i.owner_principal_id = ANY($1)
         ORDER BY kv.created_at, kv.verification_id",
    )
    .bind(principals)
    .fetch_all(&mut *tx)
    .await?;
    records.insert(
        "privateKeyVerifications".into(),
        Value::Array(private_verifications),
    );

    let mut kind_counts: Map<String, Value> = Map::new();
    let mut kind_digests: Map<String, Value> = Map::new();
    for (k, v) in &records {
        let len = v.as_array().map(|a| a.len()).unwrap_or(0);
        kind_counts.insert(k.clone(), json!(len));
        let serialized = serde_json::to_string(v).unwrap_or_default();
        kind_digests.insert(k.clone(), json!(sha256_hex(&serialized)));
    }

    let manifest = json!({
        "schemaVersion": "1.0.0",
        "ownerKind": owner_kind,
        "ownerId": owner_id,
        "principalIds": principals,
        "counts": kind_counts,
        "digests": kind_digests,
        "withheld": withheld,
    });
    let archive = json!({
        "schemaVersion": "1.0.0",
        "manifest": manifest,
        "records": records,
    });
    Ok((archive, manifest))
}
