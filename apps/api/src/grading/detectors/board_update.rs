use std::{collections::BTreeMap, sync::Arc};

use chess2gm_contracts::{ReplayRequest, training::MoveCorruption};
use chess2gm_domain::replay;

use super::{Applicability, Detection, Detector};
use crate::grading::{
    facts::{Facts, NodeFacts},
    rubric::RubricV2,
};

#[derive(Clone, Copy)]
enum BoardRule {
    VacatedOrigin,
    PreviousCapture,
    RayOccupancy,
}

pub fn rules() -> Vec<Arc<dyn Detector>> {
    vec![
        Arc::new(BoardRule::VacatedOrigin),
        Arc::new(BoardRule::PreviousCapture),
        Arc::new(BoardRule::RayOccupancy),
    ]
}

impl Detector for BoardRule {
    fn id(&self) -> &'static str {
        match self {
            Self::VacatedOrigin => "VACATED_ORIGIN",
            Self::PreviousCapture => "PREVIOUS_CAPTURE",
            Self::RayOccupancy => "RAY_OCCUPANCY_CHANGE",
        }
    }

    fn family(&self) -> &'static str {
        "BOARD_UPDATE"
    }

    fn version(&self) -> &'static str {
        "1"
    }

    fn source_ids(&self) -> &'static [&'static str] {
        match self {
            Self::VacatedOrigin | Self::PreviousCapture => &["RULE-VSSP-01"],
            Self::RayOccupancy => &["RULE-VSSP-02", "RULE-VSSP-03"],
        }
    }

    fn applicable(&self, facts: &Facts, mode: &str, _: &str) -> Applicability {
        if mode != "STRICT_OTB" || facts.nodes.values().any(|node| node.mode != "STRICT_OTB") {
            return Applicability::NotApplicable("ASSISTED_MODE");
        }
        Applicability::Applicable
    }

    fn detect(&self, facts: &Facts, _: Option<&RubricV2>) -> Result<Vec<Detection>, &'static str> {
        let scanned = self.scan(facts);
        if scanned.unsupported {
            Err("BOARD_HISTORY_UNAVAILABLE")
        } else {
            Ok(scanned.observed)
        }
    }
}

#[derive(Default)]
struct Scan {
    observed: Vec<Detection>,
    unsupported: bool,
}

enum Proof<'a> {
    Observed(&'a str),
    Unsupported,
    None,
}

impl BoardRule {
    fn scan(self, facts: &Facts) -> Scan {
        let Some(trace) = Trace::new(facts) else {
            return Scan {
                unsupported: true,
                ..Scan::default()
            };
        };
        let mut scan = Scan::default();
        for (id, node) in &facts.nodes {
            if node.legal_fen.is_none() && node.first_illegal_ply != Some(node.ply) {
                continue;
            }
            let (Some(movement), Some(parent)) =
                (node.movement.as_deref(), node.parent_node_id.as_deref())
            else {
                continue;
            };
            let Some((from, to)) = squares(movement) else {
                scan.unsupported = true;
                continue;
            };
            let Some(board) = trace.boards.get(parent) else {
                scan.unsupported = true;
                continue;
            };
            let proof = match self {
                Self::VacatedOrigin if node.corruption == Some(MoveCorruption::GhostOrigin) => {
                    vacated_origin(&trace, parent, board, from)
                }
                Self::PreviousCapture
                    if node.corruption == Some(MoveCorruption::IllegalGeometry) =>
                {
                    previous_capture(&trace, parent, board, from, to)
                }
                Self::RayOccupancy
                    if node.legal_fen.is_some()
                        || node.corruption == Some(MoveCorruption::BlockedRay) =>
                {
                    changed_ray(&trace, parent, board, from, to, node.legal_fen.is_none())
                }
                _ => Proof::None,
            };
            match proof {
                Proof::Observed(changed_at) => scan.observed.push(Detection {
                    evidence_node_ids: vec![changed_at.to_owned(), id.clone()],
                    blocking_slot: None,
                    detail: None,
                }),
                Proof::Unsupported => scan.unsupported = true,
                Proof::None => {}
            }
        }
        scan
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Piece {
    colour: u8,
    kind: u8,
}

struct Board {
    turn: u8,
    pieces: BTreeMap<String, String>,
}

impl Board {
    fn piece(&self, square: &str) -> Option<Piece> {
        let piece = self.pieces.get(square)?.as_bytes();
        Some(Piece {
            colour: *piece.first()?,
            kind: *piece.get(1)?,
        })
    }
}

struct Trace<'a> {
    facts: &'a Facts,
    boards: BTreeMap<&'a str, Board>,
}

impl<'a> Trace<'a> {
    fn new(facts: &'a Facts) -> Option<Self> {
        let mut boards = BTreeMap::new();
        for (id, node) in &facts.nodes {
            if let Some(fen) = &node.legal_fen {
                let turn = fen.split_whitespace().nth(1)?.as_bytes().first().copied()?;
                let position = replay(&ReplayRequest {
                    root_fen: fen.clone(),
                    moves: Vec::new(),
                })
                .ok()?;
                boards.insert(
                    id.as_str(),
                    Board {
                        turn,
                        pieces: position.pieces,
                    },
                );
            }
        }
        boards.get("root")?;
        Some(Self { facts, boards })
    }

