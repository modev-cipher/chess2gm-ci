use chess2gm_contracts::{
    outcome::OutcomeLevel,
    views::{LearnerReviewView, PinpointTier},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};

use super::{
    Repository, StorageError,
    commands::{command_digest, with_receipt},
    lock_active_principal,
    resolutions::{ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution},
};
use crate::review::{
    controller::classify,
    projection::{
        LatestSubmission, RunSummary, build_pinpoint_from_help_in_tx, parse_mode,
        record_view_exposures,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpRequestTier {
    Pinpoint,
    GeometricHint,
}

impl HelpRequestTier {
    const fn db_str(self) -> &'static str {
        match self {
            Self::Pinpoint => "PINPOINT",
            Self::GeometricHint => "GEOMETRIC_HINT",
        }
    }

    const fn view_tier(self) -> PinpointTier {
        match self {
            Self::Pinpoint => PinpointTier::Pinpoint,
            Self::GeometricHint => PinpointTier::GeometricHint,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReviewEventKind {
    BlindCheckOffered,
    BlindCheckConfirmed,
    SelfCheckOffered,
    HelpRequested,
    RunAbandoned,
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ReviewEvent {
    pub event_id: String,
    pub run_id: String,
    pub submission_id: Option<String>,
    pub kind: ReviewEventKind,
    pub settings_version_id: Option<String>,
    pub sequence: i64,
    pub created_at_ms: i64,
}

pub async fn insert_review_event(
    connection: &mut PgConnection,
    run_id: &str,
    submission_id: Option<&str>,
    kind: ReviewEventKind,
) -> Result<ReviewEvent, StorageError> {
    if kind == ReviewEventKind::RunAbandoned {
        return Err(StorageError::Invalid("ABANDON_SETTINGS_VERSION_REQUIRED"));
    }
    Ok(sqlx::query_as(
        "INSERT INTO c2gm.review_events(event_id,run_id,submission_id,kind)
         VALUES(gen_random_uuid()::text,$1,$2,$3)
         RETURNING event_id::text,run_id::text,submission_id::text,kind,
                   settings_version_id::text,sequence,
                   (extract(epoch FROM created_at)*1000)::bigint AS created_at_ms",
    )
    .bind(run_id)
    .bind(submission_id)
    .bind(kind)
    .fetch_one(connection)
    .await?)
}

pub async fn insert_abandoned_review_event(
    connection: &mut PgConnection,
    run_id: &str,
    submission_id: Option<&str>,
    settings_version_id: &str,
) -> Result<ReviewEvent, StorageError> {
    Ok(sqlx::query_as(
        "INSERT INTO c2gm.review_events(event_id,run_id,submission_id,kind,settings_version_id)
         VALUES(gen_random_uuid()::text,$1,$2,'RUN_ABANDONED',$3)
         RETURNING event_id::text,run_id::text,submission_id::text,kind,
                   settings_version_id::text,sequence,
                   (extract(epoch FROM created_at)*1000)::bigint AS created_at_ms",
    )
    .bind(run_id)
    .bind(submission_id)
    .bind(settings_version_id)
    .fetch_one(connection)
    .await?)
}

pub async fn review_events(
    connection: &mut PgConnection,
    run_id: &str,
) -> Result<Vec<ReviewEvent>, StorageError> {
    Ok(sqlx::query_as(
        "SELECT event_id::text,run_id::text,submission_id::text,kind,settings_version_id::text,
                sequence,(extract(epoch FROM created_at)*1000)::bigint AS created_at_ms
         FROM c2gm.review_events WHERE run_id=$1 ORDER BY sequence",
    )
    .bind(run_id)
    .fetch_all(connection)
    .await?)
}

pub(super) async fn blind_check_eligible(
    connection: &mut PgConnection,
    run_id: &str,
) -> Result<bool, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.runs r JOIN c2gm.exercise_versions e USING(exercise_version_id)
           WHERE r.run_id=$1 AND r.review_policy='STAGED' AND e.depth='DEEP_ANALYSIS'
             AND r.purpose NOT IN ('LESSON_ATTEMPT','BENCHMARK')
             AND r.drill NOT IN ('PLAY_OUT','TIMED_MIXED_BLOCK'))",
    )
    .bind(run_id)
    .fetch_one(connection)
    .await?)
}

pub(super) async fn pending_blind_check(
    connection: &mut PgConnection,
    run_id: &str,
) -> Result<Option<String>, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT s.submission_id::text FROM c2gm.submissions s
           JOIN c2gm.review_events offered USING(run_id,submission_id)
         WHERE s.run_id=$1 AND s.attempt_index=1 AND offered.kind='BLIND_CHECK_OFFERED'
           AND NOT EXISTS(SELECT FROM c2gm.review_events confirmed WHERE confirmed.run_id=s.run_id
                          AND confirmed.kind='BLIND_CHECK_CONFIRMED' AND confirmed.sequence>offered.sequence)",
    )
    .bind(run_id)
    .fetch_optional(connection)
    .await?)
}

