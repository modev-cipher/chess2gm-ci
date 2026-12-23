use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

use chess2gm_contracts::{
    evidence::{ObjectiveScoreV2, ScoreBound, ScorePerspective, WinningColor},
    worker::WorkerTerminal,
};
use chess2gm_domain::is_forcing_reply;
use serde_json::{Value, json};

use super::{Applicability, Detection, Detector};
use crate::{
    engine::score::opposite_bound,
    grading::{
        facts::{Facts, NodeFacts, ObjectiveFact},
        rubric::RubricV2,
    },
};

pub struct ForcingReply {
    margin_cp: NonZeroU32,
}

impl ForcingReply {
    pub fn new(margin_cp: NonZeroU32) -> Self {
        Self { margin_cp }
    }
}

impl Detector for ForcingReply {
    fn id(&self) -> &'static str {
        "OMITTED_FORCING_REPLY"
    }

    fn family(&self) -> &'static str {
        "FORCING_REPLY"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn source_ids(&self) -> &'static [&'static str] {
        &["RULE-HOR-01"]
    }

    fn parameters(&self) -> Option<Value> {
        Some(json!({"marginCp": self.margin_cp.get()}))
    }

    fn applicable(&self, facts: &Facts, _: &str, drill: &str) -> Applicability {
        if !facts.required_replies.is_empty() {
            Applicability::Applicable
        } else if drill == "NEXT_MOVE" {
            Applicability::NotApplicable("NO_AUTHORED_CONTINUATION")
        } else {
            Applicability::NotAssessed("NO_REQUIRED_REPLY_EVIDENCE")
        }
    }

    fn detect(&self, facts: &Facts, _: Option<&RubricV2>) -> Result<Vec<Detection>, &'static str> {
        let root_color = facts
            .nodes
            .values()
            .find(|node| node.ply == 0)
            .and_then(|node| node.legal_fen.as_deref())
            .and_then(side_to_move)
            .ok_or("REPLY_BOARD_UNAVAILABLE")?;
        let mut continuations: BTreeMap<&str, Vec<&NodeFacts>> = BTreeMap::new();
        for node in facts.nodes.values().filter(|node| node.legal_fen.is_some()) {
            if let Some(parent) = &node.parent_node_id {
                continuations.entry(parent).or_default().push(node);
            }
        }
        let mut parents = BTreeSet::new();
        for reply in &facts.required_replies {
            let parent = facts
                .nodes
                .get(&reply.parent_node_id)
                .ok_or("REPLY_BOARD_UNAVAILABLE")?;
            if parent.ply % 2 == 0 {
                continue;
            }
            let parent_fen = parent
                .legal_fen
                .as_deref()
                .ok_or("REPLY_BOARD_UNAVAILABLE")?;
            let reply_score = root_score(&reply.objective, &reply.fen, root_color)
                .ok_or("REQUIRED_REPLY_SCORE_UNAVAILABLE")?;
            let children = continuations
                .get(reply.parent_node_id.as_str())
                .map_or(&[][..], Vec::as_slice);
            if children
                .iter()
                .any(|child| child.movement.as_deref() == Some(reply.movement.as_str()))
            {
                continue;
            }
            let baselines = if children.is_empty() {
                std::slice::from_ref(&parent)
            } else {
                children
            };
            if self.proves_loss(baselines, reply_score, root_color)? {
                if !is_forcing_reply(parent_fen, &reply.movement)
                    .map_err(|_| "REPLY_BOARD_UNAVAILABLE")?
                {
                    return Err("DIRECT_THREAT_UNVERIFIED");
                }
                parents.insert(&reply.parent_node_id);
            }
        }
        Ok(parents
            .into_iter()
            .map(|parent| Detection {
                evidence_node_ids: vec![parent.clone()],
                blocking_slot: None,
                detail: None,
            })
            .collect())
    }
}

