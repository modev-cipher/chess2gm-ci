use crate::{
    MAX_REPLAY_PLIES, ReplayError, Terminal, canonical_move, restore_history, rules::RulesBoard,
};
use chess2gm_contracts::{
    PositionHistory,
    training::{MoveCorruption, NodeLegality, TrainingNode},
};
use cozy_chess::{
    BitBoard, Board, Move, Piece, Rank, Square, get_between_rays, get_bishop_rays, get_king_moves,
    get_knight_moves, get_line_rays, get_pawn_attacks, get_pawn_quiets, get_rook_rays, util,
};
use std::collections::BTreeMap;

pub fn classify_illegal(fen: &str, uci: &str) -> Result<Option<MoveCorruption>, ReplayError> {
    if fen.len() > 160 || uci.len() > 5 {
        return Err(ReplayError::InputLimit);
    }
    let state = RulesBoard::new(fen, false)?;
    if state.status().0 != Terminal::None {
        return Ok(Some(MoveCorruption::IllegalGeometry));
    }
    Ok(canonical_move(&state.board, uci)
        .is_none()
        .then(|| describe_illegal(&state.board, uci)))
}

fn describe_illegal(board: &Board, raw: &str) -> MoveCorruption {
    use MoveCorruption::*;
    let Ok(mv) = raw.parse::<Move>() else {
        return IllegalGeometry;
    };
    if mv.to_string() != raw || mv.from == mv.to {
        return IllegalGeometry;
    }
    let Some(piece) = board.piece_on(mv.from) else {
        return GhostOrigin;
    };
    let side = board.side_to_move();
    if board.color_on(mv.from) != Some(side) {
        return IllegalGeometry;
    }
    let blockers = board.occupied();
    if piece == Piece::King
        && mv.promotion.is_none()
        && let Ok(castle) = util::parse_uci_move(board, raw)
        && castle.to != mv.to
    {
        return if (get_between_rays(castle.from, castle.to) & blockers).is_empty() {
            UnresolvedCheck
        } else {
            IllegalGeometry
        };
    }
    let promotion_required = piece == Piece::Pawn && mv.to.rank() == Rank::Eighth.relative_to(side);
    if mv.promotion.is_some() != promotion_required || board.color_on(mv.to) == Some(side) {
        return IllegalGeometry;
    }
    let targets = match piece {
        Piece::Knight => get_knight_moves(mv.from),
        Piece::King => get_king_moves(mv.from),
        Piece::Pawn => {
            let ep = board.en_passant().map_or(BitBoard::EMPTY, |file| {
                Square::new(file, Rank::Sixth.relative_to(side)).bitboard()
            });
            get_pawn_quiets(mv.from, side, blockers)
                | (get_pawn_attacks(mv.from, side) & (board.colors(!side) | ep))
        }
        Piece::Rook => get_rook_rays(mv.from),
        Piece::Bishop => get_bishop_rays(mv.from),
        Piece::Queen => get_rook_rays(mv.from) | get_bishop_rays(mv.from),
    };
    if !targets.has(mv.to) {
        return IllegalGeometry;
    }
    if matches!(piece, Piece::Rook | Piece::Bishop | Piece::Queen)
        && !(get_between_rays(mv.from, mv.to) & blockers).is_empty()
    {
        return BlockedRay;
    }
    if board.pinned().has(mv.from) && !get_line_rays(board.king(side), mv.from).has(mv.to) {
        return PinBreach;
    }
    if !board.checkers().is_empty() {
        return UnresolvedCheck;
    }
    IllegalGeometry
}

pub fn derive_legality(
    root_fen: &str,
    history: &PositionHistory,
    nodes: &BTreeMap<String, TrainingNode>,
) -> Result<BTreeMap<String, NodeLegality>, ReplayError> {
    if nodes.len() > 4096 {
        return Err(ReplayError::InputLimit);
    }
    let state = restore_history(root_fen, history)?;
    let root = nodes
        .get("root")
        .filter(|root| {
            root.node_id == "root"
                && root.ply == 0
                && root.parent_id.is_none()
                && root.r#move.is_none()
        })
        .ok_or(ReplayError::InvalidRequest)?;
    let mut facts = BTreeMap::from([("root".into(), legal(root_fen.into()))]);
    visit_children(nodes, root, Continuation::Legal(state), &mut facts)?;
    if facts.len() != nodes.len() {
        return Err(ReplayError::InvalidRequest);
    }
    Ok(facts)
}

#[derive(Clone)]
enum Continuation {
    Legal(RulesBoard),
    Corrupted(u32),
}

