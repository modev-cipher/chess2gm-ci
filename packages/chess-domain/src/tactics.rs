use cozy_chess::{
    BitBoard, Board, Color, Move, Piece, Square, get_bishop_moves, get_king_moves,
    get_knight_moves, get_pawn_attacks, get_rook_moves,
};
use std::{cmp::Reverse, collections::BTreeMap};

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

pub fn exchange_gain(fen: &str, movement: &str) -> Result<i32, ReplayError> {
    let (position, mv) = prepare_move(fen, movement)?;
    Ok(exchange_gain_on(&position.board, mv))
}

pub fn offered_material(fen: &str, movement: &str) -> Result<i32, ReplayError> {
    let (position, mv) = prepare_move(fen, movement)?;
    let won_by_move = captured_value(&position.board, mv) + promotion_gain(mv);
    Ok((best_reply_capture_gain(position, mv)? - won_by_move).max(0))
}

fn best_reply_capture_gain(mut position: RulesBoard, mv: Move) -> Result<i32, ReplayError> {
    position.play(mv)?;
    if position.status().0 != Terminal::None {
        return Ok(0);
    }
    let mut best = 0;
    position.board.generate_moves(|moves| {
        for reply in moves {
            if is_capture(&position.board, reply) {
                best = best.max(exchange_gain_on(&position.board, reply));
            }
        }
        false
    });
    Ok(best)
}

const fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 1,
        Piece::Knight | Piece::Bishop => 3,
        Piece::Rook => 5,
        Piece::Queen => 9,
        Piece::King => 0,
    }
}

const fn attacker_order(piece: Piece) -> i32 {
    match piece {
        Piece::King => 100,
        _ => piece_value(piece),
    }
}

fn is_en_passant(board: &Board, mv: Move) -> bool {
    board.piece_on(mv.from) == Some(Piece::Pawn)
        && mv.from.file() != mv.to.file()
        && board.piece_on(mv.to).is_none()
}

fn is_capture(board: &Board, mv: Move) -> bool {
    board.color_on(mv.to) == Some(!board.side_to_move()) || is_en_passant(board, mv)
}

fn captured_value(board: &Board, mv: Move) -> i32 {
    if board.color_on(mv.to) == Some(!board.side_to_move()) {
        board.piece_on(mv.to).map_or(0, piece_value)
    } else if is_en_passant(board, mv) {
        piece_value(Piece::Pawn)
    } else {
        0
    }
}

fn promotion_gain(mv: Move) -> i32 {
    mv.promotion
        .map_or(0, |piece| piece_value(piece) - piece_value(Piece::Pawn))
}

fn least_valuable_capture(board: &Board, target: Square) -> Option<Move> {
    let mut best: Option<((i32, Reverse<i32>), Move)> = None;
    let target_bb = target.bitboard();
    board.generate_moves(|mut moves| {
        if (moves.to & target_bb).is_empty() {
            return false;
        }
        let Some(piece) = board.piece_on(moves.from) else {
            return false;
        };
        moves.to &= target_bb;
        for mv in moves {
            let key = (
                attacker_order(piece),
                Reverse(mv.promotion.map_or(0, piece_value)),
            );
            if best.is_none_or(|(best_key, _)| key < best_key) {
                best = Some((key, mv));
            }
        }
        false
    });
    best.map(|(_, mv)| mv)
}

fn exchange_gain_on(board: &Board, first_move: Move) -> i32 {
    let Some(first_piece) = board.piece_on(first_move.from) else {
        return 0;
    };
    let target = first_move.to;
    let first_gain = captured_value(board, first_move) + promotion_gain(first_move);
    let mut piece_on_target = first_move.promotion.unwrap_or(first_piece);
    let mut sim = board.clone();
    sim.play(first_move);
    let mut replies = Vec::new();
    while let Some(reply) = least_valuable_capture(&sim, target) {
        let Some(reply_piece) = sim.piece_on(reply.from) else {
            break;
        };
        replies.push(piece_value(piece_on_target) + promotion_gain(reply));
        piece_on_target = reply.promotion.unwrap_or(reply_piece);
        sim.play(reply);
    }
    let mut net = 0;
    for reply_gain in replies.into_iter().rev() {
        net = (reply_gain - net).max(0);
    }
    first_gain - net
}

#[cfg(test)]
mod tests {
    use super::{exchange_gain, offered_material};

    #[test]
    fn defended_and_undefended_captures() {
        let undefended = "4k3/8/8/3p4/8/8/8/3QK3 w - - 0 1";
        assert_eq!(exchange_gain(undefended, "d1d5").unwrap(), 1);
        assert_eq!(offered_material(undefended, "d1d5").unwrap(), 0);

        let defended = "4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1";
        assert_eq!(exchange_gain(defended, "d1d5").unwrap(), -8);
        assert_eq!(offered_material(defended, "d1d5").unwrap(), 8);
    }

