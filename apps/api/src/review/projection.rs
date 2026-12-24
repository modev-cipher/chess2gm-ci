use std::collections::{BTreeSet, HashSet};

use chess2gm_contracts::{
    ReplayRequest,
    evidence::{
        AuditCoverage, AuditFault, AuditPurpose, AuditStatus, AuditV2, ChallengeAttemptV2,
        ChallengeV2, ChallengeVerificationV2, EvidenceMode, EvidenceVersion, GradeV2,
        HumanPolicyV2, ObjectiveScoreV2, ResolutionOutcome, ResolutionV2, ResolutionVerificationV2,
        SafeInt,
    },
    outcome::OutcomeLevel,
    rubric::RubricV2,
    training::TrainingSnapshot,
    views::{
        BlindCheckAction, BlindCheckPrompt, BlindCheckView, ImmediateReviewView, LearnerReviewView,
        LineMoveVerdict, LinePlayedMove, LineReview, LineSolutionStep, OperationalAction,
        OperationalView, PinpointTier, PinpointView, RecallSoundness, RecallSoundnessStatus,
        ReceiptAlternative, ReceiptSlotBreakdown, ReceiptSourceGame, ReceiptView, SelfCheckAction,
        SelfCheckPrompt, SelfCheckView, ShownBoards, SparringAction, SparringView,
    },
};
use chess2gm_domain::replay;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::{
    grading::{
        key::KeyTruthDocument,
        line_play::{LineVerdict, PlayedMove},
        rubric::parse_rubric,
    },
    review::{
        hint::build_geometric_hint,
        templates::{self, TemplateFacts, TemplateParams, TemplateTier},
    },
    storage::{
        Repository, StorageError,
        exposures::{ExposureSource, ShownBoard, record_shown},
        run_moves::load_line_moves,
    },
};

const AUDIT_RETRY_AFTER_MS: u64 = 1000;

pub(crate) struct RunSummary {
    pub(crate) run_id: String,
    pub(crate) mode: EvidenceMode,
    pub(crate) state: String,
    pub(crate) purpose: Option<String>,
    pub(crate) exercise_version_id: Option<String>,
    pub(crate) root_fen: String,
    pub(crate) block_open: bool,
}

pub(crate) struct LatestSubmission {
    pub(crate) submission_id: String,
    pub(crate) attempt_index: i32,
    pub(crate) snapshot: Value,
}

#[derive(sqlx::FromRow)]
struct AuditRow {
    audit_id: String,
    submission_id: String,
    manifest_sha256: String,
    input_sha256: String,
    status: String,
    supersedes_audit_id: Option<String>,
    faults: Value,
    grade: Option<Value>,
    evidence: Value,
    sequence: i64,
    created_at_ms: i64,
    job_kind: String,
}

#[derive(sqlx::FromRow)]
struct ResolutionRow {
    initial_submission_id: Option<String>,
    initial_audit_id: Option<String>,
    final_submission_id: Option<String>,
    outcome: String,
    verification_kind: String,
    final_audit_id: Option<String>,
    challenge_ids: Value,
    resolved_at_ms: i64,
}

impl Repository {
    pub(crate) async fn review(
        &self,
        principal: &str,
        run_id: &str,
    ) -> Result<LearnerReviewView, StorageError> {
        review_for_run(self.pool(), principal, run_id).await
    }

    pub(crate) async fn receipt_response(
        &self,
        principal: &str,
        run_id: &str,
    ) -> Result<Value, StorageError> {
        receipt_response_for_run(self.pool(), principal, run_id).await
    }
}

