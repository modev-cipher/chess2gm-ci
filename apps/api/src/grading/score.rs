use std::collections::{BTreeMap, BTreeSet};

use chess2gm_contracts::evidence::GradeV2;

use super::{
    facts::{Facts, ObjectiveFact},
    rubric::{Applicability, RubricAlternative, RubricRights, RubricV2},
};

pub struct ScoreReport {
    pub grade: Option<GradeV2>,
    pub slots: Vec<SlotScore>,
}

pub struct SlotScore {
    pub slot_id: String,
    pub required: bool,
    pub evidence_node_id: String,
    pub result: SlotResult,
}

#[derive(Debug, PartialEq)]
pub enum SlotResult {
    Matched { points: f64, full: bool },
    Unmet,
    NotAssessed(&'static str),
}

pub fn score(rubric: &RubricV2, facts: &Facts) -> Result<ScoreReport, &'static str> {
    rubric.validate()?;
    if rubric.source.rights == RubricRights::Pending {
        return Err("RUBRIC_RIGHTS_PENDING");
    }
    if facts
        .nodes
        .get("root")
        .and_then(|node| node.legal_fen.as_ref())
        .is_none()
    {
        return Err("RUBRIC_ROOT_UNAVAILABLE");
    }
    let tree = VerifiedTree::from_facts(facts);
    let mut slots = Vec::new();
    let mut base_points = 0.0;
    let mut bonus_points = 0.0;
    for item in &rubric.items {
        let mut item_points = 0.0;
        let allocations = std::iter::once((
            item.item_id.as_str(),
            item.recognition_points(),
            item.alternatives.as_slice(),
        ))
        .chain(item.required_defenses.iter().map(|defense| {
            (
                defense.defense_id.as_str(),
                defense.points,
                defense.alternatives.as_slice(),
            )
        }));
        for (id, allocation, alternatives) in allocations {
            let (node, result) = if item.applicability == Applicability::Assessed {
                tree.match_slot(alternatives, allocation)
            } else {
                ("root", SlotResult::NotAssessed("AUTHORED_ITEM_UNASSESSED"))
            };
            item_points += awarded(&result);
            slots.push(SlotScore {
                slot_id: id.into(),
                required: item.required,
                evidence_node_id: node.into(),
                result,
            });
        }
        base_points += item_points.min(item.points);
    }
    for bonus in &rubric.bonus_items {
        let (node, result) = tree.match_slot(&bonus.alternatives, bonus.points);
        bonus_points += awarded(&result);
        slots.push(SlotScore {
            slot_id: bonus.item_id.clone(),
            required: false,
            evidence_node_id: node.into(),
            result,
        });
    }
    if slots
        .iter()
        .any(|slot| matches!(slot.result, SlotResult::NotAssessed(_)))
    {
        return Ok(ScoreReport { grade: None, slots });
    }
    let required = || slots.iter().filter(|slot| slot.required);
    let grade = GradeV2 {
        rubric_id: rubric.rubric_id.clone(),
        rubric_version: rubric.version.clone(),
        max_base_points: rubric.max_base_points,
        base_points,
        bonus_points,
        covered_branches: (required()
            .filter(|slot| matches!(slot.result, SlotResult::Matched { full: true, .. }))
            .count() as u64)
            .try_into()?,
        total_branches: (required().count() as u64).try_into()?,
    };
    grade.validate()?;
    Ok(ScoreReport {
        grade: Some(grade),
        slots,
    })
}

fn awarded(result: &SlotResult) -> f64 {
    if let SlotResult::Matched { points, .. } = result {
        *points
    } else {
        0.0
    }
}

struct VerifiedTree<'a> {
    children: BTreeMap<(&'a str, &'a str), Vec<&'a str>>,
    assessed: BTreeSet<&'a str>,
}

impl<'a> VerifiedTree<'a> {
    fn from_facts(facts: &'a Facts) -> Self {
        let mut tree = Self {
            children: BTreeMap::new(),
            assessed: BTreeSet::new(),
        };
        for (id, node) in facts
            .nodes
            .iter()
            .filter(|(_, node)| node.legal_fen.is_some())
        {
            if let (Some(parent), Some(movement)) =
                (node.parent_node_id.as_deref(), node.movement.as_deref())
            {
                tree.children
                    .entry((parent, movement))
                    .or_default()
                    .push(id);
            }
            if matches!(node.objective, ObjectiveFact::Known(_)) {
                tree.assessed.insert(id);
            }
        }
        for group in &facts.equal_history_groups {
            if group.iter().any(|id| tree.assessed.contains(id.as_str())) {
                tree.assessed.extend(group.iter().map(String::as_str));
            }
        }
        tree
    }

    fn match_slot(
        &self,
        alternatives: &[RubricAlternative],
        allocation: f64,
    ) -> (&'a str, SlotResult) {
        let mut best = None;
        let mut unknown = None;
        let mut missing = ("root", 0);
        for alternative in alternatives {
            match self.match_path(&alternative.moves) {
                PathMatch::Known(node) => {
                    let points = if alternative.moves.len() > 1 {
                        alternative.credit_points.unwrap_or(allocation)
                    } else {
                        0.0
                    };
                    if points == allocation {
                        return (node, SlotResult::Matched { points, full: true });
                    }
                    if best.is_none_or(|(_, awarded)| awarded < points) {
                        best = Some((node, points));
                    }
                }
                PathMatch::Unknown(node) => {
                    unknown.get_or_insert(node);
                }
                PathMatch::Missing(node, depth) if depth > missing.1 => missing = (node, depth),
                PathMatch::Missing(_, _) => {}
            }
        }
        if let Some(node) = unknown {
            (
                node,
                SlotResult::NotAssessed("ALTERNATIVE_WORK_UNAVAILABLE"),
            )
        } else if let Some((node, points)) = best {
            (
                node,
                SlotResult::Matched {
                    points,
                    full: false,
                },
            )
        } else {
            (missing.0, SlotResult::Unmet)
        }
    }

    fn match_path(&self, moves: &[String]) -> PathMatch<'a> {
        let mut level = vec![("root", true)];
        for (depth, movement) in moves.iter().enumerate() {
            let mut children = Vec::new();
            for (parent, known) in &level {
                if let Some(ids) = self.children.get(&(*parent, movement.as_str())) {
                    children.extend(
                        ids.iter()
                            .map(|&id| (id, *known && self.assessed.contains(id))),
                    );
                }
            }
            if children.is_empty() {
                return PathMatch::Missing(level[0].0, depth);
            }
            level = children;
        }
        match level.iter().find(|(_, known)| *known) {
            Some((node, _)) => PathMatch::Known(node),
            None => PathMatch::Unknown(level[0].0),
        }
    }
}

enum PathMatch<'a> {
    Known(&'a str),
    Unknown(&'a str),
    Missing(&'a str, usize),
}
