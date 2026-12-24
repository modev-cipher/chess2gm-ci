use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    sync::Arc,
};

use chess2gm_contracts::{
    evidence::{AuditCoverage, AuditFault, FaultCode, MAX_AUDIT_FAULTS},
    outcome::OutcomeLevel,
    training::TrainingSnapshot,
    worker::{RuleStatus, WorkerBudget, WorkerRuleEvidence},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, watch};

use super::{
    detectors::{DetectorRegistry, ObservationDetail, RuleReport, RuleResult},
    facts::{Facts, ObjectiveFact, build_facts},
    rubric::{
        AbAnswer, Applicability, AssessmentCapability, QuestionBinding, RubricGoal, RubricRights,
        RubricV2, TrainingSide, YesNoAnswer, parse_rubric,
    },
    score::{ScoreReport, SlotResult, score},
};
use crate::audit::{
    evaluator::{
        AssessmentContext, Assessor, AuthoredExercise, EvaluationFailure, FinalAssessment,
        PreparedExercise, RubricAssessment,
    },
    planner::{ExerciseAssessment, PlanSource, RequiredReply, WorkKind, path_to, plan},
};

pub struct RubricAssessor {
    detectors: Arc<DetectorRegistry>,
    slots: Arc<Semaphore>,
    manifest_sha256: String,
}

impl RubricAssessor {
    pub fn new(
        detectors: Arc<DetectorRegistry>,
        parallelism: NonZeroUsize,
        manifest_sha256: &str,
    ) -> Option<Self> {
        (parallelism.get() <= Semaphore::MAX_PERMITS).then(|| Self {
            detectors,
            slots: Arc::new(Semaphore::new(parallelism.get())),
            manifest_sha256: manifest_sha256.into(),
        })
    }
}

impl Assessor for RubricAssessor {
    fn prepare(
        &self,
        exercise: &AuthoredExercise,
        snapshot: &TrainingSnapshot,
        manifest_sha256: &str,
    ) -> Option<PreparedExercise> {
        if manifest_sha256 != self.manifest_sha256 {
            return None;
        }
        let rubric = bound_rubric(exercise, snapshot).ok()?;
        Some(PreparedExercise {
            rubric_sha256: exercise.verification_sha256.clone(),
            required_replies: required_replies(&rubric),
            required_human_policy: None,
        })
    }

    async fn assess(
        &self,
        context: AssessmentContext,
        mut stop: watch::Receiver<bool>,
    ) -> Result<RubricAssessment, EvaluationFailure> {
        if context.descriptor["evaluatorManifestSha256"] != self.manifest_sha256 {
            return Ok(unavailable("RUBRIC_MANIFEST_UNAVAILABLE"));
        }
        let work = async {
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| EvaluationFailure)?;
            let prepared = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                prepare_inputs(context)
            })
            .await
            .map_err(|_| EvaluationFailure)?;
            let prepared = match prepared {
                Ok(prepared) => prepared,
                Err(reason) => return Ok(unavailable(reason)),
            };
            let rules = self
                .detectors
                .evaluate_with_rubric(
                    prepared.facts.clone(),
                    &prepared.mode,
                    &prepared.drill,
                    Some(prepared.rubric.clone()),
                )
                .await;
            Ok(finalize(prepared, rules))
        };
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop) => Err(EvaluationFailure),
            result = work => result,
        }
    }
}

fn bound_rubric(
    exercise: &AuthoredExercise,
    snapshot: &TrainingSnapshot,
) -> Result<RubricV2, &'static str> {
    let authored = if exercise.rubric["kind"] == "RUBRIC" {
        &exercise.rubric["rubric"]
    } else {
        &exercise.rubric
    };
    let rubric = parse_rubric(authored, &snapshot.root_fen).map_err(|_| "RUBRIC_UNAVAILABLE")?;
    let goal = serde_json::from_value::<RubricGoal>(json!(snapshot.drill))
        .map_err(|_| "RUBRIC_BINDING_MISMATCH")?;
    let training_side = match snapshot.root_fen.split_whitespace().nth(1) {
        Some("w") => TrainingSide::White,
        Some("b") => TrainingSide::Black,
        _ => return Err("RUBRIC_BINDING_MISMATCH"),
    };
    if rubric.source.rights == RubricRights::Pending {
        return Err("RUBRIC_RIGHTS_PENDING");
    }
    if rubric.position_id != snapshot.position_id
        || rubric.goal != goal
        || rubric.training_side != training_side
    {
        return Err("RUBRIC_BINDING_MISMATCH");
    }
    Ok(rubric)
}

