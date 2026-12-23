use std::{future::Future, pin::Pin};

use chess2gm_contracts::training::SequenceMark;
use serde::{Deserialize, Serialize};

use crate::{playout::PlayOutConfig, storage::StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlayOutBand {
    Win,
    Better,
    Equal,
    Worse,
    Loss,
    Draw,
}

impl PlayOutBand {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Win => "WIN",
            Self::Better => "BETTER",
            Self::Equal => "EQUAL",
            Self::Worse => "WORSE",
            Self::Loss => "LOSS",
            Self::Draw => "DRAW",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "WIN" => Some(Self::Win),
            "BETTER" => Some(Self::Better),
            "EQUAL" => Some(Self::Equal),
            "WORSE" => Some(Self::Worse),
            "LOSS" => Some(Self::Loss),
            "DRAW" => Some(Self::Draw),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TargetBand {
    Win,
    Equal,
    Hold,
}

impl TargetBand {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Win => "WIN",
            Self::Equal => "EQUAL",
            Self::Hold => "HOLD",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "WIN" => Some(Self::Win),
            "EQUAL" => Some(Self::Equal),
            "HOLD" => Some(Self::Hold),
            _ => None,
        }
    }

    pub fn mark_for(self, observed: PlayOutBand) -> SequenceMark {
        let kept = match self {
            Self::Win => observed == PlayOutBand::Win,
            Self::Equal => matches!(
                observed,
                PlayOutBand::Win | PlayOutBand::Better | PlayOutBand::Equal | PlayOutBand::Draw
            ),
            Self::Hold => !matches!(observed, PlayOutBand::Worse | PlayOutBand::Loss),
        };
        if kept {
            SequenceMark::Kept
        } else {
            SequenceMark::Changed
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayOutPositionEval {
    pub centipawns_white: Option<i32>,
    pub mate_white: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedReply {
    pub uci: String,
    pub resulting_fen: String,
    pub player_band_after: PlayOutBand,
    pub engine_banded: bool,
    pub in_tablebase: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpponentTurnOutcome {
    Evaluated {
        player_band_after_move: PlayOutBand,
        reply: Option<SelectedReply>,
        engine_banded: bool,
    },
    NotAssessed {
        reason: &'static str,
    },
}

pub trait PlayOutEvaluator: Send + Sync {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>>;
}

pub trait PlayOutOpponent: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    fn evaluate_and_reply<'a>(
        &'a self,
        attempt_id: &'a str,
        ply: i32,
        fen_after_player: &'a str,
        player_is_white: bool,
        target_band: TargetBand,
        stop_on_changed: bool,
        cfg: &'a PlayOutConfig,
    ) -> Pin<Box<dyn Future<Output = OpponentTurnOutcome> + Send + 'a>>;
}