impl Continuation {
    fn extend(self, uci: &str, ply: u32) -> Result<(NodeLegality, Self), ReplayError> {
        let mut state = match self {
            Self::Legal(state) => state,
            Self::Corrupted(first_ply) => {
                return Ok((corrupted(first_ply, MoveCorruption::Inherited), self));
            }
        };
        if state.status().0 != Terminal::None {
            return Ok((
                corrupted(ply, MoveCorruption::IllegalGeometry),
                Self::Corrupted(ply),
            ));
        }
        if let Some(mv) = canonical_move(&state.board, uci) {
            state.play(mv)?;
            return Ok((legal(state.fen()), Self::Legal(state)));
        }
        Ok((
            corrupted(ply, describe_illegal(&state.board, uci)),
            Self::Corrupted(ply),
        ))
    }
}

fn visit_children(
    nodes: &BTreeMap<String, TrainingNode>,
    parent: &TrainingNode,
    continuation: Continuation,
    facts: &mut BTreeMap<String, NodeLegality>,
) -> Result<(), ReplayError> {
    let Some((last, others)) = parent.children.split_last() else {
        return Ok(());
    };
    for id in others {
        visit_child(nodes, parent, id, continuation.clone(), facts)?;
    }
    visit_child(nodes, parent, last, continuation, facts)
}

fn visit_child(
    nodes: &BTreeMap<String, TrainingNode>,
    parent: &TrainingNode,
    id: &str,
    continuation: Continuation,
    facts: &mut BTreeMap<String, NodeLegality>,
) -> Result<(), ReplayError> {
    let child = nodes
        .get(id)
        .filter(|child| {
            child.node_id == id
                && child.parent_id.as_deref() == Some(&parent.node_id)
                && child.ply == parent.ply + 1
        })
        .ok_or(ReplayError::InvalidRequest)?;
    if child.ply as usize > MAX_REPLAY_PLIES {
        return Err(ReplayError::InputLimit);
    }
    if facts.contains_key(id) {
        return Err(ReplayError::InvalidRequest);
    }
    let uci = child
        .r#move
        .as_deref()
        .filter(|uci| (4..=5).contains(&uci.len()))
        .ok_or(ReplayError::InvalidRequest)?;
    let (legality, next) = continuation.extend(uci, child.ply)?;
    facts.insert(id.into(), legality);
    visit_children(nodes, child, next, facts)
}

fn legal(fen: String) -> NodeLegality {
    NodeLegality {
        strictly_legal: true,
        strict_fen: Some(fen),
        first_corruption_ply: None,
        corruption: None,
    }
}

fn corrupted(ply: u32, corruption: MoveCorruption) -> NodeLegality {
    NodeLegality {
        strictly_legal: false,
        strict_fen: None,
        first_corruption_ply: Some(ply),
        corruption: Some(corruption),
    }
}

#[cfg(feature = "wasm")]
mod wasm {
    use super::*;
    use serde::Deserialize;
    use wasm_bindgen::prelude::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct DeriveRequest {
        root_fen: String,
        history: PositionHistory,
        nodes: BTreeMap<String, TrainingNode>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ClassifyRequest {
        fen: String,
        uci: String,
    }

    #[wasm_bindgen(js_name = deriveLegality)]
    pub fn derive_legality_wasm(input: &str) -> Result<String, JsValue> {
        if input.len() > chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES {
            return Err(JsValue::from_str(ReplayError::InputLimit.code()));
        }
        let request: DeriveRequest = serde_json::from_str(input)
            .map_err(|_| JsValue::from_str(ReplayError::InvalidRequest.code()))?;
        let result = derive_legality(&request.root_fen, &request.history, &request.nodes)
            .map_err(|error| JsValue::from_str(error.code()))?;
        serde_json::to_string(&result)
            .map_err(|_| JsValue::from_str(ReplayError::InvalidRequest.code()))
    }

    #[wasm_bindgen(js_name = classifyIllegal)]
    pub fn classify_illegal_wasm(input: &str) -> Result<String, JsValue> {
        if input.len() > crate::MAX_REPLAY_BYTES {
            return Err(JsValue::from_str(ReplayError::InputLimit.code()));
        }
        let request: ClassifyRequest = serde_json::from_str(input)
            .map_err(|_| JsValue::from_str(ReplayError::InvalidRequest.code()))?;
        let result = classify_illegal(&request.fen, &request.uci)
            .map_err(|error| JsValue::from_str(error.code()))?;
        serde_json::to_string(&result)
            .map_err(|_| JsValue::from_str(ReplayError::InvalidRequest.code()))
    }
}
