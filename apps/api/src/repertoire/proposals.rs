use std::collections::BTreeSet;

use chess2gm_domain::pgn::{
    RepertoireExtractLimits, RepertoirePgnExtract, extract_repertoire_from_pgn,
};

use crate::{repertoire::RepertoireConfig, storage::StorageError};

/// Parses pasted repertoire PGN in a bounded `spawn_blocking` worker (`T-030-02`).
pub async fn parse_pgn_for_side(
    pgn: String,
    side: String,
    cfg: &RepertoireConfig,
) -> Result<RepertoirePgnExtract, StorageError> {
    if pgn.len() > cfg.max_pgn_bytes {
        return Err(StorageError::Invalid("PGN_INPUT_LIMIT"));
    }
    let limits = RepertoireExtractLimits {
        max_bytes: cfg.max_pgn_bytes,
        max_games: cfg.max_pgn_games,
        max_plies: cfg.max_pgn_plies,
        max_nodes: cfg.max_pgn_nodes,
    };
    tokio::task::spawn_blocking(move || extract_repertoire_from_pgn(&pgn, &side, limits))
        .await
        .map_err(|_| StorageError::Invalid("PGN_WORKER_FAILED"))?
        .map_err(StorageError::Invalid)
}

/// Deduplicates extracted own-side candidate `(side, position_key, root_fen, move_uci)` tuples deterministically.
pub fn dedup_candidates(extract: &RepertoirePgnExtract) -> Vec<(String, String, String, String)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for c in &extract.candidates {
        if seen.insert((
            c.side.to_owned(),
            c.position_key.clone(),
            c.move_uci.clone(),
        )) {
            out.push((
                c.side.to_owned(),
                c.position_key.clone(),
                c.root_fen.clone(),
                c.move_uci.clone(),
            ));
        }
    }
    out
}
