use chess2gm_contracts::{
    DrawState, HistoryReplayRequest, PositionHistory, ReplayRequest, Terminal,
    evidence::{ObjectiveScoreV2, SafeInt, ScoreBound, ScorePerspective, WinningColor},
    worker::{AchievedSearch, WorkerRequestV2, WorkerResultV2, WorkerStatus, WorkerTerminal},
};
use chess2gm_domain::{replay, replay_with_history};

use super::uci::{RawBound, RawScore, RawScoreKind, RawSearch, RawSearchStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreError {
    InvalidRequest,
    InputMismatch,
    MissingSearch,
    InvalidEngineResult,
}

impl ScoreError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "INVALID_WORK_INPUT",
            Self::InputMismatch => "INPUT_MISMATCH",
            Self::MissingSearch | Self::InvalidEngineResult => "ENGINE_PROTOCOL",
        }
    }
}

pub struct PreparedPosition {
    result: WorkerResultV2,
    node_limit: u64,
    fen: String,
    root_turn: WinningColor,
    turn: WinningColor,
    draw: DrawState,
}

pub struct ObjectiveEvidence {
    pub result: WorkerResultV2,
    pub draw: DrawState,
}

pub fn prepare_score(request: &WorkerRequestV2) -> Result<PreparedPosition, ScoreError> {
    request.validate().map_err(|_| ScoreError::InvalidRequest)?;
    let position = replay_with_history(&HistoryReplayRequest {
        root_fen: request.root_fen.clone(),
        moves: request.moves_from_root.clone(),
        history: PositionHistory {
            start_fen: request.history.start_fen.clone(),
            moves: request.history.moves.clone(),
            completeness: request.history.completeness.clone(),
        },
    })
    .map_err(|_| ScoreError::InputMismatch)?;
    let declared_target = replay(&ReplayRequest {
        root_fen: request.fen.clone(),
        moves: Vec::new(),
    })
    .map_err(|_| ScoreError::InputMismatch)?;
    if position.first_illegal_ply.is_some()
        || position.last_legal_fen != declared_target.last_legal_fen
    {
        return Err(ScoreError::InputMismatch);
    }
    let root_turn = turn(&request.root_fen)?;
    let current_turn = turn(&position.last_legal_fen)?;
    let terminal = match position.terminal {
        Terminal::Checkmate => Some(WorkerTerminal::Checkmate),
        Terminal::Stalemate => Some(WorkerTerminal::Stalemate),
        Terminal::Draw => Some(WorkerTerminal::Draw),
        Terminal::None => None,
    };
    let empty = safe(0)?;
    let result = WorkerResultV2 {
        schema_version: request.schema_version,
        job_id: request.job_id.clone(),
        work_unit_id: request.work_unit_id.clone(),
        submission_id: request.submission_id.clone(),
        input_sha256: request.input_sha256.clone(),
        work_input_sha256: request.work_input_sha256.clone(),
        evaluator_manifest_sha256: request.evaluator_manifest_sha256.clone(),
        lease_token: request.lease_token,
        coverage_key: request.coverage_key.clone(),
        status: if terminal.is_some() {
            WorkerStatus::Terminal
        } else {
            WorkerStatus::Partial
        },
        terminal,
        score: None,
        error: None,
        achieved: AchievedSearch {
            nodes: empty,
            depth: empty,
            elapsed_ms: empty,
        },
    };
    Ok(PreparedPosition {
        result,
        node_limit: request.budget.nodes.get(),
        fen: position.last_legal_fen,
        root_turn,
        turn: current_turn,
        draw: position.draw_state,
    })
}

impl PreparedPosition {
    pub fn is_terminal(&self) -> bool {
        self.result.terminal.is_some()
    }

    pub fn fen(&self) -> &str {
        &self.fen
    }

    pub(crate) fn root_is_white(&self) -> bool {
        self.root_turn == WinningColor::W
    }

    pub(crate) fn cached(self, result: WorkerResultV2) -> ObjectiveEvidence {
        ObjectiveEvidence {
            result,
            draw: self.draw,
        }
    }