fn required_replies(rubric: &RubricV2) -> Vec<RequiredReply> {
    let mut replies = BTreeSet::new();
    for item in rubric
        .items
        .iter()
        .filter(|item| item.required && item.applicability == Applicability::Assessed)
    {
        for path in item
            .required_defenses
            .iter()
            .flat_map(|slot| &slot.alternatives)
        {
            for index in (1..path.moves.len()).step_by(2) {
                replies.insert((path.moves[..index].to_vec(), path.moves[index].clone()));
            }
        }
    }
    replies
        .into_iter()
        .map(|(parent_path, movement)| RequiredReply {
            parent_path,
            movement,
        })
        .collect()
}

struct Prepared {
    facts: Arc<Facts>,
    rubric: Arc<RubricV2>,
    mode: String,
    drill: String,
    input_sha256: String,
    manifest_sha256: String,
    covered: bool,
    scores: ScoreReport,
    decision: Decision,
}

fn prepare_inputs(context: AssessmentContext) -> Result<Prepared, &'static str> {
    let snapshot: TrainingSnapshot =
        serde_json::from_value(context.snapshot).map_err(|_| "ASSESSMENT_SNAPSHOT_INVALID")?;
    let rubric = bound_rubric(&context.exercise, &snapshot)?;
    let binding = &context.descriptor;
    let input_sha256 = binding["inputSha256"]
        .as_str()
        .ok_or("RUBRIC_PLAN_MISMATCH")?;
    let manifest_sha256 = binding["evaluatorManifestSha256"]
        .as_str()
        .ok_or("RUBRIC_PLAN_MISMATCH")?;
    let budget = context
        .prior
        .iter()
        .find(|record| record.kind == WorkKind::EnteredNode)
        .and_then(|record| {
            serde_json::from_value::<WorkerBudget>(record.descriptor["budget"].clone()).ok()
        })
        .ok_or("RUBRIC_PLAN_MISMATCH")?;
    let planned = plan(
        PlanSource {
            snapshot: &snapshot,
            snapshot_sha256: input_sha256,
            evaluator_manifest_sha256: manifest_sha256,
            budget: &budget,
            max_work_units: context.prior.len() + 1,
        },
        None,
        Some(&ExerciseAssessment {
            rubric_sha256: &context.exercise.verification_sha256,
            required_replies: &required_replies(&rubric),
            required_human_policy: None,
        }),
    )
    .map_err(|_| "RUBRIC_PLAN_MISMATCH")?;
    let rubric_unit = planned
        .units
        .iter()
        .find(|unit| unit.kind() == WorkKind::Rubric)
        .ok_or("RUBRIC_PLAN_MISMATCH")?;
    let required: BTreeMap<_, _> = planned
        .units
        .iter()
        .filter(|unit| unit.kind() != WorkKind::Rubric)
        .map(|unit| (unit.coverage_key.as_str(), unit))
        .collect();
    if planned.unit_input(rubric_unit)["descriptor"] != *binding
        || required.len() != context.prior.len()
        || context.prior.iter().any(|record| {
            required
                .get(record.coverage_key.as_str())
                .is_none_or(|unit| {
                    unit.kind() != record.kind
                        || record.payload["workInputSha256"] != unit.input_sha256
                })
        })
    {
        return Err("RUBRIC_PLAN_MISMATCH");
    }
    let facts =
        build_facts(&snapshot, &planned, &context.prior).map_err(|_| "RUBRIC_FACTS_UNAVAILABLE")?;
    let scores = score(&rubric, &facts)?;
    let decision = check_decision(&snapshot, &facts, &rubric);
    Ok(Prepared {
        facts: Arc::new(facts),
        rubric: Arc::new(rubric),
        mode: snapshot.mode,
        drill: snapshot.drill,
        input_sha256: input_sha256.to_owned(),
        manifest_sha256: manifest_sha256.to_owned(),
        covered: context.covered,
        scores,
        decision,
    })
}

