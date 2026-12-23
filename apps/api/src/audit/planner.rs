use crate::storage::LEGALITY_RULES_VERSION;
use chess2gm_contracts::{
    HistoryReplayRequest, PositionHistory, ReplayRequest,
    training::{NodeLegality, TrainingHistory, TrainingSnapshot},
    worker::{WorkerBudget, WorkerRatings, work_input_sha256},
};
use chess2gm_domain::{derive_legality, replay, replay_with_history};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const COVERAGE_KEY: &str = "audit:coverage-plan";

pub struct PlanSource<'a> {
    pub snapshot: &'a TrainingSnapshot,
    pub snapshot_sha256: &'a str,
    pub evaluator_manifest_sha256: &'a str,
    pub budget: &'a WorkerBudget,
    pub max_work_units: usize,
}

pub struct ExerciseAssessment<'a> {
    pub rubric_sha256: &'a str,
    pub required_replies: &'a [RequiredReply],
    pub required_human_policy: Option<&'a HumanPolicyContext>,
}

pub struct RequiredReply {
    pub parent_path: Vec<String>,
    pub movement: String,
}

pub struct HumanPolicyContext {
    pub model_sha256: String,
    pub preprocessing_version: String,
    pub ordered_model_fens: Vec<String>,
    pub available_prior_plies: u32,
    pub ratings: WorkerRatings,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidSnapshot,
    InvalidLegalityFacts,
    InvalidJobSettings,
    InvalidExerciseReply,
    PlanBudget,
    InvalidDescriptor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkKind {
    CoveragePlan,
    EnteredNode,
    RequiredReply,
    Rubric,
    HumanPolicy,
}

impl WorkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CoveragePlan => "COVERAGE_PLAN",
            Self::EnteredNode => "ENTERED_NODE",
            Self::RequiredReply => "REQUIRED_REPLY",
            Self::Rubric => "RUBRIC",
            Self::HumanPolicy => "HUMAN_POLICY",
        }
    }
}

#[derive(Debug)]
pub(crate) struct PositionWork {
    pub(crate) node_id: String,
    pub(crate) moves: Vec<String>,
    pub(crate) fen: String,
}

#[derive(Debug)]
enum WorkTarget {
    CoveragePlan,
    EnteredNode(PositionWork),
    RequiredReply(PositionWork),
    Rubric { required_work_sha256: String },
    HumanPolicy,
}

impl WorkTarget {
    fn kind(&self) -> WorkKind {
        match self {
            Self::CoveragePlan => WorkKind::CoveragePlan,
            Self::EnteredNode(_) => WorkKind::EnteredNode,
            Self::RequiredReply(_) => WorkKind::RequiredReply,
            Self::Rubric { .. } => WorkKind::Rubric,
            Self::HumanPolicy => WorkKind::HumanPolicy,
        }
    }
}

#[derive(Debug)]
pub struct PlannedUnit {
    pub coverage_key: String,
    pub input_sha256: String,
    target: WorkTarget,
}

impl PlannedUnit {
    pub fn kind(&self) -> WorkKind {
        self.target.kind()
    }

    pub(crate) fn position(&self) -> Option<&PositionWork> {
        match &self.target {
            WorkTarget::EnteredNode(position) | WorkTarget::RequiredReply(position) => {
                Some(position)
            }
            _ => None,
        }
    }
}

#[derive(Debug)]
struct PlanContext {
    root_fen: String,
    history: TrainingHistory,
    snapshot_sha256: String,
    evaluator_manifest_sha256: String,
    budget: Value,
    rubric_sha256: Option<String>,
    human: Option<Value>,
}

#[derive(Debug)]
pub struct Plan {
    pub plan_sha256: String,
    pub units: Vec<PlannedUnit>,
    pub can_assess: bool,
    context: PlanContext,
}

impl Plan {
    pub fn unit_input(&self, unit: &PlannedUnit) -> Value {
        json!({"workInputSha256":unit.input_sha256,"descriptor":describe(&self.context,&unit.target)})
    }

    pub(crate) fn binding_digests(&self) -> (&str, &str) {
        (
            &self.context.snapshot_sha256,
            &self.context.evaluator_manifest_sha256,
        )
    }

    pub(crate) fn matches_history(&self, snapshot: &TrainingSnapshot) -> bool {
        self.context.root_fen == snapshot.root_fen
            && self.context.history.start_fen == snapshot.history.start_fen
            && self.context.history.moves == snapshot.history.moves
            && self.context.history.completeness == snapshot.history.completeness
    }
}