pub async fn review_for_run(
    pool: &PgPool,
    principal: &str,
    run_id: &str,
) -> Result<LearnerReviewView, StorageError> {
    let mut tx = pool.begin().await?;
    let (view, root_fen) = build_review_with_root_in_tx(&mut tx, principal, run_id).await?;
    let boards = view.shown_boards_with_root(Some(&root_fen));
    record_view_exposures(&mut tx, principal, &boards).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn receipt_for_run(
    pool: &PgPool,
    principal: &str,
    run_id: &str,
) -> Result<ReceiptView, StorageError> {
    let mut tx = pool.begin().await?;
    let run = load_run_summary(&mut tx, principal, run_id).await?;
    if run.block_open || run.state != "RESOLVED" {
        return Err(StorageError::NotFound);
    }
    let view = build_receipt_in_tx(&mut tx, &run).await?;
    record_view_exposures(&mut tx, principal, &view.shown_boards()).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn receipt_response_for_run(
    pool: &PgPool,
    principal: &str,
    run_id: &str,
) -> Result<Value, StorageError> {
    let mut tx = pool.begin().await?;
    let run = load_run_summary(&mut tx, principal, run_id).await?;
    if run.block_open {
        if run.purpose.as_deref() == Some("BENCHMARK") {
            let op = build_review_for_summary_in_tx(&mut tx, run).await?;
            tx.commit().await?;
            return serde_json::to_value(op).map_err(|_| StorageError::Conflict);
        }
        return Err(StorageError::NotFound);
    }
    if run.state != "RESOLVED" {
        return Err(StorageError::NotFound);
    }
    let view = build_receipt_in_tx(&mut tx, &run).await?;
    record_view_exposures(&mut tx, principal, &view.shown_boards()).await?;
    tx.commit().await?;
    serde_json::to_value(view).map_err(|_| StorageError::Conflict)
}

pub(crate) async fn record_view_exposures(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    boards: &[ShownBoards],
) -> Result<(), StorageError> {
    if boards.is_empty() {
        return Ok(());
    }
    let shown: Vec<ShownBoard<'_>> = boards
        .iter()
        .map(|board| ShownBoard {
            root_fen: &board.root_fen,
            lines: &board.lines,
        })
        .collect();
    record_shown(tx, principal, &shown, ExposureSource::Review).await?;
    Ok(())
}

async fn load_run_summary(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    run_id: &str,
) -> Result<RunSummary, StorageError> {
    let row = sqlx::query(
        "SELECT r.run_id::text AS run_id,
                r.mode::text AS mode,
                r.state,
                pg_catalog.to_jsonb(r)->>'purpose' AS purpose,
                r.exercise_version_id::text AS exercise_version_id,
                p.root_fen,
                (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open
         FROM c2gm.runs r
         JOIN c2gm.positions p ON p.position_id = r.position_id
         JOIN c2gm.principals viewer ON viewer.principal_id = $2
         JOIN c2gm.principals owner ON owner.principal_id = r.principal_id
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE r.run_id = $1
           AND r.principal_id IN (SELECT c2gm.principal_scope($2))
           AND viewer.erased_at IS NULL
           AND (viewer.expires_at IS NULL OR viewer.expires_at > clock_timestamp())
           AND owner.erased_at IS NULL",
    )
    .bind(run_id)
    .bind(principal)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    let mode = parse_mode(row.try_get::<String, _>("mode")?.as_str())?;
    Ok(RunSummary {
        run_id: row.try_get("run_id")?,
        mode,
        state: row.try_get("state")?,
        purpose: row.try_get("purpose")?,
        exercise_version_id: row.try_get("exercise_version_id")?,
        root_fen: row.try_get("root_fen")?,
        block_open: row.try_get("block_open")?,
    })
}

async fn build_review_with_root_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    run_id: &str,
) -> Result<(LearnerReviewView, String), StorageError> {
    let run = load_run_summary(tx, principal, run_id).await?;
    let root_fen = run.root_fen.clone();
    let view = build_review_for_summary_in_tx(tx, run).await?;
    Ok((view, root_fen))
}

pub(crate) async fn try_build_immediate_review_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<Option<(ImmediateReviewView, String)>, StorageError> {
    let row = sqlx::query(
        "SELECT r.run_id::text AS run_id,
                r.mode::text AS mode,
                p.root_fen,
                r.review_policy,
                (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
                res.outcome AS resolution_outcome,
                res.final_submission_id::text AS final_submission_id,
                o.decision AS outcome_decision,
                o.justification AS outcome_justification,
                o.truth_source_type AS outcome_truth_source_type,
                e.rubric AS truth,
                (SELECT s.snapshot->'nodes'->(s.snapshot->>'committedNodeId')->>'move'
                 FROM c2gm.submissions s
                 WHERE s.submission_id = res.final_submission_id) AS played_move,
                EXISTS(
                  SELECT FROM c2gm.audits a WHERE a.submission_id = res.final_submission_id
                ) AS has_audit
         FROM c2gm.runs r
         JOIN c2gm.positions p ON p.position_id = r.position_id
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         LEFT JOIN c2gm.resolutions res ON res.run_id = r.run_id
         LEFT JOIN c2gm.exercise_versions e ON e.exercise_version_id = r.exercise_version_id
         LEFT JOIN c2gm.outcome_records o ON o.submission_id = res.final_submission_id
         WHERE r.run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    if row
        .try_get::<Option<String>, _>("review_policy")?
        .as_deref()
        != Some("IMMEDIATE")
        || row.try_get::<bool, _>("block_open")?
        || !row.try_get::<bool, _>("has_audit")?
    {
        return Ok(None);
    }

    let Some(res_outcome_str) = row.try_get::<Option<String>, _>("resolution_outcome")? else {
        return Ok(None);
    };
    let Some(truth_source_str) = row.try_get::<Option<String>, _>("outcome_truth_source_type")?
    else {
        return Ok(None);
    };
    let is_prepared_line = truth_source_str == "PREPARED_LINE";
    let outcome_allowed = matches!(
        res_outcome_str.as_str(),
        "INITIAL_SUCCESS" | "CLOSED_WITHOUT_CORRECTION" | "CLOSED_NOT_ASSESSED"
    ) || (is_prepared_line && res_outcome_str == "GIVEN_UP");
    if !outcome_allowed {
        return Ok(None);
    }
    if !is_prepared_line
        && !matches!(
            truth_source_str.as_str(),
            "PREPARED_SOLUTION" | "ACCEPT_SET" | "SOUND_MOVES" | "KEYED_ANSWER" | "REPERTOIRE"
        )
    {
        return Ok(None);
    }

    let Some(decision_str) = row.try_get::<Option<String>, _>("outcome_decision")? else {
        return Ok(None);
    };
    let decision: OutcomeLevel =
        serde_json::from_value(Value::String(decision_str)).map_err(|_| StorageError::Conflict)?;
    let justification: Option<OutcomeLevel> = row
        .try_get::<Option<String>, _>("outcome_justification")?
        .map(|s| serde_json::from_value(Value::String(s)))
        .transpose()
        .map_err(|_| StorageError::Conflict)?;

    let truth_val: Value = row
        .try_get::<Option<Value>, _>("truth")?
        .ok_or(StorageError::Conflict)?;
    let doc: KeyTruthDocument =
        serde_json::from_value(truth_val).map_err(|_| StorageError::Conflict)?;

    let mode = parse_mode(row.try_get::<String, _>("mode")?.as_str())?;
    let resolution_outcome = parse_resolution_outcome(&res_outcome_str)?;
    let root_fen: String = row.try_get("root_fen")?;
    let run_id_out: String = row.try_get("run_id")?;
    if is_prepared_line {
        let line_rows = load_line_moves(tx, &run_id_out).await?;
        if res_outcome_str == "GIVEN_UP" && line_rows.is_empty() {
            return Ok(None);
        }
        let view = build_line_immediate_review_view(
            run_id_out,
            mode,
            &doc,
            &line_rows,
            decision,
            justification,
            resolution_outcome,
        )?;
        return Ok(Some((view, root_fen)));
    }

    let explanation =
        if matches!(doc, KeyTruthDocument::Repertoire { .. }) && decision == OutcomeLevel::NotYet {
            "Not your repertoire move.".to_owned()
        } else {
            doc.explanation().to_owned()
        };
    let recall_soundness = load_recall_soundness(tx, &run_id_out).await?;
    let view = ImmediateReviewView {
        run_id: run_id_out,
        mode,
        decision,
        justification,
        accepted_moves: doc
            .reviewed_moves(row.try_get::<Option<String>, _>("played_move")?.as_deref()),
        correct_answer: doc.correct_answer().cloned(),
        key_reply: doc.key_reply().map(str::to_owned),
        explanation,
        resolution_outcome,
        recall_soundness,
        line: None,
    };
    Ok(Some((view, root_fen)))
}

pub(crate) fn line_verdict_to_contract(verdict: LineVerdict) -> LineMoveVerdict {
    match verdict {
        LineVerdict::Right => LineMoveVerdict::Right,
        LineVerdict::Tempting => LineMoveVerdict::Tempting,
        LineVerdict::Wrong => LineMoveVerdict::Wrong,
    }
}

pub(crate) fn build_line_immediate_review_view(
    run_id: String,
    mode: EvidenceMode,
    doc: &KeyTruthDocument,
    rows: &[PlayedMove],
    decision: OutcomeLevel,
    justification: Option<OutcomeLevel>,
    resolution_outcome: ResolutionOutcome,
) -> Result<ImmediateReviewView, StorageError> {
    let KeyTruthDocument::PreparedLine {
        steps, explanation, ..
    } = doc
    else {
        return Err(StorageError::Conflict);
    };
    let unassessed = decision == OutcomeLevel::NotAssessed
        || resolution_outcome == ResolutionOutcome::ClosedNotAssessed;
    let (accepted_moves, key_reply, solution) = if unassessed {
        (Vec::new(), None, Vec::new())
    } else {
        let first = steps.first().ok_or(StorageError::Conflict)?;
        (
            first.accepted.clone(),
            first.reply.clone(),
            steps
                .iter()
                .map(|step| LineSolutionStep {
                    accepted: step.accepted.clone(),
                    reply: step.reply.clone(),
                })
                .collect(),
        )
    };
    let played = rows
        .iter()
        .map(|row| LinePlayedMove {
            sequence: row.sequence,
            step: row.step,
            uci: row.uci.clone(),
            verdict: line_verdict_to_contract(row.verdict),
            reply: row.reply.clone(),
        })
        .collect();
    let view = ImmediateReviewView {
        run_id,
        mode,
        decision,
        justification,
        accepted_moves,
        correct_answer: None,
        key_reply,
        explanation: explanation.clone(),
        resolution_outcome,
        recall_soundness: None,
        line: Some(LineReview { solution, played }),
    };
    view.validate().map_err(StorageError::Invalid)?;
    Ok(view)
}

async fn build_review_for_summary_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run: RunSummary,
) -> Result<LearnerReviewView, StorageError> {
    let latest = load_latest_submission(tx, &run.run_id).await?;

    if run.block_open {
        let is_benchmark = run.purpose.as_deref() == Some("BENCHMARK");
        return match latest {
            Some(sub) => {
                let job_id = load_latest_job_id(tx, &sub.submission_id).await?;
                Ok(LearnerReviewView::Auditing(OperationalView {
                    schema_version: EvidenceVersion::V2,
                    run_id: run.run_id,
                    mode: run.mode,
                    latest_submission_id: Some(sub.submission_id),
                    attempt_index: Some(safe_int(sub.attempt_index)?),
                    job_id,
                    retry_after_ms: Some(safe_u64(AUDIT_RETRY_AFTER_MS)?),
                    actions: if is_benchmark {
                        vec![OperationalAction::Leave]
                    } else {
                        vec![OperationalAction::Leave, OperationalAction::GiveUp]
                    },
                }))
            }
            None => Ok(LearnerReviewView::Analyzing(OperationalView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                latest_submission_id: None,
                attempt_index: None,
                job_id: None,
                retry_after_ms: None,
                actions: if run.state == "RESOLVED" {
                    vec![OperationalAction::Leave]
                } else if is_benchmark {
                    vec![OperationalAction::Submit, OperationalAction::Leave]
                } else {
                    vec![
                        OperationalAction::Submit,
                        OperationalAction::Leave,
                        OperationalAction::GiveUp,
                    ]
                },
            })),
        };
    }

    match run.state.as_str() {
        "RESOLVED" => {
            if let Some((immediate_view, _)) =
                try_build_immediate_review_in_tx(tx, &run.run_id).await?
            {
                Ok(LearnerReviewView::ImmediateReview(immediate_view))
            } else {
                Ok(LearnerReviewView::Receipt(Box::new(
                    build_receipt_in_tx(tx, &run).await?,
                )))
            }
        }
        "ANALYZING" | "SUSPENDED" | "SKIPPED" => {
            let (latest_submission_id, attempt_index, job_id) = match latest {
                Some(sub) => {
                    let job_id = load_latest_job_id(tx, &sub.submission_id).await?;
                    (
                        Some(sub.submission_id),
                        Some(safe_int(sub.attempt_index)?),
                        job_id,
                    )
                }
                None => (None, None, None),
            };
            Ok(LearnerReviewView::Analyzing(OperationalView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                latest_submission_id,
                attempt_index,
                job_id,
                retry_after_ms: None,
                actions: vec![
                    OperationalAction::Submit,
                    OperationalAction::Leave,
                    OperationalAction::GiveUp,
                ],
            }))
        }
        "AUDITING" => {
            let sub = latest.ok_or(StorageError::Conflict)?;
            let job_id = load_latest_job_id(tx, &sub.submission_id).await?;
            Ok(LearnerReviewView::Auditing(OperationalView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                latest_submission_id: Some(sub.submission_id),
                attempt_index: Some(safe_int(sub.attempt_index)?),
                job_id,
                retry_after_ms: Some(safe_u64(AUDIT_RETRY_AFTER_MS)?),
                actions: vec![OperationalAction::Leave, OperationalAction::GiveUp],
            }))
        }
        "RECOVERABLE_ERROR" => {
            let sub = latest.ok_or(StorageError::Conflict)?;
            let job_id = load_latest_job_id(tx, &sub.submission_id).await?;
            Ok(LearnerReviewView::RecoverableError(OperationalView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                latest_submission_id: Some(sub.submission_id),
                attempt_index: Some(safe_int(sub.attempt_index)?),
                job_id,
                retry_after_ms: None,
                actions: vec![
                    OperationalAction::Retry,
                    OperationalAction::Leave,
                    OperationalAction::GiveUp,
                ],
            }))
        }
        "BLIND_CHECK" => {
            let attempt1: String = sqlx::query_scalar(
                "SELECT submission_id::text FROM c2gm.submissions WHERE run_id=$1 AND attempt_index=1",
            )
            .bind(&run.run_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::Conflict)?;
            Ok(LearnerReviewView::BlindCheck(BlindCheckView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                submission_id: attempt1,
                attempt_index: safe_u64(1)?,
                prompt: BlindCheckPrompt::ReviewYourAnalysis,
                actions: vec![
                    BlindCheckAction::Confirm,
                    BlindCheckAction::Revise,
                    BlindCheckAction::Leave,
                    BlindCheckAction::GiveUp,
                ],
            }))
        }
        "SELF_CHECK" => {
            let sub = latest.ok_or(StorageError::Conflict)?;
            let audit_id: String = sqlx::query_scalar(
                "SELECT audit_id::text FROM c2gm.audit_baselines WHERE submission_id=$1",
            )
            .bind(&sub.submission_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::Conflict)?;
            let prompt = if sub.attempt_index == 1 {
                SelfCheckPrompt::RecheckYourAnalysis
            } else {
                SelfCheckPrompt::TryAgainOrRequestHelp
            };
            Ok(LearnerReviewView::SelfCheck(SelfCheckView {
                schema_version: EvidenceVersion::V2,
                run_id: run.run_id,
                mode: run.mode,
                attempt_index: safe_int(sub.attempt_index)?,
                submission_id: sub.submission_id,
                audit_id,
                prompt,
                actions: vec![
                    SelfCheckAction::Edit,
                    SelfCheckAction::Retry,
                    SelfCheckAction::RequestHelp,
                    SelfCheckAction::Leave,
                    SelfCheckAction::GiveUp,
                ],
            }))
        }
        "PINPOINT" => {
            let sub = latest.ok_or(StorageError::Conflict)?;
            Ok(LearnerReviewView::Pinpoint(
                build_pinpoint_in_tx(tx, &run, &sub).await?,
            ))
        }
        "SPARRING" => {
            let sub = latest.ok_or(StorageError::Conflict)?;
            if let Some(sparring) = build_sparring_in_tx(tx, &run, &sub).await? {
                Ok(LearnerReviewView::Sparring(sparring))
            } else {
                Ok(LearnerReviewView::Pinpoint(
                    build_pinpoint_in_tx(tx, &run, &sub).await?,
                ))
            }
        }
        _ => Err(StorageError::Conflict),
    }
}