enum Decision {
    Assessed { level: OutcomeLevel, node: String },
    Unassessed(&'static str),
}

fn check_decision(snapshot: &TrainingSnapshot, facts: &Facts, rubric: &RubricV2) -> Decision {
    let Some((id, committed)) = facts
        .committed_node_id
        .as_ref()
        .and_then(|id| facts.nodes.get(id).map(|node| (id, node)))
    else {
        return Decision::Unassessed("COMMITTED_CANDIDATE_UNAVAILABLE");
    };
    let Some(movement) = committed.movement.as_deref() else {
        return Decision::Unassessed("COMMITTED_CANDIDATE_UNAVAILABLE");
    };
    if committed.legal_fen.is_none() {
        return Decision::Assessed {
            level: OutcomeLevel::NotYet,
            node: id.clone(),
        };
    }
    if !matches!(committed.objective, ObjectiveFact::Known(_)) {
        return Decision::Unassessed("COMMITTED_OBJECTIVE_UNAVAILABLE");
    }
    let accepted = if let Some(binding) = &rubric.question {
        match check_question(snapshot, facts, rubric, binding, movement) {
            Ok(matches) => matches,
            Err(reason) => return Decision::Unassessed(reason),
        }
    } else {
        rubric
            .items
            .iter()
            .flat_map(|item| &item.alternatives)
            .any(|path| path.moves.first().is_some_and(|first| first == movement))
    };
    let level = if !accepted {
        OutcomeLevel::NotYet
    } else if rubric
        .partial_decision_moves
        .iter()
        .any(|candidate| candidate == movement)
    {
        OutcomeLevel::Partial
    } else {
        OutcomeLevel::Full
    };
    Decision::Assessed {
        level,
        node: id.clone(),
    }
}

fn check_question(
    snapshot: &TrainingSnapshot,
    facts: &Facts,
    rubric: &RubricV2,
    binding: &QuestionBinding,
    movement: &str,
) -> Result<bool, &'static str> {
    let (expected, anchor, proof_ids, replacement) = match binding {
        QuestionBinding::YesNo {
            expected,
            candidate,
            proof_slot_ids,
            replacement_required,
            ..
        } => (
            if *expected == YesNoAnswer::Yes {
                "YES"
            } else {
                "NO"
            },
            candidate,
            proof_slot_ids,
            *replacement_required,
        ),
        QuestionBinding::Ab {
            expected,
            a_move,
            b_move,
            proof_slot_ids,
            replacement_required,
            ..
        } => {
            let (option, candidate) = if *expected == AbAnswer::A {
                ("A", a_move)
            } else {
                ("B", b_move)
            };
            (option, candidate, proof_slot_ids, *replacement_required)
        }
    };
    if replacement {
        return Err("QUESTION_REPLACEMENT_UNAVAILABLE");
    }
    let answer = snapshot
        .question
        .as_ref()
        .ok_or("QUESTION_ANSWER_UNAVAILABLE")?;
    if answer.option != expected || movement != anchor {
        return Ok(false);
    }
    let node = facts
        .nodes
        .get(&answer.justification_node_id)
        .ok_or("QUESTION_PROOF_UNAVAILABLE")?;
    if node.legal_fen.is_none() {
        return Ok(false);
    }
    if !matches!(node.objective, ObjectiveFact::Known(_)) {
        return Err("QUESTION_PROOF_UNAVAILABLE");
    }
    let path = path_to(snapshot, &answer.justification_node_id)
        .map_err(|_| "QUESTION_PROOF_UNAVAILABLE")?;
    Ok(rubric
        .items
        .iter()
        .flat_map(|item| {
            std::iter::once((&item.item_id, &item.alternatives)).chain(
                item.required_defenses
                    .iter()
                    .map(|defense| (&defense.defense_id, &defense.alternatives)),
            )
        })
        .filter(|(id, _)| proof_ids.contains(id))
        .flat_map(|(_, alternatives)| alternatives)
        .any(|alternative| path.starts_with(&alternative.moves)))
}

