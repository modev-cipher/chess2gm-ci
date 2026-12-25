//! Deterministic legal-chess primitives. Relaxed capture and teaching policy are
//! separate owners; a legal replay must never manufacture a FEN after corruption.
use chess2gm_contracts::training::{NodeLegality, TrainingNode};
use cozy_chess::{Color, Piece, Square, util};
use serde::Serialize;
use std::collections::BTreeMap;
mod legality;
mod notation;
mod rules;
mod tactics;

pub const MAX_REPLAY_PLIES: usize = 256;
pub const MAX_REPLAY_BYTES: usize = 8192;

pub use chess2gm_contracts::{
    AppliedMove, ApplyMoveRequest, ClassifyIllegalRequest, ClassifyIllegalResult,
    DeriveLegalityRequest, HistoryReplayRequest, LegalMovesRequest, LegalMovesResult,
    ReplayRequest, ReplayResult, Terminal,
};
pub use legality::{classify_illegal, derive_legality};
pub use notation::{SanLine, SanMove, san_line};
pub use tactics::{
    MoveFact, board_occupied_pieces, board_piece_name, exchange_gain, inspect_move,
    is_forcing_reply, offered_material,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReplayError {
    InvalidRequest,
    InputLimit,
    InvalidRoot,
    LegalityEvidenceMismatch,
}
impl ReplayError {
    /// Stable wire code; matches the serde representation.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRequest => "INVALID_REQUEST",
            Self::InputLimit => "INPUT_LIMIT",
            Self::InvalidRoot => "INVALID_ROOT",
            Self::LegalityEvidenceMismatch => "LEGALITY_EVIDENCE_MISMATCH",
        }
    }
}

pub fn replay(request: &ReplayRequest) -> Result<ReplayResult, ReplayError> {
    if request.root_fen.len() > 160 || request.moves.len() > MAX_REPLAY_PLIES {
        return Err(ReplayError::InputLimit);
    }
    let state = rules::RulesBoard::new(&request.root_fen, false)?;
    replay_state(state, &request.moves)
}

pub fn position_key(fen: &str) -> Result<String, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    Ok(rules::RulesBoard::new(fen, false)?.position_key())
}

pub fn has_single_legal_move(fen: &str) -> Result<bool, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    let state = rules::RulesBoard::new(fen, false)?;
    if state.status().0 != Terminal::None {
        return Ok(false);
    }
    let mut count = 0usize;
    state.board.generate_moves(|moves| {
        count += moves.len();
        count > 1
    });
    Ok(count == 1)
}

pub fn is_in_check(fen: &str) -> Result<bool, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    Ok(!rules::RulesBoard::new(fen, false)?
        .board
        .checkers()
        .is_empty())
}

pub fn legal_moves(fen: &str) -> Result<Vec<String>, ReplayError> {
    legal_uci_moves(fen)
}

pub fn apply_move(fen: &str, uci: &str) -> Result<AppliedMove, ReplayError> {
    let (mut position, mv) = prepare_move(fen, uci)?;
    let san = util::display_san_move(&position.board, mv).to_string();
    position.play(mv)?;
    let (terminal, draw_state) = position.status();
    Ok(AppliedMove {
        fen: position.fen(),
        pieces: board_pieces(&position.board),
        terminal,
        draw_state,
        san: Some(san),
    })
}

pub fn legal_uci_moves(fen: &str) -> Result<Vec<String>, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    let state = rules::RulesBoard::new(fen, false)?;
    if state.status().0 != Terminal::None {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    state.board.generate_moves(|moves| {
        for mv in moves {
            out.push(util::display_uci_move(&state.board, mv).to_string());
        }
        false
    });
    out.sort();
    Ok(out)
}

#[derive(Debug, PartialEq, Eq)]
pub struct MoveAttributes {
    pub capture: bool,
    pub check: bool,
    pub promotion: Option<char>,
}

pub fn move_attributes(fen: &str, movement: &str) -> Result<MoveAttributes, ReplayError> {
    let (mut position, mv) = prepare_move(fen, movement)?;
    let capture = position.is_capture(mv);
    position.play(mv)?;
    Ok(MoveAttributes {
        capture,
        check: !position.board.checkers().is_empty(),
        promotion: movement.as_bytes().get(4).copied().map(char::from),
    })
}

fn prepare_move(
    fen: &str,
    movement: &str,
) -> Result<(rules::RulesBoard, cozy_chess::Move), ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    let position = rules::RulesBoard::new(fen, false)?;
    if position.status().0 != Terminal::None {
        return Err(ReplayError::InvalidRequest);
    }
    let mv = canonical_move(&position.board, movement).ok_or(ReplayError::InvalidRequest)?;
    Ok((position, mv))
}

