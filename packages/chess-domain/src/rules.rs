//! FIDE state that the legal move primitive deliberately does not retain.
use crate::ReplayError;
use chess2gm_contracts::{DrawState, Terminal};
use cozy_chess::{Board, Color, Piece};
use std::collections::BTreeMap;

const MAX_COUNTER: u64 = 9_007_199_254_740_991;

#[derive(Clone)]
pub(crate) struct RulesBoard {
    pub board: Board,
    halfmoves: u64,
    fullmove: u64,
    repetitions: BTreeMap<String, u32>,
    pub history_complete: bool,
}

impl RulesBoard {
    pub fn new(fen: &str, history_complete: bool) -> Result<Self, ReplayError> {
        let fields: Vec<_> = fen.split_whitespace().collect();
        if fields.len() != 6 {
            return Err(ReplayError::InvalidRoot);
        }
        let counter = |text: &str| -> Result<u64, ReplayError> {
            if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
                return Err(ReplayError::InvalidRoot);
            }
            text.parse::<u64>()
                .ok()
                .filter(|n| *n <= MAX_COUNTER)
                .ok_or(ReplayError::InvalidRoot)
        };
        let halfmoves = counter(fields[4])?;
        let fullmove = counter(fields[5])?;
        if fullmove == 0 || (halfmoves > 0 && fields[3] != "-") {
            return Err(ReplayError::InvalidRoot);
        }
        // The original counters are authoritative; cozy's counters are adapter-only.
        let primitive = format!("{} {} 1", fields[..4].join(" "), halfmoves.min(100));
        let board = Board::from_fen(&primitive, false).map_err(|_| ReplayError::InvalidRoot)?;
        let mut value = Self {
            board,
            halfmoves,
            fullmove,
            repetitions: BTreeMap::new(),
            history_complete,
        };
        value.record();
        Ok(value)
    }

    pub fn fen(&self) -> String {
        format!(
            "{} {} {}",
            self.position_key(),
            self.halfmoves,
            self.fullmove
        )
    }

    pub(crate) fn position_key(&self) -> String {
        let fen = self.board.to_string();
        let fields: Vec<_> = fen.split_whitespace().collect();
        // An EP target only changes repetition identity when an EP capture is legal.
        let mut legal_ep = false;
        if self.board.en_passant().is_some() {
            self.board.generate_moves(|moves| {
                for mv in moves {
                    if self.board.piece_on(mv.from) == Some(Piece::Pawn)
                        && mv.from.file() != mv.to.file()
                        && self.board.piece_on(mv.to).is_none()
                    {
                        legal_ep = true;
                        return true;
                    }
                }
                false
            });
        }
        format!(
            "{} {}",
            fields[..3].join(" "),
            if legal_ep { fields[3] } else { "-" }
        )
    }

    fn record(&mut self) {
        *self.repetitions.entry(self.position_key()).or_default() += 1;
    }

    pub fn play(&mut self, mv: cozy_chess::Move) -> Result<(), ReplayError> {
        let pawn = self.board.piece_on(mv.from) == Some(Piece::Pawn);
        self.halfmoves = if pawn || self.is_capture(mv) {
            0
        } else {
            self.halfmoves
                .checked_add(1)
                .filter(|n| *n <= MAX_COUNTER)
                .ok_or(ReplayError::InputLimit)?
        };
        if self.board.side_to_move() == Color::Black {
            self.fullmove = self
                .fullmove
                .checked_add(1)
                .filter(|n| *n <= MAX_COUNTER)
                .ok_or(ReplayError::InputLimit)?;
        }
        self.board.play(mv);
        self.record();
        Ok(())
    }

    pub(crate) fn is_capture(&self, mv: cozy_chess::Move) -> bool {
        self.board.color_on(mv.to) == Some(!self.board.side_to_move())
            || (self.board.piece_on(mv.from) == Some(Piece::Pawn)
                && mv.from.file() != mv.to.file()
                && self.board.piece_on(mv.to).is_none())
    }

    fn proven_dead(&self) -> bool {
        if !(self.board.pieces(Piece::Pawn)
            | self.board.pieces(Piece::Rook)
            | self.board.pieces(Piece::Queen))
        .is_empty()
        {
            return false;
        }
        let bishops = self.board.pieces(Piece::Bishop);
        let knights = self.board.pieces(Piece::Knight);
        if bishops.len() + knights.len() <= 1 {
            return true;
        }
        if !knights.is_empty() {
            return false;
        }
        let mut color = None;
        for square in bishops {
            let current = (square.file() as u8 + square.rank() as u8) % 2;
            if color.is_some_and(|old| old != current) {
                return false;
            }
            color = Some(current);
        }
        true
    }

    pub fn status(&self) -> (Terminal, DrawState) {
        let count = *self.repetitions.get(&self.position_key()).unwrap_or(&0);
        let dead = self.proven_dead();
        let has_moves = self.board.generate_moves(|_| true);
        let reason = if dead {
            Some("DEAD_POSITION")
        } else if count >= 5 {
            Some("FIVEFOLD_REPETITION")
        } else if self.halfmoves >= 150 {
            Some("SEVENTY_FIVE_MOVES")
        } else {
            None
        };
        let terminal = if !has_moves {
            if self.board.checkers().is_empty() {
                Terminal::Stalemate
            } else {
                Terminal::Checkmate
            }
        } else if reason.is_some() {
            Terminal::Draw
        } else {
            Terminal::None
        };
        let active = terminal == Terminal::None;
        let draw = DrawState {
            reason: if terminal == Terminal::Draw {
                reason.map(str::to_string)
            } else {
                None
            },
            repetition_count: count,
            threefold_claim_available: active && count >= 3,
            fifty_move_claim_available: active && self.halfmoves >= 100,
            history_complete: self.history_complete,
            dead_position_assessment: if dead { "PROVEN_DRAW" } else { "NOT_ASSESSED" }.into(),
        };
        (terminal, draw)
    }
}
