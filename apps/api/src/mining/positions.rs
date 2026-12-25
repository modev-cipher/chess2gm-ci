use chess2gm_contracts::{
    PositionHistory,
    exercise::{ExercisePool, ExerciseRights, ExerciseSource},
};
use chess2gm_domain::position_key;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Row, types::Json};

use crate::{
    games::measures::PlyPositionEval,
    grading::verify::VerificationEngine,
    identity::{random_hex, sha256_hex},
    mining::{
        MiningConfig,
        candidates::{collect_candidate_moments, pick_spaced_candidates},
        suitability::{SuitabilityOutcome, assess_and_admit_candidate},
    },
    storage::{
        StorageError,
        exercises::{ExerciseItem, ExercisePosition, ItemAccess, insert_item, insert_position},
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MinedItemRecord {
    pub exercise_version_id: String,
    pub position_id: String,
    pub item_id: String,
    pub ply: usize,
    pub status: &'static str,
    pub truth_source_type: &'static str,
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiningSummary {
    pub source_game_id: String,
    pub created: Vec<MinedItemRecord>,
    pub skipped_benchmark: usize,
    pub skipped_duplicate: usize,
}

/// Extracts personal practice items from an evaluated `source_game`, enforcing:
/// - full eval completeness,
/// - benchmark pool separation by normalized position key,
/// - re-scan deduplication via `c2gm.position_sources`,
/// - private (`owner_principal_id`) ownership + `suitability::assess_and_admit_candidate`.
pub async fn mine_game_positions(
    pool: &PgPool,
    evaluator: &dyn VerificationEngine,
    principal_id: &str,
    source_game_id: &str,
    config_version: &str,
    manifest_sha256: &str,
    cfg: &MiningConfig,
) -> Result<MiningSummary, StorageError> {
    cfg.validate().map_err(StorageError::Invalid)?;

    let mut tx = pool.begin().await?;
    crate::storage::lock_active_principal(&mut tx, principal_id).await?;

    let game_row = sqlx::query(
        "SELECT sg.root_fen, sg.moves, sg.player_color, sg.content_sha256::text
         FROM c2gm.source_games sg
         WHERE sg.source_game_id = $1
           AND sg.principal_id IN (SELECT c2gm.principal_scope($2))
         FOR UPDATE",
    )
    .bind(source_game_id)
    .bind(principal_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    let root_fen: String = game_row.get("root_fen");
    let moves: Vec<String> = serde_json::from_value(game_row.get::<Value, _>("moves"))
        .map_err(|_| StorageError::Invalid("INVALID_SOURCE_GAME_MOVES"))?;
    let player_is_white = game_row.get::<String, _>("player_color") == "w";
    let game_sha256: String = game_row.get("content_sha256");

    let eval_rows: Vec<Json<PlyPositionEval>> = sqlx::query_scalar(
        "SELECT eval FROM c2gm.game_move_evals
         WHERE source_game_id = $1 AND config_version = $2
         ORDER BY ply ASC",
    )
    .bind(source_game_id)
    .bind(config_version)
    .fetch_all(&mut *tx)
    .await?;

    let evals: Vec<PlyPositionEval> = eval_rows.into_iter().map(|j| j.0).collect();
    let raw_candidates = collect_candidate_moments(&root_fen, &moves, player_is_white, &evals, cfg)
        .map_err(StorageError::Invalid)?;

    let mut created = Vec::new();
    let mut skipped_benchmark = 0usize;
    let mut skipped_duplicate = 0usize;
    let mut eligible = Vec::new();

    for cand in raw_candidates {
        let pos_key = position_key(&cand.root_fen)
            .map_err(|_| StorageError::Invalid("INVALID_POSITION_FEN"))?;

        let in_benchmark: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.exercise_versions ev
               JOIN c2gm.items i USING(item_id)
               JOIN c2gm.positions p USING(position_id)
               WHERE i.pool = 'BENCHMARK' AND p.position_key = $1
             )",
        )
        .bind(&pos_key)
        .fetch_one(&mut *tx)
        .await?;
        if in_benchmark {
            skipped_benchmark += 1;
            continue;
        }

        let already_mined: bool = sqlx::query_scalar(
            "SELECT EXISTS(
               SELECT FROM c2gm.position_sources ps
               WHERE ps.principal_id IN (SELECT c2gm.principal_scope($1))
                 AND ps.source_game_id = $2
                 AND ps.ply = $3
             )",
        )
        .bind(principal_id)
        .bind(source_game_id)
        .bind(cand.ply as i32)
        .fetch_one(&mut *tx)
        .await?;
        if already_mined {
            skipped_duplicate += 1;
            continue;
        }

        eligible.push(cand);
    }

    let candidates = pick_spaced_candidates(eligible, cfg);
    for cand in candidates {
        let position_id = format!(
            "pos-{}",
            random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        let item_id = format!(
            "itm-{}",
            random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        let source_sha256 = sha256_hex(&format!("{source_game_id}:{}:{game_sha256}", cand.ply));

        insert_position(
            &mut tx,
            &ExercisePosition {
                position_id: position_id.clone(),
                root_fen: cand.root_fen.clone(),
                history: PositionHistory {
                    start_fen: root_fen.clone(),
                    moves: cand.prior_moves.clone(),
                    completeness: "COMPLETE".to_owned(),
                },
                provenance: json!({
                    "origin": "PERSONAL_GAME",
                    "miningVersion": cfg.mining_version,
                }),
                rights: ExerciseRights::Usable,
                owner_principal_id: Some(principal_id.to_owned()),
            },
        )
        .await?;

        sqlx::query(
            "INSERT INTO c2gm.position_sources(
               position_id, principal_id, source_game_id, ply, source_sha256,
               mining_version, revision_id
             ) VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(&position_id)
        .bind(principal_id)
        .bind(source_game_id)
        .bind(cand.ply as i32)
        .bind(&source_sha256)
        .bind(&cfg.mining_version)
        .bind(&cfg.revision_id)
        .execute(&mut *tx)
        .await?;

        insert_item(
            &mut tx,
            &ExerciseItem {
                item_id: item_id.clone(),
                pool: ExercisePool::Training,
                owner_principal_id: Some(principal_id.to_owned()),
                source: ExerciseSource {
                    source_id: source_game_id.to_owned(),
                    rights_tag: ExerciseRights::Usable,
                    locator: format!("source_game:{source_game_id}#ply={}", cand.ply),
                },
                access: ItemAccess::Free,
            },
        )
        .await?;

        let fallback = cand.best_uci.as_deref().unwrap_or(cand.played_uci.as_str());
        let outcome: SuitabilityOutcome = assess_and_admit_candidate(
            &mut tx,
            evaluator,
            &item_id,
            &position_id,
            source_game_id,
            cand.ply,
            &root_fen,
            &cand.root_fen,
            &cand.prior_moves,
            fallback,
            principal_id,
            manifest_sha256,
            cfg,
        )
        .await?;

        created.push(MinedItemRecord {
            exercise_version_id: outcome.exercise_version_id,
            position_id,
            item_id,
            ply: cand.ply,
            status: outcome.status,
            truth_source_type: outcome.truth_source_type,
            reason: outcome.reason,
        });
    }

    tx.commit().await?;

    Ok(MiningSummary {
        source_game_id: source_game_id.to_owned(),
        created,
        skipped_benchmark,
        skipped_duplicate,
    })
}
