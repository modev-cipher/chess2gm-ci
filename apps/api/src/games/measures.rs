use std::collections::{BTreeMap, BTreeSet};

use crate::settings::GameAnalysisConfig;
use chess2gm_contracts::{ReplayRequest, game::GameResult};
use chess2gm_domain::{position_key, replay};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PHASE_RULE_VERSION: &str = "material-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GamePhase {
    Opening,
    Middlegame,
    Endgame,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlyPositionEval {
    pub ply: u32,
    #[serde(default)]
    pub centipawns_white: Option<i32>,
    #[serde(default)]
    pub mate_white: Option<i32>,
    #[serde(default)]
    pub best_uci: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseMoveQuality {
    pub moves: u32,
    pub exact: u32,
    pub small_loss: u32,
    pub mistake: u32,
    pub blunder: u32,
    pub mate_band_events: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveQualityByPhase {
    pub opening: PhaseMoveQuality,
    pub middlegame: PhaseMoveQuality,
    pub endgame: PhaseMoveQuality,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeUseMeasures {
    pub avg_spent_opening_sec: Option<f64>,
    pub avg_spent_middlegame_sec: Option<f64>,
    pub avg_spent_endgame_sec: Option<f64>,
    pub avg_spent_on_loss_sec: Option<f64>,
    pub loss_moves_timed: u32,
    pub low_clock_errors: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionMeasure {
    pub winning_threshold_cp: i32,
    pub held_win: bool,
    pub first_winning_ply: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMeasures {
    pub schema_version: String,
    pub config_version: String,
    pub phase_rule_version: String,
    pub total_player_moves: u32,
    pub move_quality_by_phase: MoveQualityByPhase,
    pub time_use: Option<TimeUseMeasures>,
    pub conversion: Option<ConversionMeasure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_before_departure: Option<u32>,
    /// Judged situation placeholders always carry `validated: false` (`T-033-02`).
    pub judged_situations: Value,
}

#[derive(Clone, Copy)]
enum EvalBand {
    WinningMate,
    LosingMate,
    Cp(i32),
}

fn to_player_band(eval: &PlyPositionEval, player_is_white: bool) -> Option<EvalBand> {
    let sign = if player_is_white { 1 } else { -1 };
    if let Some(m) = eval.mate_white {
        let pm = m.saturating_mul(sign);
        return Some(if pm >= 0 {
            EvalBand::WinningMate
        } else {
            EvalBand::LosingMate
        });
    }
    eval.centipawns_white
        .map(|cp| EvalBand::Cp(cp.saturating_mul(sign)))
}

/// Counts combined non-pawn, non-king material (Q=9, R=5, B/N=3) directly from FEN board.
fn fen_non_pawn_material(fen: &str) -> (u32, bool) {
    let board = fen.split_whitespace().next().unwrap_or_default();
    let mut points = 0u32;
    let mut queens = 0u32;
    for b in board.bytes() {
        match b {
            b'q' | b'Q' => {
                points += 9;
                queens += 1;
            }
            b'r' | b'R' => points += 5,
            b'b' | b'B' | b'n' | b'N' => points += 3,
            _ => {}
        }
    }
    (points, queens > 0)
}

pub fn classify_phase(ply: usize, fen: &str) -> GamePhase {
    let (material, has_queen) = fen_non_pawn_material(fen);
    if material <= 26 || (material <= 30 && !has_queen) {
        GamePhase::Endgame
    } else if ply < 20 {
        GamePhase::Opening
    } else {
        GamePhase::Middlegame
    }
}

/// Deterministically computes facts for a fully evaluated game (`T-033-02`).
/// Never emits cognitive causes, player labels, or rating estimates.
#[allow(clippy::too_many_arguments)]
pub fn compute_game_measures(
    root_fen: &str,
    moves: &[String],
    clocks_seconds: Option<&[Option<f64>]>,
    player_is_white: bool,
    game_result: GameResult,
    evals_by_ply: &[PlyPositionEval],
    cfg: &GameAnalysisConfig,
    config_version: &str,
) -> Result<GameMeasures, &'static str> {
    if evals_by_ply.len() != moves.len() + 1 {
        return Err("INCOMPLETE_GAME_EVALS");
    }
    if let Some(clocks) = clocks_seconds
        && clocks.len() != moves.len()
    {
        return Err("INVALID_CLOCKS_LENGTH");
    }

    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| "INVALID_GAME_REPLAY")?;
    if replayed.first_illegal_ply.is_some() || replayed.legal_fens.len() != moves.len() + 1 {
        return Err("ILLEGAL_GAME_MOVES");
    }

    let root_white_turn = root_fen.split_whitespace().nth(1) != Some("b");

    let mut opening = PhaseMoveQuality::default();
    let mut middlegame = PhaseMoveQuality::default();
    let mut endgame = PhaseMoveQuality::default();

    let mut opening_spent = Vec::<f64>::new();
    let mut middlegame_spent = Vec::<f64>::new();
    let mut endgame_spent = Vec::<f64>::new();
    let mut loss_spent = Vec::<f64>::new();
    let mut low_clock_errors = 0u32;
    let mut prev_player_clock: Option<f64> = None;

    for (ply, mv_fen) in replayed.legal_fens[..moves.len()].iter().enumerate() {
        let is_white_turn = if ply % 2 == 0 {
            root_white_turn
        } else {
            !root_white_turn
        };
        if is_white_turn != player_is_white {
            continue;
        }

        let phase = classify_phase(ply, mv_fen);
        let bucket = match phase {
            GamePhase::Opening => &mut opening,
            GamePhase::Middlegame => &mut middlegame,
            GamePhase::Endgame => &mut endgame,
        };
        bucket.moves += 1;

        let before = to_player_band(&evals_by_ply[ply], player_is_white);
        let after = to_player_band(&evals_by_ply[ply + 1], player_is_white);

        let is_loss_move = match (before, after) {
            (Some(EvalBand::Cp(b)), Some(EvalBand::Cp(a))) => {
                let loss = b.saturating_sub(a).max(0);
                if loss <= cfg.exact_max_loss_cp {
                    bucket.exact += 1;
                    false
                } else if loss <= cfg.inaccuracy_max_loss_cp {
                    bucket.small_loss += 1;
                    true
                } else if loss <= cfg.mistake_max_loss_cp {
                    bucket.mistake += 1;
                    true
                } else {
                    bucket.blunder += 1;
                    true
                }
            }
            (Some(EvalBand::WinningMate), Some(EvalBand::WinningMate)) => {
                bucket.exact += 1;
                false
            }
            (Some(EvalBand::WinningMate), Some(EvalBand::Cp(_))) => {
                bucket.mate_band_events += 1;
                bucket.mistake += 1;
                true
            }
            (Some(_), Some(EvalBand::LosingMate)) => {
                bucket.mate_band_events += 1;
                bucket.blunder += 1;
                true
            }
            (Some(EvalBand::LosingMate), Some(EvalBand::Cp(_) | EvalBand::WinningMate)) => {
                bucket.mate_band_events += 1;
                bucket.exact += 1;
                false
            }
            _ => {
                bucket.exact += 1;
                false
            }
        };

        if let Some(clocks) = clocks_seconds
            && let Some(curr_clock) = clocks[ply]
            && curr_clock.is_finite()
            && curr_clock >= 0.0
        {
            if let Some(prev) = prev_player_clock {
                let spent = (prev - curr_clock).max(0.0);
                match phase {
                    GamePhase::Opening => opening_spent.push(spent),
                    GamePhase::Middlegame => middlegame_spent.push(spent),
                    GamePhase::Endgame => endgame_spent.push(spent),
                }
                if is_loss_move {
                    loss_spent.push(spent);
                    if curr_clock <= cfg.low_clock_seconds {
                        low_clock_errors += 1;
                    }
                }
            }
            prev_player_clock = Some(curr_clock);
        }
    }

    let time_use = if clocks_seconds.is_some()
        && (!opening_spent.is_empty() || !middlegame_spent.is_empty() || !endgame_spent.is_empty())
    {
        Some(TimeUseMeasures {
            avg_spent_opening_sec: avg_opt(&opening_spent),
            avg_spent_middlegame_sec: avg_opt(&middlegame_spent),
            avg_spent_endgame_sec: avg_opt(&endgame_spent),
            avg_spent_on_loss_sec: avg_opt(&loss_spent),
            loss_moves_timed: u32::try_from(loss_spent.len()).unwrap_or(u32::MAX),
            low_clock_errors,
        })
    } else {
        None
    };

    let move10_idx = 20.min(evals_by_ply.len() - 1);
    let lost_at_move_ten = match to_player_band(&evals_by_ply[move10_idx], player_is_white) {
        Some(EvalBand::LosingMate) => true,
        Some(EvalBand::Cp(cp)) => cp <= -cfg.winning_threshold_cp,
        _ => false,
    };

    let first_win_ply = if lost_at_move_ten {
        None
    } else {
        evals_by_ply.iter().enumerate().find_map(|(ply, ev)| {
            let winning = match to_player_band(ev, player_is_white) {
                Some(EvalBand::WinningMate) => true,
                Some(EvalBand::Cp(cp)) => cp >= cfg.winning_threshold_cp,
                _ => false,
            };
            winning.then_some(ply)
        })
    };

    let player_won = matches!(
        (player_is_white, game_result),
        (true, GameResult::White) | (false, GameResult::Black)
    );

    let conversion = first_win_ply.map(|ply| ConversionMeasure {
        winning_threshold_cp: cfg.winning_threshold_cp,
        held_win: player_won,
        first_winning_ply: u32::try_from(ply).unwrap_or(u32::MAX),
    });

    Ok(GameMeasures {
        schema_version: "1.0.0".to_owned(),
        config_version: config_version.to_owned(),
        phase_rule_version: PHASE_RULE_VERSION.to_owned(),
        total_player_moves: opening.moves + middlegame.moves + endgame.moves,
        move_quality_by_phase: MoveQualityByPhase {
            opening,
            middlegame,
            endgame,
        },
        time_use,
        conversion,
        depth_before_departure: None,
        judged_situations: json!({
            "validated": false,
            "items": []
        }),
    })
}

/// Computes full player moves matched against the player's own active repertoire
/// before their first departure (`T-030-05`). Returns `None` when the player has no
/// active repertoire moves for that side — never uses a generic opening book.
pub fn compute_depth_before_departure(
    root_fen: &str,
    moves: &[String],
    player_is_white: bool,
    active_repertoire_by_pos: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Option<u32>, &'static str> {
    if active_repertoire_by_pos.is_empty() {
        return Ok(None);
    }
    let replayed = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.to_vec(),
    })
    .map_err(|_| "INVALID_GAME_REPLAY")?;
    if replayed.first_illegal_ply.is_some() || replayed.legal_fens.len() != moves.len() + 1 {
        return Err("ILLEGAL_GAME_MOVES");
    }

    let mut matched = 0u32;
    for (ply, pre_fen) in replayed.legal_fens[..moves.len()].iter().enumerate() {
        let is_white_turn = pre_fen.split_whitespace().nth(1) != Some("b");
        if is_white_turn == player_is_white {
            let pkey = position_key(pre_fen).map_err(|_| "INVALID_GAME_REPLAY")?;
            if active_repertoire_by_pos
                .get(&pkey)
                .is_some_and(|set| set.contains(&moves[ply]))
            {
                matched = matched.saturating_add(1);
            } else {
                break;
            }
        }
    }
    Ok(Some(matched))
}

fn avg_opt(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}
