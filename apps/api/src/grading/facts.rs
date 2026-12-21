use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::{
    DrawState, PositionHistory,
    training::{MoveCorruption, TrainingSnapshot},
    worker::{WorkerResultV2, WorkerStatus, work_input_sha256},
};
use chess2gm_domain::{MoveAttributes, derive_legality, move_attributes};

use crate::audit::{
    evaluator::RecordedWork,
    planner::{Plan, PlannedUnit, WorkKind, path_to},
};

#[derive(Debug, PartialEq, Eq)]
pub enum FactsError {
    InvalidCapture,
    PlanMismatch,
    ResultMismatch,
}

#[derive(Debug)]
pub struct Facts {
    pub nodes: BTreeMap<String, NodeFacts>,
    pub committed_node_id: Option<String>,
    pub required_replies: Vec<RequiredReplyFact>,
    pub equal_history_groups: Vec<Vec<String>>,
}

#[derive(Debug)]
pub struct NodeFacts {
    pub mode: String,
    pub parent_node_id: Option<String>,
    pub ply: u32,
    pub movement: Option<String>,
    pub legal_fen: Option<String>,
    pub board_anchor: String,
    pub corruption: Option<MoveCorruption>,
    pub first_illegal_ply: Option<u32>,
    pub attributes: Option<MoveAttributes>,
    pub declared_verdict: Option<String>,
    pub objective: ObjectiveFact,
}

#[derive(Debug)]
pub struct RequiredReplyFact {
    pub parent_node_id: String,
    pub movement: String,
    pub fen: String,
    pub objective: ObjectiveFact,
}

#[derive(Debug)]
pub enum ObjectiveFact {
    Known(Box<ObjectiveObservation>),
    Unknown,
}

#[derive(Debug)]
pub struct ObjectiveObservation {
    pub result: WorkerResultV2,
    pub draw: Option<DrawState>,
}

pub fn build_facts(
    snapshot: &TrainingSnapshot,
    plan: &Plan,
    recorded: &[RecordedWork],
) -> Result<Facts, FactsError> {
    if snapshot.lifecycle != "SUBMITTED" {
        return Err(FactsError::InvalidCapture);
    }
    snapshot
        .validate()
        .map_err(|_| FactsError::InvalidCapture)?;
    if !plan.matches_history(snapshot) {
        return Err(FactsError::PlanMismatch);
    }
    let mut nodes = capture_facts(snapshot)?;
    let mut results = BTreeMap::new();
    for record in recorded {
        if results
            .insert(record.coverage_key.as_str(), record)
            .is_some()
        {
            return Err(FactsError::ResultMismatch);
        }
    }
    let mut observed_nodes = BTreeSet::new();
    let mut histories: BTreeMap<(&str, &[String]), Vec<String>> = BTreeMap::new();
    let mut required_replies = Vec::new();

    for unit in &plan.units {
        let Some(position) = unit.position() else {
            continue;
        };
        let node = nodes
            .get_mut(&position.node_id)
            .ok_or(FactsError::PlanMismatch)?;
        let fens = node.legal_fen.as_deref().ok_or(FactsError::PlanMismatch)?;
        let path = path_to(snapshot, &position.node_id).map_err(|_| FactsError::PlanMismatch)?;
        let objective =
            objective_fact(plan, unit, results.get(unit.coverage_key.as_str()).copied())?;
        match unit.kind() {
            WorkKind::EnteredNode => {
                if position.fen != fens
                    || position.moves != path
                    || !observed_nodes.insert(&position.node_id)
                {
                    return Err(FactsError::PlanMismatch);
                }
                node.objective = objective;
                histories
                    .entry((&position.fen, &position.moves))
                    .or_default()
                    .push(position.node_id.clone());
            }
            WorkKind::RequiredReply => {
                let Some((movement, parent_path)) = position.moves.split_last() else {
                    return Err(FactsError::PlanMismatch);
                };
                if parent_path != path.as_slice() {
                    return Err(FactsError::PlanMismatch);
                }
                required_replies.push(RequiredReplyFact {
                    parent_node_id: position.node_id.clone(),
                    movement: movement.clone(),
                    fen: position.fen.clone(),
                    objective,
                });
            }
            _ => return Err(FactsError::PlanMismatch),
        }
    }
    if observed_nodes.len()
        != nodes
            .values()
            .filter(|node| node.legal_fen.is_some())
            .count()
    {
        return Err(FactsError::PlanMismatch);
    }
    let equal_history_groups = histories
        .into_values()
        .filter_map(|mut ids| {
            if ids.len() < 2 {
                return None;
            }
            ids.sort_unstable();
            Some(ids)
        })
        .collect();
    Ok(Facts {
        nodes,
        committed_node_id: snapshot.committed_node_id.clone(),
        required_replies,
        equal_history_groups,
    })
}

