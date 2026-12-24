//! Executable V2 capture boundary. Chess semantics are independently replayed by domain.
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(feature = "codegen")]
use {schemars::JsonSchema, ts_rs::TS};
pub(super) fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

// A version 2.0 snapshot must reject these keys even when their value is null.
fn present_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

fn present_response<'de, D: Deserializer<'de>>(d: D) -> Result<Option<SnapshotResponse>, D::Error> {
    SnapshotResponse::deserialize(d).map(Some)
}

const MAX_SAFE: u64 = 9_007_199_254_740_991;

pub fn mode_draws_lines(mode: &str) -> bool {
    mode == "GUIDED"
}

#[cfg(test)]
#[test]
fn mode_line_visibility_matches_contract_fixture() {
    let fixture: BTreeMap<String, bool> =
        serde_json::from_str(include_str!("../fixtures/mode-line-visibility.json")).unwrap();
    for (mode, drawn) in fixture {
        assert_eq!(mode_draws_lines(&mode), drawn, "{mode}");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingHistory {
    pub start_fen: String,
    pub moves: Vec<String>,
    pub completeness: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingQuestion {
    pub option: String,
    pub justification_node_id: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MoveCorruption {
    GhostOrigin,
    PinBreach,
    BlockedRay,
    UnresolvedCheck,
    IllegalGeometry,
    Inherited,
}

impl MoveCorruption {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GhostOrigin => "GHOST_ORIGIN",
            Self::PinBreach => "PIN_BREACH",
            Self::BlockedRay => "BLOCKED_RAY",
            Self::UnresolvedCheck => "UNRESOLVED_CHECK",
            Self::IllegalGeometry => "ILLEGAL_GEOMETRY",
            Self::Inherited => "INHERITED",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeLegality {
    pub strictly_legal: bool,
    pub strict_fen: Option<String>,
    pub first_corruption_ply: Option<u32>,
    pub corruption: Option<MoveCorruption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingNode {
    pub node_id: String,
    #[serde(deserialize_with = "nullable")]
    pub parent_id: Option<String>,
    pub ply: u32,
    pub mode: String,
    #[serde(deserialize_with = "nullable")]
    pub r#move: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub declared_eval: Option<String>,
    pub strictly_legal: bool,
    #[serde(deserialize_with = "nullable")]
    pub strict_fen: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub first_corruption_ply: Option<u32>,
    #[serde(deserialize_with = "nullable")]
    pub corruption: Option<String>,
    pub children: Vec<String>,
    #[cfg_attr(feature = "codegen", ts(type = "number"))]
    pub entered_at_ms: u64,
    pub input: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum SnapshotResponse {
    Tree {},
    ClosedAnswer { answer: SnapshotAnswer },
    MoveSequence { marks: Vec<SnapshotMoveMark> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(
    tag = "type",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SnapshotAnswer {
    Band { band: SnapshotBand },
    Square { square: String },
    Piece { square: String },
    PawnMove { r#move: String },
    Plan { option_id: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SnapshotBand {
    WhiteBetter,
    Equal,
    BlackBetter,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SequenceActor {
    Player,
    Opponent,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SequenceMark {
    Kept,
    Changed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotMoveMark {
    pub node_id: String,
    pub by: SequenceActor,
    #[serde(deserialize_with = "nullable")]
    pub mark: Option<SequenceMark>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "codegen", derive(JsonSchema, TS))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingSnapshot {
    pub schema_version: String,
    pub tree_id: String,
    pub run_id: String,
    pub position_id: String,
    pub mode: String,
    pub lifecycle: String,
    pub root_fen: String,
    pub drill: String,
    pub history: TrainingHistory,
    pub nodes: BTreeMap<String, TrainingNode>,
    pub candidate_ids: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub committed_node_id: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub question: Option<TrainingQuestion>,
    #[cfg_attr(feature = "codegen", ts(type = "number"))]
    pub elapsed_ms: u64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_response"
    )]
    #[cfg_attr(feature = "codegen", ts(optional))]
    pub response: Option<SnapshotResponse>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_nullable"
    )]
    #[cfg_attr(feature = "codegen", ts(optional, type = "string | null"))]
    pub reason_choice_id: Option<Option<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_nullable"
    )]
    #[cfg_attr(feature = "codegen", ts(optional, type = "string | null"))]
    pub free_text_reason: Option<Option<String>>,
}
pub(super) fn id(v: &str) -> bool {
    let length = v.encode_utf16().count();
    (1..=128).contains(&length)
}
fn unique(v: &[String]) -> bool {
    v.iter().collect::<BTreeSet<_>>().len() == v.len()
}
pub(super) fn uci(v: &str) -> bool {
    let b = v.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && [b[0], b[2]].iter().all(|c| (b'a'..=b'h').contains(c))
        && [b[1], b[3]].iter().all(|c| (b'1'..=b'8').contains(c))
        && (b.len() == 4 || b"qrbn".contains(&b[4]))
}
pub(super) fn fen(v: &str) -> bool {
    let f: Vec<_> = v.split(' ').collect();
    if f.len() != 6 || !matches!(f[1], "w" | "b") || v.len() > 160 {
        return false;
    }
    let ranks: Vec<_> = f[0].split('/').collect();
    ranks.len() == 8
        && ranks
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| b"prnbqkPRNBQK12345678".contains(&b)))
        && (f[2] == "-" || (!f[2].is_empty() && f[2].bytes().all(|b| b"KQkq".contains(&b))))
        && (f[3] == "-" || {
            let b = f[3].as_bytes();
            b.len() == 2 && (b'a'..=b'h').contains(&b[0]) && b"36".contains(&b[1])
        })
        && !f[4].is_empty()
        && f[4].bytes().all(|b| b.is_ascii_digit())
        && !f[5].is_empty()
        && f[5].as_bytes()[0] != b'0'
        && f[5].bytes().all(|b| b.is_ascii_digit())
}
impl TrainingSnapshot {
    pub fn validate(&self) -> Result<(), &'static str> {
        let response = match self.schema_version.as_str() {
            "2.0.0"
                if self.response.is_none()
                    && self.reason_choice_id.is_none()
                    && self.free_text_reason.is_none() =>
            {
                None
            }
            "2.1.0" => Some(self.response.as_ref().ok_or("MISSING_RESPONSE")?),
            _ => return Err("INVALID_SNAPSHOT"),
        };
        let move_sequence = matches!(response, Some(SnapshotResponse::MoveSequence { .. }));
        let closed_answer = matches!(response, Some(SnapshotResponse::ClosedAnswer { .. }));
        let submitted_with_choice = self.lifecycle == "SUBMITTED"
            && !(closed_answer || (move_sequence && self.nodes.len() == 1));
        let valid_mode = |v: &str| matches!(v, "GUIDED" | "STANDARD" | "STRICT_OTB");
        if !id(&self.tree_id)
            || !id(&self.run_id)
            || !id(&self.position_id)
            || !valid_mode(&self.mode)
            || !matches!(self.lifecycle.as_str(), "DRAFT" | "SUBMITTED")
            || self.elapsed_ms > MAX_SAFE
            || !fen(&self.root_fen)
            || !(matches!(
                self.drill.as_str(),
                "MIXED"
                    | "NEXT_MOVE"
                    | "FIND_THE_WIN"
                    | "QUESTION"
                    | "RESOURCE_HUNT"
                    | "CLEAN_CONVERSION"
                    | "CHECKPOINT_369"
                    | "TIMED_MIXED_BLOCK"
                    | "ASSISTED_EVAL_BAR"
            ) || (self.drill == "PLAY_OUT" && move_sequence))
            || (self.mode == "STRICT_OTB" && self.drill == "ASSISTED_EVAL_BAR")
            || !fen(&self.history.start_fen)
            || self.history.moves.len() > 4096
            || !self.history.moves.iter().all(|m| uci(m))
            || !matches!(self.history.completeness.as_str(), "COMPLETE" | "PARTIAL")
            || self.nodes.len() > 4096
        {
            return Err("INVALID_SNAPSHOT");
        }
        let root = self.nodes.get("root").ok_or("MISSING_ROOT")?;
        if root.ply != 0 || root.strict_fen.as_deref() != Some(self.root_fen.as_str()) {
            return Err("INVALID_ROOT_NODE");
        }
        for (key, n) in &self.nodes {
            if !id(key)
                || n.node_id != *key
                || n.mode != self.mode
                || n.ply > 256
                || n.entered_at_ms > MAX_SAFE
                || !unique(&n.children)
                || !n.children.iter().all(|s| id(s))
                || !matches!(
                    n.input.as_str(),
                    "ROOT" | "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP" | "VOICE"
                )
                || n.declared_eval
                    .as_deref()
                    .is_some_and(|s| !matches!(s, "+-" | "+/-" | "=" | "-/+" | "-+" | "UNCLEAR"))
                || n.strict_fen.as_deref().is_some_and(|s| !fen(s))
            {
                return Err("INVALID_NODE");
            }
            if n.ply == 0 {
                if n.parent_id.is_some()
                    || n.r#move.is_some()
                    || !n.strictly_legal
                    || n.strict_fen.is_none()
                    || n.first_corruption_ply.is_some()
                    || n.corruption.is_some()
                    || n.input != "ROOT"
                {
                    return Err("INVALID_ROOT_NODE");
                }
            } else if n.parent_id.as_deref().is_none_or(|s| !id(s))
                || n.r#move.as_deref().is_none_or(|s| !uci(s))
                || n.input == "ROOT"
            {
                return Err("INVALID_MOVE_NODE");
            }
            if n.strictly_legal {
                if n.strict_fen.is_none()
                    || n.first_corruption_ply.is_some()
                    || n.corruption.is_some()
                {
                    return Err("INVALID_LEGAL_EVIDENCE");
                }
            } else if n.mode != "STRICT_OTB"
                || n.strict_fen.is_some()
                || n.first_corruption_ply.is_none_or(|p| p == 0 || p > n.ply)
                || n.corruption.as_deref().is_none_or(|s| {
                    !matches!(
                        s,
                        "GHOST_ORIGIN"
                            | "PIN_BREACH"
                            | "BLOCKED_RAY"
                            | "UNRESOLVED_CHECK"
                            | "ILLEGAL_GEOMETRY"
                            | "INHERITED"
                    )
                })
            {
                return Err("INVALID_RELAXED_EVIDENCE");
            }
            if n.mode == "STRICT_OTB" && n.input == "DESTINATION_TAP" {
                return Err("STRICT_INPUT_POLICY");
            }
            if key != "root" {
                let parent = n
                    .parent_id
                    .as_ref()
                    .and_then(|p| self.nodes.get(p))
                    .ok_or("MISSING_PARENT")?;
                if parent.ply + 1 != n.ply
                    || !parent.children.contains(key)
                    || (!parent.strictly_legal
                        && (n.strictly_legal
                            || n.first_corruption_ply != parent.first_corruption_ply))
                {
                    return Err("INVALID_TREE_EDGE");
                }
            }
            for child in &n.children {
                if self
                    .nodes
                    .get(child)
                    .is_none_or(|c| c.parent_id.as_ref() != Some(key))
                {
                    return Err("DANGLING_CHILD");
                }
            }
        }
        if !unique(&self.candidate_ids)
            || self.candidate_ids.len() != root.children.len()
            || root
                .children
                .iter()
                .any(|s| !self.candidate_ids.contains(s))
            || self.candidate_ids.iter().any(|s| {
                !id(s)
                    || self
                        .nodes
                        .get(s)
                        .is_none_or(|n| n.parent_id.as_deref() != Some("root") || n.ply != 1)
            })
            || self
                .committed_node_id
                .as_ref()
                .is_some_and(|s| !self.candidate_ids.contains(s))
        {
            return Err("INVALID_CANDIDATES");
        }
        if submitted_with_choice
            && (self.candidate_ids.is_empty() || self.committed_node_id.is_none())
        {
            return Err("MISSING_COMMITMENT");
        }
        if let Some(q) = &self.question
            && (!matches!(q.option.as_str(), "YES" | "NO" | "A" | "B")
                || !id(&q.justification_node_id))
        {
            return Err("INVALID_QUESTION");
        }
        if submitted_with_choice && self.drill == "QUESTION" {
            let q = self.question.as_ref().ok_or("MISSING_JUSTIFICATION")?;
            let mut n = self
                .nodes
                .get(&q.justification_node_id)
                .ok_or("MISSING_JUSTIFICATION")?;
            if n.ply == 0 {
                return Err("MISSING_JUSTIFICATION");
            }
            while n.ply > 1 {
                n = self
                    .nodes
                    .get(n.parent_id.as_deref().ok_or("INVALID_QUESTION")?)
                    .ok_or("INVALID_QUESTION")?;
            }
            if Some(&n.node_id) != self.committed_node_id.as_ref() {
                return Err("FOREIGN_JUSTIFICATION");
            }
        }
        if let Some(response) = response {
            self.validate_response(response)?;
        }
        Ok(())
    }

    fn validate_response(&self, response: &SnapshotResponse) -> Result<(), &'static str> {
        if self
            .reason_choice_id
            .as_ref()
            .and_then(Option::as_deref)
            .is_some_and(|choice| !id(choice))
            || self
                .free_text_reason
                .as_ref()
                .and_then(Option::as_deref)
                .is_some_and(|reason| reason.encode_utf16().count() > 500)
        {
            return Err("INVALID_REASON");
        }
        match response {
            SnapshotResponse::Tree {} => Ok(()),
            SnapshotResponse::ClosedAnswer { answer } => {
                if self.nodes.len() != 1 || self.question.is_some() || !answer.valid() {
                    return Err("INVALID_CLOSED_ANSWER");
                }
                Ok(())
            }
            SnapshotResponse::MoveSequence { marks } => {
                if marks.len() != self.nodes.len() - 1
                    || self.question.is_some()
                    || self
                        .nodes
                        .values()
                        .any(|node| node.children.len() > 1 || !node.strictly_legal)
                    || marks
                        .iter()
                        .map(|mark| &mark.node_id)
                        .collect::<BTreeSet<_>>()
                        .len()
                        != marks.len()
                    || marks.iter().any(|mark| {
                        self.nodes.get(&mark.node_id).is_none_or(|node| {
                            node.ply == 0
                                || (node.ply % 2 == 1) != (mark.by == SequenceActor::Player)
                                || (mark.by == SequenceActor::Opponent && mark.mark.is_some())
                        })
                    })
                {
                    return Err("INVALID_MOVE_SEQUENCE");
                }
                Ok(())
            }
        }
    }
}

impl SnapshotAnswer {
    pub fn valid(&self) -> bool {
        match self {
            Self::Band { .. } => true,
            Self::Square { square } | Self::Piece { square } => {
                matches!(square.as_bytes(), [b'a'..=b'h', b'1'..=b'8'])
            }
            Self::PawnMove { r#move } => uci(r#move),
            Self::Plan { option_id } => id(option_id),
        }
    }
}
