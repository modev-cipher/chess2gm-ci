use cozy_chess::{
    BitBoard, Board, Color, Piece, Square, get_bishop_moves, get_king_moves, get_knight_moves,
    get_pawn_attacks, get_rook_moves,
};
use std::collections::BTreeMap;

use super::{ReplayError, Terminal, canonical_move, prepare_move, rules::RulesBoard};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveFact {
    pub from: String,
    pub to: String,
    pub piece: &'static str,
    pub is_check: bool,
    pub is_capture: bool,
}

pub fn board_piece_name(fen: &str, square: &str) -> Result<Option<&'static str>, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    let square = square
        .parse::<Square>()
        .map_err(|_| ReplayError::InvalidRequest)?;
    let position = RulesBoard::new(fen, false)?;
    Ok(position.board.piece_on(square).map(piece_name))
}

pub fn board_occupied_pieces(fen: &str) -> Result<BTreeMap<String, &'static str>, ReplayError> {
    if fen.len() > 160 {
        return Err(ReplayError::InvalidRoot);
    }
    let position = RulesBoard::new(fen, false)?;
    let mut pieces = BTreeMap::new();
    for square in position.board.occupied() {
        if let Some(piece) = position.board.piece_on(square) {
            pieces.insert(square.to_string(), piece_name(piece));
        }
    }
    Ok(pieces)
}

pub fn inspect_move(fen: &str, movement: &str) -> Result<MoveFact, ReplayError> {
    let (mut position, mv) = prepare_move(fen, movement)?;
    if canonical_move(&position.board, movement).is_none() {
        return Err(ReplayError::InvalidRequest);
    }
    let piece = position
        .board
        .piece_on(mv.from)
        .map(piece_name)
        .ok_or(ReplayError::InvalidRequest)?;
    let is_capture = position.is_capture(mv);
    position.play(mv)?;
    Ok(MoveFact {
        from: mv.from.to_string(),
        to: mv.to.to_string(),
        piece,
        is_check: !position.board.checkers().is_empty(),
        is_capture,
    })
}

fn piece_name(piece: Piece) -> &'static str {
    match piece {
        Piece::Pawn => "pawn",
        Piece::Knight => "knight",
        Piece::Bishop => "bishop",
        Piece::Rook => "rook",
        Piece::Queen => "queen",
        Piece::King => "king",
    }
}

pub fn is_forcing_reply(fen: &str, movement: &str) -> Result<bool, ReplayError> {
    let (mut position, mv) = prepare_move(fen, movement)?;
    let capture = position.is_capture(mv);
    let before = position.board.clone();
    position.play(mv)?;
    if capture || !position.board.checkers().is_empty() {
        return Ok(true);
    }
    if position.status().0 != Terminal::None {
        return Ok(false);
    }
    let Some(attacker_to_move) = position.board.null_move() else {
        return Ok(false);
    };
    Ok(!(undefended_targets(&attacker_to_move) & !undefended_targets(&before)).is_empty())
}

fn undefended_targets(board: &Board) -> BitBoard {
    let defender = !board.side_to_move();
    let mut targets = BitBoard::EMPTY;
    board.generate_moves(|moves| {
        targets |= moves.to & board.colors(defender);
        false
    });
    targets
        .into_iter()
        .filter(|&target| !is_defended(board, defender, target))
        .collect()
}

fn is_defended(board: &Board, defender: Color, target: Square) -> bool {
    let occupied = board.occupied();
    let queens = board.pieces(Piece::Queen);
    let protection = (get_rook_moves(target, occupied) & (board.pieces(Piece::Rook) | queens))
        | (get_bishop_moves(target, occupied) & (board.pieces(Piece::Bishop) | queens))
        | (get_knight_moves(target) & board.pieces(Piece::Knight))
        | (get_king_moves(target) & board.pieces(Piece::King))
        | (get_pawn_attacks(target, !defender) & board.pieces(Piece::Pawn));
    !(protection & board.colors(defender)).is_empty()
}