pub fn plan(
    source: PlanSource<'_>,
    stored_facts: Option<&BTreeMap<String, NodeLegality>>,
    exercise: Option<&ExerciseAssessment<'_>>,
) -> Result<Plan, PlanError> {
    if source.snapshot.lifecycle != "SUBMITTED" {
        return Err(PlanError::InvalidSnapshot);
    }
    source
        .snapshot
        .validate()
        .map_err(|_| PlanError::InvalidSnapshot)?;
    if !valid_hash(source.snapshot_sha256)
        || !valid_hash(source.evaluator_manifest_sha256)
        || source.budget.validate().is_err()
        || exercise.is_some_and(|exercise| !valid_hash(exercise.rubric_sha256))
    {
        return Err(PlanError::InvalidJobSettings);
    }
    let snapshot = source.snapshot;
    let history = PositionHistory {
        start_fen: snapshot.history.start_fen.clone(),
        moves: snapshot.history.moves.clone(),
        completeness: snapshot.history.completeness.clone(),
    };
    let derived = derive_legality(&snapshot.root_fen, &history, &snapshot.nodes)
        .map_err(|_| PlanError::InvalidSnapshot)?;
    if stored_facts.is_some_and(|facts| facts != &derived) {
        return Err(PlanError::InvalidLegalityFacts);
    }
    let facts = stored_facts.unwrap_or(&derived);
    let human = exercise
        .and_then(|exercise| exercise.required_human_policy)
        .map(human_descriptor)
        .transpose()?;
    let mut planner = PlanBuilder {
        max_units: source.max_work_units,
        units: BTreeMap::new(),
        context: PlanContext {
            root_fen: snapshot.root_fen.clone(),
            history: snapshot.history.clone(),
            snapshot_sha256: source.snapshot_sha256.into(),
            evaluator_manifest_sha256: source.evaluator_manifest_sha256.into(),
            budget: json!(source.budget),
            rubric_sha256: exercise.map(|exercise| exercise.rubric_sha256.into()),
            human,
        },
    };
    planner.add(COVERAGE_KEY.into(), WorkTarget::CoveragePlan)?;
    let mut entered: HashMap<Vec<String>, Vec<&str>> = HashMap::new();
    for (node_id, legality) in facts {
        let Some(fen) = &legality.strict_fen else {
            continue;
        };
        let moves = path_to(snapshot, node_id)?;
        entered.entry(moves.clone()).or_default().push(node_id);
        planner.add(
            coverage_key("node", node_id),
            WorkTarget::EnteredNode(PositionWork {
                node_id: node_id.clone(),
                moves,
                fen: fen.clone(),
            }),
        )?;
    }
    if let Some(exercise) = exercise {
        add_replies(&mut planner, &entered, exercise.required_replies, &history)?;
        if planner.context.human.is_some() {
            planner.add("audit:human-policy".into(), WorkTarget::HumanPolicy)?;
        }
        let required_work_sha256 = seal_digest(planner.units.values());
        planner.add(
            "audit:rubric".into(),
            WorkTarget::Rubric {
                required_work_sha256,
            },
        )?;
    }
    Ok(planner.finish(exercise.is_some()))
}

struct PlanBuilder {
    max_units: usize,
    units: BTreeMap<String, PlannedUnit>,
    context: PlanContext,
}

impl PlanBuilder {
    fn add(&mut self, key: String, target: WorkTarget) -> Result<(), PlanError> {
        if self.units.len() >= self.max_units {
            return Err(PlanError::PlanBudget);
        }
        let input_sha256 = digest(&describe(&self.context, &target))?;
        self.units.insert(
            key.clone(),
            PlannedUnit {
                coverage_key: key,
                input_sha256,
                target,
            },
        );
        Ok(())
    }

    fn finish(self, can_assess: bool) -> Plan {
        let units: Vec<_> = self.units.into_values().collect();
        Plan {
            plan_sha256: seal_digest(&units),
            units,
            can_assess,
            context: self.context,
        }
    }
}

fn seal_digest<'a>(units: impl IntoIterator<Item = &'a PlannedUnit>) -> String {
    plan_digest(
        units
            .into_iter()
            .map(|unit| (unit.coverage_key.as_str(), unit.input_sha256.as_str())),
    )
}

