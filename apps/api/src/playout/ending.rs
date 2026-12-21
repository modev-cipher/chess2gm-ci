use chess2gm_contracts::{Terminal, training::SequenceMark};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayOutPurpose {
    Practice,
    Assessment,
}

impl PlayOutPurpose {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Practice => "PRACTICE",
            Self::Assessment => "ASSESSMENT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEndDecision {
    pub finished: bool,
    pub final_state: Option<&'static str>,
    pub stop_reason: Option<&'static str>,
}

/// Practice attempts stop immediately when the band changes (`CHANGED_IN_PRACTICE`),
/// whereas Assessment attempts play out uninterrupted to terminal or move limit (`T-028`).
pub fn decide_after_player_move(
    purpose: PlayOutPurpose,
    player_mark: SequenceMark,
    terminal_after_player: Terminal,
    ply_after_player: u32,
    move_limit: u32,
) -> TurnEndDecision {
    if terminal_after_player != Terminal::None {
        return TurnEndDecision {
            finished: true,
            final_state: Some("COMPLETED"),
            stop_reason: Some("TERMINAL"),
        };
    }
    if purpose == PlayOutPurpose::Practice && player_mark == SequenceMark::Changed {
        return TurnEndDecision {
            finished: true,
            final_state: Some("COMPLETED"),
            stop_reason: Some("CHANGED_IN_PRACTICE"),
        };
    }
    if ply_after_player >= move_limit {
        return TurnEndDecision {
            finished: true,
            final_state: Some("COMPLETED"),
            stop_reason: Some("MOVE_LIMIT"),
        };
    }
    TurnEndDecision {
        finished: false,
        final_state: None,
        stop_reason: None,
    }
}

pub fn decide_after_opponent_move(
    terminal_after_reply: Terminal,
    ply_after_reply: u32,
    move_limit: u32,
) -> TurnEndDecision {
    if terminal_after_reply != Terminal::None {
        return TurnEndDecision {
            finished: true,
            final_state: Some("COMPLETED"),
            stop_reason: Some("TERMINAL"),
        };
    }
    if ply_after_reply >= move_limit {
        return TurnEndDecision {
            finished: true,
            final_state: Some("COMPLETED"),
            stop_reason: Some("MOVE_LIMIT"),
        };
    }
    TurnEndDecision {
        finished: false,
        final_state: None,
        stop_reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_stops_on_changed_while_assessment_continues() {
        let p = decide_after_player_move(
            PlayOutPurpose::Practice,
            SequenceMark::Changed,
            Terminal::None,
            1,
            20,
        );
        assert!(p.finished);
        assert_eq!(p.stop_reason, Some("CHANGED_IN_PRACTICE"));

        let a = decide_after_player_move(
            PlayOutPurpose::Assessment,
            SequenceMark::Changed,
            Terminal::None,
            1,
            20,
        );
        assert!(!a.finished);
    }
}