fn capture_facts(snapshot: &TrainingSnapshot) -> Result<BTreeMap<String, NodeFacts>, FactsError> {
    let history = PositionHistory {
        start_fen: snapshot.history.start_fen.clone(),
        moves: snapshot.history.moves.clone(),
        completeness: snapshot.history.completeness.clone(),
    };
    let legality = derive_legality(&snapshot.root_fen, &history, &snapshot.nodes)
        .map_err(|_| FactsError::InvalidCapture)?;
    let mut capture: Vec<_> = snapshot.nodes.values().collect();
    capture.sort_by_key(|node| node.ply);
    let mut facts: BTreeMap<String, NodeFacts> = BTreeMap::new();
    for node in capture {
        let legal = legality
            .get(&node.node_id)
            .ok_or(FactsError::InvalidCapture)?;
        let parent = node.parent_id.as_ref().and_then(|id| facts.get(id));
        let (anchor, attributes) = if !legal.strictly_legal {
            (
                parent
                    .ok_or(FactsError::InvalidCapture)?
                    .board_anchor
                    .clone(),
                None,
            )
        } else if let Some(parent) = parent {
            let fen = parent
                .legal_fen
                .as_deref()
                .ok_or(FactsError::InvalidCapture)?;
            let movement = node.r#move.as_deref().ok_or(FactsError::InvalidCapture)?;
            let attributes =
                move_attributes(fen, movement).map_err(|_| FactsError::InvalidCapture)?;
            (node.node_id.clone(), Some(attributes))
        } else {
            (node.node_id.clone(), None)
        };
        facts.insert(
            node.node_id.clone(),
            NodeFacts {
                mode: node.mode.clone(),
                parent_node_id: node.parent_id.clone(),
                ply: node.ply,
                movement: node.r#move.clone(),
                legal_fen: legal.strict_fen.clone(),
                board_anchor: anchor,
                corruption: legal.corruption,
                first_illegal_ply: legal.first_corruption_ply,
                attributes,
                declared_verdict: node.declared_eval.clone(),
                objective: ObjectiveFact::Unknown,
            },
        );
    }
    Ok(facts)
}

fn objective_fact(
    plan: &Plan,
    unit: &PlannedUnit,
    record: Option<&RecordedWork>,
) -> Result<ObjectiveFact, FactsError> {
    let Some(record) = record else {
        return Ok(ObjectiveFact::Unknown);
    };
    let digest = work_input_sha256(&record.descriptor.to_string())
        .map_err(|_| FactsError::ResultMismatch)?;
    if record.kind != unit.kind() || digest != unit.input_sha256 {
        return Err(FactsError::ResultMismatch);
    }
    let mut payload = record.payload.clone();
    let draw = payload
        .as_object_mut()
        .and_then(|object| object.remove("drawState"))
        .filter(|draw| !draw.is_null())
        .map(serde_json::from_value::<DrawState>)
        .transpose()
        .map_err(|_| FactsError::ResultMismatch)?;
    let result: WorkerResultV2 = serde_json::from_value::<WorkerResultV2>(payload)
        .map_err(|_| FactsError::ResultMismatch)?;
    result.validate().map_err(|_| FactsError::ResultMismatch)?;
    let (snapshot, evaluator) = plan.binding_digests();
    if result.coverage_key != unit.coverage_key
        || result.work_input_sha256 != unit.input_sha256
        || result.input_sha256 != snapshot
        || result.evaluator_manifest_sha256 != evaluator
    {
        return Err(FactsError::ResultMismatch);
    }
    Ok(
        if matches!(
            result.status,
            WorkerStatus::Complete | WorkerStatus::Terminal
        ) {
            ObjectiveFact::Known(Box::new(ObjectiveObservation { result, draw }))
        } else {
            ObjectiveFact::Unknown
        },
    )
}
