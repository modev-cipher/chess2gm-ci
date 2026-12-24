use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Deserializer};

use crate::{
    evidence::sha,
    training::{id, uci},
};

type Validation = Result<(), &'static str>;

macro_rules! rubric_enum {
    ($name:ident { $($(#[$variant_attr:meta])* $variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name { $($(#[$variant_attr])* $variant),+ }
    };
}

rubric_enum!(RubricGoal {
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
rubric_enum!(DrawClaimPolicy { OptimalClaim });
rubric_enum!(TranspositionPolicy {
    ExactHistory,
    RulesEquivalent
});
rubric_enum!(Applicability {
    Assessed,
    NotAssessed
});
rubric_enum!(RubricRights {
    Synthetic,
    Usable,
    Pending
});
rubric_enum!(AssessmentCapability {
    Objective,
    HumanPolicy,
    Tablebase
});
rubric_enum!(YesNoAnswer { Yes, No });
rubric_enum!(AbAnswer { A, B });

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum TrainingSide {
    #[serde(rename = "w")]
    White,
    #[serde(rename = "b")]
    Black,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RubricV2 {
    pub rubric_id: String,
    pub version: String,
    pub position_id: String,
    pub training_side: TrainingSide,
    pub goal: RubricGoal,
    pub draw_claim_policy: DrawClaimPolicy,
    pub max_base_points: f64,
    pub items: Vec<RubricItem>,
    pub source: RubricSource,
    #[serde(default)]
    pub partial_decision_moves: Vec<String>,
    #[serde(default)]
    pub bonus_items: Vec<BonusItem>,
    #[serde(default, deserialize_with = "optional")]
    pub assessment_scope: Option<AssessmentScope>,
    #[serde(default, deserialize_with = "optional")]
    pub question: Option<QuestionBinding>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RubricAlternative {
    pub moves: Vec<String>,
    pub verification_digest: String,
    #[serde(default, deserialize_with = "optional")]
    pub credit_points: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RubricItem {
    pub item_id: String,
    pub points: f64,
    pub required: bool,
    pub alternatives: Vec<RubricAlternative>,
    #[serde(default)]
    pub required_defenses: Vec<DefenseSlot>,
    pub transposition_policy: TranspositionPolicy,
    pub applicability: Applicability,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefenseSlot {
    pub defense_id: String,
    pub points: f64,
    pub alternatives: Vec<RubricAlternative>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BonusItem {
    pub item_id: String,
    pub points: f64,
    pub alternatives: Vec<RubricAlternative>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RubricSource {
    pub source_id: String,
    pub rights: RubricRights,
    pub locator: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssessmentScope {
    pub required_capabilities: Vec<AssessmentCapability>,
    pub required_rule_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum QuestionBinding {
    YesNo {
        proposition: String,
        candidate: String,
        expected: YesNoAnswer,
        proof_slot_ids: Vec<String>,
        replacement_required: bool,
    },
    #[serde(rename = "A_B")]
    Ab {
        proposition: String,
        a_move: String,
        b_move: String,
        expected: AbAnswer,
        proof_slot_ids: Vec<String>,
        replacement_required: bool,
    },
}

impl RubricItem {
    pub fn recognition_points(&self) -> f64 {
        self.points
            - self
                .required_defenses
                .iter()
                .map(|slot| slot.points)
                .sum::<f64>()
    }
}

impl QuestionBinding {
    pub fn candidates(&self) -> impl Iterator<Item = &str> {
        match self {
            Self::YesNo { candidate, .. } => [Some(candidate.as_str()), None],
            Self::Ab { a_move, b_move, .. } => [Some(a_move.as_str()), Some(b_move.as_str())],
        }
        .into_iter()
        .flatten()
    }

    fn validate(&self, required: &HashMap<&str, &[RubricAlternative]>) -> Validation {
        let (proposition, proof, anchor) = match self {
            Self::YesNo {
                proposition,
                proof_slot_ids,
                candidate,
                ..
            } => (proposition, proof_slot_ids, candidate),
            Self::Ab {
                proposition,
                proof_slot_ids,
                a_move,
                b_move,
                expected,
                ..
            } => (
                proposition,
                proof_slot_ids,
                if *expected == AbAnswer::A {
                    a_move
                } else {
                    b_move
                },
            ),
        };
        if !(1..=300).contains(&proposition.encode_utf16().count())
            || !(1..=4096).contains(&proof.len())
            || !unique(proof)
            || !proof.iter().all(|key| {
                required.get(key.as_str()).is_some_and(|alternatives| {
                    alternatives
                        .iter()
                        .any(|alternative| alternative.moves.first() == Some(anchor))
                })
            })
            || !self.candidates().all(uci)
            || matches!(self, Self::Ab { a_move, b_move, .. } if a_move == b_move)
        {
            return Err("INVALID_QUESTION_BINDING");
        }
        Ok(())
    }
}

impl RubricV2 {
    pub fn validate(&self) -> Validation {
        if ![
            &self.rubric_id,
            &self.version,
            &self.position_id,
            &self.source.source_id,
        ]
        .into_iter()
        .all(|value| id(value))
            || self.source.locator.encode_utf16().count() > 512
            || !(1..=4096).contains(&self.items.len())
            || self.bonus_items.len() > 4096
            || !self.items.iter().any(|item| item.required)
            || !self.max_base_points.is_finite()
            || self.max_base_points <= 0.0
            || self.items.iter().map(|item| item.points).sum::<f64>() > self.max_base_points
            || !self
                .bonus_items
                .iter()
                .map(|item| item.points)
                .sum::<f64>()
                .is_finite()
        {
            return Err("INVALID_RUBRIC_BOUNDS");
        }

        let mut all = HashSet::new();
        let mut required = HashMap::new();
        for item in &self.items {
            if !id(&item.item_id) || !all.insert(item.item_id.as_str()) {
                return Err("INVALID_RUBRIC_SLOT_ID");
            }
            if item.required {
                required.insert(item.item_id.as_str(), item.alternatives.as_slice());
            }
            if !points(item.points) || item.required_defenses.len() > 218 {
                return Err("INVALID_RUBRIC_POINTS");
            }
            for slot in &item.required_defenses {
                if !id(&slot.defense_id) || !all.insert(slot.defense_id.as_str()) {
                    return Err("INVALID_RUBRIC_SLOT_ID");
                }
                if item.required {
                    required.insert(slot.defense_id.as_str(), slot.alternatives.as_slice());
                }
                alternatives(&slot.alternatives, slot.points)?;
            }
            alternatives(&item.alternatives, item.recognition_points())?;
        }
        for item in &self.bonus_items {
            if !id(&item.item_id) || !all.insert(item.item_id.as_str()) {
                return Err("INVALID_RUBRIC_SLOT_ID");
            }
            alternatives(&item.alternatives, item.points)?;
        }
        if let Some(scope) = &self.assessment_scope
            && (!unique(&scope.required_capabilities)
                || scope.required_rule_ids.len() > 4096
                || !unique(&scope.required_rule_ids)
                || !scope.required_rule_ids.iter().all(|rule| id(rule)))
        {
            return Err("INVALID_ASSESSMENT_SCOPE");
        }
        if self.partial_decision_moves.len() > 218
            || !unique(&self.partial_decision_moves)
            || (self.goal == RubricGoal::Question && !self.partial_decision_moves.is_empty())
            || !self.partial_decision_moves.iter().all(|candidate| {
                self.items
                    .iter()
                    .flat_map(|item| &item.alternatives)
                    .any(|alternative| alternative.moves.first() == Some(candidate))
            })
        {
            return Err("INVALID_PARTIAL_DECISION_MOVES");
        }
        match (self.goal, &self.question) {
            (RubricGoal::Question, Some(question)) => question.validate(&required),
            (RubricGoal::Question, None) | (_, Some(_)) => Err("INVALID_QUESTION_BINDING"),
            (_, None) => Ok(()),
        }
    }

    pub fn alternatives(&self) -> impl Iterator<Item = &RubricAlternative> {
        self.items
            .iter()
            .flat_map(|item| {
                item.alternatives.iter().chain(
                    item.required_defenses
                        .iter()
                        .flat_map(|slot| &slot.alternatives),
                )
            })
            .chain(self.bonus_items.iter().flat_map(|item| &item.alternatives))
    }
}

fn points(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn alternatives(values: &[RubricAlternative], ceiling: f64) -> Validation {
    if !points(ceiling)
        || !(1..=218).contains(&values.len())
        || values.iter().any(|value| {
            !(1..=256).contains(&value.moves.len())
                || !value.moves.iter().all(|movement| uci(movement))
                || !sha(&value.verification_digest)
                || value
                    .credit_points
                    .is_some_and(|credit| !points(credit) || credit > ceiling)
        })
    {
        return Err("INVALID_RUBRIC_ALTERNATIVE");
    }
    Ok(())
}

fn unique<T: Eq + std::hash::Hash>(values: &[T]) -> bool {
    values.iter().collect::<HashSet<_>>().len() == values.len()
}

fn optional<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}
