use crate::{
    PositionHistory,
    canonical::{canonical_bytes, canonical_sha256},
    evidence::{
        AuditCoverage, AuditStatus, EvidenceVersion, GradeV2, HumanPolicyV2, ObjectiveScoreV2,
        SafeInt, sha,
    },
    training::{fen, id, nullable, uci},
};
use serde::{Deserialize, Serialize};

const WORK_PREFIX: &[u8] = b"chess2gm.work.v2\n";
type Validation = Result<(), &'static str>;

pub fn work_input_sha256(descriptor: &str) -> Result<String, String> {
    let (_, bytes) = canonical_bytes(descriptor)?;
    Ok(canonical_sha256(WORK_PREFIX, &bytes))
}

#[derive(PartialEq, Eq)]
struct Correlation<'a> {
    job_id: &'a str,
    work_unit_id: &'a str,
    submission_id: &'a str,
    input_sha256: &'a str,
    work_input_sha256: &'a str,
    evaluator_manifest_sha256: &'a str,
    lease_token: SafeInt,
    coverage_key: &'a str,
}

impl Correlation<'_> {
    fn validate(&self) -> Validation {
        if self.lease_token.get() == 0
            || ![
                self.job_id,
                self.work_unit_id,
                self.submission_id,
                self.coverage_key,
            ]
            .into_iter()
            .all(id)
            || ![
                self.input_sha256,
                self.work_input_sha256,
                self.evaluator_manifest_sha256,
            ]
            .into_iter()
            .all(sha)
        {
            return Err("INVALID_WORK_CORRELATION");
        }
        Ok(())
    }
}

macro_rules! worker_packet {
    ($name:ident { $($fields:tt)* }) => {
        #[derive(Debug, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name {
            pub schema_version: EvidenceVersion,
            pub job_id: String,
            pub work_unit_id: String,
            pub submission_id: String,
            pub input_sha256: String,
            pub work_input_sha256: String,
            pub evaluator_manifest_sha256: String,
            pub lease_token: SafeInt,
            pub coverage_key: String,
            $($fields)*
        }

        impl $name {
            fn correlation(&self) -> Correlation<'_> {
                Correlation {
                    job_id: &self.job_id,
                    work_unit_id: &self.work_unit_id,
                    submission_id: &self.submission_id,
                    input_sha256: &self.input_sha256,
                    work_input_sha256: &self.work_input_sha256,
                    evaluator_manifest_sha256: &self.evaluator_manifest_sha256,
                    lease_token: self.lease_token,
                    coverage_key: &self.coverage_key,
                }
            }
        }
    };
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkerBudget {
    pub time_ms: SafeInt,
    pub nodes: SafeInt,
    pub threads: SafeInt,
    pub hash_mi_b: SafeInt,
    pub multi_pv: SafeInt,
}

