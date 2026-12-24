use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    sync::Arc,
    time::Duration,
};

use serde_json::{Value, json};
use tokio::{sync::Semaphore, time};

use super::{facts::Facts, rubric::RubricV2};

pub mod board_update;
pub mod candidates;
pub mod forcing_reply;

pub trait Detector: Send + Sync + 'static {
    fn id(&self) -> &'static str;
    fn family(&self) -> &'static str;
    fn version(&self) -> &'static str;
    fn source_ids(&self) -> &'static [&'static str];
    fn parameters(&self) -> Option<Value> {
        None
    }
    fn applicable(&self, facts: &Facts, mode: &str, drill: &str) -> Applicability;
    fn detect(
        &self,
        facts: &Facts,
        rubric: Option<&RubricV2>,
    ) -> Result<Vec<Detection>, &'static str>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applicability {
    Applicable,
    NotApplicable(&'static str),
    NotAssessed(&'static str),
}

#[derive(Debug)]
pub struct Detection {
    pub evidence_node_ids: Vec<String>,
    pub blocking_slot: Option<String>,
    pub detail: Option<ObservationDetail>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ObservationDetail {
    CandidateCount(usize),
    CommittedCandidateAccepted(bool),
}

#[derive(Debug)]
pub struct Observation {
    pub rule_id: &'static str,
    pub rule_version: &'static str,
    pub family: &'static str,
    pub evidence_node_ids: Vec<String>,
    pub blocking_slot: Option<String>,
    pub detail: Option<ObservationDetail>,
}

impl Observation {
    pub fn blocks(&self) -> bool {
        self.blocking_slot.is_some()
    }
}

#[derive(Debug)]
pub enum RuleResult {
    Observed(Vec<Observation>),
    NotApplicable(&'static str),
    NotAssessed(&'static str),
}

#[derive(Debug)]
pub struct RuleReport {
    pub rule: RuleDefinition,
    pub result: RuleResult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleDefinition {
    pub id: &'static str,
    pub family: &'static str,
    pub version: &'static str,
    pub source_ids: &'static [&'static str],
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistryError {
    InvalidLimits,
    InvalidDefinition,
    DuplicateId,
}

struct RegisteredRule {
    definition: RuleDefinition,
    parameters: Option<Value>,
    detector: Arc<dyn Detector>,
}

pub struct DetectorRegistry {
    rules: BTreeMap<&'static str, RegisteredRule>,
    permits: Arc<Semaphore>,
    deadline: Duration,
}

impl DetectorRegistry {
    pub fn new(
        detectors: Vec<Arc<dyn Detector>>,
        parallelism: NonZeroUsize,
        deadline: Duration,
    ) -> Result<Self, RegistryError> {
        if parallelism.get() > Semaphore::MAX_PERMITS || deadline.is_zero() {
            return Err(RegistryError::InvalidLimits);
        }
        let mut rules = BTreeMap::new();
        for detector in detectors {
            let definition = RuleDefinition {
                id: detector.id(),
                family: detector.family(),
                version: detector.version(),
                source_ids: detector.source_ids(),
            };
            let parameters = detector.parameters();
            if !valid_definition(&definition) || parameters.as_ref().is_some_and(|p| !p.is_object())
            {
                return Err(RegistryError::InvalidDefinition);
            }
            let registered = RegisteredRule {
                definition,
                parameters,
                detector,
            };
            if rules.insert(definition.id, registered).is_some() {
                return Err(RegistryError::DuplicateId);
            }
        }
        Ok(Self {
            rules,
            permits: Arc::new(Semaphore::new(parallelism.get())),
            deadline,
        })
    }

    pub(crate) fn manifest_entries(&self) -> Vec<Value> {
        self.rules
            .values()
            .map(|rule| {
                let definition = rule.definition;
                let mut source_ids = definition.source_ids.to_vec();
                source_ids.sort_unstable();
                let mut entry = json!({
                    "id":definition.id,"family":definition.family,
                    "version":definition.version,"sourceIds":source_ids,
                });
                if let Some(parameters) = &rule.parameters {
                    entry["parameters"] = parameters.clone();
                }
                entry
            })
            .collect()
    }

    pub async fn evaluate(&self, facts: Arc<Facts>, mode: &str, drill: &str) -> Vec<RuleReport> {
        self.evaluate_with_rubric(facts, mode, drill, None).await
    }

    pub async fn evaluate_with_rubric(
        &self,
        facts: Arc<Facts>,
        mode: &str,
        drill: &str,
        rubric: Option<Arc<RubricV2>>,
    ) -> Vec<RuleReport> {
        let mut reports = Vec::with_capacity(self.rules.len());
        let mut claimed_slots = BTreeSet::new();
        for entry in self.rules.values() {
            let mut result = self
                .run(entry, facts.clone(), mode, drill, rubric.clone())
                .await;
            if let RuleResult::Observed(observations) = &mut result {
                for observation in observations {
                    if let Some(slot) = &observation.blocking_slot
                        && !claimed_slots.insert(slot.clone())
                    {
                        observation.blocking_slot = None;
                    }
                }
            }
            reports.push(RuleReport {
                rule: entry.definition,
                result,
            });
        }
        reports
    }

    async fn run(
        &self,
        rule: &RegisteredRule,
        facts: Arc<Facts>,
        mode: &str,
        drill: &str,
        rubric: Option<Arc<RubricV2>>,
    ) -> RuleResult {
        let detector = rule.detector.clone();
        let definition = rule.definition;
        let mode = mode.to_owned();
        let drill = drill.to_owned();
        let completed = time::timeout(self.deadline, async {
            let permit = self
                .permits
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| "DETECTOR_UNAVAILABLE")?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                classify(
                    detector.as_ref(),
                    definition,
                    &facts,
                    &mode,
                    &drill,
                    rubric.as_deref(),
                )
            })
            .await
            .map_err(|error| {
                if error.is_panic() {
                    "DETECTOR_PANICKED"
                } else {
                    "DETECTOR_UNAVAILABLE"
                }
            })
        })
        .await;
        match completed {
            Ok(Ok(result)) => result,
            Ok(Err(reason)) => RuleResult::NotAssessed(reason),
            Err(_) => RuleResult::NotAssessed("DETECTOR_TIMEOUT"),
        }
    }
}

fn classify(
    detector: &dyn Detector,
    definition: RuleDefinition,
    facts: &Facts,
    mode: &str,
    drill: &str,
    rubric: Option<&RubricV2>,
) -> RuleResult {
    match detector.applicable(facts, mode, drill) {
        Applicability::NotApplicable(reason) => return RuleResult::NotApplicable(reason),
        Applicability::NotAssessed(reason) => return RuleResult::NotAssessed(reason),
        Applicability::Applicable => {}
    }
    let detected = match detector.detect(facts, rubric) {
        Ok(detected) => detected,
        Err(reason) => return RuleResult::NotAssessed(reason),
    };
    let mut observations = Vec::with_capacity(detected.len());
    for item in detected {
        if item.evidence_node_ids.is_empty()
            || item
                .evidence_node_ids
                .iter()
                .any(|node| !facts.nodes.contains_key(node))
            || item
                .blocking_slot
                .as_ref()
                .is_some_and(|slot| !valid_key(slot))
        {
            return RuleResult::NotAssessed("INVALID_DETECTOR_EVIDENCE");
        }
        observations.push(Observation {
            rule_id: definition.id,
            family: definition.family,
            rule_version: definition.version,
            evidence_node_ids: item.evidence_node_ids,
            blocking_slot: item.blocking_slot,
            detail: item.detail,
        });
    }
    RuleResult::Observed(observations)
}

fn valid_definition(rule: &RuleDefinition) -> bool {
    [rule.id, rule.family, rule.version]
        .into_iter()
        .all(valid_key)
        && !rule.source_ids.is_empty()
        && rule.source_ids.iter().all(|source| valid_key(source))
        && rule.source_ids.iter().collect::<BTreeSet<_>>().len() == rule.source_ids.len()
}

fn valid_key(key: &str) -> bool {
    (1..=128).contains(&key.encode_utf16().count()) && !key.contains('\0')
}