pub fn replay_with_history(request: &HistoryReplayRequest) -> Result<ReplayResult, ReplayError> {
    if request.moves.len() > MAX_REPLAY_PLIES {
        return Err(ReplayError::InputLimit);
    }
    let state = restore_history(&request.root_fen, &request.history)?;
    replay_state(state, &request.moves)
}

fn restore_history(
    root_fen: &str,
    history: &chess2gm_contracts::PositionHistory,
) -> Result<rules::RulesBoard, ReplayError> {
    if root_fen.len() > 160 || history.start_fen.len() > 160 || history.moves.len() > 4096 {
        return Err(ReplayError::InputLimit);
    }
    if !matches!(history.completeness.as_str(), "COMPLETE" | "PARTIAL") {
        return Err(ReplayError::InvalidRequest);
    }
    let root = rules::RulesBoard::new(root_fen, false)?;
    let mut state = rules::RulesBoard::new(&history.start_fen, history.completeness == "COMPLETE")?;
    for raw in &history.moves {
        if state.status().0 != Terminal::None {
            return Err(ReplayError::InvalidRequest);
        }
        let mv = canonical_move(&state.board, raw).ok_or(ReplayError::InvalidRequest)?;
        state.play(mv)?;
    }
    if state.fen() != root.fen() {
        return Err(ReplayError::InvalidRequest);
    }
    Ok(state)
}

fn canonical_move(board: &cozy_chess::Board, raw: &str) -> Option<cozy_chess::Move> {
    util::parse_uci_move(board, raw)
        .ok()
        .filter(|mv| board.is_legal(*mv) && util::display_uci_move(board, *mv).to_string() == raw)
}

fn replay_state(
    mut state: rules::RulesBoard,
    moves: &[String],
) -> Result<ReplayResult, ReplayError> {
    let mut legal_fens = vec![state.fen()];
    let mut first_illegal_ply = None;
    for (index, raw) in moves.iter().enumerate() {
        if state.status().0 != Terminal::None {
            first_illegal_ply = Some(index + 1);
            break;
        }
        let board = &state.board;
        // Standard UCI only: cozy also accepts king-captures-rook castling
        // (Chess960 spelling), so require the canonical round trip.
        let mv = canonical_move(board, raw);
        let Some(mv) = mv else {
            first_illegal_ply = Some(index + 1);
            break;
        };
        state.play(mv)?;
        legal_fens.push(state.fen());
    }
    let (terminal, draw_state) = state.status();
    let pieces = board_pieces(&state.board);
    Ok(ReplayResult {
        first_illegal_ply,
        legal_fens,
        last_legal_fen: state.fen(),
        terminal,
        draw_state,
        pieces,
    })
}

fn board_pieces(board: &cozy_chess::Board) -> BTreeMap<String, String> {
    Square::ALL
        .into_iter()
        .filter_map(|square| {
            let piece = board.piece_on(square)?;
            let color = match board.color_on(square)? {
                Color::White => 'w',
                Color::Black => 'b',
            };
            let piece = match piece {
                Piece::Pawn => 'p',
                Piece::Knight => 'n',
                Piece::Bishop => 'b',
                Piece::Rook => 'r',
                Piece::Queen => 'q',
                Piece::King => 'k',
            };
            Some((square.to_string(), format!("{color}{piece}")))
        })
        .collect()
}

fn json_call<Req, Res, F>(input: &str, max_bytes: usize, f: F) -> Result<String, ReplayError>
where
    Req: serde::de::DeserializeOwned,
    Res: Serialize,
    F: FnOnce(Req) -> Result<Res, ReplayError>,
{
    if input.len() > max_bytes {
        return Err(ReplayError::InputLimit);
    }
    let request = serde_json::from_str::<Req>(input).map_err(|_| ReplayError::InvalidRequest)?;
    let result = f(request)?;
    serde_json::to_string(&result).map_err(|_| ReplayError::InvalidRequest)
}

/// JSON is the deliberate cross-target wire format (no BigInt, Map or undefined).
pub fn replay_json(input: &str) -> Result<String, ReplayError> {
    json_call(input, MAX_REPLAY_BYTES, |request: ReplayRequest| {
        replay(&request)
    })
}

pub fn replay_history_json(input: &str) -> Result<String, ReplayError> {
    json_call(input, 262_144, |request: HistoryReplayRequest| {
        replay_with_history(&request)
    })
}

pub fn legal_moves_json(input: &str) -> Result<String, ReplayError> {
    json_call(input, MAX_REPLAY_BYTES, |request: LegalMovesRequest| {
        Ok(LegalMovesResult {
            moves: legal_moves(&request.fen)?,
        })
    })
}

pub fn apply_move_json(input: &str) -> Result<String, ReplayError> {
    json_call(input, MAX_REPLAY_BYTES, |request: ApplyMoveRequest| {
        apply_move(&request.fen, &request.uci)
    })
}

