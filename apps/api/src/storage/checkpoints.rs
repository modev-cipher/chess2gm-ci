use super::{
    Repository, SAFE_REVISION, StorageError,
    commands::{command_digest, with_receipt},
};
use chess2gm_contracts::{
    PositionHistory, policy::assistance_policy_for_str, training::TrainingSnapshot,
};
use chess2gm_domain::derive_legality;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use std::collections::{BTreeMap, BTreeSet};

const CHECKPOINT_RULES_VERSION: &str = "chess2gm-checkpoint-rules/1";
pub(crate) const MAX_MOVED_PIECES: usize = 32;
pub(crate) const MAX_REMOVED_SQUARES: usize = 32;
pub(crate) const MAX_PAWN_FILES_CHANGED: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MovedPieceDelta {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredDelta {
    pub moved_pieces: Vec<MovedPieceDelta>,
    pub removed_squares: Vec<String>,
    pub pawn_files_changed: Vec<String>,
}

pub(crate) struct DeclareCheckpoint<'a> {
    pub command_key: &'a str,
    pub node_id: &'a str,
    pub draft_revision: i64,
    pub declared_delta: DeclaredDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorTag {
    White,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoardPiece {
    color: ColorTag,
    kind: PieceKind,
}

impl BoardPiece {
    fn from_fen_char(ch: u8) -> Option<Self> {
        let (color, kind) = match ch {
            b'P' => (ColorTag::White, PieceKind::Pawn),
            b'N' => (ColorTag::White, PieceKind::Knight),
            b'B' => (ColorTag::White, PieceKind::Bishop),
            b'R' => (ColorTag::White, PieceKind::Rook),
            b'Q' => (ColorTag::White, PieceKind::Queen),
            b'K' => (ColorTag::White, PieceKind::King),
            b'p' => (ColorTag::Black, PieceKind::Pawn),
            b'n' => (ColorTag::Black, PieceKind::Knight),
            b'b' => (ColorTag::Black, PieceKind::Bishop),
            b'r' => (ColorTag::Black, PieceKind::Rook),
            b'q' => (ColorTag::Black, PieceKind::Queen),
            b'k' => (ColorTag::Black, PieceKind::King),
            _ => return None,
        };
        Some(Self { color, kind })
    }
}

fn parse_square_index(square: &str) -> Option<usize> {
    let bytes = square.as_bytes();
    if bytes.len() != 2 || !(b'a'..=b'h').contains(&bytes[0]) || !(b'1'..=b'8').contains(&bytes[1])
    {
        return None;
    }
    let file = usize::from(bytes[0] - b'a');
    let rank = usize::from(bytes[1] - b'1');
    Some(rank * 8 + file)
}

fn parse_fen_board(fen: &str) -> Option<[Option<BoardPiece>; 64]> {
    let placement = fen.split_whitespace().next()?;
    let mut board = [None; 64];
    let mut rank_count = 0usize;
    for (row_idx, rank_str) in placement.split('/').enumerate() {
        if row_idx >= 8 {
            return None;
        }
        let rank = 7 - row_idx;
        let mut file = 0usize;
        for byte in rank_str.bytes() {
            if (b'1'..=b'8').contains(&byte) {
                file += usize::from(byte - b'0');
            } else {
                let piece = BoardPiece::from_fen_char(byte)?;
                if file >= 8 {
                    return None;
                }
                board[rank * 8 + file] = Some(piece);
                file += 1;
            }
        }
        if file != 8 {
            return None;
        }
        rank_count += 1;
    }
    (rank_count == 8).then_some(board)
}

fn promotion_rank(color: ColorTag) -> usize {
    match color {
        ColorTag::White => 7,
        ColorTag::Black => 0,
    }
}

fn pawn_color(square_piece: Option<BoardPiece>) -> Option<ColorTag> {
    square_piece
        .filter(|p| p.kind == PieceKind::Pawn)
        .map(|p| p.color)
}

/// Deterministically checks whether `delta` matches the exact piece and pawn-file
/// difference between `root_fen` and `target_fen`.
pub fn assess_checkpoint_delta(root_fen: &str, target_fen: &str, delta: &DeclaredDelta) -> bool {
    let Some(root) = parse_fen_board(root_fen) else {
        return false;
    };
    let Some(target) = parse_fen_board(target_fen) else {
        return false;
    };

    let mut remaining_vacated: BTreeMap<usize, BoardPiece> = BTreeMap::new();
    let mut remaining_arrived: BTreeMap<usize, BoardPiece> = BTreeMap::new();

    for (sq, (root_sq, target_sq)) in root.iter().zip(target.iter()).enumerate() {
        if root_sq != target_sq {
            if let Some(piece) = *root_sq {
                remaining_vacated.insert(sq, piece);
            }
            if let Some(piece) = *target_sq {
                remaining_arrived.insert(sq, piece);
            }
        }
    }

    for moved in &delta.moved_pieces {
        let Some(from_sq) = parse_square_index(&moved.from) else {
            return false;
        };
        let Some(to_sq) = parse_square_index(&moved.to) else {
            return false;
        };
        if from_sq == to_sq {
            return false;
        }
        let Some(from_piece) = remaining_vacated.remove(&from_sq) else {
            return false;
        };
        let Some(to_piece) = remaining_arrived.remove(&to_sq) else {
            return false;
        };
        let valid_transition = from_piece == to_piece
            || (from_piece.kind == PieceKind::Pawn
                && to_piece.color == from_piece.color
                && !matches!(to_piece.kind, PieceKind::Pawn | PieceKind::King)
                && (to_sq / 8) == promotion_rank(to_piece.color));
        if !valid_transition {
            return false;
        }
    }

    if !remaining_arrived.is_empty() {
        return false;
    }

    let mut expected_removed: BTreeSet<usize> = remaining_vacated.keys().copied().collect();
    if delta.removed_squares.len() != expected_removed.len() {
        return false;
    }
    for sq_str in &delta.removed_squares {
        let Some(sq) = parse_square_index(sq_str) else {
            return false;
        };
        if !expected_removed.remove(&sq) {
            return false;
        }
    }
    if !expected_removed.is_empty() {
        return false;
    }

    let mut expected_pawn_files: BTreeSet<u8> = BTreeSet::new();
    for file in 0..8u8 {
        let changed = (0..8usize).any(|rank| {
            let sq = rank * 8 + usize::from(file);
            pawn_color(root[sq]) != pawn_color(target[sq])
        });
        if changed {
            expected_pawn_files.insert(b'a' + file);
        }
    }

    if delta.pawn_files_changed.len() != expected_pawn_files.len() {
        return false;
    }
    for file_str in &delta.pawn_files_changed {
        let bytes = file_str.as_bytes();
        if bytes.len() != 1 || !expected_pawn_files.remove(&bytes[0]) {
            return false;
        }
    }
    expected_pawn_files.is_empty()
}

pub(crate) fn valid_square_str(square: &str) -> bool {
    parse_square_index(square).is_some()
}

pub(crate) fn valid_file_str(file: &str) -> bool {
    let bytes = file.as_bytes();
    bytes.len() == 1 && (b'a'..=b'h').contains(&bytes[0])
}

async fn ensure_checkpoint_manifest(
    connection: &mut PgConnection,
    configured: Option<&str>,
) -> Result<String, StorageError> {
    if let Some(manifest) = configured {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM c2gm.evaluator_manifests WHERE manifest_sha256=$1)",
        )
        .bind(manifest)
        .fetch_one(&mut *connection)
        .await?;
        if exists {
            return Ok(manifest.to_owned());
        }
    }
    let descriptor = json!({
        "kind": "CHECKPOINT_RULES",
        "rulesVersion": CHECKPOINT_RULES_VERSION,
        "legalityVersion": super::LEGALITY_RULES_VERSION,
    });
    let manifest_sha256 = crate::engine::manifest::manifest_digest(&descriptor)
        .map_err(|_| StorageError::Invalid("INVALID_EVALUATOR_MANIFEST"))?;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, $2)
         ON CONFLICT (manifest_sha256) DO NOTHING",
    )
    .bind(&manifest_sha256)
    .bind(&descriptor)
    .execute(connection)
    .await?;
    Ok(manifest_sha256)
}

