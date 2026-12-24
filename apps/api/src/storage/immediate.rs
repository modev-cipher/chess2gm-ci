use chess2gm_contracts::{
    PositionHistory,
    evidence::{EvidenceMode, GradeV2, ResolutionOutcome, SafeInt},
    exercise::{AnswerKind, ClosedAnswerType, ExercisePrompt, ReviewPolicy, TruthSourceType},
    outcome::{OutcomeLevel, OutcomeRecord},
    training::{SnapshotAnswer, SnapshotResponse, TrainingSnapshot},
    views::{ImmediateReviewView, LineReview, RecallSoundness, RunContext, RunPurpose},
};
use chess2gm_domain::{board_piece_name, inspect_move};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};

use crate::{
    engine::manifest::manifest_digest,
    grading::key::{
        KeyGradeError, KeyResult, KeyTruthDocument, grade as grade_key_document,
        validate_free_text_reason,
    },
    review::projection::{record_view_exposures, try_build_immediate_review_in_tx},
    settings,
    storage::{
        AcceptedSubmission, LEGALITY_RULES_VERSION, Repository, StorageError, SubmissionPolicy,
        SubmissionRequest, Validated, canonicalize, exposures, lock_active_principal,
        outcomes::{ResponseTiming, record_outcome_with_timing},
        replay_acceptance,
        resolutions::{ResolutionInput, ResolutionVerification, insert_resolution},
        validate,
    },
};

pub trait KeyGrader: Send + Sync {
    fn grader_version(&self) -> &'static str;

    fn grade_snapshot(
        &self,
        exercise: &ImmediateExercise,
        snapshot: &TrainingSnapshot,
    ) -> Result<KeyResult, KeyGradeError>;
}

pub struct DefaultKeyGrader;

impl KeyGrader for DefaultKeyGrader {
    fn grader_version(&self) -> &'static str {
        "1"
    }

    fn grade_snapshot(
        &self,
        exercise: &ImmediateExercise,
        snapshot: &TrainingSnapshot,
    ) -> Result<KeyResult, KeyGradeError> {
        let document: KeyTruthDocument = serde_json::from_value(exercise.truth.clone())
            .map_err(|_| KeyGradeError::InvalidDocument)?;
        document.validate_for_exercise(exercise.answer_kind, &exercise.prompt)?;
        grade_key_document(&document, snapshot, exercise.verified)
    }
}

#[derive(Debug, Clone)]
pub struct ImmediateExercise {
    pub exercise_version_id: String,
    pub version_number: i64,
    pub truth_source_type: TruthSourceType,
    pub answer_kind: AnswerKind,
    pub interaction: String,
    pub verified: bool,
    pub prompt: ExercisePrompt,
    pub truth: Value,
}

#[derive(Debug, Clone)]
pub struct ImmediateRun {
    pub run_id: String,
    pub principal_id: String,
    pub position_id: String,
    pub mode: EvidenceMode,
    pub drill: String,
    pub root_fen: String,
    pub history: PositionHistory,
    pub purpose: RunPurpose,
    pub review_policy: ReviewPolicy,
    pub counts_toward_mastery: bool,
    pub block_open: bool,
    pub exercise: ImmediateExercise,
}

