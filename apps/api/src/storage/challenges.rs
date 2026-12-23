use std::collections::BTreeSet;

use chess2gm_contracts::{
    ReplayRequest,
    evidence::EvidenceVersion,
    views::{LearnerReviewView, SparringAction, SparringView},
};
use chess2gm_domain::replay;
use serde_json::{Value, json};
use sqlx::Row;

use super::{
    Repository, StorageError,
    commands::{command_digest, with_receipt},
    exposures::{ExposureSource, ShownBoard, record_shown},
};
use crate::{
    review::{
        challenge::{ChallengeVerificationResult, ensure_attempt_verified},
        projection::{
            first_fault_code, legal_node_fen, parse_mode, primary_fault_node, record_view_exposures,
        },
        templates::{self, TemplateFacts, TemplateParams, TemplateTier},
    },
    settings,
};

impl Repository {
    pub(crate) async fn create_challenge(
        &self,
        principal: &str,
        run_id: &str,
        command_key: &str,
        help_event_id: &str,
        fault_ids: &[String],
    ) -> Result<Value, StorageError> {
        if fault_ids.is_empty() || fault_ids.len() > 64 {
            return Err(StorageError::Invalid("INVALID_FAULT_IDS"));
        }
        let unique_faults: BTreeSet<&str> = fault_ids.iter().map(String::as_str).collect();
        if unique_faults.len() != fault_ids.len() {
            return Err(StorageError::Invalid("INVALID_FAULT_IDS"));
        }

        let digest = command_digest(json!({
            "runId": run_id,
            "helpEventId": help_event_id,
            "faultIds": fault_ids,
        }))?;

        with_receipt(
            self.pool(),
            principal,
            "CREATE_CHALLENGE",
            command_key,
            &digest,
            async |tx| {
                let run_row = sqlx::query(
                    "SELECT r.run_id::text AS run_id,
                            r.mode::text AS mode,
                            r.state,
                            p.root_fen,
                            (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open
                     FROM c2gm.runs r
                     JOIN c2gm.positions p ON p.position_id = r.position_id
                     LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
                     WHERE r.run_id = $1
                       AND r.principal_id = $2
                     FOR UPDATE OF r",
                )
                .bind(run_id)
                .bind(principal)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::NotFound)?;

                let run_state: String = run_row.try_get("state")?;
                let resolved: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)",
                )
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
                if run_state == "RESOLVED" || resolved {
                    return Err(StorageError::RunAlreadyResolved);
                }

                let block_open: bool = run_row.try_get("block_open")?;
                if block_open {
                    return Err(StorageError::HelpUnavailable);
                }
                if run_state == "BLIND_CHECK" {
                    return Err(StorageError::BlindCheckPending);
                }
                if !matches!(run_state.as_str(), "SELF_CHECK" | "PINPOINT" | "SPARRING") {
                    return Err(StorageError::HelpUnavailable);
                }

                let latest = sqlx::query(
                    "SELECT submission_id::text AS submission_id, snapshot
                     FROM c2gm.submissions
                     WHERE run_id = $1
                     ORDER BY attempt_index DESC
                     LIMIT 1",
                )
                .bind(run_id)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::AuditRequired)?;
                let submission_id: String = latest.try_get("submission_id")?;
                let snapshot: Value = latest.try_get("snapshot")?;