pub fn classify_illegal_json(input: &str) -> Result<String, ReplayError> {
    json_call(
        input,
        MAX_REPLAY_BYTES,
        |request: ClassifyIllegalRequest| {
            Ok(ClassifyIllegalResult {
                corruption: classify_illegal(&request.fen, &request.uci)?,
            })
        },
    )
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SanLineRequest {
    fen: String,
    moves: Vec<String>,
}

pub fn san_line_json(input: &str) -> Result<String, ReplayError> {
    json_call(input, MAX_REPLAY_BYTES, |request: SanLineRequest| {
        san_line(&request.fen, &request.moves)
    })
}

pub fn derive_legality_json(input: &str) -> Result<String, ReplayError> {
    json_call(
        input,
        chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES,
        |request: DeriveLegalityRequest| {
            derive_legality(&request.root_fen, &request.history, &request.nodes)
        },
    )
}

/// The same snapshot bytes/shape validator is available natively and in WASM.
pub fn validate_snapshot_json(input: &str) -> Result<String, ReplayError> {
    if input.len() > chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES {
        return Err(ReplayError::InputLimit);
    }
    let (value, bytes, digest) =
        chess2gm_contracts::canonical::snapshot_bytes(input).map_err(|code| {
            if code == "SNAPSHOT_INPUT_LIMIT" {
                ReplayError::InputLimit
            } else {
                ReplayError::InvalidRequest
            }
        })?;
    let snapshot: chess2gm_contracts::training::TrainingSnapshot =
        serde_json::from_value(value).map_err(|_| ReplayError::InvalidRequest)?;
    snapshot
        .validate()
        .map_err(|_| ReplayError::InvalidRequest)?;
    if snapshot.schema_version == "2.1.0" {
        let history = chess2gm_contracts::PositionHistory {
            start_fen: snapshot.history.start_fen,
            moves: snapshot.history.moves,
            completeness: snapshot.history.completeness,
        };
        let legality = derive_legality(&snapshot.root_fen, &history, &snapshot.nodes)?;
        verify_snapshot_legality(&snapshot.nodes, &legality)?;
    }
    serde_json::to_string(&serde_json::json!({"snapshotSha256":digest,"canonicalJson":String::from_utf8(bytes).map_err(|_|ReplayError::InvalidRequest)?})).map_err(|_|ReplayError::InvalidRequest)
}

pub fn verify_snapshot_legality(
    nodes: &BTreeMap<String, TrainingNode>,
    legality: &BTreeMap<String, NodeLegality>,
) -> Result<(), ReplayError> {
    for (id, capture) in nodes {
        let derived = legality
            .get(id)
            .ok_or(ReplayError::LegalityEvidenceMismatch)?;
        if capture.strictly_legal != derived.strictly_legal
            || capture.strict_fen != derived.strict_fen
            || capture.first_corruption_ply != derived.first_corruption_ply
            || capture.corruption.as_deref() != derived.corruption.map(|code| code.as_str())
        {
            return Err(ReplayError::LegalityEvidenceMismatch);
        }
    }
    Ok(())
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name=validateSnapshotJson)]
pub fn validate_snapshot_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    validate_snapshot_json(input).map_err(|e| wasm_bindgen::JsValue::from_str(e.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = replayHistoryJson)]
pub fn replay_history_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    replay_history_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = replayJson)]
pub fn replay_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    replay_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = positionKey)]
pub fn position_key_wasm(fen: &str) -> Result<String, wasm_bindgen::JsValue> {
    position_key(fen).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = legalMovesJson)]
pub fn legal_moves_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    legal_moves_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = applyMoveJson)]
pub fn apply_move_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    apply_move_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = classifyIllegalJson)]
pub fn classify_illegal_wasm_json(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    classify_illegal_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = sanLineJson)]
pub fn san_line_wasm(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    san_line_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = deriveLegalityJson)]
pub fn derive_legality_wasm_json(input: &str) -> Result<String, wasm_bindgen::JsValue> {
    derive_legality_json(input).map_err(|err| wasm_bindgen::JsValue::from_str(err.code()))
}

#[cfg(feature = "pgn")]
pub mod pgn;

#[cfg(test)]
mod tests {
    use super::has_single_legal_move;

    #[test]
    fn has_single_legal_move_handles_normal_forced_terminal_and_promotion_positions() {
        assert!(
            !has_single_legal_move("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
                .unwrap()
        );
        assert!(has_single_legal_move("4k3/8/8/8/8/6P1/7P/r6K w - - 0 1").unwrap());
        assert!(
            !has_single_legal_move("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")
                .unwrap()
        );
        assert!(!has_single_legal_move("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap());
        assert!(!has_single_legal_move("8/8/8/8/8/4k3/8/4K3 w - - 0 1").unwrap());
        assert!(!has_single_legal_move("8/P7/8/8/8/7p/5k1P/7K w - - 0 1").unwrap());
    }
}