impl ImmediateRun {
    pub fn review_policy_str(&self) -> &'static str {
        match self.review_policy {
            ReviewPolicy::Immediate => "IMMEDIATE",
            ReviewPolicy::Deferred => "DEFERRED",
            ReviewPolicy::Staged => "STAGED",
        }
    }

    pub fn run_context(&self) -> RunContext {
        RunContext {
            purpose: self.purpose,
            effective_review_policy: self.review_policy,
            counts_toward_mastery: self.counts_toward_mastery,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StoredInlineAttempt {
    pub submission_id: String,
    pub job_id: String,
    pub attempt_index: i32,
    pub audit_id: Option<String>,
    pub verified: bool,
    pub has_faults: bool,
    pub key_result: KeyResult,
}

#[derive(Debug)]
pub enum SubmissionDispatch {
    Async,
    InlineImmediate,
}

#[derive(Debug)]
pub enum RouteSubmissionOutcome {
    DeferredOrAsync(AcceptedSubmission),
    Immediate {
        accepted: AcceptedSubmission,
        view: Box<ImmediateReviewView>,
    },
}

pub async fn load_immediate_run(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    principal: &str,
) -> Result<ImmediateRun, StorageError> {
    load_inline_run_inner(tx, run_id, principal, false).await
}

pub async fn load_playout_run(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    principal: &str,
) -> Result<ImmediateRun, StorageError> {
    load_inline_run_inner(tx, run_id, principal, true).await
}

pub(crate) const IMMEDIATE_RUN_SELECT: &str =
    "SELECT r.run_id::text, r.principal_id::text, r.position_id::text,
            to_jsonb(r.mode::text) AS mode_json, r.drill, r.state,
            r.purpose, r.review_policy, r.counts_toward_mastery,
            p.root_fen, p.history,
            (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
            e.exercise_version_id::text AS exercise_version_id,
            e.version_number,
            e.truth_source_type,
            e.answer_kind,
            e.interaction,
            (e.status = 'VALIDATED') AS verified,
            e.prompt,
            e.rubric AS truth
     FROM c2gm.runs r
     JOIN c2gm.positions p ON p.position_id = r.position_id
     LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
     LEFT JOIN c2gm.exercise_versions e ON e.exercise_version_id = r.exercise_version_id
     WHERE r.run_id = $1 AND r.principal_id = $2";

async fn load_inline_run_inner(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    principal: &str,
    for_playout: bool,
) -> Result<ImmediateRun, StorageError> {
    let query = format!("{IMMEDIATE_RUN_SELECT}\nFOR UPDATE OF r");
    let row = sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(run_id)
        .bind(principal)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(StorageError::NotFound)?;

    let resolved: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = $1)")
            .bind(run_id)
            .fetch_one(&mut **tx)
            .await?;
    if resolved {
        return Err(StorageError::RunAlreadyResolved);
    }

    let purpose_str: Option<String> = row.try_get("purpose")?;
    if purpose_str.as_deref() == Some("BENCHMARK") {
        let already_submitted: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.submissions WHERE run_id = $1)")
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
        if already_submitted {
            return Err(StorageError::ConflictWith(
                "BENCHMARK_SINGLE_SUBMISSION_ONLY",
            ));
        }
    }

    let review_policy_str: Option<String> = row.try_get("review_policy")?;
    let review_policy = match review_policy_str.as_deref() {
        Some("IMMEDIATE") => ReviewPolicy::Immediate,
        Some("DEFERRED") => ReviewPolicy::Deferred,
        _ => return Err(StorageError::Invalid("INLINE_POLICY_REQUIRED")),
    };

    let exercise_version_id: String = row
        .try_get::<Option<String>, _>("exercise_version_id")?
        .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?;
    let interaction: String = row
        .try_get::<Option<String>, _>("interaction")?
        .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?;
    if for_playout {
        if interaction != "PLAY_OUT" {
            return Err(StorageError::Invalid("PLAY_OUT_INTERACTION_REQUIRED"));
        }
    } else {
        if interaction == "PLAY_OUT" {
            return Err(StorageError::PlayOutRouteRequired);
        }
        if interaction != "SINGLE" {
            return Err(StorageError::Invalid("SINGLE_INTERACTION_REQUIRED"));
        }
    }

    let truth_source_str: Option<String> = row.try_get("truth_source_type")?;
    let truth_source_type: TruthSourceType = serde_json::from_value(Value::String(
        truth_source_str.ok_or(StorageError::Invalid("KEYED_TRUTH_REQUIRED"))?,
    ))
    .map_err(|_| StorageError::Invalid("KEYED_TRUTH_REQUIRED"))?;
    if for_playout {
        if !matches!(
            truth_source_type,
            TruthSourceType::PreparedSolution
                | TruthSourceType::AcceptSet
                | TruthSourceType::SoundMoves
                | TruthSourceType::KeyedAnswer
                | TruthSourceType::Rubric
                | TruthSourceType::Tablebase
        ) {
            return Err(StorageError::Invalid("PLAY_OUT_TRUTH_REQUIRED"));
        }
    } else if !matches!(
        truth_source_type,
        TruthSourceType::PreparedSolution
            | TruthSourceType::AcceptSet
            | TruthSourceType::SoundMoves
            | TruthSourceType::PreparedLine
            | TruthSourceType::KeyedAnswer
            | TruthSourceType::Repertoire
    ) {
        return Err(StorageError::Invalid("KEYED_TRUTH_REQUIRED"));
    }

    let answer_kind_str: String = row
        .try_get::<Option<String>, _>("answer_kind")?
        .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?;
    let answer_kind: AnswerKind = serde_json::from_value(Value::String(answer_kind_str))
        .map_err(|_| StorageError::Invalid("INVALID_EXERCISE_METADATA"))?;
    let prompt_value: Value = row
        .try_get::<Option<Value>, _>("prompt")?
        .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?;
    let prompt: ExercisePrompt = serde_json::from_value(prompt_value)
        .map_err(|_| StorageError::Invalid("INVALID_EXERCISE_PROMPT"))?;
    let purpose_str: String = row
        .try_get::<Option<String>, _>("purpose")?
        .ok_or(StorageError::Invalid("RUN_CONTEXT_REQUIRED"))?;
    let purpose: RunPurpose = serde_json::from_value(Value::String(purpose_str))
        .map_err(|_| StorageError::Invalid("RUN_CONTEXT_REQUIRED"))?;
    let mode: EvidenceMode =
        serde_json::from_value(row.try_get("mode_json")?).map_err(|_| StorageError::Conflict)?;
    let history: PositionHistory = serde_json::from_value(row.try_get("history")?)
        .map_err(|_| StorageError::Invalid("INVALID_HISTORY"))?;

    Ok(ImmediateRun {
        run_id: row.try_get("run_id")?,
        principal_id: row.try_get("principal_id")?,
        position_id: row.try_get("position_id")?,
        mode,
        drill: row.try_get("drill")?,
        root_fen: row.try_get("root_fen")?,
        history,
        purpose,
        review_policy,
        counts_toward_mastery: row.try_get("counts_toward_mastery")?,
        block_open: row.try_get("block_open")?,
        exercise: ImmediateExercise {
            exercise_version_id,
            version_number: row
                .try_get::<Option<i64>, _>("version_number")?
                .ok_or(StorageError::Invalid("SNAPSHOT_EXERCISE_REQUIRED"))?,
            truth_source_type,
            answer_kind,
            interaction,
            verified: row.try_get("verified")?,
            prompt,
            truth: row.try_get("truth")?,
        },
    })
}

pub fn validate_immediate_snapshot(
    run: &ImmediateRun,
    snapshot: &TrainingSnapshot,
) -> Result<(), StorageError> {
    if snapshot.run_id != run.run_id
        || snapshot.position_id != run.position_id
        || snapshot.drill != run.drill
        || snapshot.root_fen != run.root_fen
        || snapshot.history.start_fen != run.history.start_fen
        || snapshot.history.moves != run.history.moves
        || snapshot.history.completeness != run.history.completeness
        || serde_json::to_value(run.mode)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            != Some(snapshot.mode.clone())
    {
        return Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"));
    }

    let reason_choice = snapshot
        .reason_choice_id
        .as_ref()
        .and_then(Option::as_deref);
    if run.exercise.prompt.reasons.is_empty() {
        if reason_choice.is_some() {
            return Err(StorageError::Invalid("INVALID_REASON_CHOICE"));
        }
    } else if let Some(choice) = reason_choice
        && !run
            .exercise
            .prompt
            .reasons
            .iter()
            .any(|opt| opt.id == choice)
    {
        return Err(StorageError::Invalid("INVALID_REASON_CHOICE"));
    }

    let free_text = snapshot
        .free_text_reason
        .as_ref()
        .and_then(Option::as_deref);
    validate_free_text_reason(free_text, run.exercise.prompt.free_text_reason)
        .map_err(|err| StorageError::Invalid(err.code()))?;

    let move_count = snapshot.nodes.values().filter(|n| n.ply > 0).count();
    match run.exercise.answer_kind {
        AnswerKind::ClosedAnswer => {
            let Some(SnapshotResponse::ClosedAnswer { answer }) = &snapshot.response else {
                return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
            };
            let Some(prompt_closed) = &run.exercise.prompt.closed_answer else {
                return Err(StorageError::Invalid("INVALID_EXERCISE_PROMPT"));
            };
            match (prompt_closed.r#type, answer) {
                (ClosedAnswerType::Band, SnapshotAnswer::Band { .. }) => {}
                (ClosedAnswerType::Square, SnapshotAnswer::Square { square }) => {
                    if !valid_square(square) {
                        return Err(StorageError::Invalid("INVALID_CLOSED_ANSWER"));
                    }
                }
                (ClosedAnswerType::Piece, SnapshotAnswer::Piece { square }) => {
                    let has_piece = board_piece_name(&run.root_fen, square)
                        .map_err(|_| StorageError::Invalid("INVALID_CLOSED_ANSWER"))?
                        .is_some();
                    if !has_piece {
                        return Err(StorageError::Invalid("PIECE_NOT_AT_SQUARE"));
                    }
                }
                (ClosedAnswerType::PawnMove, SnapshotAnswer::PawnMove { r#move }) => {
                    let fact = inspect_move(&run.root_fen, r#move)
                        .map_err(|_| StorageError::Invalid("ILLEGAL_PAWN_MOVE"))?;
                    if fact.piece != "pawn" {
                        return Err(StorageError::Invalid("NOT_A_PAWN_MOVE"));
                    }
                }
                (ClosedAnswerType::Plan, SnapshotAnswer::Plan { option_id }) => {
                    if !prompt_closed.options.iter().any(|opt| opt.id == *option_id) {
                        return Err(StorageError::Invalid("PLAN_OPTION_NOT_FOUND"));
                    }
                }
                _ => return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH")),
            }
        }
        AnswerKind::OnePly => {
            if !matches!(
                snapshot.response.as_ref(),
                Some(SnapshotResponse::Tree {}) | None
            ) || move_count != 1
            {
                return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
            }
        }
        AnswerKind::MoveAndReply => {
            if !matches!(
                snapshot.response.as_ref(),
                Some(SnapshotResponse::Tree {}) | None
            ) || !(1..=2).contains(&move_count)
                || snapshot.candidate_ids.len() != 1
            {
                return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
            }
            if move_count == 2 {
                let committed = snapshot
                    .committed_node_id
                    .as_deref()
                    .and_then(|id| snapshot.nodes.get(id))
                    .ok_or(StorageError::Invalid("ANSWER_KIND_MISMATCH"))?;
                if committed.children.len() != 1 {
                    return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
                }
            }
        }
        AnswerKind::MoveSequence => {
            let allowed = run.exercise.interaction == "PLAY_OUT"
                || (run.exercise.interaction == "SINGLE"
                    && run.exercise.truth_source_type == TruthSourceType::PreparedLine);
            if !matches!(
                snapshot.response.as_ref(),
                Some(SnapshotResponse::MoveSequence { .. })
            ) || !allowed
            {
                return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
            }
        }
        AnswerKind::Tree => {
            return Err(StorageError::Invalid("ANSWER_KIND_MISMATCH"));
        }
    }
    Ok(())
}

pub(crate) fn prepare_inline_snapshot(
    snapshot_input: &str,
) -> Result<(Validated, Value), StorageError> {
    let canonical = canonicalize(snapshot_input)?;
    let validated = validate(canonical, true)?;
    let facts = serde_json::to_value(&validated.legality)
        .map_err(|_| StorageError::Invalid("INVALID_LEGALITY_FACTS"))?;
    Ok((validated, facts))
}

#[allow(clippy::too_many_arguments)]
pub async fn store_inline_attempt(
    tx: &mut Transaction<'_, Postgres>,
    run: &ImmediateRun,
    submission_id: &str,
    idempotency_key: &str,
    expected_previous: Option<&str>,
    snapshot_input: &str,
    grader: &dyn KeyGrader,
) -> Result<StoredInlineAttempt, StorageError> {
    if snapshot_input.len() > chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES
        || [submission_id, idempotency_key]
            .iter()
            .any(|s| s.is_empty() || s.encode_utf16().count() > 128)
    {
        return Err(StorageError::Invalid("INPUT_LIMIT"));
    }
    let (validated, facts) = prepare_inline_snapshot(snapshot_input)?;
    store_inline_attempt_prepared(
        tx,
        run,
        submission_id,
        idempotency_key,
        expected_previous,
        &validated,
        &facts,
        grader,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn store_inline_attempt_prepared(
    tx: &mut Transaction<'_, Postgres>,
    run: &ImmediateRun,
    submission_id: &str,
    idempotency_key: &str,
    expected_previous: Option<&str>,
    validated: &Validated,
    facts: &Value,
    grader: &dyn KeyGrader,
) -> Result<StoredInlineAttempt, StorageError> {
    validate_immediate_snapshot(run, &validated.tree)?;

    let current_settings = settings::current(tx).await?;
    if run.review_policy == ReviewPolicy::Immediate {
        let rate_limit = current_settings
            .settings
            .get("immediateRatePerMinute")
            .and_then(Value::as_i64)
            .filter(|&limit| limit > 0)
            .ok_or(StorageError::Invalid("MISSING_IMMEDIATE_RATE_SETTING"))?;
        let recent_commits: i64 = sqlx::query_scalar(
            "SELECT count(*)
             FROM c2gm.submissions s
             JOIN c2gm.runs r USING(run_id)
             WHERE s.principal_id IN (SELECT c2gm.principal_scope($1))
               AND r.review_policy = 'IMMEDIATE'
               AND s.created_at > clock_timestamp() - interval '1 minute'",
        )
        .bind(&run.principal_id)
        .fetch_one(&mut **tx)
        .await?;
        if recent_commits >= rate_limit {
            return Err(StorageError::RateLimited);
        }
    }

    let last = sqlx::query(
        "SELECT submission_id::text, initial_submission_id::text, attempt_index
         FROM c2gm.submissions
         WHERE run_id = $1
         ORDER BY attempt_index DESC
         LIMIT 1",
    )
    .bind(&run.run_id)
    .fetch_optional(&mut **tx)
    .await?;

    let previous = last
        .as_ref()
        .map(|row| row.try_get::<String, _>("submission_id"))
        .transpose()?;
    if previous.as_deref() != expected_previous {
        return Err(StorageError::StaleSubmission);
    }
    let (attempt_index, first_submission_id) = match last {
        Some(row) => (
            row.try_get::<i32, _>("attempt_index")? + 1,
            row.try_get::<String, _>("initial_submission_id")?,
        ),
        None => (1, submission_id.to_owned()),
    };
    if attempt_index > 1024 {
        return Err(StorageError::Invalid("ATTEMPT_LIMIT"));
    }

    let key_result = grader
        .grade_snapshot(&run.exercise, &validated.tree)
        .map_err(|err| StorageError::Invalid(err.code()))?;

    let descriptor = json!({
        "kind": "KEY_GRADER",
        "keyGraderVersion": grader.grader_version(),
        "exerciseVersionId": run.exercise.exercise_version_id,
    });
    let manifest_sha256 = manifest_digest(&descriptor)
        .map_err(|_| StorageError::Invalid("INVALID_EVALUATOR_MANIFEST"))?;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, $2)
         ON CONFLICT (manifest_sha256) DO NOTHING",
    )
    .bind(&manifest_sha256)
    .bind(&descriptor)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        "INSERT INTO c2gm.submissions(
             submission_id, run_id, principal_id, mode, attempt_index,
             initial_submission_id, previous_submission_id, idempotency_key,
             manifest_sha256, snapshot, canonical_bytes, snapshot_sha256
         ) VALUES($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(submission_id)
    .bind(&run.run_id)
    .bind(&run.principal_id)
    .bind(&validated.tree.mode)
    .bind(attempt_index)
    .bind(&first_submission_id)
    .bind(&previous)
    .bind(idempotency_key)
    .bind(&manifest_sha256)
    .bind(&validated.canonical.snapshot)
    .bind(&validated.canonical.bytes)
    .bind(&validated.canonical.digest)
    .execute(&mut **tx)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|db| db.is_unique_violation())
        {
            StorageError::Conflict
        } else {
            error.into()
        }
    })?;

    sqlx::query(
        "INSERT INTO c2gm.submission_legality(submission_id, rules_version, facts)
         VALUES($1, $2, $3)",
    )
    .bind(submission_id)
    .bind(LEGALITY_RULES_VERSION)
    .bind(facts)
    .execute(&mut **tx)
    .await?;

    exposures::record_entered_lines(tx, &run.principal_id, &validated.tree, &validated.legality)
        .await?;

    let job_id: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(&mut **tx)
        .await?;
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, max_work_units)
         VALUES($1, $2, $3, $4, 1)",
    )
    .bind(&job_id)
    .bind(submission_id)
    .bind(&manifest_sha256)
    .bind(&validated.canonical.digest)
    .execute(&mut **tx)
    .await?;

    let unit_input = json!({
        "kind": "KEY_GRADE",
        "exerciseVersionId": run.exercise.exercise_version_id,
        "manifestSha256": manifest_sha256,
        "snapshotSha256": validated.canonical.digest,
    });
    let coverage_key = format!("key-grade:{}", run.exercise.exercise_version_id);
    let plan_sha256 = sha256_hex(
        &serde_json::to_vec(&json!([coverage_key, unit_input]))
            .map_err(|_| StorageError::Invalid("INVALID_COVERAGE_RESERVATION"))?,
    );

    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id, job_id, coverage_key, kind, input, required)
         VALUES(gen_random_uuid()::text, $1, $2, 'KEY_GRADE', $3, true)",
    )
    .bind(&job_id)
    .bind(&coverage_key)
    .bind(&unit_input)
    .execute(&mut **tx)
    .await?;

    let audit_id: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(&mut **tx)
        .await?;
    let unit_payload = json!({
        "workKind": "KEY_GRADE",
        "status": if run.exercise.verified { "COMPLETE" } else { "PARTIAL" },
        "decision": key_result.decision,
        "justification": key_result.justification,
        "explanationKey": key_result.explanation_key,
    });
    let faults_json = serde_json::to_value(&key_result.faults)
        .map_err(|_| StorageError::Invalid("INVALID_AUDIT_FAULTS"))?;
    let grade_json = if run.exercise.verified {
        let base_points = match key_result.decision {
            OutcomeLevel::Full => 1.0,
            OutcomeLevel::Partial => 0.5,
            OutcomeLevel::NotYet | OutcomeLevel::NotAssessed => 0.0,
        };
        let grade = GradeV2 {
            rubric_id: run.exercise.exercise_version_id.clone(),
            rubric_version: run.exercise.version_number.to_string(),
            max_base_points: 1.0,
            base_points,
            bonus_points: 0.0,
            covered_branches: SafeInt::try_from(1).map_err(StorageError::Invalid)?,
            total_branches: SafeInt::try_from(1).map_err(StorageError::Invalid)?,
        };
        Some(serde_json::to_value(grade).map_err(|_| StorageError::Invalid("INVALID_GRADE"))?)
    } else {
        None
    };

    let family_map: serde_json::Map<String, Value> = key_result
        .fault_families
        .iter()
        .map(|item| (item.family.clone(), json!(item.status)))
        .collect();
    let evidence = json!({
        "source": "KEY_GRADER",
        "verificationId": key_result.explanation_key,
        "decision": key_result.decision,
        "justification": key_result.justification,
        "familyResults": Value::Object(family_map),
        "coverage": {
            "required": [coverage_key],
            "assessed": if run.exercise.verified { vec![coverage_key] } else { Vec::<String>::new() }
        }
    });

    let completed: bool =
        sqlx::query_scalar("SELECT c2gm.complete_inline_audit($1, $2, $3, $4, $5, $6, $7)")
            .bind(&job_id)
            .bind(&audit_id)
            .bind(&plan_sha256)
            .bind(&unit_payload)
            .bind(&faults_json)
            .bind(grade_json)
            .bind(&evidence)
            .fetch_one(&mut **tx)
            .await?;
    if !completed {
        return Err(StorageError::Conflict);
    }

    let slack_ms: i64 = current_settings
        .settings
        .get("responseTimeSlackMs")
        .and_then(Value::as_i64)
        .filter(|&slack| slack >= 0)
        .ok_or(StorageError::Invalid("MISSING_RESPONSE_TIME_SLACK_SETTING"))?;
    let raw_server_ms: Option<i64> = sqlx::query_scalar(
        "SELECT floor(EXTRACT(EPOCH FROM (s.created_at - ex.shown_at)) * 1000.0)::bigint
         FROM c2gm.submissions s
         LEFT JOIN c2gm.exposures ex ON ex.run_id = s.run_id AND ex.source = 'RUN'
         WHERE s.submission_id = $1",
    )
    .bind(submission_id)
    .fetch_one(&mut **tx)
    .await?;
    let client_response_ms = i64::try_from(validated.tree.elapsed_ms)
        .map_err(|_| StorageError::Invalid("INPUT_LIMIT"))?;
    let server_interval_ms = raw_server_ms.map(|ms| ms.max(0));
    let response_time_usable = server_interval_ms.is_some_and(|server| {
        client_response_ms > 0 && client_response_ms <= server.saturating_add(slack_ms)
    });

    let outcome = OutcomeRecord {
        submission_id: submission_id.to_owned(),
        decision: key_result.decision,
        justification: key_result.justification,
        truth_source_type: run.exercise.truth_source_type,
        run_context: run.run_context(),
        exercise_version_id: Some(run.exercise.exercise_version_id.clone()),
        settings_version_id: current_settings.settings_version_id,
        evaluator_manifest_sha256: manifest_sha256,
        fault_families: key_result.fault_families.clone(),
    };
    record_outcome_with_timing(
        tx,
        run.exercise.verified.then_some(audit_id.as_str()),
        &outcome,
        Some(ResponseTiming {
            client_response_ms,
            server_interval_ms,
            response_time_usable,
        }),
    )
    .await?;
    if attempt_index == 1 {
        crate::progression::on_first_attempt(tx, &run.run_id).await?;
    }

    Ok(StoredInlineAttempt {
        submission_id: submission_id.to_owned(),
        job_id,
        attempt_index,
        audit_id: Some(audit_id),
        verified: run.exercise.verified,
        has_faults: !key_result.faults.is_empty(),
        key_result,
    })
}