                let audit = sqlx::query(
                    "SELECT a.audit_id::text AS audit_id, a.faults, a.evidence
                     FROM c2gm.audit_baselines b
                     JOIN c2gm.audits a USING(audit_id)
                     WHERE b.submission_id = $1
                       AND a.status = 'COMPLETE'
                       AND jsonb_array_length(a.faults) > 0",
                )
                .bind(&submission_id)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::AuditRequired)?;
                let audit_id: String = audit.try_get("audit_id")?;
                let faults: Value = audit.try_get("faults")?;
                let evidence: Value = audit.try_get("evidence")?;

                let authorized_help: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.help_commands
                        WHERE event_id = $1
                          AND run_id = $2
                          AND submission_id = $3
                          AND tier IN ('PINPOINT', 'GEOMETRIC_HINT')
                    )",
                )
                .bind(help_event_id)
                .bind(run_id)
                .bind(&submission_id)
                .fetch_one(&mut **tx)
                .await?;
                if !authorized_help {
                    return Err(StorageError::HelpUnavailable);
                }

                let fault_entries = faults
                    .as_array()
                    .ok_or(StorageError::Invalid("INVALID_FAULT_IDS"))?;
                let available_fault_ids: BTreeSet<&str> = fault_entries
                    .iter()
                    .filter_map(|entry| entry.get("faultId").and_then(Value::as_str))
                    .collect();

                for requested in fault_ids {
                    if !available_fault_ids.contains(requested.as_str()) {
                        let existed_earlier: bool = sqlx::query_scalar(
                            "SELECT EXISTS(
                                SELECT FROM c2gm.submissions s
                                JOIN c2gm.audits a USING(submission_id)
                                CROSS JOIN LATERAL jsonb_array_elements(a.faults) f
                                WHERE s.run_id = $1 AND (f->>'faultId') = $2
                            )",
                        )
                        .bind(run_id)
                        .bind(requested)
                        .fetch_one(&mut **tx)
                        .await?;
                        if existed_earlier {
                            return Err(StorageError::StaleSubmission);
                        }
                        return Err(StorageError::Invalid("INVALID_FAULT_IDS"));
                    }
                }

                let target_fault = fault_entries
                    .iter()
                    .find(|entry| {
                        entry
                            .get("faultId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| unique_faults.contains(id))
                    })
                    .ok_or(StorageError::Invalid("INVALID_FAULT_IDS"))?;
                let target_node_id = target_fault
                    .get("nodeId")
                    .and_then(Value::as_str)
                    .unwrap_or("root");

                let facts: Option<Value> = sqlx::query_scalar(
                    "SELECT facts FROM c2gm.submission_legality WHERE submission_id = $1",
                )
                .bind(&submission_id)
                .fetch_optional(&mut **tx)
                .await?;

                let root_fen: String = run_row.try_get("root_fen")?;
                let legal_ancestor_fen =
                    legal_node_fen(&root_fen, &snapshot, facts.as_ref(), target_node_id)?;

                let challenge_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.challenges(
                        challenge_id, run_id, source_audit_id, fault_ids, legal_ancestor_fen
                     ) VALUES(gen_random_uuid()::text, $1, $2, $3, $4)
                     RETURNING challenge_id::text",
                )
                .bind(run_id)
                .bind(&audit_id)
                .bind(json!(fault_ids))
                .bind(&legal_ancestor_fen)
                .fetch_one(&mut **tx)
                .await?;

                sqlx::query(
                    "UPDATE c2gm.runs
                     SET state = 'SPARRING', revision = revision + 1
                     WHERE run_id = $1 AND state <> 'SPARRING'",
                )
                .bind(run_id)
                .execute(&mut **tx)
                .await?;

                let fault_code = first_fault_code(&faults, fault_ids)
                    .or_else(|| primary_fault_node(&faults, &evidence).1);
                let question = templates::render(
                    fault_code.as_deref(),
                    TemplateTier::Sparring,
                    &TemplateParams::default(),
                    &TemplateFacts::from_fen(&legal_ancestor_fen),
                );
                let mode = parse_mode(run_row.try_get::<String, _>("mode")?.as_str())?;
                let view = SparringView {
                    schema_version: EvidenceVersion::V2,
                    run_id: run_row.try_get("run_id")?,
                    mode,
                    challenge_id,
                    submission_id,
                    audit_id,
                    assistance_event_id: help_event_id.to_owned(),
                    current_fen: legal_ancestor_fen,
                    question,
                    actions: vec![
                        SparringAction::Move,
                        SparringAction::RequestHint,
                        SparringAction::Leave,
                        SparringAction::GiveUp,
                    ],
                };
                record_view_exposures(tx, principal, &view.shown_boards()).await?;

                serde_json::to_value(LearnerReviewView::Sparring(view))
                    .map_err(|_| StorageError::Conflict)
            },
        )
        .await
    }

    pub(crate) async fn submit_challenge_attempt(
        &self,
        principal: &str,
        challenge_id: &str,
        command_key: &str,
        moves: &[String],
    ) -> Result<Value, StorageError> {
        if moves.is_empty() || moves.len() > 256 {
            return Err(StorageError::Invalid("CHALLENGE_MOVE_LIMIT"));
        }

        let digest = command_digest(json!({
            "challengeId": challenge_id,
            "moves": moves,
        }))?;

        let accepted = with_receipt(
            self.pool(),
            principal,
            "CHALLENGE_ATTEMPT",
            command_key,
            &digest,
            async |tx| {
                let row = sqlx::query(
                    "SELECT c.challenge_id::text AS challenge_id,
                            c.run_id::text AS run_id,
                            a.submission_id::text AS source_submission_id,
                            c.legal_ancestor_fen,
                            r.state AS run_state,
                            (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open
                     FROM c2gm.challenges c
                     JOIN c2gm.runs r ON r.run_id = c.run_id
                     JOIN c2gm.audits a ON a.audit_id = c.source_audit_id
                     LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
                     WHERE c.challenge_id = $1
                       AND r.principal_id = $2
                     FOR UPDATE OF r",
                )
                .bind(challenge_id)
                .bind(principal)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::NotFound)?;

                let run_id: String = row.try_get("run_id")?;
                let run_state: String = row.try_get("run_state")?;
                let resolved: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)",
                )
                .bind(&run_id)
                .fetch_one(&mut **tx)
                .await?;
                if run_state == "RESOLVED" || resolved {
                    return Err(StorageError::RunAlreadyResolved);
                }

                let block_open: bool = row.try_get("block_open")?;
                if block_open {
                    return Err(StorageError::HelpUnavailable);
                }

                let already_repaired: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.challenge_verifications
                        WHERE challenge_id = $1
                          AND jsonb_array_length(remaining_fault_ids) = 0
                    )",
                )
                .bind(challenge_id)
                .fetch_one(&mut **tx)
                .await?;
                if already_repaired {
                    return Err(StorageError::ChallengeRepaired);
                }

                let source_submission_id: String = row.try_get("source_submission_id")?;
                let latest_submission_id: Option<String> = sqlx::query_scalar(
                    "SELECT submission_id::text FROM c2gm.submissions
                     WHERE run_id = $1 ORDER BY attempt_index DESC LIMIT 1",
                )
                .bind(&run_id)
                .fetch_optional(&mut **tx)
                .await?;
                if latest_submission_id.as_deref() != Some(source_submission_id.as_str()) {
                    return Err(StorageError::StaleSubmission);
                }

                let has_pinpoint: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.help_commands
                        WHERE run_id = $1
                          AND submission_id = $2
                          AND tier IN ('PINPOINT', 'GEOMETRIC_HINT')
                    )",
                )
                .bind(&run_id)
                .bind(&source_submission_id)
                .fetch_one(&mut **tx)
                .await?;
                if !has_pinpoint {
                    return Err(StorageError::HelpUnavailable);
                }

                let current_settings = settings::current(tx).await?;
                let move_limit = current_settings
                    .settings
                    .get("challengeMoveLimit")
                    .and_then(Value::as_u64)
                    .filter(|&limit| limit > 0)
                    .ok_or(StorageError::Conflict)?;
                if moves.len() as u64 > move_limit {
                    return Err(StorageError::Invalid("CHALLENGE_MOVE_LIMIT"));
                }

                let legal_ancestor_fen: String = row.try_get("legal_ancestor_fen")?;
                let played = replay(&ReplayRequest {
                    root_fen: legal_ancestor_fen.clone(),
                    moves: moves.to_vec(),
                })
                .map_err(|_| StorageError::Invalid("ILLEGAL_CHALLENGE_MOVE"))?;
                if played.first_illegal_ply.is_some() || played.legal_fens.len() != moves.len() + 1
                {
                    return Err(StorageError::Invalid("ILLEGAL_CHALLENGE_MOVE"));
                }

                let attempt_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.challenge_attempts(attempt_id, challenge_id, moves)
                     VALUES(gen_random_uuid()::text, $1, $2)
                     RETURNING attempt_id::text",
                )
                .bind(challenge_id)
                .bind(json!(moves))
                .fetch_one(&mut **tx)
                .await?;

                let lines = [moves.to_vec()];
                record_shown(
                    tx,
                    principal,
                    &[ShownBoard {
                        root_fen: &legal_ancestor_fen,
                        lines: &lines,
                    }],
                    ExposureSource::OwnLine,
                )
                .await?;

                Ok(json!({
                    "challengeId": challenge_id,
                    "attemptId": attempt_id,
                    "runId": run_id,
                    "legal": true,
                    "resultingFen": played.last_legal_fen,
                }))
            },
        )
        .await?;

        let attempt_id = accepted["attemptId"]
            .as_str()
            .ok_or(StorageError::Conflict)?;
        let verification = ensure_attempt_verified(
            self.pool(),
            self.challenge_evaluator.as_deref(),
            challenge_id,
            attempt_id,
        )
        .await?;

        let mut response = accepted;
        match verification {
            ChallengeVerificationResult::Verified {
                verification_id,
                remaining_fault_ids,
                repaired,
                resolved,
                run_state,
            } => {
                response["verified"] = json!(true);
                response["verificationStatus"] = json!("VERIFIED");
                response["verificationId"] = json!(verification_id);
                response["remainingFaultIds"] = json!(remaining_fault_ids);
                response["repaired"] = json!(repaired);
                response["resolved"] = json!(resolved);
                response["runState"] = json!(run_state);
            }
            ChallengeVerificationResult::Unavailable => {
                response["verified"] = json!(false);
                response["verificationStatus"] = json!("UNAVAILABLE");
                response["retryable"] = json!(true);
                response["repaired"] = json!(false);
                response["message"] = json!(
                    "Engine verification is unavailable; the attempt is saved, please retry later."
                );
            }
        }
        Ok(response)
    }
}
