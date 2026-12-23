use std::collections::BTreeSet;

use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};

use crate::storage::{
    StorageError,
    resolutions::{ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution},
    review::{ReviewEventKind, insert_review_event},
};

#[derive(sqlx::FromRow)]
struct Evidence {
    initial_submission_id: String,
    initial_audit_id: Option<String>,
    initial_faults: Option<bool>,
    latest_submission_id: String,
    latest_audit_id: Option<String>,
    latest_faults: Option<bool>,
    blind_pending: bool,
    help_authorized: bool,
    self_check_offered: bool,
    pending_audit_state: Option<String>,
}

pub async fn classify(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<bool, StorageError> {
    let evidence: Option<Evidence> = sqlx::query_as(
        "SELECT initial_submission_id::text,initial_audit_id::text,initial_faults,
                latest_submission_id::text,latest_audit_id::text,latest_faults,blind_pending,
                help_authorized,self_check_offered,pending_audit_state
         FROM c2gm.staged_review_evidence WHERE run_id=$1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(evidence) = evidence else {
        return Ok(false);
    };
    if evidence.blind_pending {
        return Ok(false);
    }
    if let Some(state) = &evidence.pending_audit_state {
        return set_stage(tx, run_id, state).await;
    }

    if evidence.latest_faults == Some(false) {
        let latest_audit_id = evidence
            .latest_audit_id
            .as_deref()
            .ok_or(StorageError::Invalid("REVIEW_BASELINE_MISSING"))?;
        let initial_faults = evidence
            .initial_faults
            .ok_or(StorageError::Invalid("REVIEW_BASELINE_MISSING"))?;
        let outcome = match (initial_faults, evidence.help_authorized) {
            (false, false) => ResolutionOutcome::InitialSuccess,
            (false, true) => ResolutionOutcome::InitialAssistedSuccess,
            (true, false) => ResolutionOutcome::UnassistedCorrection,
            (true, true) => ResolutionOutcome::AssistedCorrection,
        };
        insert_resolution(
            tx,
            &ResolutionInput {
                run_id,
                initial_submission_id: Some(&evidence.initial_submission_id),
                initial_audit_id: evidence.initial_audit_id.as_deref(),
                final_submission_id: Some(&evidence.latest_submission_id),
                outcome,
                verification: ResolutionVerification::Submission {
                    audit_id: latest_audit_id,
                },
            },
        )
        .await?;
        return Ok(true);
    }
    if evidence.help_authorized
        && evidence.latest_faults == Some(true)
        && try_resolve_by_challenges(tx, run_id, &evidence).await?
    {
        return Ok(true);
    }
    if evidence.help_authorized {
        return set_stage(tx, run_id, "SPARRING").await;
    }

    let offered = !evidence.self_check_offered;
    if offered {
        insert_review_event(
            tx,
            run_id,
            Some(&evidence.latest_submission_id),
            ReviewEventKind::SelfCheckOffered,
        )
        .await?;
    }
    let changed = set_stage(tx, run_id, "SELF_CHECK").await?;
    Ok(offered || changed)
}

async fn try_resolve_by_challenges(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    evidence: &Evidence,
) -> Result<bool, StorageError> {
    let Some(latest_audit_id) = evidence.latest_audit_id.as_deref() else {
        return Ok(false);
    };
    let faults: Option<Value> =
        sqlx::query_scalar("SELECT faults FROM c2gm.audits WHERE audit_id=$1")
            .bind(latest_audit_id)
            .fetch_optional(&mut **tx)
            .await?;
    let required: BTreeSet<String> = faults
        .as_ref()
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("faultId")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect()
        })
        .unwrap_or_default();
    if required.is_empty() {
        return Ok(false);
    }

    let repaired = sqlx::query(
        "SELECT c.challenge_id::text AS challenge_id, c.fault_ids
         FROM c2gm.challenges c
         JOIN c2gm.audits a ON a.audit_id = c.source_audit_id
         WHERE c.run_id = $1
           AND c.source_audit_id = $2
           AND EXISTS(
               SELECT FROM c2gm.challenge_verifications v
               WHERE v.challenge_id = c.challenge_id
                 AND v.manifest_sha256 = a.manifest_sha256
                 AND v.remaining_fault_ids = '[]'::jsonb
           )
         ORDER BY c.challenge_id",
    )
    .bind(run_id)
    .bind(latest_audit_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut covered = BTreeSet::new();
    let mut challenge_ids = Vec::new();
    for row in repaired {
        let ch_id: String = row.try_get("challenge_id")?;
        let ch_faults: Vec<String> =
            serde_json::from_value(row.try_get("fault_ids")?).unwrap_or_default();
        let contributes = ch_faults
            .iter()
            .any(|id| required.contains(id) && !covered.contains(id));
        if contributes {
            for id in ch_faults {
                covered.insert(id);
            }
            challenge_ids.push(ch_id);
        }
    }

    if challenge_ids.is_empty() || !required.is_subset(&covered) {
        return Ok(false);
    }

    let outcome = if evidence.initial_faults == Some(false) {
        ResolutionOutcome::InitialAssistedSuccess
    } else {
        ResolutionOutcome::AssistedCorrection
    };
    insert_resolution(
        tx,
        &ResolutionInput {
            run_id,
            initial_submission_id: Some(&evidence.initial_submission_id),
            initial_audit_id: evidence.initial_audit_id.as_deref(),
            final_submission_id: Some(&evidence.latest_submission_id),
            outcome,
            verification: ResolutionVerification::Challenges {
                challenge_ids: &challenge_ids,
            },
        },
    )
    .await?;
    Ok(true)
}

async fn set_stage(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    state: &str,
) -> Result<bool, StorageError> {
    let changed = sqlx::query(
        "UPDATE c2gm.runs SET state=$2,revision=revision+1 WHERE run_id=$1 AND state<>$2",
    )
    .bind(run_id)
    .bind(state)
    .execute(&mut **tx)
    .await?;
    Ok(changed.rows_affected() == 1)
}