fn finalize(prepared: Prepared, reports: Vec<RuleReport>) -> RubricAssessment {
    let mut findings = Findings::default();
    let (rules, required_rules_assessed) = findings.rules(&prepared.rubric, reports);
    let decision = match prepared.decision {
        Decision::Assessed { level, node } => {
            if level == OutcomeLevel::Full {
                findings.family("DECISION", FamilyResult::Absent);
            } else {
                findings.family("DECISION", FamilyResult::Present);
                findings
                    .faults
                    .insert("decision".into(), (FaultCode::AuthoredDecisionNotMet, node));
            }
            Some(level)
        }
        Decision::Unassessed(reason) => {
            findings.family("DECISION", FamilyResult::NotAssessed);
            findings.limitations.insert(reason);
            None
        }
    };
    let mut slot_results = Vec::with_capacity(prepared.scores.slots.len());
    for slot in prepared.scores.slots {
        let (status, points, limitation) = match slot.result {
            SlotResult::Matched { points, full } => {
                if slot.required {
                    findings.family("REQUIRED_SLOT", FamilyResult::Absent);
                }
                (if full { "FULL" } else { "PARTIAL" }, Some(points), None)
            }
            SlotResult::Unmet => {
                if slot.required {
                    findings.family("REQUIRED_SLOT", FamilyResult::Present);
                    findings
                        .faults
                        .entry(format!("slot:{}", slot.slot_id))
                        .or_insert((
                            FaultCode::AuthoredRequiredSlotUnmet,
                            slot.evidence_node_id.clone(),
                        ));
                }
                ("UNMET", None, None)
            }
            SlotResult::NotAssessed(reason) => {
                findings.limitations.insert(reason);
                if slot.required {
                    findings.family("REQUIRED_SLOT", FamilyResult::NotAssessed);
                }
                ("NOT_ASSESSED", None, Some(reason))
            }
        };
        slot_results.push(json!({
            "slotId":slot.slot_id,"nodeId":slot.evidence_node_id,"required":slot.required,
            "status":status,"points":points,"limitation":limitation,
        }));
    }
    if !prepared.covered {
        findings.limitations.insert("REQUIRED_WORK_INCOMPLETE");
    }
    let mut capabilities_assessed = true;
    if let Some(scope) = &prepared.rubric.assessment_scope {
        for capability in &scope.required_capabilities {
            let limitation = match capability {
                AssessmentCapability::Objective if !prepared.covered => {
                    Some("OBJECTIVE_UNAVAILABLE")
                }
                AssessmentCapability::HumanPolicy => Some("CAPABILITY_UNAVAILABLE"),
                AssessmentCapability::Tablebase => Some("TABLEBASE_UNAVAILABLE"),
                _ => None,
            };
            if let Some(reason) = limitation {
                capabilities_assessed = false;
                findings.limitations.insert(reason);
            }
        }
    }
    let stages = [
        ("authored-rubric", true),
        ("required-work", prepared.covered),
        ("required-capabilities", capabilities_assessed),
        ("required-rules", required_rules_assessed),
        ("scoring", prepared.scores.grade.is_some()),
        ("decision", decision.is_some()),
        ("fault-coverage", findings.faults.len() <= MAX_AUDIT_FAULTS),
    ];
    if findings.faults.len() > MAX_AUDIT_FAULTS {
        findings.limitations.insert("AUDIT_FAULT_LIMIT");
    }
    let coverage = AuditCoverage {
        required: stages.iter().map(|(name, _)| (*name).into()).collect(),
        assessed: stages
            .iter()
            .filter(|(_, complete)| *complete)
            .map(|(name, _)| (*name).into())
            .collect(),
    };
    let limitations: Vec<_> = findings
        .limitations
        .iter()
        .map(|&reason| reason.to_owned())
        .collect();
    let family_results: BTreeMap<_, _> = findings
        .families
        .into_iter()
        .map(|(family, result)| (family, result.as_str()))
        .collect();
    let evidence = json!({
        "coverage":coverage,
        "familyResults":family_results,
        "decision":decision,
        "slotResults":slot_results,
        "ruleObservations":findings.observations,
        "notAssessed":limitations,
        "limitations":limitations,
    });
    let outcome = if stages.iter().all(|(_, complete)| *complete) {
        let faults = findings
            .faults
            .into_iter()
            .map(|(key, (code, node_id))| AuditFault {
                fault_id: format!(
                    "{:x}",
                    Sha256::digest(format!(
                        "chess2gm.audit-fault.v1\n{}\n{}\n{key}",
                        prepared.input_sha256, prepared.manifest_sha256,
                    ))
                ),
                code,
                node_id,
            })
            .collect();
        FinalAssessment::Complete {
            faults,
            grade: prepared.scores.grade,
            evidence,
        }
    } else {
        FinalAssessment::Partial { evidence }
    };
    RubricAssessment {
        outcome,
        coverage,
        rules,
        limitations,
    }
}

