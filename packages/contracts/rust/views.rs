use std::collections::HashSet;

use serde::{Deserialize, Serialize};
#[cfg(feature = "codegen")]
use {schemars::JsonSchema, ts_rs::TS};

use crate::{
    PositionHistory,
    evidence::{
        AuditPurpose, AuditStatus, AuditV2, ChallengeV2, EvidenceMode, EvidenceVersion,
        ResolutionOutcome, ResolutionV2, ResolutionVerificationV2, SafeInt, unique,
    },
    exercise::{AnswerKind, ExerciseDrill, ExerciseInteraction, ExercisePrompt, ReviewPolicy},
    outcome::OutcomeLevel,
    training::{SnapshotAnswer, fen, id, nullable, uci},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunPurpose {
    Practice,
    LessonAttempt,
    Review,
    MasteryCheck,
    Benchmark,
    Calibration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunContext {
    pub purpose: RunPurpose,
    pub effective_review_policy: ReviewPolicy,
    pub counts_toward_mastery: bool,
}

impl RunContext {
    pub fn for_exercise(
        purpose: RunPurpose,
        default_policy: ReviewPolicy,
        validated: bool,
    ) -> Self {
        Self {
            purpose,
            effective_review_policy: match purpose {
                RunPurpose::Benchmark => ReviewPolicy::Deferred,
                RunPurpose::LessonAttempt => ReviewPolicy::Immediate,
                _ => default_policy,
            },
            counts_toward_mastery: validated
                && !matches!(purpose, RunPurpose::LessonAttempt | RunPurpose::Calibration),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunStartPosition {
    pub position_id: String,
    pub root_fen: String,
    pub history: PositionHistory,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunStartExercise {
    pub interaction: ExerciseInteraction,
    pub answer_kind: AnswerKind,
    #[serde(deserialize_with = "nullable")]
    pub prompt: Option<ExercisePrompt>,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunStartView {
    pub run_id: String,
    pub mode: EvidenceMode,
    pub drill: ExerciseDrill,
    pub position: RunStartPosition,
    pub run_context: RunContext,
    #[serde(deserialize_with = "nullable")]
    pub exercise: Option<RunStartExercise>,
}

const MAX_MOVE_SEQUENCE: usize = 256;
const MAX_LINE_BRANCHES: usize = 256;

fn valid_square(square: &str) -> bool {
    let bytes = square.as_bytes();
    bytes.len() == 2 && (b'a'..=b'h').contains(&bytes[0]) && (b'1'..=b'8').contains(&bytes[1])
}

fn valid_move_line(moves: &[String]) -> bool {
    !moves.is_empty() && moves.len() <= MAX_MOVE_SEQUENCE && moves.iter().all(|mv| uci(mv))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownBoards {
    pub root_fen: String,
    pub lines: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OperationalAction {
    Submit,
    Retry,
    Leave,
    GiveUp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperationalView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    #[serde(deserialize_with = "nullable")]
    pub latest_submission_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub attempt_index: Option<SafeInt>,
    #[serde(deserialize_with = "nullable")]
    pub job_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub retry_after_ms: Option<SafeInt>,
    pub actions: Vec<OperationalAction>,
}

impl OperationalView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        Vec::new()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || self.latest_submission_id.as_deref().is_some_and(|v| !id(v))
            || self.job_id.as_deref().is_some_and(|v| !id(v))
            || self.latest_submission_id.is_none() && self.attempt_index.is_some()
            || self
                .attempt_index
                .is_some_and(|n| !(1..=1024).contains(&n.get()))
            || self.actions.is_empty()
            || self.actions.len() > 4
            || !unique(self.actions.iter().copied())
        {
            return Err("INVALID_OPERATIONAL_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BlindCheckPrompt {
    ReviewYourAnalysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BlindCheckAction {
    Confirm,
    Revise,
    Leave,
    GiveUp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlindCheckView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub submission_id: String,
    pub attempt_index: SafeInt,
    pub prompt: BlindCheckPrompt,
    pub actions: Vec<BlindCheckAction>,
}

impl BlindCheckView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        Vec::new()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || !id(&self.submission_id)
            || self.attempt_index.get() != 1
            || self.actions.is_empty()
            || self.actions.len() > 4
            || !unique(self.actions.iter().copied())
        {
            return Err("INVALID_BLIND_CHECK_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SelfCheckPrompt {
    RecheckYourAnalysis,
    TryAgainOrRequestHelp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SelfCheckAction {
    Edit,
    Retry,
    RequestHelp,
    Leave,
    GiveUp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelfCheckView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub attempt_index: SafeInt,
    pub submission_id: String,
    pub audit_id: String,
    pub prompt: SelfCheckPrompt,
    pub actions: Vec<SelfCheckAction>,
}

impl SelfCheckView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        Vec::new()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || !id(&self.submission_id)
            || !id(&self.audit_id)
            || !(1..=1024).contains(&self.attempt_index.get())
            || self.actions.is_empty()
            || self.actions.len() > 5
            || !unique(self.actions.iter().copied())
        {
            return Err("INVALID_SELF_CHECK_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PinpointTier {
    Pinpoint,
    GeometricHint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PinpointView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub breakdown_node_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "codegen", ts(optional, type = "string | undefined"))]
    pub breakdown_fault_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "codegen", ts(optional, type = "Array<string> | undefined"))]
    pub breakdown_fault_ids: Vec<String>,
    pub fault_ids: Vec<String>,
    pub current_fen: String,
    pub question: String,
    pub highlight_squares: Vec<String>,
    pub submission_id: String,
    pub audit_id: String,
    pub assistance_event_id: String,
    pub assistance_tier: PinpointTier,
}

impl PinpointView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        vec![ShownBoards {
            root_fen: self.current_fen.clone(),
            lines: Vec::new(),
        }]
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || !id(&self.breakdown_node_id)
            || !self.breakdown_fault_id.as_deref().is_none_or(id)
            || self.breakdown_fault_ids.len() > 64
            || !self.breakdown_fault_ids.iter().all(|f| id(f))
            || !unique(self.breakdown_fault_ids.iter())
            || self.fault_ids.len() > 64
            || !self.fault_ids.iter().all(|f| id(f))
            || !unique(self.fault_ids.iter())
            || !id(&self.submission_id)
            || !id(&self.audit_id)
            || !id(&self.assistance_event_id)
            || !fen(&self.current_fen)
            || self.question.is_empty()
            || self.question.encode_utf16().count() > 280
            || self.highlight_squares.len() > 2
            || !self.highlight_squares.iter().all(|s| valid_square(s))
            || !unique(self.highlight_squares.iter())
            || (self.assistance_tier == PinpointTier::Pinpoint
                && !self.highlight_squares.is_empty())
        {
            return Err("INVALID_PINPOINT_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SparringAction {
    Move,
    RequestHint,
    Leave,
    GiveUp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SparringView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub challenge_id: String,
    pub submission_id: String,
    pub audit_id: String,
    pub assistance_event_id: String,
    pub current_fen: String,
    pub question: String,
    pub actions: Vec<SparringAction>,
}

impl SparringView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        vec![ShownBoards {
            root_fen: self.current_fen.clone(),
            lines: Vec::new(),
        }]
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || !id(&self.challenge_id)
            || !id(&self.submission_id)
            || !id(&self.audit_id)
            || !id(&self.assistance_event_id)
            || !fen(&self.current_fen)
            || self.question.is_empty()
            || self.question.encode_utf16().count() > 280
            || self.actions.is_empty()
            || self.actions.len() > 4
            || !unique(self.actions.iter().copied())
        {
            return Err("INVALID_SPARRING_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptAlternative {
    pub moves: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub credit_points: Option<f64>,
    #[serde(deserialize_with = "nullable")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptSlotBreakdown {
    pub slot_id: String,
    pub node_id: String,
    pub required: bool,
    pub status: String,
    #[serde(deserialize_with = "nullable")]
    pub points: Option<f64>,
    #[serde(deserialize_with = "nullable")]
    pub limitation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptSourceGame {
    pub source_game_id: String,
    pub ply: SafeInt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecallSoundnessStatus {
    Sound,
    Unsound,
    NotAssessed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecallSoundness {
    pub evaluated_move_uci: String,
    pub assessment: RecallSoundnessStatus,
    #[serde(deserialize_with = "nullable")]
    pub cp_loss: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "codegen", ts(optional, type = "string | undefined"))]
    pub manifest_sha256: Option<String>,
}

impl RecallSoundness {
    pub fn validate(&self) -> Result<(), &'static str> {
        let valid_move = crate::training::uci(&self.evaluated_move_uci);
        let valid_cp = self.cp_loss.is_none_or(|c| c >= 0);
        let valid_sha = self.manifest_sha256.as_deref().is_none_or(|s| {
            s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if !valid_move || !valid_cp || !valid_sha {
            return Err("INVALID_RECALL_SOUNDNESS");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptView {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub root_fen: String,
    pub resolution: ResolutionV2,
    #[serde(deserialize_with = "nullable")]
    pub initial_audit: Option<AuditV2>,
    #[serde(deserialize_with = "nullable")]
    pub final_audit: Option<AuditV2>,
    pub challenges: Vec<ChallengeV2>,
    pub player_lines: Vec<Vec<String>>,
    #[serde(deserialize_with = "nullable")]
    pub best_line: Option<Vec<String>>,
    pub alternatives: Vec<ReceiptAlternative>,
    #[serde(deserialize_with = "nullable")]
    pub grade_breakdown: Option<Vec<ReceiptSlotBreakdown>>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "codegen",
        ts(optional, type = "ReceiptSourceGame | undefined")
    )]
    pub source_game: Option<ReceiptSourceGame>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "codegen",
        ts(optional, type = "RecallSoundness | undefined")
    )]
    pub recall_soundness: Option<RecallSoundness>,
}

impl ReceiptView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        let mut lines = self.player_lines.clone();
        if let Some(best) = &self.best_line {
            lines.push(best.clone());
        }
        for alternative in &self.alternatives {
            lines.push(alternative.moves.clone());
        }
        vec![ShownBoards {
            root_fen: self.root_fen.clone(),
            lines,
        }]
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || !fen(&self.root_fen)
            || self.challenges.len() > 1024
            || self.player_lines.len() > MAX_LINE_BRANCHES
            || !self.player_lines.iter().all(|line| valid_move_line(line))
            || self
                .best_line
                .as_ref()
                .is_some_and(|line| !valid_move_line(line))
            || self.alternatives.len() > MAX_LINE_BRANCHES
            || self.alternatives.iter().any(|alt| {
                !valid_move_line(&alt.moves)
                    || alt
                        .credit_points
                        .is_some_and(|points| !points.is_finite() || points < 0.0)
                    || alt
                        .label
                        .as_deref()
                        .is_some_and(|label| label.is_empty() || label.encode_utf16().count() > 280)
            })
            || self.grade_breakdown.as_ref().is_some_and(|slots| {
                slots.len() > 1024
                    || slots.iter().any(|slot| {
                        !id(&slot.slot_id)
                            || !id(&slot.node_id)
                            || !id(&slot.status)
                            || slot
                                .points
                                .is_some_and(|points| !points.is_finite() || points < 0.0)
                            || slot.limitation.as_deref().is_some_and(|value| {
                                value.is_empty() || value.encode_utf16().count() > 128
                            })
                    })
            })
            || self.summary.encode_utf16().count() > 4000
            || self
                .source_game
                .as_ref()
                .is_some_and(|sg| !id(&sg.source_game_id))
        {
            return Err("INVALID_RECEIPT_VIEW");
        }
        self.resolution.validate()?;
        if self.resolution.run_id != self.run_id || self.resolution.mode != self.mode {
            return Err("INVALID_RECEIPT_VIEW");
        }
        for audit in self.initial_audit.iter().chain(self.final_audit.iter()) {
            audit.validate()?;
            if audit.status != AuditStatus::Complete
                || audit.audit_purpose == AuditPurpose::Reprocess
                || audit.created_at_ms > self.resolution.resolved_at_ms
            {
                return Err("INVALID_RECEIPT_VIEW");
            }
        }
        if self.initial_audit.as_ref().map(|a| &a.audit_id)
            != self.resolution.initial_audit_id.as_ref()
            || self.initial_audit.as_ref().is_some_and(|a| {
                Some(&a.submission_id) != self.resolution.initial_submission_id.as_ref()
                    || a.mode != self.mode
            })
            || self.final_audit.as_ref().is_some_and(|a| {
                Some(&a.submission_id) != self.resolution.final_submission_id.as_ref()
                    || a.mode != self.mode
            })
            || self
                .initial_audit
                .as_ref()
                .zip(self.final_audit.as_ref())
                .is_some_and(|(initial, final_audit)| {
                    initial.evaluator_manifest_sha256 != final_audit.evaluator_manifest_sha256
                })
        {
            return Err("INVALID_RECEIPT_VIEW");
        }
        if matches!(
            self.resolution.outcome,
            ResolutionOutcome::InitialSuccess | ResolutionOutcome::InitialAssistedSuccess
        ) && self
            .initial_audit
            .as_ref()
            .is_none_or(|a| !a.faults.is_empty())
        {
            return Err("INVALID_RECEIPT_VIEW");
        }
        if matches!(
            self.resolution.outcome,
            ResolutionOutcome::UnassistedCorrection | ResolutionOutcome::AssistedCorrection
        ) && self
            .initial_audit
            .as_ref()
            .is_none_or(|a| a.faults.is_empty())
        {
            return Err("INVALID_RECEIPT_VIEW");
        }
        match &self.resolution.verification {
            ResolutionVerificationV2::Submission { audit_id, .. } => {
                if self
                    .final_audit
                    .as_ref()
                    .is_none_or(|a| &a.audit_id != audit_id || !a.faults.is_empty())
                    || !self.challenges.is_empty()
                {
                    return Err("INVALID_RECEIPT_VIEW");
                }
            }
            ResolutionVerificationV2::Challenges { challenge_ids } => {
                let Some(final_audit) = &self.final_audit else {
                    return Err("INVALID_RECEIPT_VIEW");
                };
                let seen: HashSet<_> = self.challenges.iter().map(|c| &c.challenge_id).collect();
                let expected: HashSet<_> = challenge_ids.iter().collect();
                if final_audit.faults.is_empty()
                    || seen.len() != self.challenges.len()
                    || seen != expected
                {
                    return Err("INVALID_RECEIPT_VIEW");
                }
                let audit_faults: HashSet<_> =
                    final_audit.faults.iter().map(|f| &f.fault_id).collect();
                let mut covered_faults = HashSet::new();
                for ch in &self.challenges {
                    ch.validate()?;
                    let challenge_faults: HashSet<_> = ch.fault_ids.iter().collect();
                    if ch.run_id != self.run_id
                        || ch.source_audit_id != final_audit.audit_id
                        || ch
                            .attempts
                            .iter()
                            .any(|attempt| attempt.entered_at_ms > self.resolution.resolved_at_ms)
                        || !ch.fault_ids.iter().all(|id| audit_faults.contains(id))
                        || ch.verifications.iter().any(|v| {
                            v.evaluator_manifest_sha256 != final_audit.evaluator_manifest_sha256
                                || v.completed_at_ms > self.resolution.resolved_at_ms
                                || !v
                                    .remaining_fault_ids
                                    .iter()
                                    .all(|id| challenge_faults.contains(id))
                        })
                        || !ch
                            .verifications
                            .iter()
                            .any(|v| v.remaining_fault_ids.is_empty())
                    {
                        return Err("INVALID_RECEIPT_VIEW");
                    }
                    covered_faults.extend(ch.fault_ids.iter());
                }
                if !audit_faults.iter().all(|id| covered_faults.contains(*id)) {
                    return Err("INVALID_RECEIPT_VIEW");
                }
            }
            ResolutionVerificationV2::GiveUp {}
            | ResolutionVerificationV2::ReviewPolicy { .. }
            | ResolutionVerificationV2::Expiry {} => {
                if !self.challenges.is_empty() {
                    return Err("INVALID_RECEIPT_VIEW");
                }
            }
        }
        if let Some(ref soundness) = self.recall_soundness {
            soundness.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LineMoveVerdict {
    Right,
    Tempting,
    Wrong,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineSolutionStep {
    pub accepted: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinePlayedMove {
    pub sequence: u8,
    pub step: u8,
    pub uci: String,
    pub verdict: LineMoveVerdict,
    #[serde(deserialize_with = "nullable")]
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineReview {
    pub solution: Vec<LineSolutionStep>,
    pub played: Vec<LinePlayedMove>,
}

impl LineReview {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.solution.len() > 8 || self.played.len() > 9 {
            return Err("INVALID_LINE_REVIEW");
        }
        for (idx, step) in self.solution.iter().enumerate() {
            let is_last = idx + 1 == self.solution.len();
            let valid_arity = if is_last {
                (1..=4).contains(&step.accepted.len()) && step.reply.is_none()
            } else {
                step.accepted.len() == 1 && step.reply.is_some()
            };
            if !valid_arity
                || !step.accepted.iter().all(|mv| uci(mv))
                || !unique(step.accepted.iter().map(String::as_str))
                || step.reply.as_deref().is_some_and(|mv| !uci(mv))
            {
                return Err("INVALID_LINE_REVIEW");
            }
        }
        for mv in &self.played {
            if !(1..=9).contains(&mv.sequence)
                || !(1..=8).contains(&mv.step)
                || !uci(&mv.uci)
                || mv.reply.as_deref().is_some_and(|r| !uci(r))
                || (mv.reply.is_some() && mv.verdict != LineMoveVerdict::Right)
            {
                return Err("INVALID_LINE_REVIEW");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImmediateReviewView {
    pub run_id: String,
    pub mode: EvidenceMode,
    pub decision: OutcomeLevel,
    #[serde(deserialize_with = "nullable")]
    pub justification: Option<OutcomeLevel>,
    pub accepted_moves: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub correct_answer: Option<SnapshotAnswer>,
    #[serde(deserialize_with = "nullable")]
    pub key_reply: Option<String>,
    pub explanation: String,
    pub resolution_outcome: ResolutionOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "codegen",
        ts(optional, type = "RecallSoundness | undefined")
    )]
    pub recall_soundness: Option<RecallSoundness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "codegen", ts(optional, type = "LineReview | undefined"))]
    pub line: Option<LineReview>,
}

impl ImmediateReviewView {
    pub fn shown_boards(&self, root_fen: &str) -> Vec<ShownBoards> {
        let mut lines: Vec<Vec<String>> = self
            .accepted_moves
            .iter()
            .map(|mv| match &self.key_reply {
                Some(reply) => vec![mv.clone(), reply.clone()],
                None => vec![mv.clone()],
            })
            .collect();
        if let Some(line) = &self.line
            && !line.solution.is_empty()
        {
            let mut prefix = Vec::new();
            for (idx, step) in line.solution.iter().enumerate() {
                if idx + 1 == line.solution.len() {
                    for mv in &step.accepted {
                        let mut full = prefix.clone();
                        full.push(mv.clone());
                        if !lines.contains(&full) {
                            lines.push(full);
                        }
                    }
                } else if let (Some(mv), Some(reply)) = (step.accepted.first(), &step.reply) {
                    prefix.push(mv.clone());
                    prefix.push(reply.clone());
                } else {
                    break;
                }
            }
        }
        if lines.is_empty() {
            return Vec::new();
        }
        vec![ShownBoards {
            root_fen: root_fen.to_owned(),
            lines,
        }]
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !id(&self.run_id)
            || self.accepted_moves.len() > MAX_LINE_BRANCHES
            || !self.accepted_moves.iter().all(|mv| uci(mv))
            || !unique(self.accepted_moves.iter().map(String::as_str))
            || self
                .correct_answer
                .as_ref()
                .is_some_and(|answer| !answer.valid())
            || self.key_reply.as_deref().is_some_and(|mv| !uci(mv))
            || self.explanation.encode_utf16().count() > 4000
            || self
                .recall_soundness
                .as_ref()
                .is_some_and(|soundness| soundness.validate().is_err())
            || self
                .line
                .as_ref()
                .is_some_and(|line| line.validate().is_err())
        {
            return Err("INVALID_IMMEDIATE_REVIEW_VIEW");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunMoveEntry {
    pub sequence: u8,
    pub uci: String,
    pub verdict: LineMoveVerdict,
    #[serde(deserialize_with = "nullable")]
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunMoveProgressView {
    pub run_id: String,
    pub next_sequence: u8,
    pub current_fen: String,
    pub moves: Vec<RunMoveEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(
    tag = "stage",
    rename_all = "SCREAMING_SNAKE_CASE",
    deny_unknown_fields
)]
pub enum RunMoveView {
    Continue(RunMoveProgressView),
    TryAgain(RunMoveProgressView),
    Done { review: ImmediateReviewView },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(
    tag = "stage",
    rename_all = "SCREAMING_SNAKE_CASE",
    deny_unknown_fields
)]
pub enum LearnerReviewView {
    Analyzing(OperationalView),
    Auditing(OperationalView),
    RecoverableError(OperationalView),
    BlindCheck(BlindCheckView),
    SelfCheck(SelfCheckView),
    Pinpoint(PinpointView),
    Sparring(SparringView),
    Receipt(Box<ReceiptView>),
    ImmediateReview(ImmediateReviewView),
}

impl LearnerReviewView {
    pub fn shown_boards(&self) -> Vec<ShownBoards> {
        self.shown_boards_with_root(None)
    }

    pub fn shown_boards_with_root(&self, root_fen: Option<&str>) -> Vec<ShownBoards> {
        match self {
            Self::Analyzing(view) | Self::Auditing(view) | Self::RecoverableError(view) => {
                view.shown_boards()
            }
            Self::BlindCheck(view) => view.shown_boards(),
            Self::SelfCheck(view) => view.shown_boards(),
            Self::Pinpoint(view) => view.shown_boards(),
            Self::Sparring(view) => view.shown_boards(),
            Self::Receipt(view) => view.shown_boards(),
            Self::ImmediateReview(view) => {
                root_fen.map_or_else(Vec::new, |fen| view.shown_boards(fen))
            }
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Analyzing(view) | Self::Auditing(view) | Self::RecoverableError(view) => {
                view.validate()
            }
            Self::BlindCheck(view) => view.validate(),
            Self::SelfCheck(view) => view.validate(),
            Self::Pinpoint(view) => view.validate(),
            Self::Sparring(view) => view.validate(),
            Self::Receipt(view) => view.validate(),
            Self::ImmediateReview(view) => view.validate(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ViewCase {
        id: String,
        valid: bool,
        expected_board_count: usize,
        expected_line_count: usize,
        payload: serde_json::Value,
    }

    #[test]
    fn learner_review_views_match_parity_corpus() {
        let cases: Vec<ViewCase> =
            serde_json::from_str(include_str!("../fixtures/learner-views-v2.json")).unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let parsed = serde_json::from_value::<LearnerReviewView>(case.payload)
                .map_err(|_| "DESERIALIZE")
                .and_then(|view| {
                    view.validate()?;
                    Ok(view)
                });
            if case.valid {
                let view = parsed.unwrap_or_else(|e| panic!("expected valid {}: {e}", case.id));
                let boards = view.shown_boards();
                assert_eq!(boards.len(), case.expected_board_count, "{}", case.id);
                let line_count: usize = boards.iter().map(|b| b.lines.len()).sum();
                assert_eq!(line_count, case.expected_line_count, "{}", case.id);
            } else {
                assert!(parsed.is_err(), "expected invalid {}", case.id);
            }
        }
    }
}
