use std::fmt;

use chess2gm_contracts::{
    ReplayRequest, Terminal,
    outcome::OutcomeLevel,
    training::{SnapshotResponse, TrainingSnapshot},
};
use chess2gm_domain::replay;

use crate::{
    grading::key::{
        KeyGradeError, KeyResult, KeyTruthDocument, PreparedLineStep, assessed_result,
        unassessed_result, valid_prepared_steps,
    },
    storage::immediate::{ImmediateExercise, KeyGrader},
};

pub const POLICY: &str = "line-play-1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineVerdict {
    Right,
    Tempting,
    Wrong,
}

impl LineVerdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Right => "RIGHT",
            Self::Tempting => "TEMPTING",
            Self::Wrong => "WRONG",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "RIGHT" => Some(Self::Right),
            "TEMPTING" => Some(Self::Tempting),
            "WRONG" => Some(Self::Wrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayedMove {
    pub sequence: u8,
    pub step: u8,
    pub uci: String,
    pub verdict: LineVerdict,
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineState {
    pub step_index: usize,
    pub had_tempting: bool,
    pub blocked_move: Option<String>,
    pub chain: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineTurn {
    Continue { reply: String },
    TryAgain,
    AlreadyTried,
    Finished { decision: OutcomeLevel },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineError {
    InvalidSteps,
    SequenceGap,
    WrongStep,
    MoveAfterWrong,
    MultipleTempting,
    RightOnLastStep,
    ReplyMismatch,
    InvalidPosition,
}

impl LineError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidSteps => "INVALID_LINE_STEPS",
            Self::SequenceGap => "LINE_SEQUENCE_GAP",
            Self::WrongStep => "LINE_WRONG_STEP",
            Self::MoveAfterWrong => "LINE_MOVE_AFTER_WRONG",
            Self::MultipleTempting => "LINE_MULTIPLE_TEMPTING",
            Self::RightOnLastStep => "LINE_RIGHT_ON_LAST_STEP",
            Self::ReplyMismatch => "LINE_REPLY_MISMATCH",
            Self::InvalidPosition => "INVALID_LINE_POSITION",
        }
    }
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for LineError {}

pub fn state(steps: &[PreparedLineStep], played: &[PlayedMove]) -> Result<LineState, LineError> {
    if !valid_prepared_steps(steps) {
        return Err(LineError::InvalidSteps);
    }

    let mut step_index = 0usize;
    let mut had_tempting = false;
    let mut blocked_move: Option<String> = None;
    let mut chain = Vec::new();
    let mut ended_by_wrong = false;

    for (idx, row) in played.iter().enumerate() {
        if usize::from(row.sequence) != idx + 1 {
            return Err(LineError::SequenceGap);
        }
        if ended_by_wrong {
            return Err(LineError::MoveAfterWrong);
        }
        if usize::from(row.step) != step_index + 1 {
            return Err(LineError::WrongStep);
        }

        let step = &steps[step_index];
        let is_last = step_index + 1 == steps.len();

        match row.verdict {
            LineVerdict::Right => {
                if is_last {
                    return Err(LineError::RightOnLastStep);
                }
                if row.reply != step.reply {
                    return Err(LineError::ReplyMismatch);
                }
                let reply = step.reply.as_deref().ok_or(LineError::InvalidSteps)?;
                chain.push(row.uci.clone());
                chain.push(reply.to_owned());
                step_index += 1;
                blocked_move = None;
            }
            LineVerdict::Tempting => {
                if had_tempting {
                    return Err(LineError::MultipleTempting);
                }
                if row.reply.is_some() {
                    return Err(LineError::ReplyMismatch);
                }
                had_tempting = true;
                blocked_move = Some(row.uci.clone());
            }
            LineVerdict::Wrong => {
                if row.reply.is_some() {
                    return Err(LineError::ReplyMismatch);
                }
                ended_by_wrong = true;
                blocked_move = None;
            }
        }
    }

    Ok(LineState {
        step_index,
        had_tempting,
        blocked_move,
        chain,
    })
}

pub fn judge(
    root_fen: &str,
    steps: &[PreparedLineStep],
    played: &[PlayedMove],
    uci: &str,
) -> Result<(Option<LineVerdict>, LineTurn), LineError> {
    let current = state(steps, played)?;
    if played
        .last()
        .is_some_and(|row| row.verdict == LineVerdict::Wrong)
    {
        return Err(LineError::MoveAfterWrong);
    }

    if current.blocked_move.as_deref() == Some(uci) {
        return Ok((None, LineTurn::AlreadyTried));
    }

    let mut moves = current.chain;
    moves.push(uci.to_owned());
    let submitted_ply = moves.len();
    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves,
    })
    .map_err(|_| LineError::InvalidPosition)?;

    if let Some(illegal_ply) = replayed.first_illegal_ply {
        if illegal_ply < submitted_ply {
            return Err(LineError::InvalidPosition);
        }
        return Ok((
            Some(LineVerdict::Wrong),
            LineTurn::Finished {
                decision: OutcomeLevel::NotYet,
            },
        ));
    }

    let finish_decision = if current.had_tempting {
        OutcomeLevel::Partial
    } else {
        OutcomeLevel::Full
    };

    if replayed.terminal == Terminal::Checkmate {
        return Ok((
            Some(LineVerdict::Right),
            LineTurn::Finished {
                decision: finish_decision,
            },
        ));
    }

    let step = &steps[current.step_index];
    let is_last = current.step_index + 1 == steps.len();
    let is_accepted = step.accepted.iter().any(|mv| mv == uci);
    let is_tempting = step.tempting.iter().any(|mv| mv == uci);

    if is_accepted && !is_last {
        let reply = step.reply.clone().ok_or(LineError::InvalidSteps)?;
        return Ok((Some(LineVerdict::Right), LineTurn::Continue { reply }));
    }
    if is_accepted && is_last {
        return Ok((
            Some(LineVerdict::Right),
            LineTurn::Finished {
                decision: finish_decision,
            },
        ));
    }
    if is_tempting && !current.had_tempting {
        return Ok((Some(LineVerdict::Tempting), LineTurn::TryAgain));
    }
    if is_tempting && current.had_tempting {
        return Ok((
            Some(LineVerdict::Tempting),
            LineTurn::Finished {
                decision: OutcomeLevel::Partial,
            },
        ));
    }

    Ok((
        Some(LineVerdict::Wrong),
        LineTurn::Finished {
            decision: OutcomeLevel::NotYet,
        },
    ))
}