    fn find_step<T>(
        &self,
        mut current: &'a str,
        mut check: impl FnMut(&NodeFacts, &Board, &Board) -> Option<T>,
    ) -> Option<(&'a str, T)> {
        loop {
            let step = self.facts.nodes.get(current)?;
            let parent = step.parent_node_id.as_deref()?;
            if self.facts.nodes.get(parent)?.ply != step.ply.checked_sub(1)? {
                return None;
            }
            let before = self.boards.get(parent)?;
            let after = self.boards.get(current)?;
            if let Some(value) = check(step, before, after) {
                return Some((current, value));
            }
            current = parent;
        }
    }
}

fn vacated_origin<'a>(
    trace: &Trace<'a>,
    parent: &'a str,
    board: &Board,
    square: &str,
) -> Proof<'a> {
    if board.piece(square).is_some() {
        return Proof::Unsupported;
    }
    let changed = trace.find_step(parent, |_, before, after| {
        let previous = before.piece(square);
        (previous != after.piece(square)).then_some(
            previous.is_some_and(|piece| piece.colour == board.turn && piece.colour == before.turn)
                && after.piece(square).is_none(),
        )
    });
    match changed {
        Some((id, true)) => Proof::Observed(id),
        _ => Proof::Unsupported,
    }
}

fn previous_capture<'a>(
    trace: &Trace<'a>,
    parent: &'a str,
    board: &Board,
    from: &str,
    to: &str,
) -> Proof<'a> {
    let Some(piece) = board.piece(from) else {
        return Proof::None;
    };
    let from_bytes = from.as_bytes();
    let to_bytes = to.as_bytes();
    let forward = if piece.colour == b'w' { 1 } else { -1 };
    if piece.kind != b'p'
        || piece.colour != board.turn
        || board.piece(to).is_some()
        || from_bytes[0].abs_diff(to_bytes[0]) != 1
        || (to_bytes[1] as i8 - from_bytes[1] as i8) != forward
    {
        return Proof::None;
    }
    let captured = trace.find_step(parent, |step, before, _| {
        let victim = before.piece(to)?;
        (victim.colour != board.turn && captured_square(step, before).as_deref() == Some(to))
            .then_some(())
    });
    captured.map_or(Proof::Unsupported, |(id, ())| Proof::Observed(id))
}

fn captured_square(step: &NodeFacts, before: &Board) -> Option<String> {
    if !step.attributes.as_ref()?.capture {
        return None;
    }
    let (from, to) = squares(step.movement.as_deref()?)?;
    if before.piece(to).is_some() {
        return Some(to.to_owned());
    }
    let piece = before.piece(from)?;
    let from = from.as_bytes();
    let to = to.as_bytes();
    (piece.kind == b'p' && from[0] != to[0]).then(|| square_name(to[0], from[1]))
}

fn changed_ray<'a>(
    trace: &Trace<'a>,
    parent: &'a str,
    board: &Board,
    from: &str,
    to: &str,
    blocked: bool,
) -> Proof<'a> {
    let Some(piece) = board.piece(from) else {
        return Proof::None;
    };
    if piece.colour != board.turn {
        return Proof::None;
    }
    let from = from.as_bytes();
    let to = to.as_bytes();
    let file = to[0] as i8 - from[0] as i8;
    let rank = to[1] as i8 - from[1] as i8;
    let diagonal = file != 0 && file.abs() == rank.abs();
    let straight = (file == 0) != (rank == 0);
    if !matches!(
        (piece.kind, diagonal, straight),
        (b'b' | b'q', true, _) | (b'r' | b'q', _, true)
    ) {
        return Proof::None;
    }
    for step in 1..file.abs().max(rank.abs()) {
        let square = square_name(
            (from[0] as i8 + file.signum() * step) as u8,
            (from[1] as i8 + rank.signum() * step) as u8,
        );
        let occupied = board.piece(&square).is_some();
        if occupied != blocked {
            continue;
        }
        if let Some((id, ())) = trace.find_step(parent, |_, before, after| {
            (before.piece(&square).is_some() != after.piece(&square).is_some()).then_some(())
        }) {
            return Proof::Observed(id);
        }
    }
    if blocked {
        Proof::Unsupported
    } else {
        Proof::None
    }
}

fn squares(movement: &str) -> Option<(&str, &str)> {
    let labels = (movement.get(..2)?, movement.get(2..4)?);
    [labels.0, labels.1]
        .into_iter()
        .all(|square| {
            let bytes = square.as_bytes();
            (b'a'..=b'h').contains(&bytes[0]) && (b'1'..=b'8').contains(&bytes[1])
        })
        .then_some(labels)
}

fn square_name(file: u8, rank: u8) -> String {
    [char::from(file), char::from(rank)].into_iter().collect()
}
