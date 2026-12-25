use std::collections::BTreeSet;

use chess2gm_contracts::{
    evidence::{AuditFault, FaultCode},
    exercise::{AnswerKind, ClosedAnswerType, ExercisePrompt},
    outcome::{FaultFamilyOutcome, FaultFamilyStatus, OutcomeLevel},
    training::{SnapshotAnswer, SnapshotResponse, TrainingSnapshot},
};
use serde::{Deserialize, Deserializer, Serialize};
use unicode_normalization::UnicodeNormalization;

fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::deserialize(d)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReadingResult {
    Agreed,
    Disagreed,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerificationReading {
    pub source_id: String,
    pub result: ReadingResult,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TruthVerification {
    pub verification_id: String,
    pub manifest_sha256: String,
    #[serde(deserialize_with = "nullable")]
    pub depth: Option<u32>,
    #[serde(deserialize_with = "nullable")]
    pub margin_cp: Option<i64>,
    pub readings: Vec<VerificationReading>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AcceptLevel {
    Full,
    Partial,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptSetMember {
    pub r#move: String,
    pub level: AcceptLevel,
    #[serde(deserialize_with = "nullable")]
    pub reason_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoundMoveMember {
    pub r#move: String,
    pub level: AcceptLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreparedLineStep {
    pub accepted: Vec<String>,
    pub tempting: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum KeyTruthDocument {
    PreparedSolution {
        r#move: String,
        #[serde(deserialize_with = "nullable")]
        key_reply: Option<String>,
        verification: TruthVerification,
        explanation: String,
    },
    AcceptSet {
        members: Vec<AcceptSetMember>,
        verification: TruthVerification,
        explanation: String,
    },
    SoundMoves {
        members: Vec<SoundMoveMember>,
        verification: TruthVerification,
        explanation: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        strict: bool,
    },
    PreparedLine {
        steps: Vec<PreparedLineStep>,
        verification: TruthVerification,
        explanation: String,
    },
    KeyedAnswer {
        answer: SnapshotAnswer,
        verification: TruthVerification,
        explanation: String,
    },
    Repertoire {
        expected_moves: Vec<String>,
        verification: TruthVerification,
        explanation: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyGradeError {
    TypeMismatch,
    InvalidDocument,
    InvalidSubmission(&'static str),
}

impl KeyGradeError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TypeMismatch => "ANSWER_KIND_MISMATCH",
            Self::InvalidDocument => "INVALID_EXERCISE_TRUTH",
            Self::InvalidSubmission(code) => code,
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyResult {
    pub decision: OutcomeLevel,
    pub justification: Option<OutcomeLevel>,
    pub faults: Vec<AuditFault>,
    pub fault_families: Vec<FaultFamilyOutcome>,
    pub explanation_key: String,
    pub explanation: String,
    pub accepted_moves: Vec<String>,
    pub key_reply: Option<String>,
    pub correct_answer: Option<SnapshotAnswer>,
}

const MAX_SHOWN_SOUND_MOVES: usize = 5;

impl KeyTruthDocument {
    pub fn verification(&self) -> &TruthVerification {
        match self {
            Self::PreparedSolution { verification, .. }
            | Self::AcceptSet { verification, .. }
            | Self::SoundMoves { verification, .. }
            | Self::PreparedLine { verification, .. }
            | Self::KeyedAnswer { verification, .. }
            | Self::Repertoire { verification, .. } => verification,
        }
    }

    pub fn explanation(&self) -> &str {
        match self {
            Self::PreparedSolution { explanation, .. }
            | Self::AcceptSet { explanation, .. }
            | Self::SoundMoves { explanation, .. }
            | Self::PreparedLine { explanation, .. }
            | Self::KeyedAnswer { explanation, .. }
            | Self::Repertoire { explanation, .. } => explanation,
        }
    }

    pub fn accepted_moves(&self) -> Vec<String> {
        match self {
            Self::PreparedSolution { r#move, .. } => vec![r#move.clone()],
            Self::AcceptSet { members, .. } => {
                members.iter().map(|member| member.r#move.clone()).collect()
            }
            Self::SoundMoves { members, .. } => members
                .iter()
                .filter(|member| member.level == AcceptLevel::Full)
                .take(MAX_SHOWN_SOUND_MOVES)
                .map(|member| member.r#move.clone())
                .collect(),
            Self::PreparedLine { .. } | Self::KeyedAnswer { .. } => Vec::new(),
            Self::Repertoire { expected_moves, .. } => expected_moves.clone(),
        }
    }

    /// The moves a review shows. A sound move the player found is always among them.
    pub fn reviewed_moves(&self, played: Option<&str>) -> Vec<String> {
        let mut moves = self.accepted_moves();
        if let (Self::SoundMoves { members, .. }, Some(played)) = (self, played)
            && !moves.iter().any(|mv| mv == played)
            && members
                .iter()
                .any(|member| member.level == AcceptLevel::Full && member.r#move == played)
        {
            moves.truncate(MAX_SHOWN_SOUND_MOVES - 1);
            moves.push(played.to_owned());
        }
        moves
    }

    pub fn key_reply(&self) -> Option<&str> {
        match self {
            Self::PreparedSolution { key_reply, .. } => key_reply.as_deref(),
            Self::AcceptSet { .. }
            | Self::SoundMoves { .. }
            | Self::PreparedLine { .. }
            | Self::KeyedAnswer { .. }
            | Self::Repertoire { .. } => None,
        }
    }

    pub fn correct_answer(&self) -> Option<&SnapshotAnswer> {
        match self {
            Self::KeyedAnswer { answer, .. } => Some(answer),
            Self::PreparedSolution { .. }
            | Self::AcceptSet { .. }
            | Self::SoundMoves { .. }
            | Self::PreparedLine { .. }
            | Self::Repertoire { .. } => None,
        }
    }

    pub fn validate_for_exercise(
        &self,
        answer_kind: AnswerKind,
        prompt: &ExercisePrompt,
    ) -> Result<(), KeyGradeError> {
        let verification = self.verification();
        if !valid_id(&verification.verification_id)
            || !valid_sha256(&verification.manifest_sha256)
            || verification.depth.is_some_and(|depth| depth == 0)
            || self.explanation().encode_utf16().count() > 4000
        {
            return Err(KeyGradeError::InvalidDocument);
        }
        match self {
            Self::PreparedSolution {
                r#move, key_reply, ..
            } => {
                if !valid_uci(r#move) || key_reply.as_deref().is_some_and(|reply| !valid_uci(reply))
                {
                    return Err(KeyGradeError::InvalidDocument);
                }
                if key_reply.is_some() && answer_kind != AnswerKind::MoveAndReply {
                    return Err(KeyGradeError::InvalidDocument);
                }
                if !matches!(answer_kind, AnswerKind::OnePly | AnswerKind::MoveAndReply) {
                    return Err(KeyGradeError::InvalidDocument);
                }
            }
            Self::AcceptSet { members, .. } => {
                if members.is_empty()
                    || !matches!(
                        answer_kind,
                        AnswerKind::Tree | AnswerKind::OnePly | AnswerKind::MoveAndReply
                    )
                {
                    return Err(KeyGradeError::InvalidDocument);
                }
                let mut seen = BTreeSet::new();
                for member in members {
                    if !valid_uci(&member.r#move) || !seen.insert(&member.r#move) {
                        return Err(KeyGradeError::InvalidDocument);
                    }
                    if let Some(reason_id) = &member.reason_id
                        && (!valid_id(reason_id)
                            || !prompt.reasons.iter().any(|opt| opt.id == *reason_id))
                    {
                        return Err(KeyGradeError::InvalidDocument);
                    }
                }
            }
            Self::SoundMoves {
                members, strict, ..
            } => {
                if answer_kind != AnswerKind::OnePly
                    || !prompt.reasons.is_empty()
                    || !valid_sound_members(members, *strict)
                {
                    return Err(KeyGradeError::InvalidDocument);
                }
            }
            Self::PreparedLine { steps, .. } => {
                if answer_kind != AnswerKind::MoveSequence || !valid_prepared_steps(steps) {
                    return Err(KeyGradeError::InvalidDocument);
                }
            }
            Self::KeyedAnswer { answer, .. } => {
                if answer_kind != AnswerKind::ClosedAnswer || !answer.valid() {
                    return Err(KeyGradeError::InvalidDocument);
                }
                let Some(closed) = &prompt.closed_answer else {
                    return Err(KeyGradeError::InvalidDocument);
                };
                if answer_type(answer) != closed.r#type {
                    return Err(KeyGradeError::TypeMismatch);
                }
                if let SnapshotAnswer::Plan { option_id } = answer
                    && !closed.options.iter().any(|opt| opt.id == *option_id)
                {
                    return Err(KeyGradeError::InvalidDocument);
                }
            }
            Self::Repertoire { expected_moves, .. } => {
                if expected_moves.is_empty()
                    || expected_moves.len() > 64
                    || answer_kind != AnswerKind::OnePly
                {
                    return Err(KeyGradeError::InvalidDocument);
                }
                let mut seen = BTreeSet::new();
                for mv in expected_moves {
                    if !valid_uci(mv) || !seen.insert(mv) {
                        return Err(KeyGradeError::InvalidDocument);
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn validate_free_text_reason(raw: Option<&str>, allowed: bool) -> Result<(), KeyGradeError> {
    let Some(text) = raw else {
        return Ok(());
    };
    if !allowed {
        return Err(KeyGradeError::InvalidSubmission("FREE_TEXT_NOT_ALLOWED"));
    }
    let normalized: String = text.nfc().collect();
    if normalized.chars().count() > 500 || normalized.chars().any(char::is_control) {
        return Err(KeyGradeError::InvalidSubmission("INVALID_FREE_TEXT_REASON"));
    }
    Ok(())
}

pub fn grade(
    document: &KeyTruthDocument,
    snapshot: &TrainingSnapshot,
    verified: bool,
) -> Result<KeyResult, KeyGradeError> {
    let explanation_key = document.verification().verification_id.clone();
    let explanation = document.explanation().to_owned();
    let accepted_moves = document.accepted_moves();
    let correct_answer = document.correct_answer().cloned();

    match document {
        KeyTruthDocument::PreparedSolution {
            r#move, key_reply, ..
        } => {
            if !valid_uci(r#move) || key_reply.as_deref().is_some_and(|reply| !valid_uci(reply)) {
                return Err(KeyGradeError::InvalidDocument);
            }
            if matches!(
                snapshot.response,
                Some(SnapshotResponse::ClosedAnswer { .. } | SnapshotResponse::MoveSequence { .. })
            ) {
                return Err(KeyGradeError::TypeMismatch);
            }
            let (committed_id, committed_move, reply_move) = extract_tree_moves(snapshot, true)?;
            let asks_justification = key_reply.is_some();

            if !verified {
                return Ok(unassessed_result(
                    asks_justification,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    key_reply.clone(),
                    correct_answer,
                ));
            }

            let decision = if committed_move == r#move.as_str() {
                OutcomeLevel::Full
            } else {
                OutcomeLevel::NotYet
            };
            let justification = key_reply.as_deref().map(|expected_reply| {
                if decision == OutcomeLevel::Full && reply_move == Some(expected_reply) {
                    OutcomeLevel::Full
                } else {
                    OutcomeLevel::NotYet
                }
            });

            Ok(assessed_result(
                &committed_id,
                decision,
                justification,
                explanation_key,
                explanation,
                accepted_moves,
                key_reply.clone(),
                correct_answer,
            ))
        }
        KeyTruthDocument::AcceptSet { members, .. } => {
            if members.is_empty() {
                return Err(KeyGradeError::InvalidDocument);
            }
            let mut seen = BTreeSet::new();
            for m in members {
                if !valid_uci(&m.r#move) || !seen.insert(&m.r#move) {
                    return Err(KeyGradeError::InvalidDocument);
                }
            }
            if matches!(
                snapshot.response,
                Some(SnapshotResponse::ClosedAnswer { .. } | SnapshotResponse::MoveSequence { .. })
            ) {
                return Err(KeyGradeError::TypeMismatch);
            }
            let (committed_id, committed_move, _) = extract_tree_moves(snapshot, false)?;
            let player_reason = snapshot
                .reason_choice_id
                .as_ref()
                .and_then(Option::as_deref);
            let asks_justification =
                members.iter().any(|m| m.reason_id.is_some()) || player_reason.is_some();

            if !verified {
                return Ok(unassessed_result(
                    asks_justification,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    None,
                    None,
                ));
            }

            let (decision, justification) =
                if let Some(matched) = members.iter().find(|m| m.r#move == committed_move) {
                    let decision = match matched.level {
                        AcceptLevel::Full => OutcomeLevel::Full,
                        AcceptLevel::Partial => OutcomeLevel::Partial,
                    };
                    let justification = if asks_justification {
                        let matched_reason = matched.reason_id.as_deref().is_some()
                            && matched.reason_id.as_deref() == player_reason;
                        Some(if matched_reason {
                            OutcomeLevel::Full
                        } else {
                            OutcomeLevel::NotYet
                        })
                    } else {
                        None
                    };
                    (decision, justification)
                } else {
                    (
                        OutcomeLevel::NotYet,
                        asks_justification.then_some(OutcomeLevel::NotYet),
                    )
                };

            Ok(assessed_result(
                &committed_id,
                decision,
                justification,
                explanation_key,
                explanation,
                accepted_moves,
                None,
                None,
            ))
        }
        KeyTruthDocument::SoundMoves {
            members, strict, ..
        } => {
            if !valid_sound_members(members, *strict) {
                return Err(KeyGradeError::InvalidDocument);
            }
            if matches!(
                snapshot.response,
                Some(SnapshotResponse::ClosedAnswer { .. } | SnapshotResponse::MoveSequence { .. })
            ) {
                return Err(KeyGradeError::TypeMismatch);
            }
            let (committed_id, committed_move, _) = extract_tree_moves(snapshot, false)?;
            let accepted_moves = document.reviewed_moves(Some(committed_move));
            if !verified {
                return Ok(unassessed_result(
                    false,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    None,
                    None,
                ));
            }
            let decision = members
                .iter()
                .find(|member| member.r#move == committed_move)
                .map_or(OutcomeLevel::NotYet, |member| match member.level {
                    AcceptLevel::Full => OutcomeLevel::Full,
                    AcceptLevel::Partial => OutcomeLevel::Partial,
                });
            Ok(assessed_result(
                &committed_id,
                decision,
                None,
                explanation_key,
                explanation,
                accepted_moves,
                None,
                None,
            ))
        }
        KeyTruthDocument::PreparedLine { .. } => Err(KeyGradeError::TypeMismatch),
        KeyTruthDocument::KeyedAnswer { answer, .. } => {
            if !answer.valid() {
                return Err(KeyGradeError::InvalidDocument);
            }
            let Some(SnapshotResponse::ClosedAnswer { answer: submitted }) = &snapshot.response
            else {
                return Err(KeyGradeError::TypeMismatch);
            };
            if answer_type(answer) != answer_type(submitted) {
                return Err(KeyGradeError::TypeMismatch);
            }
            if !verified {
                return Ok(unassessed_result(
                    false,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    None,
                    correct_answer,
                ));
            }
            let decision = if answer == submitted {
                OutcomeLevel::Full
            } else {
                OutcomeLevel::NotYet
            };
            Ok(assessed_result(
                "root",
                decision,
                None,
                explanation_key,
                explanation,
                accepted_moves,
                None,
                correct_answer,
            ))
        }
        KeyTruthDocument::Repertoire { expected_moves, .. } => {
            if expected_moves.is_empty() || expected_moves.iter().any(|m| !valid_uci(m)) {
                return Err(KeyGradeError::InvalidDocument);
            }
            if matches!(
                snapshot.response,
                Some(SnapshotResponse::ClosedAnswer { .. } | SnapshotResponse::MoveSequence { .. })
            ) {
                return Err(KeyGradeError::TypeMismatch);
            }
            let (committed_id, committed_move, _) = extract_tree_moves(snapshot, false)?;
            if !verified {
                return Ok(unassessed_result(
                    false,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    None,
                    None,
                ));
            }
            if expected_moves.iter().any(|m| m == committed_move) {
                Ok(assessed_result(
                    &committed_id,
                    OutcomeLevel::Full,
                    None,
                    explanation_key,
                    explanation,
                    accepted_moves,
                    None,
                    None,
                ))
            } else {
                Ok(assessed_result(
                    &committed_id,
                    OutcomeLevel::NotYet,
                    None,
                    "not-your-repertoire-move".to_owned(),
                    "Not your repertoire move.".to_owned(),
                    accepted_moves,
                    None,
                    None,
                ))
            }
        }
    }
}

pub(crate) fn unassessed_result(
    asks_justification: bool,
    explanation_key: String,
    explanation: String,
    accepted_moves: Vec<String>,
    key_reply: Option<String>,
    correct_answer: Option<SnapshotAnswer>,
) -> KeyResult {
    let mut fault_families = vec![FaultFamilyOutcome {
        family: "DECISION".into(),
        status: FaultFamilyStatus::NotAssessed,
    }];
    let justification = if asks_justification {
        fault_families.push(FaultFamilyOutcome {
            family: "JUSTIFICATION".into(),
            status: FaultFamilyStatus::NotAssessed,
        });
        Some(OutcomeLevel::NotAssessed)
    } else {
        None
    };
    KeyResult {
        decision: OutcomeLevel::NotAssessed,
        justification,
        faults: Vec::new(),
        fault_families,
        explanation_key,
        explanation,
        accepted_moves,
        key_reply,
        correct_answer,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn assessed_result(
    node_id: &str,
    decision: OutcomeLevel,
    justification: Option<OutcomeLevel>,
    explanation_key: String,
    explanation: String,
    accepted_moves: Vec<String>,
    key_reply: Option<String>,
    correct_answer: Option<SnapshotAnswer>,
) -> KeyResult {
    let mut faults = Vec::new();
    let mut fault_families = vec![FaultFamilyOutcome {
        family: "DECISION".into(),
        status: if decision == OutcomeLevel::Full {
            FaultFamilyStatus::Absent
        } else {
            faults.push(AuditFault {
                fault_id: "decision-not-full".into(),
                code: FaultCode::DecisionNotFull,
                node_id: node_id.to_owned(),
            });
            FaultFamilyStatus::Present
        },
    }];
    if let Some(just) = justification {
        fault_families.push(FaultFamilyOutcome {
            family: "JUSTIFICATION".into(),
            status: if just == OutcomeLevel::Full {
                FaultFamilyStatus::Absent
            } else {
                faults.push(AuditFault {
                    fault_id: "justification-not-full".into(),
                    code: FaultCode::JustificationNotFull,
                    node_id: node_id.to_owned(),
                });
                FaultFamilyStatus::Present
            },
        });
    }
    KeyResult {
        decision,
        justification,
        faults,
        fault_families,
        explanation_key,
        explanation,
        accepted_moves,
        key_reply,
        correct_answer,
    }
}

fn extract_tree_moves(
    snapshot: &TrainingSnapshot,
    require_single_reply: bool,
) -> Result<(String, &str, Option<&str>), KeyGradeError> {
    let committed_id = snapshot
        .committed_node_id
        .as_deref()
        .ok_or(KeyGradeError::InvalidSubmission("MISSING_COMMITMENT"))?;
    let committed_node = snapshot
        .nodes
        .get(committed_id)
        .ok_or(KeyGradeError::InvalidSubmission("MISSING_COMMITMENT"))?;
    let committed_move = committed_node
        .r#move
        .as_deref()
        .ok_or(KeyGradeError::InvalidSubmission("MISSING_COMMITMENT"))?;
    let reply_move = match committed_node.children.as_slice() {
        [] => None,
        [child_id] => snapshot
            .nodes
            .get(child_id)
            .and_then(|node| node.r#move.as_deref()),
        _ if !require_single_reply => None,
        _ => return Err(KeyGradeError::InvalidSubmission("ANSWER_KIND_MISMATCH")),
    };
    Ok((committed_id.to_owned(), committed_move, reply_move))
}

fn answer_type(answer: &SnapshotAnswer) -> ClosedAnswerType {
    match answer {
        SnapshotAnswer::Band { .. } => ClosedAnswerType::Band,
        SnapshotAnswer::Square { .. } => ClosedAnswerType::Square,
        SnapshotAnswer::Piece { .. } => ClosedAnswerType::Piece,
        SnapshotAnswer::PawnMove { .. } => ClosedAnswerType::PawnMove,
        SnapshotAnswer::Plan { .. } => ClosedAnswerType::Plan,
    }
}

fn valid_id(v: &str) -> bool {
    let len = v.encode_utf16().count();
    (1..=128).contains(&len)
}

fn valid_sha256(v: &str) -> bool {
    v.len() == 64
        && v.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_sound_members(members: &[SoundMoveMember], strict: bool) -> bool {
    if members.len() > 64 {
        return false;
    }
    let mut seen = BTreeSet::new();
    let mut full = 0usize;
    for member in members {
        if !valid_uci(&member.r#move) || !seen.insert(&member.r#move) {
            return false;
        }
        if member.level == AcceptLevel::Full {
            full += 1;
        }
    }
    let tolerance = crate::grading::win_chance::SoundTolerance::for_strict(strict);
    full >= tolerance.min_full && tolerance.max_full.is_none_or(|max| full <= max)
}

pub(crate) fn valid_prepared_steps(steps: &[PreparedLineStep]) -> bool {
    if !(1..=8).contains(&steps.len()) {
        return false;
    }
    for (idx, step) in steps.iter().enumerate() {
        let is_last = idx + 1 == steps.len();
        if step.tempting.len() > 3 {
            return false;
        }
        if is_last {
            if !(1..=4).contains(&step.accepted.len()) || step.reply.is_some() {
                return false;
            }
        } else if step.accepted.len() != 1 || step.reply.is_none() {
            return false;
        }
        if step.reply.as_deref().is_some_and(|r| !valid_uci(r)) {
            return false;
        }
        let mut seen = BTreeSet::new();
        for mv in step.accepted.iter().chain(step.tempting.iter()) {
            if !valid_uci(mv) || !seen.insert(mv) {
                return false;
            }
        }
    }
    true
}

fn valid_uci(v: &str) -> bool {
    let b = v.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && [b[0], b[2]].iter().all(|c| (b'a'..=b'h').contains(c))
        && [b[1], b[3]].iter().all(|c| (b'1'..=b'8').contains(c))
        && (b.len() == 4 || b"qrbn".contains(&b[4]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess2gm_contracts::{exercise::TruthSourceType, outcome::OutcomeRecord};
    use serde_json::Value;

    #[test]
    fn six_exemplars_grade_to_their_recorded_outcomes() {
        let exemplars: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../docs/specification/six-skill-exemplars.json"
        ))
        .unwrap();
        for number in [1usize, 2, 5, 6, 7, 12] {
            let entry = &exemplars[number - 1];
            let document: KeyTruthDocument =
                serde_json::from_value(entry["truth"].clone()).expect("truth doc");
            let snapshot: TrainingSnapshot =
                serde_json::from_value(entry["snapshot"].clone()).expect("snapshot");
            let expected: OutcomeRecord =
                serde_json::from_value(entry["outcome"].clone()).expect("outcome");
            let prompt: ExercisePrompt =
                serde_json::from_value(entry["exercise"]["prompt"].clone()).unwrap();
            let answer_kind: AnswerKind =
                serde_json::from_value(entry["exercise"]["answerKind"].clone()).unwrap();

            document
                .validate_for_exercise(answer_kind, &prompt)
                .unwrap();
            let result = grade(&document, &snapshot, true).expect("key grade");
            assert_eq!(result.decision, expected.decision, "exemplar-{number:02}");
            assert_eq!(
                result.justification, expected.justification,
                "exemplar-{number:02}"
            );
            assert_eq!(
                result.fault_families, expected.fault_families,
                "exemplar-{number:02}"
            );
            assert!(result.faults.is_empty());
            assert_ne!(expected.truth_source_type, TruthSourceType::Rubric);
        }
    }

    #[test]
    fn prepared_solution_castling_promotion_and_reply_rules() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/keys/key_cases.json")).unwrap();

        // Exemplar 1 variants: key reply, missing reply, wrong reply, wrong move with key reply.
        let doc1: KeyTruthDocument =
            serde_json::from_value(fixtures["preparedWithReply"]["truth"].clone()).unwrap();
        let snap_full: TrainingSnapshot =
            serde_json::from_value(fixtures["preparedWithReply"]["full"].clone()).unwrap();
        let snap_no_reply: TrainingSnapshot =
            serde_json::from_value(fixtures["preparedWithReply"]["missingReply"].clone()).unwrap();
        let snap_wrong_reply: TrainingSnapshot =
            serde_json::from_value(fixtures["preparedWithReply"]["wrongReply"].clone()).unwrap();
        let snap_wrong_move: TrainingSnapshot =
            serde_json::from_value(fixtures["preparedWithReply"]["wrongMoveWithKeyReply"].clone())
                .unwrap();

        let r_full = grade(&doc1, &snap_full, true).unwrap();
        assert_eq!(
            (r_full.decision, r_full.justification),
            (OutcomeLevel::Full, Some(OutcomeLevel::Full))
        );
        assert!(r_full.faults.is_empty());

        let r_missing = grade(&doc1, &snap_no_reply, true).unwrap();
        assert_eq!(
            (r_missing.decision, r_missing.justification),
            (OutcomeLevel::Full, Some(OutcomeLevel::NotYet))
        );
        assert_eq!(r_missing.faults.len(), 1);
        assert_eq!(r_missing.faults[0].code, FaultCode::JustificationNotFull);
        assert_eq!(r_missing.faults[0].node_id, "n1");

        let r_wrong_rep = grade(&doc1, &snap_wrong_reply, true).unwrap();
        assert_eq!(
            (r_wrong_rep.decision, r_wrong_rep.justification),
            (OutcomeLevel::Full, Some(OutcomeLevel::NotYet))
        );

        let r_wrong_mv = grade(&doc1, &snap_wrong_move, true).unwrap();
        assert_eq!(
            (r_wrong_mv.decision, r_wrong_mv.justification),
            (OutcomeLevel::NotYet, Some(OutcomeLevel::NotYet))
        );
        assert_eq!(r_wrong_mv.faults.len(), 2);
        assert_eq!(r_wrong_mv.faults[0].code, FaultCode::DecisionNotFull);
        assert_eq!(r_wrong_mv.faults[1].code, FaultCode::JustificationNotFull);

        // Castling (UCI e1g1) and promotion (UCI e7e8q) match & unverified check.
        let castle_doc: KeyTruthDocument =
            serde_json::from_value(fixtures["castlingAndPromotion"]["castleTruth"].clone())
                .unwrap();
        let castle_snap: TrainingSnapshot =
            serde_json::from_value(fixtures["castlingAndPromotion"]["castleSnapshot"].clone())
                .unwrap();
        let promo_doc: KeyTruthDocument =
            serde_json::from_value(fixtures["castlingAndPromotion"]["promoTruth"].clone()).unwrap();
        let promo_snap: TrainingSnapshot =
            serde_json::from_value(fixtures["castlingAndPromotion"]["promoSnapshot"].clone())
                .unwrap();

        assert_eq!(
            grade(&castle_doc, &castle_snap, true).unwrap().decision,
            OutcomeLevel::Full
        );
        assert_eq!(
            grade(&promo_doc, &promo_snap, true).unwrap().decision,
            OutcomeLevel::Full
        );
        let unverified = grade(&doc1, &snap_full, false).unwrap();
        assert_eq!(unverified.decision, OutcomeLevel::NotAssessed);
        assert_eq!(unverified.justification, Some(OutcomeLevel::NotAssessed));
        assert!(unverified.faults.is_empty());
        assert!(
            unverified
                .fault_families
                .iter()
                .all(|f| f.status == FaultFamilyStatus::NotAssessed)
        );
    }

    #[test]
    fn accept_set_partial_reason_and_closed_answer_type_mismatch() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/keys/key_cases.json")).unwrap();

        let accept_doc: KeyTruthDocument =
            serde_json::from_value(fixtures["acceptSet"]["truth"].clone()).unwrap();
        let partial_snap: TrainingSnapshot =
            serde_json::from_value(fixtures["acceptSet"]["partialMatch"].clone()).unwrap();
        let outside_with_reason: TrainingSnapshot =
            serde_json::from_value(fixtures["acceptSet"]["outsideWithReason"].clone()).unwrap();

        let r_partial = grade(&accept_doc, &partial_snap, true).unwrap();
        assert_eq!(
            (r_partial.decision, r_partial.justification),
            (OutcomeLevel::Partial, Some(OutcomeLevel::Full))
        );
        assert_eq!(r_partial.faults.len(), 1);
        assert_eq!(r_partial.faults[0].code, FaultCode::DecisionNotFull);

        let r_out = grade(&accept_doc, &outside_with_reason, true).unwrap();
        assert_eq!(
            (r_out.decision, r_out.justification),
            (OutcomeLevel::NotYet, Some(OutcomeLevel::NotYet))
        );
        assert_eq!(r_out.faults.len(), 2);

        // KeyedAnswer mismatch returns TypeMismatch error, never NotYet.
        let keyed_plan_doc: KeyTruthDocument =
            serde_json::from_value(fixtures["keyedAnswer"]["planTruth"].clone()).unwrap();
        let square_snap: TrainingSnapshot =
            serde_json::from_value(fixtures["keyedAnswer"]["squareAnswerSnapshot"].clone())
                .unwrap();
        let plan_snap: TrainingSnapshot =
            serde_json::from_value(fixtures["keyedAnswer"]["planMatchSnapshot"].clone()).unwrap();
        let mut plan_snap_with_text = plan_snap.clone();
        plan_snap_with_text.free_text_reason =
            Some(Some("<b>Free text never alters grading</b>".into()));

        assert_eq!(
            grade(&keyed_plan_doc, &square_snap, true).unwrap_err(),
            KeyGradeError::TypeMismatch
        );
        let r_plan = grade(&keyed_plan_doc, &plan_snap, true).unwrap();
        let r_plan_text = grade(&keyed_plan_doc, &plan_snap_with_text, true).unwrap();
        assert_eq!(r_plan.decision, OutcomeLevel::Full);
        assert_eq!(r_plan.decision, r_plan_text.decision);
        assert_eq!(r_plan.justification, r_plan_text.justification);
        assert_eq!(r_plan.fault_families, r_plan_text.fault_families);

        // Free text validation bounds (Unicode NFC normalization & control char rejection).
        let nfd_at_500 = "e\u{0301}".repeat(500);
        assert!(validate_free_text_reason(Some(&nfd_at_500), true).is_ok());
        assert!(validate_free_text_reason(Some(&"a".repeat(501)), true).is_err());
        assert!(validate_free_text_reason(Some("bad\nline"), true).is_err());
        assert!(validate_free_text_reason(Some("not allowed"), false).is_err());
    }

    #[test]
    fn accept_set_allows_tree_answer_with_multiple_reply_branches() {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/keys/key_cases.json")).unwrap();
        let accept_doc: KeyTruthDocument =
            serde_json::from_value(fixtures["acceptSet"]["truth"].clone()).unwrap();
        let mut snap: TrainingSnapshot =
            serde_json::from_value(fixtures["acceptSet"]["partialMatch"].clone()).unwrap();
        let committed_id = snap.committed_node_id.clone().unwrap();
        let template = snap.nodes[&committed_id].clone();
        for (reply_id, reply_uci) in [("reply-a", "e8d7"), ("reply-b", "e8f8")] {
            let mut reply = template.clone();
            reply.node_id = reply_id.into();
            reply.parent_id = Some(committed_id.clone());
            reply.ply = template.ply + 1;
            reply.r#move = Some(reply_uci.into());
            reply.children.clear();
            snap.nodes.insert(reply_id.into(), reply);
            snap.nodes
                .get_mut(&committed_id)
                .unwrap()
                .children
                .push(reply_id.into());
        }

        let result = grade(&accept_doc, &snap, true).unwrap();
        assert_eq!(result.decision, OutcomeLevel::Partial);
    }

    fn base_verification() -> TruthVerification {
        TruthVerification {
            verification_id: "v-test".into(),
            manifest_sha256: "a".repeat(64),
            depth: Some(18),
            margin_cp: None,
            readings: Vec::new(),
        }
    }

    fn empty_prompt() -> ExercisePrompt {
        ExercisePrompt {
            question: None,
            closed_answer: None,
            reasons: Vec::new(),
            free_text_reason: false,
        }
    }

    fn one_ply_snapshot(mv: &str) -> TrainingSnapshot {
        let fixtures: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/keys/key_cases.json")).unwrap();
        let mut snap: TrainingSnapshot =
            serde_json::from_value(fixtures["acceptSet"]["partialMatch"].clone()).unwrap();
        let cid = snap.committed_node_id.clone().unwrap();
        snap.nodes.get_mut(&cid).unwrap().r#move = Some(mv.into());
        snap
    }

    #[test]
    fn sound_moves_validation_accepted_cap_and_grading() {
        let doc = KeyTruthDocument::SoundMoves {
            members: vec![
                SoundMoveMember {
                    r#move: "e2e4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "d2d4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "g1f3".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "c2c4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "b1c3".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "g2g3".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "a2a3".into(),
                    level: AcceptLevel::Partial,
                },
            ],
            verification: base_verification(),
            explanation: "Quiet choices.".into(),
            strict: false,
        };
        assert!(
            doc.validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_ok()
        );
        assert!(
            doc.validate_for_exercise(AnswerKind::Tree, &empty_prompt())
                .is_err()
        );
        let mut with_reason = empty_prompt();
        with_reason
            .reasons
            .push(chess2gm_contracts::exercise::PromptOption {
                id: "r1".into(),
                text: "reason".into(),
            });
        assert!(
            doc.validate_for_exercise(AnswerKind::OnePly, &with_reason)
                .is_err()
        );
        assert_eq!(
            doc.accepted_moves(),
            vec!["e2e4", "d2d4", "g1f3", "c2c4", "b1c3"]
        );

        let r_full = grade(&doc, &one_ply_snapshot("e2e4"), true).unwrap();
        assert_eq!(
            (r_full.decision, r_full.justification),
            (OutcomeLevel::Full, None)
        );
        assert_eq!(r_full.accepted_moves.len(), 5);
        let r_partial = grade(&doc, &one_ply_snapshot("a2a3"), true).unwrap();
        assert_eq!(
            (r_partial.decision, r_partial.justification),
            (OutcomeLevel::Partial, None)
        );
        let r_not_yet = grade(&doc, &one_ply_snapshot("h2h4"), true).unwrap();
        assert_eq!(
            (r_not_yet.decision, r_not_yet.justification),
            (OutcomeLevel::NotYet, None)
        );

        // Fewer than 3 FULL rejected.
        let too_few = KeyTruthDocument::SoundMoves {
            members: vec![
                SoundMoveMember {
                    r#move: "e2e4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "d2d4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "c2c4".into(),
                    level: AcceptLevel::Partial,
                },
            ],
            verification: base_verification(),
            explanation: "x".into(),
            strict: false,
        };
        assert!(
            too_few
                .validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_err()
        );
    }

    #[test]
    fn sound_moves_strict_validation_grading_and_json_round_trip() {
        let old_json = format!(
            r#"{{"kind":"SOUND_MOVES","members":[{{"move":"e2e4","level":"FULL"}},{{"move":"d2d4","level":"FULL"}},{{"move":"g1f3","level":"FULL"}}],"verification":{{"verificationId":"v-test","manifestSha256":"{}","depth":18,"marginCp":null,"readings":[]}},"explanation":"Quiet."}}"#,
            "a".repeat(64)
        );
        let parsed_old: KeyTruthDocument = serde_json::from_str(&old_json).unwrap();
        assert!(matches!(
            parsed_old,
            KeyTruthDocument::SoundMoves { strict: false, .. }
        ));
        let reserialized = serde_json::to_string(&parsed_old).unwrap();
        assert_eq!(reserialized, old_json);
        assert!(!reserialized.contains("strict"));

        let strict_doc = KeyTruthDocument::SoundMoves {
            members: vec![
                SoundMoveMember {
                    r#move: "e2e4".into(),
                    level: AcceptLevel::Full,
                },
                SoundMoveMember {
                    r#move: "d2d4".into(),
                    level: AcceptLevel::Partial,
                },
            ],
            verification: base_verification(),
            explanation: "Only quiet move.".into(),
            strict: true,
        };
        let strict_json = serde_json::to_string(&strict_doc).unwrap();
        assert!(strict_json.contains(r#""strict":true"#));
        let round_tripped: KeyTruthDocument = serde_json::from_str(&strict_json).unwrap();
        assert_eq!(round_tripped, strict_doc);

        assert!(
            strict_doc
                .validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_ok()
        );
        assert_eq!(
            grade(&strict_doc, &one_ply_snapshot("e2e4"), true)
                .unwrap()
                .decision,
            OutcomeLevel::Full
        );
        assert_eq!(
            grade(&strict_doc, &one_ply_snapshot("d2d4"), true)
                .unwrap()
                .decision,
            OutcomeLevel::Partial
        );
        assert_eq!(
            grade(&strict_doc, &one_ply_snapshot("h2h4"), true)
                .unwrap()
                .decision,
            OutcomeLevel::NotYet
        );

        let full_member = |mv: &str| SoundMoveMember {
            r#move: mv.into(),
            level: AcceptLevel::Full,
        };
        let make_strict = |moves: &[&str]| KeyTruthDocument::SoundMoves {
            members: moves.iter().copied().map(full_member).collect(),
            verification: base_verification(),
            explanation: "x".into(),
            strict: true,
        };
        assert!(
            make_strict(&[])
                .validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_err()
        );
        assert!(
            make_strict(&["e2e4", "d2d4", "g1f3", "c2c4"])
                .validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_ok()
        );
        assert!(
            make_strict(&["e2e4", "d2d4", "g1f3", "c2c4", "b1c3"])
                .validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                .is_err()
        );
    }

    #[test]
    fn prepared_line_validation_lengths_and_grade_type_mismatch() {
        for len in 1..=8 {
            let mut steps = Vec::new();
            for i in 0..len {
                let is_last = i + 1 == len;
                steps.push(PreparedLineStep {
                    accepted: if is_last {
                        vec!["e2e4".into(), "d2d4".into()]
                    } else {
                        vec!["e2e4".into()]
                    },
                    tempting: vec!["c2c4".into()],
                    reply: (!is_last).then(|| "e7e5".into()),
                });
            }
            let doc = KeyTruthDocument::PreparedLine {
                steps,
                verification: base_verification(),
                explanation: "Line.".into(),
            };
            assert!(
                doc.validate_for_exercise(AnswerKind::MoveSequence, &empty_prompt())
                    .is_ok(),
                "len={len}"
            );
            assert!(
                doc.validate_for_exercise(AnswerKind::OnePly, &empty_prompt())
                    .is_err()
            );
            assert_eq!(
                grade(&doc, &one_ply_snapshot("e2e4"), true).unwrap_err(),
                KeyGradeError::TypeMismatch
            );
        }

        // Overlapping tempting/accepted rejected.
        let overlap = KeyTruthDocument::PreparedLine {
            steps: vec![PreparedLineStep {
                accepted: vec!["e2e4".into()],
                tempting: vec!["e2e4".into()],
                reply: None,
            }],
            verification: base_verification(),
            explanation: "Line.".into(),
        };
        assert!(
            overlap
                .validate_for_exercise(AnswerKind::MoveSequence, &empty_prompt())
                .is_err()
        );
    }
}