pub(super) fn plan_digest<'a>(units: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut seal = Sha256::new();
    seal.update(b"chess2gm.plan.v2\n");
    let mut units: Vec<_> = units.into_iter().collect();
    units.sort_unstable();
    for (key, digest) in units {
        seal.update(key.as_bytes());
        seal.update(b"\n");
        seal.update(digest.as_bytes());
        seal.update(b"\n");
    }
    format!("{:x}", seal.finalize())
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn path_to(
    snapshot: &TrainingSnapshot,
    node_id: &str,
) -> Result<Vec<String>, PlanError> {
    let mut node = snapshot
        .nodes
        .get(node_id)
        .ok_or(PlanError::InvalidSnapshot)?;
    let mut path = Vec::with_capacity(node.ply as usize);
    while node.ply > 0 {
        path.push(node.r#move.clone().ok_or(PlanError::InvalidSnapshot)?);
        let parent_id = node
            .parent_id
            .as_deref()
            .ok_or(PlanError::InvalidSnapshot)?;
        node = snapshot
            .nodes
            .get(parent_id)
            .ok_or(PlanError::InvalidSnapshot)?;
    }
    path.reverse();
    Ok(path)
}

fn add_replies(
    planner: &mut PlanBuilder,
    entered: &HashMap<Vec<String>, Vec<&str>>,
    replies: &[RequiredReply],
    history: &PositionHistory,
) -> Result<(), PlanError> {
    let mut dispatched = BTreeSet::new();
    for reply in replies {
        let Some(nodes) = entered.get(&reply.parent_path) else {
            continue;
        };
        let nodes: Vec<_> = nodes
            .iter()
            .copied()
            .filter(|id| dispatched.insert((*id, reply.movement.as_str())))
            .collect();
        if nodes.is_empty() {
            continue;
        }
        if nodes.len() > planner.max_units.saturating_sub(planner.units.len()) {
            return Err(PlanError::PlanBudget);
        }
        let mut moves = reply.parent_path.clone();
        moves.push(reply.movement.clone());
        let replay = replay_with_history(&HistoryReplayRequest {
            root_fen: planner.context.root_fen.clone(),
            moves: moves.clone(),
            history: PositionHistory {
                start_fen: history.start_fen.clone(),
                moves: history.moves.clone(),
                completeness: history.completeness.clone(),
            },
        })
        .map_err(|_| PlanError::InvalidExerciseReply)?;
        if replay.first_illegal_ply.is_some() {
            return Err(PlanError::InvalidExerciseReply);
        }
        for id in nodes {
            let key = coverage_key("reply", &json!([id, reply.movement]).to_string());
            let target = WorkTarget::RequiredReply(PositionWork {
                node_id: id.into(),
                moves: moves.clone(),
                fen: replay.last_legal_fen.clone(),
            });
            planner.add(key, target)?;
        }
    }
    Ok(())
}

fn human_descriptor(context: &HumanPolicyContext) -> Result<Value, PlanError> {
    if !valid_hash(&context.model_sha256)
        || context.preprocessing_version.is_empty()
        || context.preprocessing_version.encode_utf16().count() > 128
        || context.ordered_model_fens.len() > 256
        || context.ratings.validate().is_err()
        || context.ordered_model_fens.iter().any(|fen| {
            replay(&ReplayRequest {
                root_fen: fen.clone(),
                moves: vec![],
            })
            .is_err()
        })
    {
        return Err(PlanError::InvalidJobSettings);
    }
    Ok(
        json!({"modelSha256":context.model_sha256,"preprocessingVersion":context.preprocessing_version,
        "orderedModelFens":context.ordered_model_fens,"availablePriorPlies":context.available_prior_plies,
        "ratings":context.ratings,"outputKind":"RAW_POLICY"}),
    )
}

fn coverage_key(prefix: &str, identity: &str) -> String {
    format!("{prefix}:{:x}", Sha256::digest(identity.as_bytes()))
}

fn digest(descriptor: &Value) -> Result<String, PlanError> {
    work_input_sha256(&descriptor.to_string()).map_err(|_| PlanError::InvalidDescriptor)
}

fn coverage_descriptor(snapshot: &str, evaluator: &str) -> Value {
    json!({"kind":"COVERAGE_PLAN","inputSha256":snapshot,"evaluatorManifestSha256":evaluator,"rulesVersion":LEGALITY_RULES_VERSION})
}

pub(crate) fn coverage_reservation(
    snapshot: &str,
    evaluator: &str,
) -> Result<(&'static str, Value), PlanError> {
    let descriptor = coverage_descriptor(snapshot, evaluator);
    let work_digest = digest(&descriptor)?;
    Ok((
        COVERAGE_KEY,
        json!({"workInputSha256":work_digest,"descriptor":descriptor}),
    ))
}

fn describe(context: &PlanContext, target: &WorkTarget) -> Value {
    if matches!(target, WorkTarget::CoveragePlan) {
        return coverage_descriptor(&context.snapshot_sha256, &context.evaluator_manifest_sha256);
    }
    let mut descriptor = json!({"kind":target.kind().as_str(),"evaluatorManifestSha256":context.evaluator_manifest_sha256,
        "rootFen":context.root_fen,"history":context.history,"rulesVersion":LEGALITY_RULES_VERSION});
    match target {
        WorkTarget::EnteredNode(position) | WorkTarget::RequiredReply(position) => {
            descriptor["nodeId"] = json!(position.node_id);
            descriptor["movesFromRoot"] = json!(position.moves);
            descriptor["fen"] = json!(position.fen);
            descriptor["budget"] = context.budget.clone();
            if matches!(target, WorkTarget::RequiredReply(_)) {
                descriptor["rubricSha256"] = json!(context.rubric_sha256);
            }
        }
        WorkTarget::Rubric {
            required_work_sha256,
        } => {
            descriptor["rubricSha256"] = json!(context.rubric_sha256);
            descriptor["inputSha256"] = json!(context.snapshot_sha256);
            descriptor["requiredWorkSha256"] = json!(required_work_sha256);
        }
        WorkTarget::HumanPolicy => {
            descriptor["rubricSha256"] = json!(context.rubric_sha256);
            descriptor["inputSha256"] = json!(context.snapshot_sha256);
            descriptor["inference"] = json!(context.human);
            descriptor["fen"] = json!(context.root_fen);
            descriptor["movesFromRoot"] = json!([]);
        }
        WorkTarget::CoveragePlan => {}
    }
    descriptor
}