worker_packet!(WorkerRequestV2 {
    pub history: PositionHistory,
    pub root_fen: String,
    pub moves_from_root: Vec<String>,
    pub fen: String,
    pub budget: WorkerBudget,
});

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkerRatings {
    pub source_scale: String,
    #[serde(deserialize_with = "nullable")]
    pub time_control: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub self_rating: Option<SafeInt>,
    #[serde(deserialize_with = "nullable")]
    pub opponent_rating: Option<SafeInt>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HumanOutputKind {
    RawPolicy,
}

worker_packet!(HumanPolicyRequestV2 {
    pub fen: String,
    pub root_fen: String,
    pub moves_from_root: Vec<String>,
    pub rules_history: PositionHistory,
    pub ordered_model_fens: Vec<String>,
    pub available_prior_plies: SafeInt,
    pub ratings: WorkerRatings,
    pub model_sha256: String,
    pub preprocessing_version: String,
    pub output_kind: HumanOutputKind,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorkerStatus {
    Complete,
    Partial,
    Terminal,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorkerTerminal {
    Checkmate,
    Stalemate,
    Draw,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AchievedSearch {
    pub nodes: SafeInt,
    pub depth: SafeInt,
    pub elapsed_ms: SafeInt,
}

worker_packet!(WorkerResultV2 {
    pub status: WorkerStatus,
    #[serde(deserialize_with = "nullable")]
    pub terminal: Option<WorkerTerminal>,
    #[serde(deserialize_with = "nullable")]
    pub score: Option<ObjectiveScoreV2>,
    #[serde(deserialize_with = "nullable")]
    pub error: Option<String>,
    pub achieved: AchievedSearch,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AssessmentKind {
    Rubric,
    CoveragePlan,
    HumanPolicy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleStatus {
    Observed,
    NotObserved,
    NotAssessed,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkerRuleEvidence {
    pub rule_id: String,
    pub rule_version: String,
    pub status: RuleStatus,
    pub evidence_node_ids: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub limitation: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkAssessment {
    pub coverage: AuditCoverage,
    pub rules: Vec<WorkerRuleEvidence>,
    #[serde(deserialize_with = "nullable")]
    pub grade: Option<GradeV2>,
    #[serde(deserialize_with = "nullable")]
    pub human_policy: Option<HumanPolicyV2>,
    pub limitations: Vec<String>,
}

worker_packet!(AssessmentWorkResultV2 {
    pub work_kind: AssessmentKind,
    pub status: AuditStatus,
    #[serde(deserialize_with = "nullable")]
    pub assessment: Option<WorkAssessment>,
    #[serde(deserialize_with = "nullable")]
    pub error: Option<String>,
});

fn validate_path(
    root_fen: &str,
    target_fen: &str,
    moves: &[String],
    history: &PositionHistory,
) -> Validation {
    if !fen(root_fen)
        || !fen(target_fen)
        || moves.len() > 256
        || !moves.iter().all(|s| uci(s))
        || !fen(&history.start_fen)
        || history.moves.len() > 4096
        || !history.moves.iter().all(|s| uci(s))
        || !matches!(history.completeness.as_str(), "COMPLETE" | "PARTIAL")
    {
        return Err("INVALID_WORK_PATH");
    }
    Ok(())
}

impl WorkerRequestV2 {
    pub fn validate(&self) -> Validation {
        self.correlation().validate()?;
        validate_path(
            &self.root_fen,
            &self.fen,
            &self.moves_from_root,
            &self.history,
        )?;
        self.budget.validate()
    }
}

impl WorkerBudget {
    pub fn validate(&self) -> Validation {
        if self.nodes.get() == 0
            || !(1..=30_000).contains(&self.time_ms.get())
            || !(1..=64).contains(&self.threads.get())
            || !(1..=4096).contains(&self.hash_mi_b.get())
            || !(1..=218).contains(&self.multi_pv.get())
        {
            return Err("INVALID_WORK_BUDGET");
        }
        Ok(())
    }
}

impl HumanPolicyRequestV2 {
    pub fn validate(&self) -> Validation {
        self.correlation().validate()?;
        validate_path(
            &self.root_fen,
            &self.fen,
            &self.moves_from_root,
            &self.rules_history,
        )?;
        if self.ordered_model_fens.len() > 256
            || !self.ordered_model_fens.iter().all(|model| fen(model))
            || !sha(&self.model_sha256)
            || !id(&self.preprocessing_version)
        {
            return Err("INVALID_HUMAN_WORK_REQUEST");
        }
        self.ratings.validate()
    }
}

impl WorkerRatings {
    pub fn validate(&self) -> Validation {
        if !id(&self.source_scale)
            || self
                .time_control
                .as_ref()
                .is_some_and(|s| s.encode_utf16().count() > 128)
            || [self.self_rating, self.opponent_rating]
                .into_iter()
                .flatten()
                .any(|r| r.get() > i32::MAX as u64)
        {
            return Err("INVALID_HUMAN_WORK_RATINGS");
        }
        Ok(())
    }
}

impl WorkerResultV2 {
    pub fn validate(&self) -> Validation {
        self.correlation().validate()?;
        if (self.status == WorkerStatus::Terminal) != self.terminal.is_some()
            || (self.status == WorkerStatus::Failed) != self.error.is_some()
            || self.error.as_deref().is_some_and(|error| !id(error))
            || (matches!(self.status, WorkerStatus::Failed | WorkerStatus::Cancelled)
                && self.score.is_some())
            || (self.status == WorkerStatus::Complete && self.score.is_none())
        {
            return Err("INVALID_WORK_RESULT");
        }
        if let Some(score) = &self.score {
            score.validate()?;
        }
        Ok(())
    }
}

impl AssessmentWorkResultV2 {
    pub fn validate(&self) -> Validation {
        self.correlation().validate()?;
        if (self.status == AuditStatus::Failed) != self.error.is_some()
            || self.error.as_deref().is_some_and(|error| !id(error))
        {
            return Err("INVALID_ASSESSMENT_RESULT");
        }
        let Some(assessment) = &self.assessment else {
            return if self.status == AuditStatus::Failed {
                Ok(())
            } else {
                Err("MISSING_ASSESSMENT")
            };
        };
        assessment.coverage.validate()?;
        if assessment.rules.len() > 4096
            || assessment.rules.iter().any(|rule| {
                !id(&rule.rule_id)
                    || !id(&rule.rule_version)
                    || !rule.evidence_node_ids.iter().all(|node| id(node))
            })
            || assessment.limitations.len() > 100
            || assessment
                .limitations
                .iter()
                .any(|s| s.encode_utf16().count() > 500)
            || (self.status == AuditStatus::Complete && !assessment.coverage.is_complete())
            || (self.status != AuditStatus::Complete && assessment.grade.is_some())
            || (self.status == AuditStatus::Complete
                && self.work_kind == AssessmentKind::HumanPolicy
                && assessment.human_policy.is_none())
        {
            return Err("INVALID_ASSESSMENT_EVIDENCE");
        }
        if let Some(grade) = &assessment.grade {
            grade.validate()?;
        }
        if let Some(policy) = &assessment.human_policy {
            policy.validate()?;
        }
        Ok(())
    }
}

pub fn accept_worker_result(request: &WorkerRequestV2, result: &WorkerResultV2) -> bool {
    request.validate().is_ok()
        && result.validate().is_ok()
        && request.correlation() == result.correlation()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;
    use serde_json::Value;

    #[derive(Deserialize)]
    struct Fixture {
        kind: String,
        id: String,
        valid: bool,
        payload: Value,
        sha256: Option<String>,
    }

    fn check<T: DeserializeOwned>(value: Value, validate: fn(&T) -> Validation) -> bool {
        serde_json::from_value(value).is_ok_and(|packet| validate(&packet).is_ok())
    }

    #[test]
    fn worker_corpus_matches_the_executable_specification() {
        let cases: Vec<Fixture> =
            serde_json::from_str(include_str!("../fixtures/worker-v2.json")).unwrap();
        for case in cases {
            let valid = match case.kind.as_str() {
                "WorkerRequestV2" => check(case.payload, WorkerRequestV2::validate),
                "WorkerResultV2" => check(case.payload, WorkerResultV2::validate),
                "HumanPolicyRequestV2" => check(case.payload, HumanPolicyRequestV2::validate),
                "AssessmentWorkResultV2" => check(case.payload, AssessmentWorkResultV2::validate),
                "acceptWorkerResult" => {
                    let request = serde_json::from_value(case.payload["request"].clone()).unwrap();
                    let result = serde_json::from_value(case.payload["result"].clone()).unwrap();
                    accept_worker_result(&request, &result)
                }
                "workInputSha256" => {
                    let input = case.payload.as_str().unwrap();
                    let digest = work_input_sha256(input).ok();
                    assert_eq!(digest, case.sha256, "{}", case.id);
                    if let Some(work) = &digest {
                        assert_ne!(*work, crate::canonical::snapshot_bytes(input).unwrap().2);
                    }
                    digest.is_some()
                }
                other => panic!("Unexpected worker fixture {other}"),
            };
            assert_eq!(valid, case.valid, "{} {}", case.kind, case.id);
        }
    }
}