impl Repository {
    pub(crate) async fn confirm_blind_check(
        &self,
        principal: &str,
        run_id: &str,
        command_key: &str,
    ) -> Result<Value, StorageError> {
        let digest = command_digest(json!({"runId":run_id,"action":"CONFIRM"}))?;
        with_receipt(
            self.pool(),
            principal,
            "CONFIRM_BLIND_CHECK",
            command_key,
            &digest,
            async |tx| {
                let state: String = sqlx::query_scalar(
                    "SELECT state FROM c2gm.runs WHERE run_id=$1 AND principal_id=$2 FOR UPDATE",
                )
                .bind(run_id)
                .bind(principal)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::NotFound)?;
                if state != "BLIND_CHECK" {
                    return Err(StorageError::BlindCheckUnavailable);
                }
                let original = pending_blind_check(tx, run_id)
                    .await?
                    .ok_or(StorageError::BlindCheckUnavailable)?;
                insert_review_event(
                    tx,
                    run_id,
                    Some(&original),
                    ReviewEventKind::BlindCheckConfirmed,
                )
                .await?;
                classify(tx, run_id).await?;
                Ok(json!({"runId":run_id,"confirmed":true}))
            },
        )
        .await
    }

    pub(crate) async fn give_up(
        &self,
        principal: &str,
        run_id: &str,
        command_key: &str,
    ) -> Result<Value, StorageError> {
        let digest = command_digest(json!({"runId":run_id,"action":"GIVE_UP"}))?;
        with_receipt(
            self.pool(),
            principal,
            "GIVE_UP",
            command_key,
            &digest,
            async |tx| {
                let (state, purpose): (String, Option<String>) = sqlx::query_as(
                    "SELECT state, pg_catalog.to_jsonb(r)->>'purpose'
                     FROM c2gm.runs r WHERE run_id=$1 AND principal_id=$2 FOR UPDATE",
                )
                .bind(run_id)
                .bind(principal)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::NotFound)?;

                if purpose.as_deref() == Some("BENCHMARK") {
                    return Err(StorageError::HelpUnavailable);
                }

                if state == "RESOLVED" {
                    return Err(StorageError::RunAlreadyResolved);
                }

                let has_submission: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT FROM c2gm.submissions WHERE run_id=$1)",
                )
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
                if !has_submission {
                    let is_line: bool = sqlx::query_scalar(
                        "SELECT EXISTS(
                           SELECT FROM c2gm.runs r
                           JOIN c2gm.exercise_versions e ON e.exercise_version_id = r.exercise_version_id
                           WHERE r.run_id = $1 AND e.truth_source_type = 'PREPARED_LINE'
                         )",
                    )
                    .bind(run_id)
                    .fetch_one(&mut **tx)
                    .await?;
                    if is_line {
                        let line_rows = super::run_moves::load_line_moves(tx, run_id).await?;
                        if !line_rows.is_empty() {
                            let imm =
                                super::immediate::load_immediate_run(tx, run_id, principal).await?;
                            super::run_moves::seal_line(
                                tx,
                                &imm,
                                &line_rows,
                                None,
                                OutcomeLevel::NotYet,
                            )
                            .await?;
                        }
                    }
                }

                let initial_sub: Option<String> = sqlx::query_scalar(
                    "SELECT submission_id::text FROM c2gm.submissions
                     WHERE run_id=$1 AND attempt_index=1",
                )
                .bind(run_id)
                .fetch_optional(&mut **tx)
                .await?;

                let latest_sub: Option<String> = sqlx::query_scalar(
                    "SELECT submission_id::text FROM c2gm.submissions
                     WHERE run_id=$1 ORDER BY attempt_index DESC LIMIT 1",
                )
                .bind(run_id)
                .fetch_optional(&mut **tx)
                .await?;

                let initial_audit: Option<String> = match &initial_sub {
                    Some(first_id) => {
                        sqlx::query_scalar(
                            "SELECT a.audit_id::text
                             FROM c2gm.audit_baselines b
                             JOIN c2gm.audits a USING(audit_id)
                             WHERE b.submission_id=$1 AND a.status='COMPLETE'",
                        )
                        .bind(first_id)
                        .fetch_optional(&mut **tx)
                        .await?
                    }
                    None => None,
                };

                let event_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
                     VALUES(gen_random_uuid()::text,$1,$2,$3,'SOLUTION')
                     RETURNING event_id::text",
                )
                .bind(run_id)
                .bind(latest_sub.as_deref())
                .bind(command_key)
                .fetch_one(&mut **tx)
                .await
                .map_err(|error| match &error {
                    sqlx::Error::Database(db) if db.is_unique_violation() => StorageError::Conflict,
                    _ => StorageError::Database(error),
                })?;

                insert_resolution(
                    tx,
                    &ResolutionInput {
                        run_id,
                        initial_submission_id: initial_sub.as_deref(),
                        initial_audit_id: initial_audit.as_deref(),
                        final_submission_id: latest_sub.as_deref(),
                        outcome: ResolutionOutcome::GivenUp,
                        verification: ResolutionVerification::GiveUp,
                    },
                )
                .await?;

                Ok(json!({
                    "runId": run_id,
                    "outcome": "GIVEN_UP",
                    "eventId": event_id,
                }))
            },
        )
        .await
    }

    pub(crate) async fn request_help(
        &self,
        principal: &str,
        run_id: &str,
        command_key: &str,
        expected_submission_id: &str,
        tier: HelpRequestTier,
    ) -> Result<Value, StorageError> {
        let digest = command_digest(json!({
            "runId": run_id,
            "expectedSubmissionId": expected_submission_id,
            "tier": tier.db_str(),
        }))?;
        with_receipt(
            self.pool(),
            principal,
            "REQUEST_HELP",
            command_key,
            &digest,
            async |tx| {
                let run_row = sqlx::query(
                    "SELECT r.run_id::text AS run_id,
                            r.mode::text AS mode,
                            r.state,
                            pg_catalog.to_jsonb(r)->>'purpose' AS purpose,
                            r.exercise_version_id::text AS exercise_version_id,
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

                let purpose: Option<String> = run_row.try_get("purpose")?;
                if purpose.as_deref() == Some("BENCHMARK") {
                    return Err(StorageError::HelpUnavailable);
                }

                let state: String = run_row.try_get("state")?;
                let resolved: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=$1)",
                )
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
                if state == "RESOLVED" || resolved {
                    return Err(StorageError::RunAlreadyResolved);
                }

                let block_open: bool = run_row.try_get("block_open")?;
                if block_open {
                    return Err(StorageError::HelpUnavailable);
                }

                let latest_row = sqlx::query(
                    "SELECT submission_id::text AS submission_id, attempt_index, snapshot
                     FROM c2gm.submissions
                     WHERE run_id = $1
                     ORDER BY attempt_index DESC
                     LIMIT 1",
                )
                .bind(run_id)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::HelpUnavailable)?;

                let latest = LatestSubmission {
                    submission_id: latest_row.try_get("submission_id")?,
                    attempt_index: latest_row.try_get("attempt_index")?,
                    snapshot: latest_row.try_get("snapshot")?,
                };
                if latest.submission_id != expected_submission_id {
                    return Err(StorageError::StaleSubmission);
                }

                if state == "BLIND_CHECK" {
                    return Err(StorageError::BlindCheckPending);
                }
                if !matches!(state.as_str(), "SELF_CHECK" | "PINPOINT" | "SPARRING") {
                    return Err(StorageError::HelpUnavailable);
                }

                let has_flawed_baseline: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.audit_baselines b
                        JOIN c2gm.audits a USING(audit_id)
                        WHERE b.submission_id = $1
                          AND a.status = 'COMPLETE'
                          AND jsonb_array_length(a.faults) > 0
                    )",
                )
                .bind(&latest.submission_id)
                .fetch_one(&mut **tx)
                .await?;
                if !has_flawed_baseline {
                    return Err(StorageError::HelpUnavailable);
                }

                let has_self_check: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.review_events
                        WHERE run_id = $1 AND kind IN ('SELF_CHECK_OFFERED', 'HELP_REQUESTED')
                    )",
                )
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
                if !has_self_check {
                    return Err(StorageError::HelpUnavailable);
                }

                if tier == HelpRequestTier::GeometricHint {
                    let has_pinpoint: bool = sqlx::query_scalar(
                        "SELECT EXISTS(
                            SELECT FROM c2gm.help_commands
                            WHERE run_id = $1
                              AND submission_id = $2
                              AND tier = 'PINPOINT'
                        )",
                    )
                    .bind(run_id)
                    .bind(&latest.submission_id)
                    .fetch_one(&mut **tx)
                    .await?;
                    if !has_pinpoint {
                        return Err(StorageError::HelpUnavailable);
                    }
                }

                insert_review_event(
                    tx,
                    run_id,
                    Some(&latest.submission_id),
                    ReviewEventKind::HelpRequested,
                )
                .await?;

                let event_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
                     VALUES(gen_random_uuid()::text,$1,$2,$3,$4)
                     RETURNING event_id::text",
                )
                .bind(run_id)
                .bind(&latest.submission_id)
                .bind(command_key)
                .bind(tier.db_str())
                .fetch_one(&mut **tx)
                .await
                .map_err(|error| match &error {
                    sqlx::Error::Database(db) if db.is_unique_violation() => StorageError::Conflict,
                    _ => StorageError::Database(error),
                })?;

                let has_open_challenge: bool = sqlx::query_scalar(
                    "SELECT EXISTS(
                        SELECT FROM c2gm.challenges c
                        JOIN c2gm.audits a ON a.audit_id = c.source_audit_id
                        WHERE c.run_id = $1
                          AND a.submission_id = $2
                          AND NOT EXISTS(
                              SELECT FROM c2gm.challenge_verifications v
                              WHERE v.challenge_id = c.challenge_id
                                AND jsonb_array_length(v.remaining_fault_ids) = 0
                          )
                    )",
                )
                .bind(run_id)
                .bind(&latest.submission_id)
                .fetch_one(&mut **tx)
                .await?;

                if tier == HelpRequestTier::Pinpoint && !has_open_challenge {
                    sqlx::query(
                        "UPDATE c2gm.runs
                         SET state = 'PINPOINT', revision = revision + 1
                         WHERE run_id = $1 AND state <> 'PINPOINT'",
                    )
                    .bind(run_id)
                    .execute(&mut **tx)
                    .await?;
                }

                let summary = RunSummary {
                    run_id: run_row.try_get("run_id")?,
                    mode: parse_mode(run_row.try_get::<String, _>("mode")?.as_str())?,
                    state: if tier == HelpRequestTier::Pinpoint && !has_open_challenge {
                        "PINPOINT".into()
                    } else {
                        state
                    },
                    purpose,
                    exercise_version_id: run_row.try_get("exercise_version_id")?,
                    root_fen: run_row.try_get("root_fen")?,
                    block_open,
                };
                let pinpoint = build_pinpoint_from_help_in_tx(
                    tx,
                    &summary,
                    &latest,
                    &event_id,
                    tier.view_tier(),
                )
                .await?;
                record_view_exposures(tx, principal, &pinpoint.shown_boards()).await?;

                serde_json::to_value(LearnerReviewView::Pinpoint(pinpoint))
                    .map_err(|_| StorageError::Conflict)
            },
        )
        .await
    }

    pub(crate) async fn acknowledge_help(
        &self,
        principal: &str,
        event_id: &str,
    ) -> Result<Value, StorageError> {
        let mut tx = self.pool().begin().await?;
        lock_active_principal(&mut tx, principal).await?;
        let owned = sqlx::query_scalar::<_, String>(
            "SELECT h.event_id::text
             FROM c2gm.help_commands h
             JOIN c2gm.runs r USING(run_id)
             JOIN c2gm.principals owner ON owner.principal_id = r.principal_id
             WHERE h.event_id = $1
               AND r.principal_id = $2
               AND owner.erased_at IS NULL
             FOR UPDATE OF r",
        )
        .bind(event_id)
        .bind(principal)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StorageError::NotFound)?;

        sqlx::query(
            "INSERT INTO c2gm.help_acknowledgements(event_id) VALUES($1)
             ON CONFLICT (event_id) DO NOTHING",
        )
        .bind(&owned)
        .execute(&mut *tx)
        .await?;

        let ack_ms: i64 = sqlx::query_scalar(
            "SELECT (extract(epoch FROM acknowledged_at) * 1000)::bigint
             FROM c2gm.help_acknowledgements
             WHERE event_id = $1",
        )
        .bind(&owned)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(json!({
            "eventId": owned,
            "acknowledgedAtMs": ack_ms,
        }))
    }
}