async fn load_latest_submission(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<Option<LatestSubmission>, StorageError> {
    let row = sqlx::query(
        "SELECT submission_id::text AS submission_id, attempt_index, snapshot
         FROM c2gm.submissions
         WHERE run_id = $1
         ORDER BY attempt_index DESC
         LIMIT 1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some(LatestSubmission {
        submission_id: row.try_get("submission_id")?,
        attempt_index: row.try_get("attempt_index")?,
        snapshot: row.try_get("snapshot")?,
    }))
}

async fn load_latest_job_id(
    tx: &mut Transaction<'_, Postgres>,
    submission_id: &str,
) -> Result<Option<String>, StorageError> {
    Ok(sqlx::query_scalar(
        "SELECT job_id::text
         FROM c2gm.audit_jobs
         WHERE submission_id = $1 AND kind IN ('INITIAL', 'RECOVERY')
         ORDER BY created_at DESC, job_id DESC
         LIMIT 1",
    )
    .bind(submission_id)
    .fetch_optional(&mut **tx)
    .await?)
}

async fn build_pinpoint_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run: &RunSummary,
    sub: &LatestSubmission,
) -> Result<PinpointView, StorageError> {
    let help = sqlx::query(
        "SELECT event_id::text AS event_id, tier
         FROM c2gm.help_commands
         WHERE run_id = $1 AND tier IN ('PINPOINT', 'GEOMETRIC_HINT')
         ORDER BY (submission_id = $2) DESC NULLS LAST, authorized_at DESC, event_id DESC
         LIMIT 1",
    )
    .bind(&run.run_id)
    .bind(&sub.submission_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::Conflict)?;

    let assistance_event_id: String = help.try_get("event_id")?;
    let tier_str: String = help.try_get("tier")?;
    let assistance_tier = match tier_str.as_str() {
        "GEOMETRIC_HINT" => PinpointTier::GeometricHint,
        "PINPOINT" => PinpointTier::Pinpoint,
        _ => return Err(StorageError::Conflict),
    };

    build_pinpoint_from_help_in_tx(tx, run, sub, &assistance_event_id, assistance_tier).await
}