pub async fn resolve_single_attempt(
    tx: &mut Transaction<'_, Postgres>,
    run: &ImmediateRun,
    stored: &StoredInlineAttempt,
) -> Result<ResolutionOutcome, StorageError> {
    let first: Option<(String, Option<String>, Option<bool>)> = sqlx::query_as(
        "SELECT s.submission_id::text, a.audit_id::text,
                (jsonb_array_length(a.faults) > 0) AS has_faults
         FROM c2gm.submissions s
         LEFT JOIN c2gm.audit_baselines b USING(submission_id)
         LEFT JOIN c2gm.audits a USING(audit_id)
         WHERE s.run_id = $1 AND s.attempt_index = 1",
    )
    .bind(&run.run_id)
    .fetch_optional(&mut **tx)
    .await?;
    let (initial_sub, initial_audit, first_has_faults) = first
        .map(|(sub, aud, faults)| (Some(sub), aud, faults))
        .unwrap_or_else(|| {
            (
                Some(stored.submission_id.clone()),
                if stored.verified {
                    stored.audit_id.clone()
                } else {
                    None
                },
                Some(stored.has_faults),
            )
        });

    let helped: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.help_commands WHERE run_id = $1)")
            .bind(&run.run_id)
            .fetch_one(&mut **tx)
            .await?;

    let (outcome, storage_outcome, verification) = if !stored.verified {
        (
            ResolutionOutcome::ClosedNotAssessed,
            super::resolutions::ResolutionOutcome::ClosedNotAssessed,
            ResolutionVerification::ReviewPolicy {
                audit_id: stored.audit_id.as_deref(),
            },
        )
    } else if !stored.has_faults {
        let (contract_out, storage_out) = if first_has_faults == Some(true) {
            if helped {
                (
                    ResolutionOutcome::AssistedCorrection,
                    super::resolutions::ResolutionOutcome::AssistedCorrection,
                )
            } else {
                (
                    ResolutionOutcome::UnassistedCorrection,
                    super::resolutions::ResolutionOutcome::UnassistedCorrection,
                )
            }
        } else if helped {
            (
                ResolutionOutcome::InitialAssistedSuccess,
                super::resolutions::ResolutionOutcome::InitialAssistedSuccess,
            )
        } else {
            (
                ResolutionOutcome::InitialSuccess,
                super::resolutions::ResolutionOutcome::InitialSuccess,
            )
        };
        let verification = match stored.audit_id.as_deref() {
            Some(audit_id) => ResolutionVerification::Submission { audit_id },
            None => ResolutionVerification::ReviewPolicy { audit_id: None },
        };
        (contract_out, storage_out, verification)
    } else {
        (
            ResolutionOutcome::ClosedWithoutCorrection,
            super::resolutions::ResolutionOutcome::ClosedWithoutCorrection,
            ResolutionVerification::ReviewPolicy {
                audit_id: stored.audit_id.as_deref(),
            },
        )
    };

    insert_resolution(
        tx,
        &ResolutionInput {
            run_id: &run.run_id,
            initial_submission_id: initial_sub.as_deref(),
            initial_audit_id: initial_audit.as_deref(),
            final_submission_id: Some(&stored.submission_id),
            outcome: storage_out_from(storage_outcome),
            verification,
        },
    )
    .await?;

    Ok(outcome)
}