pub struct LineGrader {
    pub decision: OutcomeLevel,
}

impl KeyGrader for LineGrader {
    fn grader_version(&self) -> &'static str {
        POLICY
    }

    fn grade_snapshot(
        &self,
        exercise: &ImmediateExercise,
        snapshot: &TrainingSnapshot,
    ) -> Result<KeyResult, KeyGradeError> {
        let document: KeyTruthDocument = serde_json::from_value(exercise.truth.clone())
            .map_err(|_| KeyGradeError::InvalidDocument)?;
        let KeyTruthDocument::PreparedLine {
            steps,
            verification,
            explanation,
        } = document
        else {
            return Err(KeyGradeError::TypeMismatch);
        };
        if !valid_prepared_steps(&steps) {
            return Err(KeyGradeError::InvalidDocument);
        }
        if !matches!(
            snapshot.response,
            Some(SnapshotResponse::MoveSequence { .. })
        ) {
            return Err(KeyGradeError::TypeMismatch);
        }
        if !exercise.verified || self.decision == OutcomeLevel::NotAssessed {
            return Ok(unassessed_result(
                false,
                verification.verification_id,
                explanation,
                Vec::new(),
                None,
                None,
            ));
        }
        let first = &steps[0];
        let node_id = snapshot
            .nodes
            .values()
            .max_by_key(|n| n.ply)
            .map_or("root", |n| n.node_id.as_str());
        Ok(assessed_result(
            node_id,
            self.decision,
            None,
            verification.verification_id,
            explanation,
            first.accepted.clone(),
            first.reply.clone(),
            None,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const TWO_MATES_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/3QR1K1 w - - 0 1";
    const EARLY_MATE_FEN: &str = "6k1/5ppp/8/8/8/5Q2/5PPP/3R2K1 w - - 0 1";

    fn step(accepted: &[&str], tempting: &[&str], reply: Option<&str>) -> PreparedLineStep {
        PreparedLineStep {
            accepted: accepted.iter().map(|s| (*s).to_owned()).collect(),
            tempting: tempting.iter().map(|s| (*s).to_owned()).collect(),
            reply: reply.map(str::to_owned),
        }
    }

    fn played(
        sequence: u8,
        step: u8,
        uci: &str,
        verdict: LineVerdict,
        reply: Option<&str>,
    ) -> PlayedMove {
        PlayedMove {
            sequence,
            step,
            uci: uci.to_owned(),
            verdict,
            reply: reply.map(str::to_owned),
        }
    }

    #[test]
    fn verdict_as_str_and_parse_round_trip() {
        for (verdict, label) in [
            (LineVerdict::Right, "RIGHT"),
            (LineVerdict::Tempting, "TEMPTING"),
            (LineVerdict::Wrong, "WRONG"),
        ] {
            assert_eq!(verdict.as_str(), label);
            assert_eq!(LineVerdict::parse(label), Some(verdict));
        }
        assert_eq!(LineVerdict::parse("right"), None);
        assert_eq!(LineVerdict::parse("OTHER"), None);
        assert_eq!(POLICY, "line-play-1");
    }

    #[test]
    fn rule_a_same_tempting_twice_returns_already_tried_without_verdict() {
        let steps = vec![
            step(&["e2e4"], &["d2d4"], Some("e7e5")),
            step(&["g1f3"], &[], None),
        ];
        let history = vec![played(1, 1, "d2d4", LineVerdict::Tempting, None)];
        let got = judge(START_FEN, &steps, &history, "d2d4").unwrap();
        assert_eq!(got, (None, LineTurn::AlreadyTried));

        let st = state(&steps, &history).unwrap();
        assert_eq!(st.step_index, 0);
        assert!(st.had_tempting);
        assert_eq!(st.blocked_move.as_deref(), Some("d2d4"));
        assert!(st.chain.is_empty());
    }

    #[test]
    fn rule_b_illegal_move_returns_wrong_not_yet() {
        let steps = vec![step(&["e2e4"], &[], None)];
        let got = judge(START_FEN, &steps, &[], "e2e5").unwrap();
        assert_eq!(
            got,
            (
                Some(LineVerdict::Wrong),
                LineTurn::Finished {
                    decision: OutcomeLevel::NotYet
                }
            )
        );
        let malformed = judge(START_FEN, &steps, &[], "not-uci").unwrap();
        assert_eq!(
            malformed,
            (
                Some(LineVerdict::Wrong),
                LineTurn::Finished {
                    decision: OutcomeLevel::NotYet
                }
            )
        );
    }

    #[test]
    fn rule_c_different_mate_at_early_step_wins_and_respects_prior_tempting() {
        let steps = vec![
            step(&["g2g3"], &["h2h3"], Some("h7h6")),
            step(&["f3a8"], &[], None),
        ];
        assert_eq!(
            judge(EARLY_MATE_FEN, &steps, &[], "d1d8").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Full
                }
            )
        );

        let after_tempting = vec![played(1, 1, "h2h3", LineVerdict::Tempting, None)];
        assert_eq!(
            judge(EARLY_MATE_FEN, &steps, &after_tempting, "d1d8").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Partial
                }
            )
        );

        let two_mate_steps = vec![step(&["d1d8"], &[], None)];
        assert_eq!(
            judge(TWO_MATES_FEN, &two_mate_steps, &[], "e1e8").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Full
                }
            )
        );
    }

    #[test]
    fn one_step_line_rules_e_f_h() {
        let steps = vec![step(&["e2e4", "d2d4"], &["c2c4"], None)];

        assert_eq!(
            judge(START_FEN, &steps, &[], "e2e4").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Full
                }
            )
        );
        assert_eq!(
            judge(START_FEN, &steps, &[], "d2d4").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Full
                }
            )
        );
        assert_eq!(
            judge(START_FEN, &steps, &[], "c2c4").unwrap(),
            (Some(LineVerdict::Tempting), LineTurn::TryAgain)
        );
        assert_eq!(
            judge(START_FEN, &steps, &[], "a2a3").unwrap(),
            (
                Some(LineVerdict::Wrong),
                LineTurn::Finished {
                    decision: OutcomeLevel::NotYet
                }
            )
        );
    }

    #[test]
    fn tempting_then_right_is_partial_and_tempting_then_wrong_is_not_yet() {
        let steps = vec![
            step(&["e2e4"], &["d2d4"], Some("e7e5")),
            step(&["g1f3"], &[], None),
        ];
        let after_tempting = vec![played(1, 1, "d2d4", LineVerdict::Tempting, None)];

        assert_eq!(
            judge(START_FEN, &steps, &after_tempting, "e2e4").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Continue {
                    reply: "e7e5".into()
                }
            )
        );

        let step2_history = vec![
            played(1, 1, "d2d4", LineVerdict::Tempting, None),
            played(2, 1, "e2e4", LineVerdict::Right, Some("e7e5")),
        ];
        let st2 = state(&steps, &step2_history).unwrap();
        assert_eq!(st2.step_index, 1);
        assert!(st2.had_tempting);
        assert_eq!(st2.blocked_move, None);
        assert_eq!(st2.chain, vec!["e2e4", "e7e5"]);

        assert_eq!(
            judge(START_FEN, &steps, &step2_history, "g1f3").unwrap(),
            (
                Some(LineVerdict::Right),
                LineTurn::Finished {
                    decision: OutcomeLevel::Partial
                }
            )
        );
        assert_eq!(
            judge(START_FEN, &steps, &after_tempting, "a2a3").unwrap(),
            (
                Some(LineVerdict::Wrong),
                LineTurn::Finished {
                    decision: OutcomeLevel::NotYet
                }
            )
        );
    }

    #[test]
    fn tempting_at_step_1_then_different_tempting_at_step_3_ends_partial() {
        let steps = vec![
            step(&["e2e4"], &["d2d4"], Some("e7e5")),
            step(&["g1f3"], &[], Some("b8c6")),
            step(&["f1b5"], &["f1c4"], None),
        ];
        let history = vec![
            played(1, 1, "d2d4", LineVerdict::Tempting, None),
            played(2, 1, "e2e4", LineVerdict::Right, Some("e7e5")),
            played(3, 2, "g1f3", LineVerdict::Right, Some("b8c6")),
        ];
        assert_eq!(
            judge(START_FEN, &steps, &history, "f1c4").unwrap(),
            (
                Some(LineVerdict::Tempting),
                LineTurn::Finished {
                    decision: OutcomeLevel::Partial
                }
            )
        );
        assert_eq!(state(&steps, &history).unwrap().blocked_move, None);
    }

    #[test]
    fn eight_step_line_continues_through_all_steps_and_finishes_full() {
        let steps = vec![
            step(&["e2e4"], &[], Some("e7e5")),
            step(&["g1f3"], &[], Some("b8c6")),
            step(&["f1b5"], &[], Some("a7a6")),
            step(&["b5a4"], &[], Some("g8f6")),
            step(&["e1g1"], &[], Some("f8e7")),
            step(&["f1e1"], &[], Some("b7b5")),
            step(&["a4b3"], &[], Some("d7d6")),
            step(&["c2c3", "h2h3"], &[], None),
        ];
        let mut history = Vec::new();
        for (idx, s) in steps.iter().enumerate() {
            let mv = &s.accepted[0];
            let got = judge(START_FEN, &steps, &history, mv).unwrap();
            if idx + 1 < steps.len() {
                let expected_reply = s.reply.clone().unwrap();
                assert_eq!(
                    got,
                    (
                        Some(LineVerdict::Right),
                        LineTurn::Continue {
                            reply: expected_reply.clone()
                        }
                    ),
                    "step {}",
                    idx + 1
                );
                history.push(played(
                    (idx + 1) as u8,
                    (idx + 1) as u8,
                    mv,
                    LineVerdict::Right,
                    Some(&expected_reply),
                ));
            } else {
                assert_eq!(
                    got,
                    (
                        Some(LineVerdict::Right),
                        LineTurn::Finished {
                            decision: OutcomeLevel::Full
                        }
                    )
                );
            }
        }
        assert_eq!(state(&steps, &history).unwrap().chain.len(), 14);
    }

    #[test]
    fn state_and_judge_reject_inconsistent_rows_and_invalid_steps() {
        let steps = vec![
            step(&["e2e4"], &["d2d4"], Some("e7e5")),
            step(&["g1f3"], &["c2c4"], None),
        ];

        assert_eq!(state(&[], &[]).unwrap_err(), LineError::InvalidSteps);
        assert_eq!(
            state(
                &steps,
                &[played(2, 1, "e2e4", LineVerdict::Right, Some("e7e5"))]
            )
            .unwrap_err(),
            LineError::SequenceGap
        );
        assert_eq!(
            state(
                &steps,
                &[played(1, 2, "e2e4", LineVerdict::Right, Some("e7e5"))]
            )
            .unwrap_err(),
            LineError::WrongStep
        );
        assert_eq!(
            state(
                &steps,
                &[
                    played(1, 1, "a2a3", LineVerdict::Wrong, None),
                    played(2, 1, "e2e4", LineVerdict::Right, Some("e7e5")),
                ]
            )
            .unwrap_err(),
            LineError::MoveAfterWrong
        );
        assert_eq!(
            state(&steps, &[played(1, 1, "a2a3", LineVerdict::Wrong, None)])
                .unwrap()
                .blocked_move,
            None
        );
        assert_eq!(
            judge(
                START_FEN,
                &steps,
                &[played(1, 1, "a2a3", LineVerdict::Wrong, None)],
                "e2e4"
            )
            .unwrap_err(),
            LineError::MoveAfterWrong
        );
        assert_eq!(
            state(
                &steps,
                &[
                    played(1, 1, "d2d4", LineVerdict::Tempting, None),
                    played(2, 1, "e2e4", LineVerdict::Right, Some("e7e5")),
                    played(3, 2, "c2c4", LineVerdict::Tempting, None),
                ]
            )
            .unwrap_err(),
            LineError::MultipleTempting
        );
        assert_eq!(
            state(
                &steps,
                &[
                    played(1, 1, "e2e4", LineVerdict::Right, Some("e7e5")),
                    played(2, 2, "g1f3", LineVerdict::Right, None),
                ]
            )
            .unwrap_err(),
            LineError::RightOnLastStep
        );
        assert_eq!(
            state(
                &steps,
                &[played(1, 1, "e2e4", LineVerdict::Right, Some("c7c5"))]
            )
            .unwrap_err(),
            LineError::ReplyMismatch
        );
        assert_eq!(
            state(&steps, &[played(1, 1, "e2e4", LineVerdict::Right, None)]).unwrap_err(),
            LineError::ReplyMismatch
        );
        assert_eq!(
            state(
                &steps,
                &[played(1, 1, "d2d4", LineVerdict::Tempting, Some("e7e5"))]
            )
            .unwrap_err(),
            LineError::ReplyMismatch
        );
        assert_eq!(
            state(
                &steps,
                &[played(1, 1, "a2a3", LineVerdict::Wrong, Some("e7e5"))]
            )
            .unwrap_err(),
            LineError::ReplyMismatch
        );
    }
}