pub(crate) async fn build_pinpoint_from_help_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run: &RunSummary,
    sub: &LatestSubmission,
    assistance_event_id: &str,
    assistance_tier: PinpointTier,
) -> Result<PinpointView, StorageError> {
    let audit = sqlx::query(
        "SELECT a.audit_id::text AS audit_id, a.faults, a.evidence
         FROM c2gm.audit_baselines b
         JOIN c2gm.audits a ON a.audit_id = b.audit_id
         WHERE b.submission_id = $1",
    )
    .bind(&sub.submission_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::Conflict)?;

    let facts: Option<Value> =
        sqlx::query_scalar("SELECT facts FROM c2gm.submission_legality WHERE submission_id = $1")
            .bind(&sub.submission_id)
            .fetch_optional(&mut **tx)
            .await?;

    let audit_id: String = audit.try_get("audit_id")?;
    let faults: Value = audit.try_get("faults")?;
    let evidence: Value = audit.try_get("evidence")?;

    let (breakdown_node_id, breakdown_fault_id, fault_code) =
        primary_fault_target(&faults, &evidence);
    let breakdown_fault_ids = collect_audit_fault_ids(&faults, breakdown_fault_id.as_deref());
    let fault_ids = faults_at_node(&faults, &breakdown_node_id, breakdown_fault_id.as_deref());
    let current_fen = legal_node_fen(
        &run.root_fen,
        &sub.snapshot,
        facts.as_ref(),
        &breakdown_node_id,
    )?;

    let (question, highlight_squares) = if assistance_tier == PinpointTier::GeometricHint {
        let rubric =
            load_rubric_in_tx(tx, run.exercise_version_id.as_deref(), &run.root_fen).await?;
        let hint = build_geometric_hint(
            &current_fen,
            &breakdown_node_id,
            fault_code.as_deref(),
            &evidence,
            &sub.snapshot,
            rubric.as_ref(),
        );
        (hint.question, hint.highlight_squares)
    } else {
        let template_facts = TemplateFacts::from_fen(&current_fen);
        let question = templates::render(
            fault_code.as_deref(),
            TemplateTier::Pinpoint,
            &TemplateParams::default(),
            &template_facts,
        );
        (question, Vec::new())
    };

    Ok(PinpointView {
        schema_version: EvidenceVersion::V2,
        run_id: run.run_id.clone(),
        mode: run.mode,
        breakdown_node_id,
        breakdown_fault_id,
        breakdown_fault_ids,
        fault_ids,
        current_fen,
        question,
        highlight_squares,
        submission_id: sub.submission_id.clone(),
        audit_id,
        assistance_event_id: assistance_event_id.to_owned(),
        assistance_tier,
    })
}