fn storage_out_from(
    outcome: super::resolutions::ResolutionOutcome,
) -> super::resolutions::ResolutionOutcome {
    outcome
}

pub(crate) struct RouteSubmission<'a> {
    pub principal: &'a str,
    pub submission_id: &'a str,
    pub idempotency_key: &'a str,
    pub expected_previous: Option<&'a str>,
    pub run_id: &'a str,
    pub input: &'a str,
    pub blind_revision: bool,
}

impl Repository {
    pub(crate) async fn submit_route(
        &self,
        req: RouteSubmission<'_>,
    ) -> Result<RouteSubmissionOutcome, StorageError> {
        let RouteSubmission {
            principal,
            submission_id,
            idempotency_key,
            expected_previous,
            run_id,
            input,
            blind_revision,
        } = req;
        let dispatch: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT r.review_policy, e.interaction, e.truth_source_type
             FROM c2gm.runs r
             LEFT JOIN c2gm.exercise_versions e ON e.exercise_version_id = r.exercise_version_id
             WHERE r.run_id = $1 AND r.principal_id = $2",
        )
        .bind(run_id)
        .bind(principal)
        .fetch_optional(self.pool())
        .await?;

        let Some((policy, interaction, truth_source)) = dispatch else {
            return self
                .accept_submission_expecting(
                    principal,
                    submission_id,
                    idempotency_key,
                    expected_previous,
                    super::SubmissionSnapshot {
                        run_id,
                        input,
                        blind_revision,
                    },
                )
                .await
                .map(RouteSubmissionOutcome::DeferredOrAsync);
        };