fn unavailable(reason: &'static str) -> RubricAssessment {
    let coverage = AuditCoverage {
        required: vec!["authored-rubric".into()],
        assessed: Vec::new(),
    };
    RubricAssessment {
        outcome: FinalAssessment::Partial {
            evidence: json!({
                "coverage":coverage,
                "familyResults":{},
                "notAssessed":[reason],
                "limitations":[reason],
            }),
        },
        coverage,
        rules: Vec::new(),
        limitations: vec![reason.into()],
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FamilyResult {
    Absent,
    NotAssessed,
    Present,
}

impl FamilyResult {
    fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "ABSENT",
            Self::NotAssessed => "NOT_ASSESSED",
            Self::Present => "PRESENT",
        }
    }
}

#[derive(Default)]
struct Findings {
    families: BTreeMap<&'static str, FamilyResult>,
    faults: BTreeMap<String, (FaultCode, String)>,
    limitations: BTreeSet<&'static str>,
    observations: Vec<Value>,
}

impl Findings {
    fn family(&mut self, family: &'static str, result: FamilyResult) {
        self.families
            .entry(family)
            .and_modify(|old| *old = (*old).max(result))
            .or_insert(result);
    }

    fn rules(
        &mut self,
        rubric: &RubricV2,
        reports: Vec<RuleReport>,
    ) -> (Vec<WorkerRuleEvidence>, bool) {
        let mut required: BTreeSet<_> = rubric
            .assessment_scope
            .iter()
            .flat_map(|scope| scope.required_rule_ids.iter().map(String::as_str))
            .collect();
        let mut assessed = true;
        let mut rules = Vec::new();
        let authored_slots: BTreeSet<_> = rubric
            .items
            .iter()
            .filter(|item| item.required && item.applicability == Applicability::Assessed)
            .flat_map(|item| {
                std::iter::once(item.item_id.as_str()).chain(
                    item.required_defenses
                        .iter()
                        .map(|defense| defense.defense_id.as_str()),
                )
            })
            .collect();
        for report in reports {
            let is_required = required.remove(report.rule.id);
            let result = match report.result {
                RuleResult::Observed(observations)
                    if observations.iter().any(|observation| {
                        observation
                            .blocking_slot
                            .as_deref()
                            .is_some_and(|slot| !authored_slots.contains(slot))
                    }) =>
                {
                    RuleResult::NotAssessed("UNBOUND_BLOCKING_OBSERVATION")
                }
                result => result,
            };
            let (status, evidence_node_ids, limitation) = match result {
                RuleResult::NotApplicable(_) => {
                    if is_required {
                        assessed = false;
                        self.limitations.insert("REQUIRED_RULE_NOT_APPLICABLE");
                    }
                    continue;
                }
                RuleResult::NotAssessed(reason) => {
                    self.family(report.rule.family, FamilyResult::NotAssessed);
                    self.limitations.insert(reason);
                    assessed &= !is_required;
                    (RuleStatus::NotAssessed, Vec::new(), Some(reason.into()))
                }
                RuleResult::Observed(observations) => {
                    self.family(report.rule.family, FamilyResult::Absent);
                    let status = if observations.is_empty() {
                        RuleStatus::NotObserved
                    } else {
                        RuleStatus::Observed
                    };
                    let mut nodes = BTreeSet::new();
                    for observation in observations {
                        let detail = match observation.detail {
                            Some(ObservationDetail::CandidateCount(count)) => {
                                json!({"candidateCount":count})
                            }
                            Some(ObservationDetail::CommittedCandidateAccepted(accepted)) => {
                                json!({"committedCandidateAccepted":accepted})
                            }
                            None => Value::Null,
                        };
                        self.observations.push(json!({
                            "ruleId":observation.rule_id,"nodeIds":observation.evidence_node_ids,
                            "blockingSlot":observation.blocking_slot,"detail":detail,
                        }));
                        if let Some(slot) = observation.blocking_slot {
                            self.family(report.rule.family, FamilyResult::Present);
                            let node = observation.evidence_node_ids[0].clone();
                            self.faults
                                .entry(format!("slot:{slot}"))
                                .or_insert((FaultCode::AuthoredRequiredSlotUnmet, node));
                        }
                        nodes.extend(observation.evidence_node_ids);
                    }
                    (status, nodes.into_iter().collect(), None)
                }
            };
            rules.push(WorkerRuleEvidence {
                rule_id: report.rule.id.into(),
                rule_version: report.rule.version.into(),
                status,
                evidence_node_ids,
                limitation,
            });
        }
        if !required.is_empty() {
            assessed = false;
            self.limitations.insert("REQUIRED_RULE_UNAVAILABLE");
        }
        (rules, assessed)
    }
}
