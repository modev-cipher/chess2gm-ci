//! Standard algebraic notation for display. Legality and evaluation stay with replay.
use crate::{ReplayError, Terminal, canonical_move, rules::RulesBoard};
use cozy_chess::{Board, Move, Piece};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SanMove {
    pub uci: String,
    pub san: String,
    pub check: bool,
    pub checkmate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SanLine {
    pub moves: Vec<SanMove>,
    pub first_illegal_ply: Option<usize>,
}

pub fn san_line(fen: &str, moves: &[String]) -> Result<SanLine, ReplayError> {
    if fen.len() > 160 || moves.len() > crate::MAX_REPLAY_PLIES {
        return Err(ReplayError::InputLimit);
    }
    let mut state = RulesBoard::new(fen, false)?;
    let mut out = Vec::with_capacity(moves.len());
    for (index, raw) in moves.iter().enumerate() {
        let mv = (state.status().0 == Terminal::None)
            .then(|| canonical_move(&state.board, raw))
            .flatten();
        let Some(mv) = mv else {
            return Ok(SanLine {
                moves: out,
                first_illegal_ply: Some(index + 1),
            });
        };
        let body = san_body(&state.board, mv);
        state.play(mv)?;
        let check = !state.board.checkers().is_empty();
        let checkmate = check && !state.board.generate_moves(|_| true);
        let suffix = if checkmate {
            "#"
        } else if check {
            "+"
        } else {
            ""
        };
        out.push(SanMove {
            uci: raw.clone(),
            san: format!("{body}{suffix}"),
            check,
            checkmate,
        });
    }
    Ok(SanLine {
        moves: out,
        first_illegal_ply: None,
    })
}

fn san_body(board: &Board, mv: Move) -> String {
    let piece = board.piece_on(mv.from).unwrap_or(Piece::Pawn);
    let side = board.side_to_move();
    if piece == Piece::King && board.color_on(mv.to) == Some(side) {
        return if mv.to.file() > mv.from.file() {
            "O-O".to_owned()
        } else {
            "O-O-O".to_owned()
        };
    }
    let capture = board.color_on(mv.to) == Some(!side)
        || (piece == Piece::Pawn && mv.from.file() != mv.to.file());
    let destination = mv.to.to_string();
    let promotion = mv
        .promotion
        .map(|p| format!("={}", piece_letter(p)))
        .unwrap_or_default();
    if piece == Piece::Pawn {
        let from_file = mv.from.to_string()[..1].to_owned();
        return if capture {
            format!("{from_file}x{destination}{promotion}")
        } else {
            format!("{destination}{promotion}")
        };
    }
    let mut rivals = Vec::new();
    if piece != Piece::King {
        board.generate_moves(|moves| {
            for other in moves {
                if other.to == mv.to
                    && other.from != mv.from
                    && board.piece_on(other.from) == Some(piece)
                {
                    rivals.push(other.from);
                }
            }
            false
        });
    }
    let from = mv.from.to_string();
    let disambiguation = if rivals.is_empty() {
        String::new()
    } else if rivals.iter().all(|sq| sq.file() != mv.from.file()) {
        from[..1].to_owned()
    } else if rivals.iter().all(|sq| sq.rank() != mv.from.rank()) {
        from[1..].to_owned()
    } else {
        from
    };
    format!(
        "{}{}{}{}",
        piece_letter(piece),
        disambiguation,
        if capture { "x" } else { "" },
        destination
    )
}

fn piece_letter(piece: Piece) -> char {
    match piece {
        Piece::Pawn => 'P',
        Piece::Knight => 'N',
        Piece::Bishop => 'B',
        Piece::Rook => 'R',
        Piece::Queen => 'Q',
        Piece::King => 'K',
    }
}