impl Repository {
    pub(crate) async fn declare_checkpoint(
        &self,
        principal: &str,
        run_id: &str,
        input: DeclareCheckpoint<'_>,
    ) -> Result<Value, StorageError> {
        if !(0..=SAFE_REVISION).contains(&input.draft_revision)
            || input.declared_delta.moved_pieces.len() > MAX_MOVED_PIECES
            || input.declared_delta.removed_squares.len() > MAX_REMOVED_SQUARES
            || input.declared_delta.pawn_files_changed.len() > MAX_PAWN_FILES_CHANGED
        {
            return Err(StorageError::Invalid("INVALID_CHECKPOINT_REQUEST"));
        }

        let delta_value = serde_json::to_value(&input.declared_delta)
            .map_err(|_| StorageError::Invalid("INVALID_CHECKPOINT_REQUEST"))?;
        let digest = command_digest(json!([
            run_id,
            input.node_id,
            input.draft_revision,
            delta_value
        ]))?;

        with_receipt(
            self.pool(),
            principal,
            "DECLARE_CHECKPOINT",
            input.command_key,
            &digest,
            async |tx| {
                let run_row = sqlx::query(
                    "SELECT r.mode::text, r.position_id::text, p.root_fen, p.history,
                            EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
                     FROM c2gm.runs r
                     JOIN c2gm.positions p USING(position_id)
                     WHERE r.run_id = $1 AND r.principal_id = $2
                     FOR UPDATE OF r",
                )
                .bind(run_id)
                .bind(principal)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::NotFound)?;

                let resolved: bool = run_row.try_get("resolved")?;
                if resolved {
                    return Err(StorageError::RunAlreadyResolved);
                }

                let mode: String = run_row.try_get("mode")?;
                let policy = assistance_policy_for_str(&mode)
                    .ok_or(StorageError::Invalid("INVALID_MODE"))?;
                let root_fen: String = run_row.try_get("root_fen")?;
                let history: PositionHistory =
                    serde_json::from_value(run_row.try_get("history")?)
                        .map_err(|_| StorageError::Invalid("INVALID_HISTORY"))?;

                let snapshot_value: Value = sqlx::query_scalar(
                    "SELECT snapshot FROM c2gm.drafts
                     WHERE run_id = $1 AND revision = $2
                     ORDER BY updated_at DESC, draft_id
                     LIMIT 1",
                )
                .bind(run_id)
                .bind(input.draft_revision)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::Invalid("CHECKPOINT_DRAFT_NOT_FOUND"))?;

                let snapshot: TrainingSnapshot = serde_json::from_value(snapshot_value.clone())
                    .map_err(|_| StorageError::Invalid("INVALID_SNAPSHOT_SHAPE"))?;

                if !snapshot.nodes.contains_key(input.node_id) {
                    return Err(StorageError::Invalid("CHECKPOINT_NODE_NOT_FOUND"));
                }

                let checkpoint_id: String = sqlx::query_scalar(
                    "INSERT INTO c2gm.checkpoint_inputs(
                         checkpoint_id, run_id, node_id, declared_delta, draft_revision, provisional_snapshot
                     )
                     VALUES(gen_random_uuid()::text, $1, $2, $3, $4, $5)
                     RETURNING checkpoint_id::text",
                )
                .bind(run_id)
                .bind(input.node_id)
                .bind(&delta_value)
                .bind(input.draft_revision)
                .bind(&snapshot_value)
                .fetch_one(&mut **tx)
                .await?;

