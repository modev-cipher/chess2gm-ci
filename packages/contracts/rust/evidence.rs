use crate::training::{TrainingSnapshot, id, nullable, uci};
#[cfg(feature = "codegen")]
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Number, Value};
use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};
#[cfg(feature = "codegen")]
use ts_rs::TS;

mod run;

const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
type Validation = Result<(), &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(transparent)]
pub struct SafeInt(#[cfg_attr(feature = "codegen", ts(type = "number"))] u64);

impl SafeInt {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl TryFrom<u64> for SafeInt {
    type Error = &'static str;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        (value <= MAX_SAFE_INTEGER)
            .then_some(Self(value))
            .ok_or("UNSAFE_INTEGER")
    }
}

impl<'de> Deserialize<'de> for SafeInt {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = read_signed_safe(deserializer)?;
        u64::try_from(value).map(Self).map_err(de::Error::custom)
    }
}

fn read_signed_safe<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    let number = Number::deserialize(deserializer)?;
    number
        .as_f64()
        .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER as f64)
        .map(|n| n as i64)
        .ok_or_else(|| de::Error::custom("UNSAFE_INTEGER"))
}

macro_rules! wire_enum {
    ($name:ident { $($(#[$attribute:meta])* $variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($(#[$attribute])* $variant),+ }
    };
}

wire_enum!(EvidenceMode {
    Guided,
    Standard,
    StrictOtb
});
wire_enum!(EvidenceDrill {
    Mixed,
    NextMove,
    FindTheWin,
    Question,
    ResourceHunt,
    CleanConversion,
    #[serde(rename = "CHECKPOINT_369")]
    Checkpoint369,
    TimedMixedBlock,
    AssistedEvalBar,
});
wire_enum!(PolicyCoverage { Full, TopK });
wire_enum!(ScorePerspective { White, RootSide });
wire_enum!(ScoreBound {
    Exact,
    Lower,
    Upper
});
wire_enum!(AuditPurpose {
    Initial,
    Recovery,
    Reprocess
});
wire_enum!(AuditStatus {
    Complete,
    Partial,
    Failed
});
wire_enum!(AssistanceTier {
    Pinpoint,
    GeometricHint,
    EvalBar,
    Solution
});
wire_enum!(ResolutionOutcome {
    InitialSuccess,
    InitialAssistedSuccess,
    UnassistedCorrection,
    AssistedCorrection,
    GivenUp,
    ClosedWithoutCorrection,
    ClosedNotAssessed,
    Abandoned,
});
wire_enum!(FaultCode {
    AuthoredDecisionNotMet,
    AuthoredRequiredSlotUnmet,
    RetainedImageFault,
    GhostVacatedSquareConflict,
    GhostOccupiedSquareConflict,
    PhantomPinFault,
    UnpinnedDefenderError,
    VacatedFlightSquareError,
    IllegalImaginedMove,
    PrematureQuiescenceStop,
    OddPlyOwnMoveTermination,
    OptimisticStoppingShort,
    PessimisticFearPruning,
    PostPromotionHorizonStop,
    CandidateOmissionBlunder,
    ImpulsiveObviousBlunder,
    EinstellungFixationTrap,
    HopeChessTrapAttempt,
    PassiveRetreatBias,
    CircularBranchThrashing,
    GhostChasingSelfSabotage,
    MissedOpponentIntermezzo,
    MoveOrderInversionFault,
    MissedRetroactiveRootInversion,
    MissedOpponentDefensiveResource,
    TabooSquareFilteringError,
    IrreversiblePawnImpulseFault,
    PrematureTensionRelease,
    WorstPieceNeglect,
    BadBishopBailoutOrSelfLock,
    ImpatientCashInCounterplayFault,
    CriticalMomentInitiativeDecay,
    InvertedBlurryHorizonHierarchy,
    CorrectCalculationFaultyLeafEval,
    EndgameTempoOrBahrMiscount,
    EndgameOppositionOrTriangulationFault,
    EndgamePrematureReserveTempoBurn,
    EndgameOcbBlockadeColorBlunder,
    EndgameStalemateOrUnderpromotionTrap,
    DecisionNotFull,
    JustificationNotFull,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "lowercase")]
pub enum WinningColor {
    W,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
pub enum EvidenceVersion {
    #[serde(rename = "2.0.0")]
    V2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyMove {
    pub r#move: String,
    pub probability: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanPolicyV2 {
    pub coverage: PolicyCoverage,
    pub moves: Vec<PolicyMove>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GradeV2 {
    pub rubric_id: String,
    pub rubric_version: String,
    pub max_base_points: f64,
    pub base_points: f64,
    pub bonus_points: f64,
    pub covered_branches: SafeInt,
    pub total_branches: SafeInt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ObjectiveScoreV2 {
    Cp {
        #[serde(deserialize_with = "read_signed_safe")]
        #[cfg_attr(feature = "codegen", ts(type = "number"))]
        cp: i64,
        perspective: ScorePerspective,
        bound: ScoreBound,
    },
    Mate {
        distance_moves: SafeInt,
        #[serde(deserialize_with = "nullable")]
        distance_plies: Option<SafeInt>,
        winning_color: WinningColor,
        bound: ScoreBound,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditFault {
    pub fault_id: String,
    pub code: FaultCode,
    pub node_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(deny_unknown_fields)]
pub struct AuditCoverage {
    pub required: Vec<String>,
    pub assessed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditV2 {
    pub schema_version: EvidenceVersion,
    pub audit_id: String,
    pub submission_id: String,
    pub mode: EvidenceMode,
    pub input_sha256: String,
    pub evaluator_manifest_sha256: String,
    pub audit_purpose: AuditPurpose,
    pub sequence: SafeInt,
    pub created_at_ms: SafeInt,
    #[serde(deserialize_with = "nullable")]
    pub supersedes_audit_id: Option<String>,
    pub status: AuditStatus,
    #[serde(deserialize_with = "nullable")]
    pub primary_fault: Option<String>,
    pub faults: Vec<AuditFault>,
    pub coverage: AuditCoverage,
    #[serde(deserialize_with = "nullable")]
    pub grade: Option<GradeV2>,
    #[serde(deserialize_with = "nullable")]
    pub objective_score: Option<ObjectiveScoreV2>,
    #[serde(deserialize_with = "nullable")]
    pub human_policy: Option<HumanPolicyV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssistanceV2 {
    pub event_id: String,
    pub run_id: String,
    #[serde(deserialize_with = "nullable")]
    pub submission_id: Option<String>,
    pub mode: EvidenceMode,
    pub tier: AssistanceTier,
    pub authorized_at_ms: SafeInt,
    #[serde(deserialize_with = "nullable")]
    pub acknowledged_at_ms: Option<SafeInt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeAttemptV2 {
    pub attempt_id: String,
    pub moves: Vec<String>,
    pub entered_at_ms: SafeInt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeVerificationV2 {
    pub verification_id: String,
    pub accepted_attempt_id: String,
    pub evaluator_manifest_sha256: String,
    pub completed_at_ms: SafeInt,
    pub remaining_fault_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeV2 {
    pub challenge_id: String,
    pub run_id: String,
    pub source_audit_id: String,
    pub fault_ids: Vec<String>,
    pub attempts: Vec<ChallengeAttemptV2>,
    pub verifications: Vec<ChallengeVerificationV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ResolutionVerificationV2 {
    Submission {
        submission_id: String,
        audit_id: String,
    },
    Challenges {
        challenge_ids: Vec<String>,
    },
    GiveUp {},
    ReviewPolicy {
        #[serde(deserialize_with = "nullable")]
        audit_id: Option<String>,
    },
    Expiry {},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolutionV2 {
    pub run_id: String,
    pub mode: EvidenceMode,
    #[serde(deserialize_with = "nullable")]
    pub initial_submission_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub initial_audit_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub final_submission_id: Option<String>,
    pub outcome: ResolutionOutcome,
    pub verification: ResolutionVerificationV2,
    pub resolved_at_ms: SafeInt,
    pub assistance_event_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubmissionV2 {
    pub schema_version: EvidenceVersion,
    pub submission_id: String,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub attempt_index: SafeInt,
    pub initial_submission_id: String,
    #[serde(deserialize_with = "nullable")]
    pub previous_submission_id: Option<String>,
    pub idempotency_key: String,
    pub snapshot_sha256: String,
    pub evaluator_manifest_sha256: String,
    pub submitted_at_ms: SafeInt,
    #[serde(deserialize_with = "read_tree")]
    pub tree: TrainingSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunEvidenceV2 {
    pub schema_version: EvidenceVersion,
    pub run_id: String,
    pub mode: EvidenceMode,
    pub drill: EvidenceDrill,
    pub position_id: String,
    pub submissions: Vec<SubmissionV2>,
    pub audits: Vec<AuditV2>,
    pub assistance: Vec<AssistanceV2>,
    pub challenges: Vec<ChallengeV2>,
    #[serde(deserialize_with = "nullable")]
    pub resolution: Option<ResolutionV2>,
}

fn read_tree<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TrainingSnapshot, D::Error> {
    fn normalize(value: &mut Value) {
        match value {
            Value::Number(number) if number.is_f64() => {
                if let Some(n) = number
                    .as_f64()
                    .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER as f64)
                {
                    *number = Number::from(n as i64);
                }
            }
            Value::Array(values) => values.iter_mut().for_each(normalize),
            Value::Object(values) => values.values_mut().for_each(normalize),
            _ => {}
        }
    }
    let mut value = Value::deserialize(deserializer)?;
    normalize(&mut value);
    serde_json::from_value(value).map_err(de::Error::custom)
}

impl EvidenceMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Guided => "GUIDED",
            Self::Standard => "STANDARD",
            Self::StrictOtb => "STRICT_OTB",
        }
    }
}

impl EvidenceDrill {
    fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "MIXED",
            Self::NextMove => "NEXT_MOVE",
            Self::FindTheWin => "FIND_THE_WIN",
            Self::Question => "QUESTION",
            Self::ResourceHunt => "RESOURCE_HUNT",
            Self::CleanConversion => "CLEAN_CONVERSION",
            Self::Checkpoint369 => "CHECKPOINT_369",
            Self::TimedMixedBlock => "TIMED_MIXED_BLOCK",
            Self::AssistedEvalBar => "ASSISTED_EVAL_BAR",
        }
    }
}

impl ResolutionOutcome {
    fn assisted(self) -> bool {
        matches!(
            self,
            Self::InitialAssistedSuccess | Self::AssistedCorrection
        )
    }

    fn initial(self) -> bool {
        matches!(self, Self::InitialSuccess | Self::InitialAssistedSuccess)
    }
}

pub(super) fn sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn unique<T: Eq + Hash>(values: impl IntoIterator<Item = T>) -> bool {
    let mut seen = HashSet::new();
    values.into_iter().all(|item| seen.insert(item))
}

pub(super) fn ids(values: &[String]) -> bool {
    values.len() <= 4096 && values.iter().all(|value| id(value)) && unique(values)
}

impl AuditCoverage {
    pub(super) fn validate(&self) -> Validation {
        if !ids(&self.required) || !ids(&self.assessed) {
            return Err("INVALID_AUDIT_COVERAGE");
        }
        Ok(())
    }

    pub(super) fn is_complete(&self) -> bool {
        let assessed: HashSet<_> = self.assessed.iter().collect();
        !self.required.is_empty()
            && self
                .required
                .iter()
                .all(|required| assessed.contains(required))
    }
}

impl HumanPolicyV2 {
    pub fn validate(&self) -> Validation {
        let sum = self
            .moves
            .iter()
            .map(|entry| entry.probability)
            .sum::<f64>();
        if self.moves.len() > 218
            || self
                .moves
                .iter()
                .any(|entry| !uci(&entry.r#move) || !(0.0..=1.0).contains(&entry.probability))
            || !unique(self.moves.iter().map(|entry| &entry.r#move))
            || sum > 1.0 + 1e-6
            || (self.coverage == PolicyCoverage::Full && (sum - 1.0).abs() > 1e-6)
        {
            return Err("INVALID_HUMAN_POLICY");
        }
        Ok(())
    }
}

impl GradeV2 {
    pub fn validate(&self) -> Validation {
        if !id(&self.rubric_id)
            || !id(&self.rubric_version)
            || !self.max_base_points.is_finite()
            || self.max_base_points <= 0.0
            || !self.base_points.is_finite()
            || self.base_points < 0.0
            || self.base_points > self.max_base_points
            || !self.bonus_points.is_finite()
            || self.bonus_points < 0.0
            || self.covered_branches > self.total_branches
        {
            return Err("INVALID_GRADE");
        }
        Ok(())
    }
}

impl ObjectiveScoreV2 {
    pub fn validate(&self) -> Validation {
        if matches!(self, Self::Cp { cp, .. } if cp.unsigned_abs() > MAX_SAFE_INTEGER) {
            return Err("INVALID_OBJECTIVE_SCORE");
        }
        Ok(())
    }
}

pub const MAX_AUDIT_FAULTS: usize = 4096;

impl AuditV2 {
    pub fn validate(&self) -> Validation {
        self.coverage.validate()?;
        if !id(&self.audit_id)
            || !id(&self.submission_id)
            || !sha(&self.input_sha256)
            || !sha(&self.evaluator_manifest_sha256)
            || self.sequence.get() == 0
            || self
                .supersedes_audit_id
                .as_deref()
                .is_some_and(|value| !id(value))
            || self.faults.len() > MAX_AUDIT_FAULTS
            || self
                .faults
                .iter()
                .any(|fault| !id(&fault.fault_id) || !id(&fault.node_id))
            || !unique(self.faults.iter().map(|fault| &fault.fault_id))
            || self
                .primary_fault
                .as_ref()
                .is_some_and(|primary| !self.faults.iter().any(|fault| &fault.fault_id == primary))
        {
            return Err("INVALID_AUDIT");
        }
        if let Some(grade) = &self.grade {
            grade.validate()?;
        }
        if let Some(score) = &self.objective_score {
            score.validate()?;
        }
        if let Some(policy) = &self.human_policy {
            policy.validate()?;
        }
        if self.status == AuditStatus::Complete {
            if !self.coverage.is_complete()
                || (!self.faults.is_empty() && self.primary_fault.is_none())
            {
                return Err("INCOMPLETE_AUDIT_COVERAGE");
            }
        } else if self.grade.is_some() || self.primary_fault.is_some() {
            return Err("INCOMPLETE_AUDIT_ASSESSMENT");
        }
        Ok(())
    }

    fn is_operational_baseline(&self) -> bool {
        self.status == AuditStatus::Complete && self.audit_purpose != AuditPurpose::Reprocess
    }
}

impl AssistanceV2 {
    pub fn validate(&self) -> Validation {
        if !id(&self.event_id)
            || !id(&self.run_id)
            || self
                .submission_id
                .as_deref()
                .is_some_and(|value| !id(value))
            || self
                .acknowledged_at_ms
                .is_some_and(|at| at < self.authorized_at_ms)
        {
            return Err("INVALID_ASSISTANCE");
        }
        Ok(())
    }
}

impl ChallengeV2 {
    pub fn validate(&self) -> Validation {
        if !id(&self.challenge_id)
            || !id(&self.run_id)
            || !id(&self.source_audit_id)
            || self.fault_ids.is_empty()
            || !ids(&self.fault_ids)
            || self.attempts.len() > 256
            || self.verifications.len() > 256
            || !unique(self.attempts.iter().map(|attempt| &attempt.attempt_id))
            || !unique(
                self.verifications
                    .iter()
                    .map(|verify| &verify.verification_id),
            )
            || !unique(
                self.verifications
                    .iter()
                    .map(|verify| &verify.accepted_attempt_id),
            )
        {
            return Err("INVALID_CHALLENGE");
        }
        if self.attempts.iter().any(|attempt| {
            !id(&attempt.attempt_id)
                || !(1..=256).contains(&attempt.moves.len())
                || attempt.moves.iter().any(|movement| !uci(movement))
        }) {
            return Err("INVALID_CHALLENGE_ATTEMPT");
        }
        let attempts: HashMap<_, _> = self
            .attempts
            .iter()
            .map(|attempt| (&attempt.attempt_id, attempt.entered_at_ms))
            .collect();
        if self.verifications.iter().any(|verify| {
            !id(&verify.verification_id)
                || !sha(&verify.evaluator_manifest_sha256)
                || !ids(&verify.remaining_fault_ids)
                || attempts
                    .get(&verify.accepted_attempt_id)
                    .is_none_or(|&entered| entered > verify.completed_at_ms)
        }) {
            return Err("INVALID_CHALLENGE_VERIFICATION");
        }
        Ok(())
    }

    fn repaired_at(&self, at: SafeInt) -> bool {
        self.verifications
            .iter()
            .any(|verify| verify.remaining_fault_ids.is_empty() && verify.completed_at_ms <= at)
    }
}

impl ResolutionV2 {
    pub fn validate(&self) -> Validation {
        let gave_up = self.outcome == ResolutionOutcome::GivenUp;
        let closed_by_policy = matches!(
            self.outcome,
            ResolutionOutcome::ClosedWithoutCorrection | ResolutionOutcome::ClosedNotAssessed
        );
        let abandoned = self.outcome == ResolutionOutcome::Abandoned;
        if !id(&self.run_id)
            || !ids(&self.assistance_event_ids)
            || [
                &self.initial_submission_id,
                &self.initial_audit_id,
                &self.final_submission_id,
            ]
            .into_iter()
            .any(|entry| entry.as_deref().is_some_and(|value| !id(value)))
            || (self.initial_submission_id.is_none()
                && (self.final_submission_id.is_some()
                    || self.initial_audit_id.is_some()
                    || !gave_up))
            || (self.initial_submission_id.is_some() && self.final_submission_id.is_none())
            || (!gave_up
                && !abandoned
                && self.outcome != ResolutionOutcome::ClosedNotAssessed
                && self.initial_audit_id.is_none())
            || (closed_by_policy
                && (self.final_submission_id != self.initial_submission_id
                    || !self.assistance_event_ids.is_empty()))
            || (!gave_up
                && !abandoned
                && !closed_by_policy
                && self.outcome.assisted() == self.assistance_event_ids.is_empty())
            || (self.outcome == ResolutionOutcome::UnassistedCorrection
                && self.final_submission_id == self.initial_submission_id)
        {
            return Err("INVALID_RESOLUTION");
        }
        match (&self.outcome, &self.verification) {
            (
                ResolutionOutcome::InitialSuccess
                | ResolutionOutcome::InitialAssistedSuccess
                | ResolutionOutcome::UnassistedCorrection
                | ResolutionOutcome::AssistedCorrection,
                ResolutionVerificationV2::Submission {
                    submission_id,
                    audit_id,
                },
            ) => {
                if !id(audit_id) || Some(submission_id) != self.final_submission_id.as_ref() {
                    return Err("INVALID_SUBMISSION_VERIFICATION");
                }
                Ok(())
            }
            (
                ResolutionOutcome::InitialAssistedSuccess | ResolutionOutcome::AssistedCorrection,
                ResolutionVerificationV2::Challenges { challenge_ids },
            ) if ids(challenge_ids) && !challenge_ids.is_empty() => Ok(()),
            (_, ResolutionVerificationV2::Challenges { .. }) => Err("INVALID_CHALLENGE_RESOLUTION"),
            (ResolutionOutcome::GivenUp, ResolutionVerificationV2::GiveUp {}) => Ok(()),
            (
                ResolutionOutcome::ClosedWithoutCorrection,
                ResolutionVerificationV2::ReviewPolicy {
                    audit_id: Some(audit_id),
                },
            ) if id(audit_id) => Ok(()),
            (
                ResolutionOutcome::ClosedNotAssessed,
                ResolutionVerificationV2::ReviewPolicy { audit_id: None },
            ) if self.initial_audit_id.is_none() => Ok(()),
            (ResolutionOutcome::Abandoned, ResolutionVerificationV2::Expiry {}) => Ok(()),
            _ => Err("INVALID_RESOLUTION"),
        }
    }
}

impl SubmissionV2 {
    pub fn validate(&self) -> Validation {
        self.tree.validate()?;
        if ![
            &self.submission_id,
            &self.run_id,
            &self.initial_submission_id,
            &self.idempotency_key,
        ]
        .into_iter()
        .all(|value| id(value))
            || self
                .previous_submission_id
                .as_deref()
                .is_some_and(|previous| !id(previous))
            || !sha(&self.snapshot_sha256)
            || !sha(&self.evaluator_manifest_sha256)
            || !(1..=1024).contains(&self.attempt_index.get())
            || self.tree.lifecycle != "SUBMITTED"
            || self.tree.run_id != self.run_id
            || self.tree.mode != self.mode.as_str()
            || ((self.attempt_index.get() == 1)
                != (self.initial_submission_id == self.submission_id))
            || ((self.attempt_index.get() == 1) != self.previous_submission_id.is_none())
        {
            return Err("INVALID_SUBMISSION");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;

    #[derive(Deserialize)]
    struct Case {
        schema: String,
        id: String,
        valid: bool,
        payload: Value,
    }

    fn verdict<T: DeserializeOwned>(
        payload: Value,
        validate: fn(&T) -> Validation,
    ) -> Result<(), String> {
        let evidence = serde_json::from_value(payload).map_err(|err| err.to_string())?;
        validate(&evidence).map_err(str::to_owned)
    }

    #[test]
    fn shared_evidence_corpus_matches_the_executable_specification() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../fixtures/evidence-v2.json")).unwrap();
        for case in cases {
            let result = match case.schema.as_str() {
                "GradeV2" => verdict(case.payload, GradeV2::validate),
                "ObjectiveScoreV2" => verdict(case.payload, ObjectiveScoreV2::validate),
                "HumanPolicyV2" => verdict(case.payload, HumanPolicyV2::validate),
                "AuditV2" => verdict(case.payload, AuditV2::validate),
                "AssistanceV2" => verdict(case.payload, AssistanceV2::validate),
                "ChallengeV2" => verdict(case.payload, ChallengeV2::validate),
                "ResolutionV2" => verdict(case.payload, ResolutionV2::validate),
                "RunEvidenceV2" => verdict(case.payload, RunEvidenceV2::validate),
                schema => panic!("Unexpected evidence schema {schema}"),
            };
            assert_eq!(
                result.is_ok(),
                case.valid,
                "{} {}: {result:?}",
                case.schema,
                case.id
            );
        }
    }
}