        let inline_policy = matches!(policy.as_deref(), Some("IMMEDIATE" | "DEFERRED"));
        if inline_policy && interaction.as_deref() == Some("PLAY_OUT") {
            return Err(StorageError::PlayOutRouteRequired);
        }
        if inline_policy && truth_source.as_deref() == Some("PREPARED_LINE") {
            return Err(StorageError::ConflictWith("MOVE_ROUTE_REQUIRED"));
        }
        let keyed_truth = matches!(
            truth_source.as_deref(),
            Some(
                "PREPARED_SOLUTION" | "ACCEPT_SET" | "SOUND_MOVES" | "KEYED_ANSWER" | "REPERTOIRE"
            )
        );
        if inline_policy && keyed_truth {
            if interaction.as_deref() != Some("SINGLE") {
                return Err(StorageError::Invalid("SINGLE_INTERACTION_REQUIRED"));
            }
            if blind_revision {
                return Err(StorageError::BlindCheckUnavailable);
            }
            return self
                .accept_immediate(
                    principal,
                    submission_id,
                    idempotency_key,
                    expected_previous,
                    run_id,
                    input,
                )
                .await;
        }

        self.accept_submission_expecting(
            principal,
            submission_id,
            idempotency_key,
            expected_previous,
            super::SubmissionSnapshot {
                run_id,
                input,
                blind_revision,
            },
        )
        .await
        .map(RouteSubmissionOutcome::DeferredOrAsync)
    }

    pub async fn accept_immediate(
        &self,
        principal: &str,
        submission_id: &str,
        idempotency_key: &str,
        expected_previous: Option<&str>,
        run_id: &str,
        input: &str,
    ) -> Result<RouteSubmissionOutcome, StorageError> {
        if input.len() > chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES
            || [principal, submission_id, idempotency_key]
                .iter()
                .any(|s| s.is_empty() || s.encode_utf16().count() > 128)
        {
            return Err(StorageError::Invalid("INPUT_LIMIT"));
        }
        let permit = self
            .validation
            .clone()
            .try_acquire_owned()
            .map_err(|_| StorageError::Capacity)?;
        let owned = input.to_owned();
        let (validated, facts) = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            prepare_inline_snapshot(&owned)
        })
        .await
        .map_err(|_| StorageError::Invalid("VALIDATION_FAILED"))??;

        if validated.tree.run_id != run_id {
            return Err(StorageError::Invalid("RUN_CONTEXT_MISMATCH"));
        }

        let request = SubmissionRequest {
            principal,
            submission_id,
            idempotency_key,
            input,
            policy: SubmissionPolicy::Server {
                run_id,
                expected_previous,
                blind_revision: false,
            },
        };
        // Pre-compute off-repertoire soundness outside the write transaction (`T-030-04`).
        let pending_soundness = {
            let mut rtx = self.pool.begin().await?;
            let pre = if replay_acceptance(&mut rtx, &request, &validated.canonical)
                .await?
                .is_none()
                && let Ok(pre_run) = load_immediate_run(&mut rtx, run_id, principal).await
                && pre_run.exercise.truth_source_type == TruthSourceType::Repertoire
                && let Ok(kr) = DefaultKeyGrader.grade_snapshot(&pre_run.exercise, &validated.tree)
                && kr.decision == OutcomeLevel::NotYet
                && let Some(mv) = validated
                    .tree
                    .committed_node_id
                    .as_deref()
                    .and_then(|nid| validated.tree.nodes.get(nid))
                    .and_then(|n| n.r#move.as_deref())
                    .map(str::to_owned)
            {
                let spec = settings::current_spec_conn(&mut rtx)
                    .await
                    .unwrap_or_default();
                let rep_cfg = crate::repertoire::RepertoireConfig::from_settings_value(
                    spec.repertoire.as_ref(),
                )
                .unwrap_or_default();
                Some((pre_run.root_fen, mv, rep_cfg))
            } else {
                None
            };
            drop(rtx);
            match pre {
                Some((root_fen, mv, rep_cfg)) => Some(
                    crate::repertoire::soundness::assess_off_repertoire_move(
                        self.soundness_evaluator(),
                        &root_fen,
                        &mv,
                        &rep_cfg,
                        self.soundness_manifest(),
                    )
                    .await,
                ),
                None => None,
            }
        };

        let mut tx = self.pool.begin().await?;
        crate::billing::entitlements::lock_principal_quota_scope(&mut tx, principal).await?;
        let _ =
            crate::billing::entitlements::resolve_effective_tier_for_principal(&mut tx, principal)
                .await?;
        lock_active_principal(&mut tx, principal).await?;
        if let Some(accepted) = replay_acceptance(&mut tx, &request, &validated.canonical).await? {
            if let Some((view, root_fen)) =
                try_build_immediate_review_in_tx(&mut tx, run_id).await?
            {
                let boards = view.shown_boards(&root_fen);
                record_view_exposures(&mut tx, principal, &boards).await?;
                tx.commit().await?;
                return Ok(RouteSubmissionOutcome::Immediate {
                    accepted,
                    view: Box::new(view),
                });
            }
            tx.commit().await?;
            return Ok(RouteSubmissionOutcome::DeferredOrAsync(accepted));
        }

        crate::billing::entitlements::enforce_submission_quota_in_tx(
            &mut tx,
            principal,
            run_id,
            idempotency_key,
        )
        .await?;

        let run = load_immediate_run(&mut tx, run_id, principal).await?;
        let stored = store_inline_attempt_prepared(
            &mut tx,
            &run,
            submission_id,
            idempotency_key,
            expected_previous,
            &validated,
            &facts,
            &DefaultKeyGrader,
        )
        .await?;
        let resolution_outcome = resolve_single_attempt(&mut tx, &run, &stored).await?;
        let persisted_soundness = if let Some(ref soundness) = pending_soundness
            && stored.key_result.decision == OutcomeLevel::NotYet
            && run.exercise.truth_source_type == TruthSourceType::Repertoire
        {
            let assessment_str = match soundness.assessment {
                chess2gm_contracts::views::RecallSoundnessStatus::Sound => "SOUND",
                chess2gm_contracts::views::RecallSoundnessStatus::Unsound => "UNSOUND",
                chess2gm_contracts::views::RecallSoundnessStatus::NotAssessed => "NOT_ASSESSED",
            };
            sqlx::query(
                "INSERT INTO c2gm.recall_soundness(
                   run_id, principal_id, evaluated_move_uci, assessment, cp_loss, manifest_sha256
                 ) VALUES($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (run_id) DO NOTHING",
            )
            .bind(&run.run_id)
            .bind(principal)
            .bind(&soundness.evaluated_move_uci)
            .bind(assessment_str)
            .bind(soundness.cp_loss)
            .bind(&soundness.manifest_sha256)
            .execute(&mut *tx)
            .await?;
            Some(soundness.clone())
        } else {
            None
        };
        let accepted = AcceptedSubmission {
            submission_id: stored.submission_id,
            job_id: stored.job_id,
            attempt_index: stored.attempt_index,
            duplicate: false,
        };

        if run.review_policy == ReviewPolicy::Immediate && !run.block_open {
            let view = build_and_record_immediate_view(
                &mut tx,
                principal,
                &run,
                stored.key_result,
                resolution_outcome,
                persisted_soundness,
                None,
            )
            .await?;
            tx.commit().await?;
            return Ok(RouteSubmissionOutcome::Immediate {
                accepted,
                view: Box::new(view),
            });
        }

        tx.commit().await?;
        Ok(RouteSubmissionOutcome::DeferredOrAsync(accepted))
    }
}

pub(crate) async fn build_and_record_immediate_view(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    run: &ImmediateRun,
    key_result: crate::grading::key::KeyResult,
    resolution_outcome: ResolutionOutcome,
    recall_soundness: Option<RecallSoundness>,
    line: Option<LineReview>,
) -> Result<ImmediateReviewView, StorageError> {
    let view = ImmediateReviewView {
        run_id: run.run_id.clone(),
        mode: run.mode,
        decision: key_result.decision,
        justification: key_result.justification,
        accepted_moves: key_result.accepted_moves,
        correct_answer: key_result.correct_answer,
        key_reply: key_result.key_reply,
        explanation: key_result.explanation,
        resolution_outcome,
        recall_soundness,
        line,
    };
    view.validate().map_err(StorageError::Invalid)?;
    let boards = view.shown_boards(&run.root_fen);
    record_view_exposures(tx, principal, &boards).await?;
    Ok(view)
}

fn valid_square(square: &str) -> bool {
    matches!(square.as_bytes(), [b'a'..=b'h', b'1'..=b'8'])
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
