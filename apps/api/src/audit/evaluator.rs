use std::{future::Future, sync::Arc};

use chess2gm_contracts::{
    DrawState,
    evidence::{AuditCoverage, AuditFault, GradeV2},
    training::TrainingSnapshot,
    worker::{
        AssessmentKind, AssessmentWorkResultV2, HumanPolicyRequestV2, WorkerRequestV2,
        WorkerResultV2, WorkerRuleEvidence, WorkerStatus,
    },
};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::planner::{HumanPolicyContext, RequiredReply, WorkKind};

#[derive(Debug)]
pub struct EvaluationFailure;

pub struct WorkAssignment {
    pub kind: WorkKind,
    pub descriptor: Value,
    identity: Value,
}

impl WorkAssignment {
    pub fn new(kind: WorkKind, descriptor: Value, identity: Value) -> Self {
        Self {
            kind,
            descriptor,
            identity,
        }
    }

    pub fn objective_request(&self) -> Result<WorkerRequestV2, EvaluationFailure> {
        if self.assessment_kind().is_some() {
            return Err(EvaluationFailure);
        }
        let request: WorkerRequestV2 = serde_json::from_value(self.correlate(json!({
            "history": self.descriptor["history"],
            "rootFen": self.descriptor["rootFen"],
            "movesFromRoot": self.descriptor["movesFromRoot"],
            "fen": self.descriptor["fen"],
            "budget": self.descriptor["budget"],
        })))
        .map_err(|_| EvaluationFailure)?;
        request.validate().map_err(|_| EvaluationFailure)?;
        Ok(request)
    }

    pub fn human_policy_request(&self) -> Result<HumanPolicyRequestV2, EvaluationFailure> {
        if self.kind != WorkKind::HumanPolicy {
            return Err(EvaluationFailure);
        }
        let inference = &self.descriptor["inference"];
        let request: HumanPolicyRequestV2 = serde_json::from_value(self.correlate(json!({
            "fen": self.descriptor["fen"],
            "rootFen": self.descriptor["rootFen"],
            "movesFromRoot": self.descriptor["movesFromRoot"],
            "rulesHistory": self.descriptor["history"],
            "orderedModelFens": inference["orderedModelFens"],
            "availablePriorPlies": inference["availablePriorPlies"],
            "ratings": inference["ratings"],
            "modelSha256": inference["modelSha256"],
            "preprocessingVersion": inference["preprocessingVersion"],
            "outputKind": inference["outputKind"],
        })))
        .map_err(|_| EvaluationFailure)?;
        request.validate().map_err(|_| EvaluationFailure)?;
        Ok(request)
    }

    pub fn correlate(&self, mut payload: Value) -> Value {
        self.identity
            .as_object()
            .unwrap()
            .iter()
            .for_each(|(key, value)| {
                payload[key] = value.clone();
            });
        payload
    }

    fn assessment_kind(&self) -> Option<AssessmentKind> {
        match self.kind {
            WorkKind::CoveragePlan => Some(AssessmentKind::CoveragePlan),
            WorkKind::Rubric => Some(AssessmentKind::Rubric),
            WorkKind::HumanPolicy => Some(AssessmentKind::HumanPolicy),
            WorkKind::EnteredNode | WorkKind::RequiredReply => None,
        }
    }

    pub(super) fn checked_payload(&self, outcome: UnitResult) -> Result<Value, EvaluationFailure> {
        let payload = match outcome {
            UnitResult::Objective(result) => return self.objective_payload(result, None),
            UnitResult::ObjectiveWithDraw { result, draw } => {
                return self.objective_payload(result, Some(draw));
            }
            UnitResult::Failed(code) => return Ok(self.failure(code)),
            UnitResult::Assessment(result) if self.assessment_kind() == Some(result.work_kind) => {
                result.validate().map_err(|_| EvaluationFailure)?;
                serde_json::to_value(result)
            }
            _ => return Err(EvaluationFailure),
        }
        .map_err(|_| EvaluationFailure)?;

        if payload["status"] == "FAILED"
            || !self
                .identity
                .as_object()
                .unwrap()
                .iter()
                .all(|(key, value)| payload[key] == *value)
        {
            return Err(EvaluationFailure);
        }
        Ok(payload)
    }