                let legality = derive_legality(&root_fen, &history, &snapshot.nodes)
                    .map_err(|_| StorageError::Invalid("INVALID_POSITION_HISTORY"))?;
                let node_legality = legality.get(input.node_id);

                if let Some(facts) = node_legality
                    && facts.strictly_legal
                    && let Some(ref target_fen) = facts.strict_fen
                {
                    let passed =
                        assess_checkpoint_delta(&root_fen, target_fen, &input.declared_delta);
                    let manifest_sha256 =
                        ensure_checkpoint_manifest(tx, self.default_manifest_sha256()).await?;
                    sqlx::query(
                        "INSERT INTO c2gm.checkpoint_assessments(
                             assessment_id, checkpoint_id, manifest_sha256, passed
                         )
                         VALUES(gen_random_uuid()::text, $1, $2, $3)",
                    )
                    .bind(&checkpoint_id)
                    .bind(&manifest_sha256)
                    .bind(passed)
                    .execute(&mut **tx)
                    .await?;

                    if policy.verify_checkpoint {
                        Ok(json!({ "checkpointId": checkpoint_id, "passed": passed }))
                    } else {
                        Ok(json!({ "checkpointId": checkpoint_id, "recorded": true }))
                    }
                } else if policy.verify_checkpoint {
                    Err(StorageError::Invalid("CHECKPOINT_UNASSESSABLE"))
                } else {
                    Ok(json!({ "checkpointId": checkpoint_id, "recorded": true }))
                }
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    fn mv(from: &str, to: &str) -> MovedPieceDelta {
        MovedPieceDelta {
            from: from.into(),
            to: to.into(),
        }
    }

    fn delta(
        moved: Vec<MovedPieceDelta>,
        removed: Vec<&str>,
        pawn_files: Vec<&str>,
    ) -> DeclaredDelta {
        DeclaredDelta {
            moved_pieces: moved,
            removed_squares: removed.into_iter().map(str::to_owned).collect(),
            pawn_files_changed: pawn_files.into_iter().map(str::to_owned).collect(),
        }
    }

    #[test]
    fn assess_checkpoint_delta_handles_quiet_move_and_rejects_mismatch() {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        assert!(assess_checkpoint_delta(
            START_FEN,
            after_e4,
            &delta(vec![mv("e2", "e4")], vec![], vec!["e"])
        ));
        // Wrong destination
        assert!(!assess_checkpoint_delta(
            START_FEN,
            after_e4,
            &delta(vec![mv("e2", "e3")], vec![], vec!["e"])
        ));
        // Missing pawn file
        assert!(!assess_checkpoint_delta(
            START_FEN,
            after_e4,
            &delta(vec![mv("e2", "e4")], vec![], vec![])
        ));
        // Extra removed square
        assert!(!assess_checkpoint_delta(
            START_FEN,
            after_e4,
            &delta(vec![mv("e2", "e4")], vec!["e2"], vec!["e"])
        ));
    }

    #[test]
    fn assess_checkpoint_delta_handles_captures_and_en_passant() {
        let before_ep = "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2";
        let after_ep = "k7/8/3P4/8/8/8/8/4K3 b - - 0 2";
        assert!(assess_checkpoint_delta(
            before_ep,
            after_ep,
            &delta(vec![mv("e5", "d6")], vec!["d5"], vec!["d", "e"])
        ));
        assert!(!assess_checkpoint_delta(
            before_ep,
            after_ep,
            &delta(vec![mv("e5", "d6")], vec![], vec!["d", "e"])
        ));

        // 1. e4 d5 2. exd5 Qxd5
        let after_qxd5 = "rnb1kbnr/ppp1pppp/8/3q4/8/8/PPPP1PPP/RNBQKBNR w KQkq - 0 3";
        assert!(assess_checkpoint_delta(
            START_FEN,
            after_qxd5,
            &delta(vec![mv("d8", "d5")], vec!["d7", "e2"], vec!["d", "e"])
        ));
        // Duplicate removed square rejected
        assert!(!assess_checkpoint_delta(
            START_FEN,
            after_qxd5,
            &delta(vec![mv("d8", "d5")], vec!["d7", "d7"], vec!["d", "e"])
        ));
    }

    #[test]
    fn assess_checkpoint_delta_handles_castling_promotion_and_vacated_replacement() {
        let before_castle = "4k3/8/8/8/8/8/8/4K2R w K - 0 1";
        let after_castle = "4k3/8/8/8/8/8/8/5RK1 b - - 1 1";
        assert!(assess_checkpoint_delta(
            before_castle,
            after_castle,
            &delta(vec![mv("e1", "g1"), mv("h1", "f1")], vec![], vec![])
        ));
        assert!(!assess_checkpoint_delta(
            before_castle,
            after_castle,
            &delta(vec![mv("e1", "g1")], vec![], vec![])
        ));

        let before_promo = "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        let after_promo_capture = "1Q2k3/8/8/8/8/8/8/4K3 b - - 0 1";
        assert!(assess_checkpoint_delta(
            before_promo,
            after_promo_capture,
            &delta(vec![mv("a7", "b8")], vec!["b8"], vec!["a"])
        ));

        // 1. e3 a6 2. Be2 (bishop moves onto vacated e2 pawn square)
        let after_be2 = "rnbqkbnr/1ppppppp/p7/8/8/4P3/PPPPBPPP/RNBQK1NR b KQkq - 1 2";
        assert!(assess_checkpoint_delta(
            START_FEN,
            after_be2,
            &delta(
                vec![mv("e2", "e3"), mv("f1", "e2"), mv("a7", "a6")],
                vec![],
                vec!["a", "e"]
            )
        ));
    }

    #[test]
    fn assess_checkpoint_delta_handles_identity_and_invalid_fens() {
        assert!(assess_checkpoint_delta(
            START_FEN,
            START_FEN,
            &delta(vec![], vec![], vec![])
        ));
        assert!(!assess_checkpoint_delta(
            "invalid-fen",
            START_FEN,
            &delta(vec![], vec![], vec![])
        ));
    }
}
