use std::{collections::BTreeSet, sync::Arc};

use super::{Applicability, Detection, Detector, ObservationDetail};
use crate::grading::{
    facts::Facts,
    rubric::{Applicability as RubricApplicability, RubricItem, RubricV2},
};

enum CandidateRule {
    Count,
    CommittedAcceptance,
    RequiredMissing,
}

pub fn rules() -> Vec<Arc<dyn Detector>> {
    vec![
        Arc::new(CandidateRule::Count),
        Arc::new(CandidateRule::CommittedAcceptance),
        Arc::new(CandidateRule::RequiredMissing),
    ]
}

impl Detector for CandidateRule {
    fn id(&self) -> &'static str {
        match self {
            Self::Count => "FIRST_PLY_CANDIDATE_COUNT",
            Self::CommittedAcceptance => "COMMITTED_CANDIDATE_ACCEPTANCE",
            Self::RequiredMissing => "REQUIRED_CANDIDATE_MISSING",
        }
    }

    fn family(&self) -> &'static str {
        "CANDIDATES"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn source_ids(&self) -> &'static [&'static str] {
        match self {
            Self::Count => &["RULE-CAND-01"],
            Self::CommittedAcceptance => &["RULE-CAND-03"],
            Self::RequiredMissing => &["RULE-CAND-02"],
        }
    }

    fn applicable(&self, _: &Facts, _: &str, _: &str) -> Applicability {
        Applicability::Applicable
    }

    fn detect(
        &self,
        facts: &Facts,
        rubric: Option<&RubricV2>,
    ) -> Result<Vec<Detection>, &'static str> {
        if !facts.nodes.contains_key("root") {
            return Err("CANDIDATE_TREE_UNAVAILABLE");
        }
        match self {
            Self::Count => {
                let ids: Vec<_> = facts
                    .nodes
                    .iter()
                    .filter(|(_, node)| node.ply == 1)
                    .map(|(id, _)| id.clone())
                    .collect();
                if ids.is_empty() {
                    return Err("CANDIDATE_TREE_UNAVAILABLE");
                }
                Ok(vec![Detection {
                    detail: Some(ObservationDetail::CandidateCount(ids.len())),
                    evidence_node_ids: ids,
                    blocking_slot: None,
                }])
            }
            Self::CommittedAcceptance => committed_acceptance(facts, authored_items(rubric)?),
            Self::RequiredMissing => required_missing(facts, authored_items(rubric)?),
        }
    }
}

fn authored_items(rubric: Option<&RubricV2>) -> Result<&[RubricItem], &'static str> {
    rubric
        .map(|rubric| rubric.items.as_slice())
        .ok_or("CANDIDATE_RUBRIC_UNAVAILABLE")
}

fn first_moves(item: &RubricItem) -> impl Iterator<Item = &str> {
    item.alternatives
        .iter()
        .filter_map(|alternative| alternative.moves.first().map(String::as_str))
}

fn committed_acceptance(
    facts: &Facts,
    items: &[RubricItem],
) -> Result<Vec<Detection>, &'static str> {
    let committed = facts
        .committed_node_id
        .as_ref()
        .ok_or("COMMITTED_CANDIDATE_UNAVAILABLE")?;
    let node = facts
        .nodes
        .get(committed)
        .filter(|node| node.ply == 1)
        .ok_or("COMMITTED_CANDIDATE_UNAVAILABLE")?;
    let movement = node
        .movement
        .as_deref()
        .ok_or("COMMITTED_CANDIDATE_UNAVAILABLE")?;
    let accepted =
        node.legal_fen.is_some() && items.iter().flat_map(first_moves).any(|mv| mv == movement);
    Ok(vec![Detection {
        evidence_node_ids: vec![committed.clone()],
        blocking_slot: None,
        detail: Some(ObservationDetail::CommittedCandidateAccepted(accepted)),
    }])
}

fn required_missing(facts: &Facts, items: &[RubricItem]) -> Result<Vec<Detection>, &'static str> {
    let entered: BTreeSet<_> = facts
        .nodes
        .values()
        .filter(|node| node.ply == 1 && node.legal_fen.is_some())
        .filter_map(|node| node.movement.as_deref())
        .collect();
    let mut missing = Vec::new();
    for item in items.iter().filter(|item| item.required) {
        if item.applicability == RubricApplicability::NotAssessed {
            return Err("REQUIRED_CANDIDATE_SCOPE_UNAVAILABLE");
        }
        if !first_moves(item).any(|mv| entered.contains(mv)) {
            missing.push(Detection {
                evidence_node_ids: vec!["root".into()],
                blocking_slot: Some(item.item_id.clone()),
                detail: None,
            });
        }
    }
    Ok(missing)
}