impl ForcingReply {
    fn proves_loss(
        &self,
        baselines: &[&NodeFacts],
        reply: Score,
        root_color: WinningColor,
    ) -> Result<bool, &'static str> {
        let mut incomplete = false;
        for baseline in baselines {
            let loss = baseline
                .legal_fen
                .as_deref()
                .and_then(|fen| root_score(&baseline.objective, fen, root_color))
                .and_then(|before| loss_exceeds(before, reply, i64::from(self.margin_cp.get())));
            match loss {
                Some(true) => return Ok(true),
                Some(false) => {}
                None => incomplete = true,
            }
        }
        if incomplete {
            Err("REPLY_COMPARISON_UNAVAILABLE")
        } else {
            Ok(false)
        }
    }
}

#[derive(Clone, Copy)]
enum Score {
    Cp(i64, ScoreBound),
    Mate(bool),
}

fn root_score(fact: &ObjectiveFact, fen: &str, root: WinningColor) -> Option<Score> {
    let ObjectiveFact::Known(evidence) = fact else {
        return None;
    };
    match evidence.result.terminal {
        Some(WorkerTerminal::Stalemate | WorkerTerminal::Draw) => {
            return Some(Score::Cp(0, ScoreBound::Exact));
        }
        Some(WorkerTerminal::Checkmate) => return Some(Score::Mate(side_to_move(fen)? != root)),
        None => {}
    }
    match *evidence.result.score.as_ref()? {
        ObjectiveScoreV2::Cp {
            cp,
            perspective: ScorePerspective::White,
            bound,
        } if root == WinningColor::B => Some(Score::Cp(-cp, opposite_bound(bound))),
        ObjectiveScoreV2::Cp { cp, bound, .. } => Some(Score::Cp(cp, bound)),
        ObjectiveScoreV2::Mate {
            winning_color,
            bound: ScoreBound::Exact,
            ..
        } => Some(Score::Mate(winning_color == root)),
        ObjectiveScoreV2::Mate { .. } => None,
    }
}

fn side_to_move(fen: &str) -> Option<WinningColor> {
    match fen.split_whitespace().nth(1)? {
        "w" => Some(WinningColor::W),
        "b" => Some(WinningColor::B),
        _ => None,
    }
}

fn loss_exceeds(before: Score, after: Score, margin: i64) -> Option<bool> {
    match (before, after) {
        (Score::Cp(before, before_bound), Score::Cp(after, after_bound)) => {
            let loss = before.saturating_sub(after);
            if loss > margin
                && before_bound != ScoreBound::Upper
                && after_bound != ScoreBound::Lower
            {
                Some(true)
            } else if loss <= margin
                && before_bound != ScoreBound::Lower
                && after_bound != ScoreBound::Upper
            {
                Some(false)
            } else {
                None
            }
        }
        (Score::Mate(before_wins), Score::Mate(after_wins)) => Some(before_wins && !after_wins),
        (Score::Cp(_, before_bound), Score::Mate(after_wins)) => {
            if after_wins {
                Some(false)
            } else if before_bound == ScoreBound::Upper {
                None
            } else {
                Some(true)
            }
        }
        (Score::Mate(before_wins), Score::Cp(_, after_bound)) => {
            if !before_wins {
                Some(false)
            } else if after_bound == ScoreBound::Lower {
                None
            } else {
                Some(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss_exceeds_handles_mate_vs_cp_transitions_and_bounds() {
        assert_eq!(
            loss_exceeds(Score::Cp(50, ScoreBound::Exact), Score::Mate(false), 140),
            Some(true)
        );
        assert_eq!(
            loss_exceeds(Score::Cp(50, ScoreBound::Upper), Score::Mate(false), 140),
            None
        );
        assert_eq!(
            loss_exceeds(Score::Cp(50, ScoreBound::Exact), Score::Mate(true), 140),
            Some(false)
        );
        assert_eq!(
            loss_exceeds(Score::Mate(true), Score::Cp(80, ScoreBound::Exact), 140),
            Some(true)
        );
        assert_eq!(
            loss_exceeds(Score::Mate(true), Score::Cp(80, ScoreBound::Lower), 140),
            None
        );
        assert_eq!(
            loss_exceeds(Score::Mate(false), Score::Cp(0, ScoreBound::Exact), 140),
            Some(false)
        );
    }
}