    fn objective_payload(
        &self,
        result: WorkerResultV2,
        draw: Option<DrawState>,
    ) -> Result<Value, EvaluationFailure> {
        let request = self.objective_request()?;
        if !chess2gm_contracts::worker::accept_worker_result(&request, &result)
            || matches!(
                result.status,
                WorkerStatus::Cancelled | WorkerStatus::Failed
            )
        {
            return Err(EvaluationFailure);
        }
        let mut payload = serde_json::to_value(result).map_err(|_| EvaluationFailure)?;
        if let Some(draw) = draw {
            payload["drawState"] = serde_json::to_value(draw).map_err(|_| EvaluationFailure)?;
        }
        Ok(payload)
    }

    pub(super) fn failure(&self, reason: &'static str) -> Value {
        let common = json!({"status":"FAILED","error":reason});
        let mut payload = self.correlate(common);
        if let Some(kind) = self.assessment_kind() {
            payload["workKind"] = json!(kind);
            payload["assessment"] = Value::Null;
        } else {
            payload["achieved"] = json!({"nodes":0,"depth":0,"elapsedMs":0});
            payload["terminal"] = Value::Null;
            payload["score"] = Value::Null;
        }
        payload
    }
}

pub enum UnitResult {
    Objective(WorkerResultV2),
    ObjectiveWithDraw {
        result: WorkerResultV2,
        draw: DrawState,
    },
    WaitingForBudget,
    Failed(&'static str),
    Assessment(AssessmentWorkResultV2),
}

pub trait Evaluator: Send + Sync {
    fn evaluate(
        &self,
        unit: &WorkAssignment,
        context: EvaluationContext<'_>,
        stop: watch::Receiver<bool>,
    ) -> impl Future<Output = Result<UnitResult, EvaluationFailure>> + Send;
}

pub struct RecordedWork {
    pub coverage_key: String,
    pub kind: WorkKind,
    pub descriptor: Value,
    pub payload: Value,
}

pub struct EvaluationContext<'a> {
    pub snapshot: &'a Value,
    pub exercise: Option<&'a AuthoredExercise>,
    pub prior: &'a [RecordedWork],
}

pub struct AuthoredExercise {
    pub rubric: Value,
    pub verification_sha256: String,
}

pub struct PreparedExercise {
    pub rubric_sha256: String,
    pub required_replies: Vec<RequiredReply>,
    pub required_human_policy: Option<HumanPolicyContext>,
}

pub enum FinalAssessment {
    Complete {
        faults: Vec<AuditFault>,
        grade: Option<GradeV2>,
        evidence: Value,
    },
    Partial {
        evidence: Value,
    },
}

pub struct AssessmentContext {
    pub exercise: Arc<AuthoredExercise>,
    pub snapshot: Value,
    pub prior: Vec<RecordedWork>,
    pub descriptor: Value,
    pub covered: bool,
}

pub struct RubricAssessment {
    pub outcome: FinalAssessment,
    pub coverage: AuditCoverage,
    pub rules: Vec<WorkerRuleEvidence>,
    pub limitations: Vec<String>,
}

pub trait Assessor: Send + Sync {
    fn prepare(
        &self,
        exercise: &AuthoredExercise,
        snapshot: &TrainingSnapshot,
        manifest_sha256: &str,
    ) -> Option<PreparedExercise>;

    fn assess(
        &self,
        context: AssessmentContext,
        stop: watch::Receiver<bool>,
    ) -> impl Future<Output = Result<RubricAssessment, EvaluationFailure>> + Send;
}

#[derive(Clone, Copy)]
pub struct UnavailableAuditAdapter;

impl Evaluator for UnavailableAuditAdapter {
    async fn evaluate(
        &self,
        _: &WorkAssignment,
        _: EvaluationContext<'_>,
        _: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        Err(EvaluationFailure)
    }
}

impl Assessor for UnavailableAuditAdapter {
    fn prepare(
        &self,
        _: &AuthoredExercise,
        _: &TrainingSnapshot,
        _: &str,
    ) -> Option<PreparedExercise> {
        None
    }

    async fn assess(
        &self,
        _: AssessmentContext,
        _: watch::Receiver<bool>,
    ) -> Result<RubricAssessment, EvaluationFailure> {
        Err(EvaluationFailure)
    }
}