    #[test]
    fn pinned_defender_cannot_recapture() {
        let pinned = "4k3/4n3/8/3p4/8/8/8/3QRK2 w - - 0 1";
        assert_eq!(exchange_gain(pinned, "d1d5").unwrap(), 1);
        assert_eq!(offered_material(pinned, "d1d5").unwrap(), 0);

        let unpinned = "6k1/4n3/8/3p4/8/8/8/3QRK2 w - - 0 1";
        assert_eq!(exchange_gain(unpinned, "d1d5").unwrap(), -8);
        assert_eq!(offered_material(unpinned, "d1d5").unwrap(), 8);
    }

    #[test]
    fn xray_battery_on_file_counts_hidden_rook() {
        let winning_xray = "4k3/3r4/8/3n4/8/8/3R4/3RK3 w - - 0 1";
        assert_eq!(exchange_gain(winning_xray, "d2d5").unwrap(), 3);
        assert_eq!(offered_material(winning_xray, "d2d5").unwrap(), 0);

        let losing_to_battery = "3rk3/3r4/8/3n4/8/8/3R4/3RK3 w - - 0 1";
        assert_eq!(exchange_gain(losing_to_battery, "d2d5").unwrap(), -2);
        assert_eq!(offered_material(losing_to_battery, "d2d5").unwrap(), 2);
    }

    #[test]
    fn en_passant_counts_captured_pawn_and_recapture() {
        let undefended = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
        assert_eq!(exchange_gain(undefended, "e5d6").unwrap(), 1);
        assert_eq!(offered_material(undefended, "e5d6").unwrap(), 0);

        let defended = "4k3/2p5/8/3pP3/8/8/8/4K3 w - d6 0 1";
        assert_eq!(exchange_gain(defended, "e5d6").unwrap(), 0);
        assert_eq!(offered_material(defended, "e5d6").unwrap(), 0);
    }

    #[test]
    fn promotion_capture_counts_upgrade_and_recapture() {
        let undefended = "3r3k/4P3/8/8/8/8/8/4K3 w - - 0 1";
        assert_eq!(exchange_gain(undefended, "e7d8q").unwrap(), 13);
        assert_eq!(offered_material(undefended, "e7d8q").unwrap(), 0);
        assert_eq!(exchange_gain(undefended, "e7d8n").unwrap(), 7);

        let defended = "r2r3k/4P3/8/8/8/8/8/4K3 w - - 0 1";
        assert_eq!(exchange_gain(defended, "e7d8q").unwrap(), 4);
        assert_eq!(offered_material(defended, "e7d8q").unwrap(), 0);

        let quiet_promotion = "1k6/8/8/8/8/8/1p6/2R4K b - - 0 1";
        assert_eq!(offered_material(quiet_promotion, "b2b1q").unwrap(), 1);

        let promo_recapture = "4k3/8/8/8/8/3Q4/4p2K/3r4 w - - 0 1";
        assert_eq!(exchange_gain(promo_recapture, "d3d1").unwrap(), -12);
    }

    #[test]
    fn queen_sacrifice_offered_material_subtracts_captured_piece() {
        let fen = "4k3/6p1/5n2/8/8/5Q2/8/4K3 w - - 0 1";
        assert_eq!(exchange_gain(fen, "f3f6").unwrap(), -6);
        assert_eq!(offered_material(fen, "f3f6").unwrap(), 6);

        let quiet_hang = "4k3/8/5p2/8/8/5Q2/8/4K3 w - - 0 1";
        assert_eq!(offered_material(quiet_hang, "f3e4").unwrap(), 0);
        let rook_capture = "4k3/6p1/5r2/8/8/5Q2/8/4K3 w - - 0 1";
        assert_eq!(offered_material(rook_capture, "f3f6").unwrap(), 4);
    }

    #[test]
    fn equal_trade_and_no_capture_reply_give_zero() {
        let trade = "4k3/4n3/8/3n4/8/2N5/8/4K3 w - - 0 1";
        assert_eq!(exchange_gain(trade, "c3d5").unwrap(), 0);
        assert_eq!(offered_material(trade, "c3d5").unwrap(), 0);

        let quiet = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
        assert_eq!(offered_material(quiet, "e2e4").unwrap(), 0);
    }

    #[test]
    fn king_cannot_recapture_defended_piece() {
        let defended = "4k3/3n4/8/8/B7/8/8/3QK3 w - - 0 1";
        assert_eq!(exchange_gain(defended, "d1d7").unwrap(), 3);
        assert_eq!(offered_material(defended, "d1d7").unwrap(), 0);

        let undefended = "4k3/3n4/8/8/8/8/8/3QK3 w - - 0 1";
        assert_eq!(exchange_gain(undefended, "d1d7").unwrap(), -6);
        assert_eq!(offered_material(undefended, "d1d7").unwrap(), 6);
    }
}