async fn load_rubric_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    exercise_version_id: Option<&str>,
    root_fen: &str,
) -> Result<Option<RubricV2>, StorageError> {
    let Some(version_id) = exercise_version_id else {
        return Ok(None);
    };
    let raw: Option<Value> = sqlx::query_scalar(
        "SELECT rubric FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
    )
    .bind(version_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    let authored = if raw["kind"] == "RUBRIC" {
        &raw["rubric"]
    } else {
        &raw
    };
    Ok(parse_rubric(authored, root_fen).ok())
}

async fn build_sparring_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run: &RunSummary,
    latest: &LatestSubmission,
) -> Result<Option<SparringView>, StorageError> {
    let challenge = sqlx::query(
        "SELECT c.challenge_id::text AS challenge_id,
                c.source_audit_id::text AS source_audit_id,
                a.submission_id::text AS submission_id,
                a.faults AS audit_faults,
                a.evidence AS audit_evidence,
                c.fault_ids AS challenge_fault_ids,
                c.legal_ancestor_fen
         FROM c2gm.challenges c
         JOIN c2gm.audits a ON a.audit_id = c.source_audit_id
         WHERE c.run_id = $1
           AND a.submission_id = $2
           AND NOT EXISTS(
               SELECT FROM c2gm.challenge_verifications v
               WHERE v.challenge_id = c.challenge_id
                 AND jsonb_array_length(v.remaining_fault_ids) = 0
           )
         ORDER BY a.sequence DESC, c.challenge_id DESC
         LIMIT 1",
    )
    .bind(&run.run_id)
    .bind(&latest.submission_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(challenge) = challenge else {
        return Ok(None);
    };

    let submission_id: String = challenge.try_get("submission_id")?;
    let assistance_event_id: String = sqlx::query_scalar(
        "SELECT event_id::text
         FROM c2gm.help_commands
         WHERE run_id = $1 AND tier IN ('PINPOINT', 'GEOMETRIC_HINT')
         ORDER BY (submission_id = $2) DESC NULLS LAST, authorized_at DESC, event_id DESC
         LIMIT 1",
    )
    .bind(&run.run_id)
    .bind(&submission_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::Conflict)?;

    let current_fen: String = challenge.try_get("legal_ancestor_fen")?;
    let audit_faults: Value = challenge.try_get("audit_faults")?;
    let audit_evidence: Value = challenge.try_get("audit_evidence")?;
    let fault_ids: Vec<String> =
        serde_json::from_value(challenge.try_get("challenge_fault_ids")?).unwrap_or_default();
    let fault_code = first_fault_code(&audit_faults, &fault_ids)
        .or_else(|| primary_fault_node(&audit_faults, &audit_evidence).1);
    let question = templates::render(
        fault_code.as_deref(),
        TemplateTier::Sparring,
        &TemplateParams::default(),
        &TemplateFacts::from_fen(&current_fen),
    );
    Ok(Some(SparringView {
        schema_version: EvidenceVersion::V2,
        run_id: run.run_id.clone(),
        mode: run.mode,
        challenge_id: challenge.try_get("challenge_id")?,
        submission_id,
        audit_id: challenge.try_get("source_audit_id")?,
        assistance_event_id,
        current_fen,
        question,
        actions: vec![
            SparringAction::Move,
            SparringAction::RequestHint,
            SparringAction::Leave,
            SparringAction::GiveUp,
        ],
    }))
}

async fn build_receipt_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run: &RunSummary,
) -> Result<ReceiptView, StorageError> {
    let res: ResolutionRow = sqlx::query_as(
        "SELECT initial_submission_id::text AS initial_submission_id,
                initial_audit_id::text AS initial_audit_id,
                final_submission_id::text AS final_submission_id,
                outcome,
                verification_kind,
                final_audit_id::text AS final_audit_id,
                challenge_ids,
                (extract(epoch FROM resolved_at) * 1000)::bigint AS resolved_at_ms
         FROM c2gm.resolutions
         WHERE run_id = $1",
    )
    .bind(&run.run_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    let assistance_event_ids: Vec<String> = sqlx::query_scalar(
        "SELECT h.event_id::text
         FROM c2gm.help_commands h
         JOIN c2gm.resolutions r ON r.run_id = h.run_id
         WHERE h.run_id = $1
           AND h.tier IN ('PINPOINT', 'GEOMETRIC_HINT', 'EVAL_BAR')
           AND h.authorized_at <= r.resolved_at
         ORDER BY h.authorized_at, h.event_id",
    )
    .bind(&run.run_id)
    .fetch_all(&mut **tx)
    .await?;

    let challenge_id_list: Vec<String> =
        serde_json::from_value(res.challenge_ids.clone()).unwrap_or_default();

    let outcome = parse_resolution_outcome(&res.outcome)?;
    let verification = match res.verification_kind.as_str() {
        "SUBMISSION" => ResolutionVerificationV2::Submission {
            submission_id: res
                .final_submission_id
                .clone()
                .ok_or(StorageError::Conflict)?,
            audit_id: res.final_audit_id.clone().ok_or(StorageError::Conflict)?,
        },
        "CHALLENGES" => ResolutionVerificationV2::Challenges {
            challenge_ids: challenge_id_list.clone(),
        },
        "GIVE_UP" => ResolutionVerificationV2::GiveUp {},
        "REVIEW_POLICY" => ResolutionVerificationV2::ReviewPolicy {
            audit_id: res.final_audit_id.clone(),
        },
        "EXPIRY" => ResolutionVerificationV2::Expiry {},
        _ => return Err(StorageError::Conflict),
    };

    let resolution = ResolutionV2 {
        run_id: run.run_id.clone(),
        mode: run.mode,
        initial_submission_id: res.initial_submission_id.clone(),
        initial_audit_id: res.initial_audit_id.clone(),
        final_submission_id: res.final_submission_id.clone(),
        outcome,
        verification,
        resolved_at_ms: safe_int_ms(res.resolved_at_ms)?,
        assistance_event_ids,
    };

    let initial_audit_row = match &res.initial_audit_id {
        Some(audit_id) => load_audit_row(tx, audit_id).await?,
        None => None,
    };
    let mut challenges = Vec::new();
    let final_audit_row = if let Some(audit_id) = &res.final_audit_id {
        load_audit_row(tx, audit_id).await?
    } else if res.verification_kind == "CHALLENGES" {
        challenges = load_challenges_in_tx(tx, &run.run_id, &challenge_id_list).await?;
        match challenges.first() {
            Some(ch) => load_audit_row(tx, &ch.source_audit_id).await?,
            None => None,
        }
    } else if matches!(res.verification_kind.as_str(), "GIVE_UP" | "EXPIRY") {
        if let Some(sub_id) = &res.final_submission_id {
            load_pinned_audit_at_resolution(tx, &run.run_id, sub_id).await?
        } else {
            None
        }
    } else {
        None
    };

    let grade_breakdown = final_audit_row
        .as_ref()
        .or(initial_audit_row.as_ref())
        .and_then(|row| parse_grade_breakdown(&row.evidence));

    let initial_audit = initial_audit_row
        .as_ref()
        .map(|row| to_audit_v2(row, run.mode))
        .transpose()?;
    let final_audit = final_audit_row
        .as_ref()
        .map(|row| to_audit_v2(row, run.mode))
        .transpose()?;

    let player_lines = load_player_lines_in_tx(tx, &run.run_id, &run.root_fen).await?;
    let (best_line, alternatives) = load_solution_lines_in_tx(
        tx,
        run.exercise_version_id.as_deref(),
        &run.root_fen,
        final_audit_row
            .as_ref()
            .or(initial_audit_row.as_ref())
            .map(|row| &row.evidence),
    )
    .await?;

    let summary = receipt_summary(outcome, initial_audit.as_ref(), final_audit.as_ref());
    let source_game = sqlx::query(
        "SELECT ps.source_game_id::text AS source_game_id, ps.ply
         FROM c2gm.runs r
         JOIN c2gm.position_sources ps ON ps.position_id = r.position_id
         WHERE r.run_id = $1",
    )
    .bind(&run.run_id)
    .fetch_optional(&mut **tx)
    .await?
    .map(|row| -> Result<ReceiptSourceGame, StorageError> {
        Ok(ReceiptSourceGame {
            source_game_id: row.try_get("source_game_id")?,
            ply: safe_int(row.try_get::<i32, _>("ply")?)?,
        })
    })
    .transpose()?;

    let recall_soundness = load_recall_soundness(tx, &run.run_id).await?;

    Ok(ReceiptView {
        schema_version: EvidenceVersion::V2,
        run_id: run.run_id.clone(),
        mode: run.mode,
        root_fen: run.root_fen.clone(),
        resolution,
        initial_audit,
        final_audit,
        challenges,
        player_lines,
        best_line,
        alternatives,
        grade_breakdown,
        summary,
        source_game,
        recall_soundness,
    })
}

async fn load_recall_soundness(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<Option<RecallSoundness>, StorageError> {
    let row = sqlx::query(
        "SELECT evaluated_move_uci, assessment, cp_loss, manifest_sha256::text AS manifest_sha256
         FROM c2gm.recall_soundness
         WHERE run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;
    row.map(|r| {
        let status_str: String = r.try_get("assessment")?;
        let assessment = match status_str.as_str() {
            "SOUND" => RecallSoundnessStatus::Sound,
            "UNSOUND" => RecallSoundnessStatus::Unsound,
            _ => RecallSoundnessStatus::NotAssessed,
        };
        Ok(RecallSoundness {
            evaluated_move_uci: r.try_get("evaluated_move_uci")?,
            assessment,
            cp_loss: r.try_get("cp_loss")?,
            manifest_sha256: r.try_get("manifest_sha256")?,
        })
    })
    .transpose()
}

async fn load_audit_row(
    tx: &mut Transaction<'_, Postgres>,
    audit_id: &str,
) -> Result<Option<AuditRow>, StorageError> {
    Ok(sqlx::query_as(
        "SELECT a.audit_id::text AS audit_id,
                a.submission_id::text AS submission_id,
                a.manifest_sha256,
                a.input_sha256,
                a.status,
                a.supersedes_audit_id::text AS supersedes_audit_id,
                a.faults,
                a.grade,
                a.evidence,
                a.sequence,
                (extract(epoch FROM a.created_at) * 1000)::bigint AS created_at_ms,
                j.kind AS job_kind
         FROM c2gm.audits a
         JOIN c2gm.audit_jobs j USING(job_id)
         WHERE a.audit_id = $1",
    )
    .bind(audit_id)
    .fetch_optional(&mut **tx)
    .await?)
}

async fn load_pinned_audit_at_resolution(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    submission_id: &str,
) -> Result<Option<AuditRow>, StorageError> {
    Ok(sqlx::query_as(
        "SELECT a.audit_id::text AS audit_id,
                a.submission_id::text AS submission_id,
                a.manifest_sha256,
                a.input_sha256,
                a.status,
                a.supersedes_audit_id::text AS supersedes_audit_id,
                a.faults,
                a.grade,
                a.evidence,
                a.sequence,
                (extract(epoch FROM a.created_at) * 1000)::bigint AS created_at_ms,
                j.kind AS job_kind
         FROM c2gm.audit_baselines b
         JOIN c2gm.audits a ON a.audit_id = b.audit_id
         JOIN c2gm.audit_jobs j USING(job_id)
         JOIN c2gm.resolutions r ON r.run_id = $1
         WHERE b.submission_id = $2
           AND a.status = 'COMPLETE'
           AND a.created_at <= r.resolved_at",
    )
    .bind(run_id)
    .bind(submission_id)
    .fetch_optional(&mut **tx)
    .await?)
}

async fn load_challenges_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    challenge_ids: &[String],
) -> Result<Vec<ChallengeV2>, StorageError> {
    if challenge_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT challenge_id::text AS challenge_id,
                run_id::text AS run_id,
                source_audit_id::text AS source_audit_id,
                fault_ids
         FROM c2gm.challenges
         WHERE run_id = $1 AND challenge_id = ANY($2)
         ORDER BY challenge_id",
    )
    .bind(run_id)
    .bind(challenge_ids)
    .fetch_all(&mut **tx)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let challenge_id: String = row.try_get("challenge_id")?;
        let attempt_rows = sqlx::query(
            "SELECT a.attempt_id::text AS attempt_id,
                    a.moves,
                    (extract(epoch FROM a.entered_at) * 1000)::bigint AS entered_at_ms
             FROM c2gm.challenge_attempts a
             JOIN c2gm.resolutions r ON r.run_id = $1
             WHERE a.challenge_id = $2 AND a.entered_at <= r.resolved_at
             ORDER BY a.entered_at, a.attempt_id",
        )
        .bind(run_id)
        .bind(&challenge_id)
        .fetch_all(&mut **tx)
        .await?;

        let mut attempts = Vec::with_capacity(attempt_rows.len());
        for a in attempt_rows {
            attempts.push(ChallengeAttemptV2 {
                attempt_id: a.try_get("attempt_id")?,
                moves: serde_json::from_value(a.try_get("moves")?)
                    .map_err(|_| StorageError::Conflict)?,
                entered_at_ms: safe_int_ms(a.try_get("entered_at_ms")?)?,
            });
        }

        let verif_rows = sqlx::query(
            "SELECT v.verification_id::text AS verification_id,
                    v.accepted_attempt_id::text AS accepted_attempt_id,
                    v.manifest_sha256,
                    (extract(epoch FROM v.completed_at) * 1000)::bigint AS completed_at_ms,
                    v.remaining_fault_ids
             FROM c2gm.challenge_verifications v
             JOIN c2gm.resolutions r ON r.run_id = $1
             WHERE v.challenge_id = $2 AND v.completed_at <= r.resolved_at
             ORDER BY v.completed_at, v.verification_id",
        )
        .bind(run_id)
        .bind(&challenge_id)
        .fetch_all(&mut **tx)
        .await?;

        let mut verifications = Vec::with_capacity(verif_rows.len());
        for v in verif_rows {
            verifications.push(ChallengeVerificationV2 {
                verification_id: v.try_get("verification_id")?,
                accepted_attempt_id: v.try_get("accepted_attempt_id")?,
                evaluator_manifest_sha256: v.try_get("manifest_sha256")?,
                completed_at_ms: safe_int_ms(v.try_get("completed_at_ms")?)?,
                remaining_fault_ids: serde_json::from_value(v.try_get("remaining_fault_ids")?)
                    .map_err(|_| StorageError::Conflict)?,
            });
        }

        out.push(ChallengeV2 {
            challenge_id,
            run_id: row.try_get("run_id")?,
            source_audit_id: row.try_get("source_audit_id")?,
            fault_ids: serde_json::from_value(row.try_get("fault_ids")?)
                .map_err(|_| StorageError::Conflict)?,
            attempts,
            verifications,
        });
    }
    Ok(out)
}