    pub fn finish(mut self, raw: Option<RawSearch>) -> Result<ObjectiveEvidence, ScoreError> {
        if !self.is_terminal() {
            let raw = raw.ok_or(ScoreError::MissingSearch)?;
            let score = raw
                .progress
                .score
                .map(|score| normalize(score, self.root_turn, self.turn))
                .transpose()?;
            if raw.status == RawSearchStatus::Finished
                && raw.best_move.is_some()
                && search_complete(
                    raw.progress.nodes.unwrap_or_default(),
                    u64::from(raw.progress.depth.unwrap_or_default()),
                    self.node_limit,
                    score.as_ref(),
                )
            {
                self.result.status = WorkerStatus::Complete;
            }
            self.result.score = score;
            self.result.achieved = AchievedSearch {
                nodes: safe(raw.progress.nodes.unwrap_or_default())?,
                depth: safe(u64::from(raw.progress.depth.unwrap_or_default()))?,
                elapsed_ms: safe(raw.progress.elapsed_ms.unwrap_or_default())?,
            };
        }
        self.result
            .validate()
            .map_err(|_| ScoreError::InvalidEngineResult)?;
        Ok(ObjectiveEvidence {
            result: self.result,
            draw: self.draw,
        })
    }
}

/// Stockfish 19 caps iterative deepening at `MAX_PLY - 1` (245).
pub(crate) const MAX_ENGINE_DEPTH: u64 = 245;

/// Authoritative audits complete only on deterministic node-budget completion,
/// a proven exact mate, or an exact score that exhausted Stockfish's max depth.
/// Wall-clock expiration never qualifies a truncated search as `Complete`.
pub(crate) fn search_complete(
    nodes: u64,
    depth: u64,
    node_limit: u64,
    score: Option<&ObjectiveScoreV2>,
) -> bool {
    match score {
        Some(ObjectiveScoreV2::Mate {
            bound: ScoreBound::Exact,
            ..
        }) => true,
        Some(ObjectiveScoreV2::Cp {
            bound: ScoreBound::Exact,
            ..
        }) if depth >= MAX_ENGINE_DEPTH => true,
        Some(_) => nodes >= node_limit,
        None => false,
    }
}

fn normalize(
    score: RawScore,
    root_turn: WinningColor,
    turn: WinningColor,
) -> Result<ObjectiveScoreV2, ScoreError> {
    let same_side = root_turn == turn;
    let bound = match score.bound {
        RawBound::Exact => ScoreBound::Exact,
        RawBound::Lower => ScoreBound::Lower,
        RawBound::Upper => ScoreBound::Upper,
    };
    let bound = if same_side {
        bound
    } else {
        opposite_bound(bound)
    };
    Ok(match score.kind {
        RawScoreKind::Centipawns => ObjectiveScoreV2::Cp {
            cp: i64::from(score.value) * if same_side { 1 } else { -1 },
            perspective: ScorePerspective::RootSide,
            bound,
        },
        RawScoreKind::Mate if score.value != 0 => {
            let side_to_move_wins = score.value > 0;
            let distance = u64::from(score.value.unsigned_abs());
            let winner = match (turn, side_to_move_wins) {
                (WinningColor::W, true) | (WinningColor::B, false) => WinningColor::W,
                (WinningColor::B, true) | (WinningColor::W, false) => WinningColor::B,
            };
            ObjectiveScoreV2::Mate {
                distance_moves: safe(distance)?,
                distance_plies: Some(safe(distance * 2 - u64::from(side_to_move_wins))?),
                winning_color: winner,
                bound,
            }
        }
        RawScoreKind::Mate => return Err(ScoreError::InvalidEngineResult),
    })
}

pub(crate) fn opposite_bound(bound: ScoreBound) -> ScoreBound {
    match bound {
        ScoreBound::Exact => ScoreBound::Exact,
        ScoreBound::Lower => ScoreBound::Upper,
        ScoreBound::Upper => ScoreBound::Lower,
    }
}

fn turn(fen: &str) -> Result<WinningColor, ScoreError> {
    match fen.split_whitespace().nth(1) {
        Some("w") => Ok(WinningColor::W),
        Some("b") => Ok(WinningColor::B),
        _ => Err(ScoreError::InputMismatch),
    }
}

fn safe(value: u64) -> Result<SafeInt, ScoreError> {
    value
        .try_into()
        .map_err(|_| ScoreError::InvalidEngineResult)
}