async fn load_player_lines_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    root_fen: &str,
) -> Result<Vec<Vec<String>>, StorageError> {
    let rows = sqlx::query(
        "SELECT s.snapshot, l.facts
         FROM c2gm.submissions s
         LEFT JOIN c2gm.submission_legality l USING(submission_id)
         WHERE s.run_id = $1
         ORDER BY s.attempt_index",
    )
    .bind(run_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut unique_lines = BTreeSet::new();
    if rows.is_empty() {
        let played: Vec<String> = load_line_moves(tx, run_id)
            .await?
            .into_iter()
            .filter(|row| row.verdict == LineVerdict::Right)
            .flat_map(|row| std::iter::once(row.uci).chain(row.reply))
            .collect();
        if !played.is_empty() && line_is_legal(root_fen, &played) {
            unique_lines.insert(played);
        }
    }
    for row in rows {
        let snapshot_val: Value = row.try_get("snapshot")?;
        let facts_val: Option<Value> = row.try_get("facts")?;
        let Ok(snapshot) = serde_json::from_value::<TrainingSnapshot>(snapshot_val) else {
            continue;
        };
        let legal_override = facts_val
            .as_ref()
            .and_then(|v| v.get("nodes"))
            .and_then(Value::as_object);
        if !snapshot.nodes.contains_key("root") {
            continue;
        }
        let mut stack = vec![("root".to_owned(), Vec::<String>::new(), 0usize)];
        let mut seen_nodes = HashSet::new();
        while let Some((node_id, path, depth)) = stack.pop() {
            if !seen_nodes.insert(node_id.clone()) || depth > 256 {
                continue;
            }
            let Some(node) = snapshot.nodes.get(&node_id) else {
                continue;
            };
            let mut has_legal_child = false;
            for child_id in &node.children {
                let Some(child) = snapshot.nodes.get(child_id) else {
                    continue;
                };
                let child_legal = legal_override
                    .and_then(|nodes| nodes.get(child_id))
                    .and_then(|entry| entry.get("strictlyLegal"))
                    .and_then(Value::as_bool)
                    .unwrap_or(child.strictly_legal);
                if child_legal && let Some(mv) = &child.r#move {
                    has_legal_child = true;
                    let mut next = path.clone();
                    next.push(mv.clone());
                    stack.push((child_id.clone(), next, depth + 1));
                }
            }
            if !has_legal_child && !path.is_empty() && line_is_legal(root_fen, &path) {
                unique_lines.insert(path);
            }
        }
    }
    Ok(unique_lines.into_iter().take(256).collect())
}

async fn load_solution_lines_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    exercise_version_id: Option<&str>,
    root_fen: &str,
    evidence: Option<&Value>,
) -> Result<(Option<Vec<String>>, Vec<ReceiptAlternative>), StorageError> {
    let mut best_line: Option<Vec<String>> = evidence
        .and_then(|ev| ev.get("bestLine"))
        .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
        .filter(|moves| !moves.is_empty() && line_is_legal(root_fen, moves));

    let mut alternatives: Vec<ReceiptAlternative> = Vec::new();
    let mut seen_moves: HashSet<Vec<String>> = HashSet::new();

    if let Some(ev) = evidence
        && let Some(alts) = ev.get("alternatives").and_then(Value::as_array)
    {
        for alt in alts {
            if let Ok(parsed) = serde_json::from_value::<ReceiptAlternative>(alt.clone())
                && !parsed.moves.is_empty()
                && line_is_legal(root_fen, &parsed.moves)
                && seen_moves.insert(parsed.moves.clone())
            {
                alternatives.push(parsed);
            }
        }
    }

    if let Some(version_id) = exercise_version_id
        && let Some(truth) = sqlx::query_scalar::<_, Value>(
            "SELECT rubric FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
        )
        .bind(version_id)
        .fetch_optional(&mut **tx)
        .await?
    {
        extract_truth_lines(
            &truth,
            root_fen,
            &mut best_line,
            &mut alternatives,
            &mut seen_moves,
        );
    }

    alternatives.truncate(256);
    Ok((best_line, alternatives))
}

fn extract_truth_lines(
    truth: &Value,
    root_fen: &str,
    best_line: &mut Option<Vec<String>>,
    alternatives: &mut Vec<ReceiptAlternative>,
    seen_moves: &mut HashSet<Vec<String>>,
) {
    match truth.get("kind").and_then(Value::as_str) {
        Some("RUBRIC") => {
            if let Some(rubric_val) = truth.get("rubric") {
                if let Ok(rubric) = serde_json::from_value::<RubricV2>(rubric_val.clone()) {
                    push_rubric_lines(&rubric, root_fen, best_line, alternatives, seen_moves);
                } else {
                    push_rubric_json_lines(
                        rubric_val,
                        root_fen,
                        best_line,
                        alternatives,
                        seen_moves,
                    );
                }
            }
        }
        None if truth.get("items").is_some() => {
            if let Ok(rubric) = serde_json::from_value::<RubricV2>(truth.clone()) {
                push_rubric_lines(&rubric, root_fen, best_line, alternatives, seen_moves);
            } else {
                push_rubric_json_lines(truth, root_fen, best_line, alternatives, seen_moves);
            }
        }
        Some("PREPARED_SOLUTION") => {
            let mut moves = Vec::new();
            if let Some(mv) = truth.get("move").and_then(Value::as_str) {
                moves.push(mv.to_owned());
            }
            if let Some(reply) = truth.get("keyReply").and_then(Value::as_str) {
                moves.push(reply.to_owned());
            }
            if !moves.is_empty() && line_is_legal(root_fen, &moves) && best_line.is_none() {
                *best_line = Some(moves);
            }
        }
        Some("ACCEPT_SET") => {
            if let Some(members) = truth.get("members").and_then(Value::as_array) {
                for member in members {
                    if let Some(mv) = member.get("move").and_then(Value::as_str) {
                        let moves = vec![mv.to_owned()];
                        push_solution_line(
                            moves,
                            None,
                            None,
                            root_fen,
                            best_line,
                            alternatives,
                            seen_moves,
                        );
                    }
                }
            }
        }
        Some("PREPARED_LINE") => {
            let Ok(KeyTruthDocument::PreparedLine { steps, .. }) =
                serde_json::from_value::<KeyTruthDocument>(truth.clone())
            else {
                return;
            };
            let Some((last, earlier)) = steps.split_last() else {
                return;
            };
            let prefix: Vec<String> = earlier
                .iter()
                .flat_map(|step| step.accepted.first().into_iter().chain(&step.reply))
                .cloned()
                .collect();
            for mv in &last.accepted {
                let mut moves = prefix.clone();
                moves.push(mv.clone());
                push_solution_line(
                    moves,
                    None,
                    None,
                    root_fen,
                    best_line,
                    alternatives,
                    seen_moves,
                );
            }
        }
        Some("SOUND_MOVES") => {
            if let Some(members) = truth.get("members").and_then(Value::as_array) {
                for member in members
                    .iter()
                    .filter(|m| m.get("level").and_then(Value::as_str) == Some("FULL"))
                    .take(5)
                {
                    if let Some(mv) = member.get("move").and_then(Value::as_str) {
                        push_solution_line(
                            vec![mv.to_owned()],
                            None,
                            None,
                            root_fen,
                            best_line,
                            alternatives,
                            seen_moves,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

fn push_rubric_json_lines(
    rubric: &Value,
    root_fen: &str,
    best_line: &mut Option<Vec<String>>,
    alternatives: &mut Vec<ReceiptAlternative>,
    seen_moves: &mut HashSet<Vec<String>>,
) {
    let Some(items) = rubric.get("items").and_then(Value::as_array) else {
        return;
    };
    for item in items {
        let pts = item.get("points").and_then(Value::as_f64);
        if let Some(alts) = item.get("alternatives").and_then(Value::as_array) {
            for alt in alts {
                if let Some(moves) = alt
                    .get("moves")
                    .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
                {
                    let credit = alt.get("creditPoints").and_then(Value::as_f64).or(pts);
                    push_solution_line(
                        moves,
                        credit,
                        None,
                        root_fen,
                        best_line,
                        alternatives,
                        seen_moves,
                    );
                }
            }
        }
    }
}

fn push_rubric_lines(
    rubric: &RubricV2,
    root_fen: &str,
    best_line: &mut Option<Vec<String>>,
    alternatives: &mut Vec<ReceiptAlternative>,
    seen_moves: &mut HashSet<Vec<String>>,
) {
    for item in &rubric.items {
        for alt in &item.alternatives {
            push_solution_line(
                alt.moves.clone(),
                alt.credit_points.or(Some(item.points)),
                None,
                root_fen,
                best_line,
                alternatives,
                seen_moves,
            );
        }
        for defense in &item.required_defenses {
            for alt in &defense.alternatives {
                push_solution_line(
                    alt.moves.clone(),
                    alt.credit_points.or(Some(defense.points)),
                    None,
                    root_fen,
                    best_line,
                    alternatives,
                    seen_moves,
                );
            }
        }
    }
    for bonus in &rubric.bonus_items {
        for alt in &bonus.alternatives {
            push_solution_line(
                alt.moves.clone(),
                alt.credit_points.or(Some(bonus.points)),
                None,
                root_fen,
                best_line,
                alternatives,
                seen_moves,
            );
        }
    }
}

fn push_solution_line(
    moves: Vec<String>,
    credit_points: Option<f64>,
    label: Option<String>,
    root_fen: &str,
    best_line: &mut Option<Vec<String>>,
    alternatives: &mut Vec<ReceiptAlternative>,
    seen_moves: &mut HashSet<Vec<String>>,
) {
    if moves.is_empty() || !line_is_legal(root_fen, &moves) {
        return;
    }
    if best_line.is_none() {
        *best_line = Some(moves.clone());
    }
    if seen_moves.insert(moves.clone()) {
        alternatives.push(ReceiptAlternative {
            moves,
            credit_points,
            label,
        });
    }
}

fn line_is_legal(root_fen: &str, moves: &[String]) -> bool {
    matches!(
        replay(&ReplayRequest {
            root_fen: root_fen.to_owned(),
            moves: moves.to_vec(),
        }),
        Ok(res) if res.first_illegal_ply.is_none()
    )
}

fn to_audit_v2(row: &AuditRow, mode: EvidenceMode) -> Result<AuditV2, StorageError> {
    let status = match row.status.as_str() {
        "COMPLETE" => AuditStatus::Complete,
        "PARTIAL" => AuditStatus::Partial,
        "FAILED" => AuditStatus::Failed,
        _ => return Err(StorageError::Conflict),
    };
    let audit_purpose = match row.job_kind.as_str() {
        "RECOVERY" => AuditPurpose::Recovery,
        "REPROCESS" => AuditPurpose::Reprocess,
        _ => AuditPurpose::Initial,
    };
    let faults: Vec<AuditFault> = serde_json::from_value(row.faults.clone()).unwrap_or_default();
    let coverage = row
        .evidence
        .get("coverage")
        .and_then(|v| serde_json::from_value::<AuditCoverage>(v.clone()).ok())
        .unwrap_or_else(|| AuditCoverage {
            required: Vec::new(),
            assessed: Vec::new(),
        });
    let primary_fault = row
        .evidence
        .get("primaryFault")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| faults.first().map(|fault| fault.fault_id.clone()));
    let grade = row
        .grade
        .as_ref()
        .and_then(|v| serde_json::from_value::<GradeV2>(v.clone()).ok())
        .filter(|g| g.validate().is_ok());
    let objective_score = row
        .evidence
        .get("objectiveScore")
        .and_then(|v| serde_json::from_value::<ObjectiveScoreV2>(v.clone()).ok())
        .filter(|score| score.validate().is_ok());
    let human_policy = row
        .evidence
        .get("humanPolicy")
        .and_then(|v| serde_json::from_value::<HumanPolicyV2>(v.clone()).ok())
        .filter(|policy| policy.validate().is_ok());

    Ok(AuditV2 {
        schema_version: EvidenceVersion::V2,
        audit_id: row.audit_id.clone(),
        submission_id: row.submission_id.clone(),
        mode,
        input_sha256: row.input_sha256.clone(),
        evaluator_manifest_sha256: row.manifest_sha256.clone(),
        audit_purpose,
        sequence: safe_i64(row.sequence)?,
        created_at_ms: safe_int_ms(row.created_at_ms)?,
        supersedes_audit_id: row.supersedes_audit_id.clone(),
        status,
        primary_fault,
        faults,
        coverage,
        grade,
        objective_score,
        human_policy,
    })
}

fn parse_grade_breakdown(evidence: &Value) -> Option<Vec<ReceiptSlotBreakdown>> {
    let slots = evidence.get("slotResults")?.as_array()?;
    let mut parsed = Vec::with_capacity(slots.len());
    for slot in slots {
        let Ok(item) = serde_json::from_value::<ReceiptSlotBreakdown>(slot.clone()) else {
            return None;
        };
        parsed.push(item);
    }
    Some(parsed)
}

pub(crate) fn first_fault_code(faults: &Value, fault_ids: &[String]) -> Option<String> {
    let items = faults.as_array()?;
    fault_ids
        .iter()
        .find_map(|id| {
            items
                .iter()
                .find(|fault| fault.get("faultId").and_then(Value::as_str) == Some(id.as_str()))
        })
        .and_then(|fault| fault.get("code"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(crate) fn primary_fault_node(faults: &Value, evidence: &Value) -> (String, Option<String>) {
    let (node_id, _fault_id, code) = primary_fault_target(faults, evidence);
    (node_id, code)
}

pub(crate) fn primary_fault_target(
    faults: &Value,
    evidence: &Value,
) -> (String, Option<String>, Option<String>) {
    let primary_id = evidence.get("primaryFault").and_then(Value::as_str);
    let Some(items) = faults.as_array() else {
        return ("root".into(), None, None);
    };
    let chosen = primary_id
        .and_then(|id| {
            items
                .iter()
                .find(|fault| fault.get("faultId").and_then(Value::as_str) == Some(id))
        })
        .or_else(|| items.first());
    let Some(chosen) = chosen else {
        return ("root".into(), None, None);
    };
    let node_id = chosen
        .get("nodeId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.encode_utf16().count() <= 128 && !id.contains('\0'))
        .unwrap_or("root")
        .to_owned();
    let fault_id = chosen
        .get("faultId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.encode_utf16().count() <= 128 && !id.contains('\0'))
        .map(str::to_owned);
    let code = chosen
        .get("code")
        .and_then(Value::as_str)
        .map(str::to_owned);
    (node_id, fault_id, code)
}

fn collect_audit_fault_ids(faults: &Value, primary_fault_id: Option<&str>) -> Vec<String> {
    let Some(items) = faults.as_array() else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if let Some(primary) = primary_fault_id
        && !primary.is_empty()
        && primary.encode_utf16().count() <= 128
        && !primary.contains('\0')
        && seen.insert(primary.to_owned())
    {
        out.push(primary.to_owned());
    }
    for fault in items {
        if out.len() >= 64 {
            break;
        }
        if let Some(fid) = fault
            .get("faultId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.encode_utf16().count() <= 128 && !id.contains('\0'))
            && seen.insert(fid.to_owned())
        {
            out.push(fid.to_owned());
        }
    }
    out
}

fn faults_at_node(faults: &Value, node_id: &str, primary_fault_id: Option<&str>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let Some(items) = faults.as_array() else {
        return ids;
    };
    let at_requested_node = |fault: &Value| {
        fault
            .get("nodeId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .unwrap_or("root")
            == node_id
    };
    if let Some(primary) = primary_fault_id
        && crate::http::valid_identifier(primary)
        && items.iter().any(|fault| {
            at_requested_node(fault)
                && fault.get("faultId").and_then(Value::as_str) == Some(primary)
        })
    {
        ids.push(primary.to_owned());
    }
    for fault in items {
        if ids.len() >= 64 {
            break;
        }
        if let Some(id) = fault
            .get("faultId")
            .and_then(Value::as_str)
            .filter(|id| crate::http::valid_identifier(id))
            && at_requested_node(fault)
            && !ids.iter().any(|known| known == id)
        {
            ids.push(id.to_owned());
        }
    }
    ids
}

pub(crate) fn legal_node_fen(
    root_fen: &str,
    snapshot: &Value,
    facts: Option<&Value>,
    node_id: &str,
) -> Result<String, StorageError> {
    let snapshot_nodes = snapshot.get("nodes").and_then(Value::as_object);
    let facts_nodes = facts
        .and_then(|v| v.get("nodes"))
        .and_then(Value::as_object);
    let mut current = Some(node_id);
    let mut steps = 0usize;
    while let Some(id) = current {
        if steps > 256 {
            break;
        }
        steps += 1;
        let candidate = facts_nodes
            .and_then(|nodes| nodes.get(id))
            .and_then(|node| node.get("strictFen"))
            .and_then(Value::as_str)
            .or_else(|| {
                snapshot_nodes
                    .and_then(|nodes| nodes.get(id))
                    .and_then(|node| node.get("strictFen"))
                    .and_then(Value::as_str)
            });
        if let Some(fen_str) = candidate
            && replay(&ReplayRequest {
                root_fen: fen_str.to_owned(),
                moves: Vec::new(),
            })
            .is_ok()
        {
            return Ok(fen_str.to_owned());
        }
        current = snapshot_nodes
            .and_then(|nodes| nodes.get(id))
            .and_then(|node| node.get("parentId"))
            .and_then(Value::as_str);
    }
    Ok(root_fen.to_owned())
}

fn receipt_summary(
    outcome: ResolutionOutcome,
    _initial_audit: Option<&AuditV2>,
    _final_audit: Option<&AuditV2>,
) -> String {
    let key = match outcome {
        ResolutionOutcome::InitialSuccess => "INITIAL_SUCCESS",
        ResolutionOutcome::InitialAssistedSuccess => "INITIAL_ASSISTED_SUCCESS",
        ResolutionOutcome::UnassistedCorrection => "UNASSISTED_CORRECTION",
        ResolutionOutcome::AssistedCorrection => "ASSISTED_CORRECTION",
        ResolutionOutcome::GivenUp => "GIVEN_UP",
        ResolutionOutcome::ClosedWithoutCorrection => "CLOSED_WITHOUT_CORRECTION",
        ResolutionOutcome::ClosedNotAssessed => "CLOSED_NOT_ASSESSED",
        ResolutionOutcome::Abandoned => "ABANDONED",
    };
    templates::render(
        Some(key),
        TemplateTier::Receipt,
        &TemplateParams::default(),
        &TemplateFacts::default(),
    )
}

pub(crate) fn parse_mode(value: &str) -> Result<EvidenceMode, StorageError> {
    match value {
        "GUIDED" => Ok(EvidenceMode::Guided),
        "STANDARD" => Ok(EvidenceMode::Standard),
        "STRICT_OTB" => Ok(EvidenceMode::StrictOtb),
        _ => Err(StorageError::Conflict),
    }
}

fn parse_resolution_outcome(value: &str) -> Result<ResolutionOutcome, StorageError> {
    match value {
        "INITIAL_SUCCESS" => Ok(ResolutionOutcome::InitialSuccess),
        "INITIAL_ASSISTED_SUCCESS" => Ok(ResolutionOutcome::InitialAssistedSuccess),
        "UNASSISTED_CORRECTION" => Ok(ResolutionOutcome::UnassistedCorrection),
        "ASSISTED_CORRECTION" => Ok(ResolutionOutcome::AssistedCorrection),
        "GIVEN_UP" => Ok(ResolutionOutcome::GivenUp),
        "CLOSED_WITHOUT_CORRECTION" => Ok(ResolutionOutcome::ClosedWithoutCorrection),
        "CLOSED_NOT_ASSESSED" => Ok(ResolutionOutcome::ClosedNotAssessed),
        "ABANDONED" => Ok(ResolutionOutcome::Abandoned),
        _ => Err(StorageError::Conflict),
    }
}

fn safe_int(value: i32) -> Result<SafeInt, StorageError> {
    u64::try_from(value)
        .ok()
        .and_then(|v| SafeInt::try_from(v).ok())
        .ok_or(StorageError::Conflict)
}

fn safe_i64(value: i64) -> Result<SafeInt, StorageError> {
    u64::try_from(value)
        .ok()
        .and_then(|v| SafeInt::try_from(v).ok())
        .ok_or(StorageError::Conflict)
}

fn safe_int_ms(value: i64) -> Result<SafeInt, StorageError> {
    let clamped = u64::try_from(value.max(0)).unwrap_or(0);
    SafeInt::try_from(clamped).map_err(|_| StorageError::Conflict)
}

fn safe_u64(value: u64) -> Result<SafeInt, StorageError> {
    SafeInt::try_from(value).map_err(|_| StorageError::Conflict)
}
