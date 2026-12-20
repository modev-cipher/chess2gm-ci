use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use chess2gm_contracts::{ReplayRequest, game::GameResult};
use chess2gm_domain::{Terminal, replay};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Row, types::Json};
use tokio::{sync::watch, time};

use crate::{
    billing::entitlements::{
        PlanTier, lock_principal_quota_scope, resolve_effective_tier_for_principal,
    },
    games::{
        cache::{DEFAULT_OPENING_CACHE_CAPACITY, OPENING_CACHE_MAX_PLY, OpeningEvalCache},
        measures::{PlyPositionEval, compute_depth_before_departure, compute_game_measures},
    },
    identity::random_hex,
    observe::ObserveHandle,
    settings::{self, GameAnalysisConfig},
    storage::StorageError,
};

#[derive(Debug, Clone)]
pub struct PositionEvalResult {
    pub centipawns_white: Option<i32>,
    pub mate_white: Option<i32>,
    pub best_uci: Option<String>,
}

pub trait GamePositionEvaluator: Send + Sync {
    fn evaluate_position<'a>(
        &'a self,
        root_fen: &'a str,
        moves: &'a [String],
        depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>>;
}

pub struct UnavailableGameEvaluator;

impl GamePositionEvaluator for UnavailableGameEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        _moves: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        Box::pin(async { Err(StorageError::EvaluatorUnavailable) })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisStepOutcome {
    YieldedToAudits,
    OverBudgetWaiting,
    Idle,
    Progressed {
        job_id: String,
        completed: bool,
        plies_evaluated: usize,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueuedAnalysisJob {
    pub job_id: String,
    pub source_game_id: String,
    pub config_version: String,
    pub state: String,
}

/// Applies both Freemium monthly quota (`402`) and per-player daily ply budget before inserting jobs.
/// Over-budget players receive `WAITING_FOR_BUDGET` rather than an error (`T-033-01`).
pub async fn enqueue_game_analysis(
    pool: &PgPool,
    principal_id: &str,
    source_game_ids: &[String],
    manifest_sha256: &str,
    priority: i32,
) -> Result<Vec<EnqueuedAnalysisJob>, StorageError> {
    if source_game_ids.is_empty() || source_game_ids.len() > 50 {
        return Err(StorageError::Invalid("INVALID_GAME_BATCH"));
    }

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let config_version = cfg.config_version(manifest_sha256);

    let mut seen_ids = std::collections::HashSet::with_capacity(source_game_ids.len());
    let unique_game_ids: Vec<String> = source_game_ids
        .iter()
        .filter(|id| seen_ids.insert((*id).clone()))
        .cloned()
        .collect();

    let mut tx = pool.begin().await?;
    lock_principal_quota_scope(&mut tx, principal_id).await?;
    let (tier, _, _, _) = resolve_effective_tier_for_principal(&mut tx, principal_id).await?;

    // Validate all requested games are inside the caller's principal scope.
    let owned_games: Vec<(String, String)> = sqlx::query_as(
        "SELECT sg.source_game_id::text, sg.principal_id::text
         FROM c2gm.source_games sg
         WHERE sg.source_game_id = ANY($1)
           AND sg.principal_id IN (SELECT c2gm.principal_scope($2))",
    )
    .bind(&unique_game_ids)
    .bind(principal_id)
    .fetch_all(&mut *tx)
    .await?;

    if owned_games.len() != unique_game_ids.len() {
        return Err(StorageError::NotFound);
    }

    // Check which requested games don't already have a job under this config_version.
    let existing_ids: Vec<String> = sqlx::query_scalar(
        "SELECT source_game_id::text
         FROM c2gm.game_analysis_jobs
         WHERE source_game_id = ANY($1) AND config_version = $2",
    )
    .bind(&unique_game_ids)
    .bind(&config_version)
    .fetch_all(&mut *tx)
    .await?;

    let new_count = i64::try_from(
        unique_game_ids
            .iter()
            .filter(|id| !existing_ids.contains(id))
            .count(),
    )
    .unwrap_or(i64::MAX);

    if tier == PlanTier::Free && new_count > 0 {
        let monthly_used: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT source_game_id)
             FROM c2gm.game_analysis_jobs
             WHERE principal_id IN (SELECT c2gm.principal_scope($1))
               AND created_at > clock_timestamp() - interval '30 days'",
        )
        .bind(principal_id)
        .fetch_one(&mut *tx)
        .await?;
        if monthly_used + new_count > i64::from(spec.entitlements.free_game_analysis_per_month) {
            return Err(StorageError::PaymentRequired);
        }
    }

    let player_plies_today: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM c2gm.game_move_evals gme
         JOIN c2gm.source_games sg USING(source_game_id)
         WHERE sg.principal_id IN (SELECT c2gm.principal_scope($1))
           AND gme.evaluated_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
    )
    .bind(principal_id)
    .fetch_one(&mut *tx)
    .await?;

    let initial_state = if player_plies_today >= i64::from(cfg.plies_per_player_per_day) {
        "WAITING_FOR_BUDGET"
    } else {
        "QUEUED"
    };

    let mut result = Vec::with_capacity(owned_games.len());
    for (game_id, game_owner) in &owned_games {
        let job_id = format!(
            "gaj-{}",
            random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
        );
        let inserted: Option<(String, String)> = sqlx::query_as(
            "INSERT INTO c2gm.game_analysis_jobs(
               job_id, principal_id, source_game_id, config_version, manifest_sha256, state, priority
             ) VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (source_game_id, config_version) DO NOTHING
             RETURNING job_id::text, state",
        )
        .bind(&job_id)
        .bind(game_owner)
        .bind(game_id)
        .bind(&config_version)
        .bind(manifest_sha256)
        .bind(initial_state)
        .bind(priority)
        .fetch_optional(&mut *tx)
        .await?;

        let (final_job_id, final_state) = match inserted {
            Some(pair) => pair,
            None => {
                sqlx::query_as(
                    "SELECT job_id::text, state
                     FROM c2gm.game_analysis_jobs
                     WHERE source_game_id = $1 AND config_version = $2",
                )
                .bind(game_id)
                .bind(&config_version)
                .fetch_one(&mut *tx)
                .await?
            }
        };

        result.push(EnqueuedAnalysisJob {
            job_id: final_job_id,
            source_game_id: game_id.clone(),
            config_version: config_version.clone(),
            state: final_state,
        });
    }

    tx.commit().await?;
    Ok(result)
}

async fn has_queued_audits(pool: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.audit_jobs WHERE state = 'QUEUED'
         )",
    )
    .fetch_one(pool)
    .await
}

pub(crate) fn backfill_forced_ply_eval(
    next_eval: &PositionEvalResult,
    next_is_terminal_checkmate: bool,
    ply_is_white: bool,
    forced_move_uci: &str,
) -> PositionEvalResult {
    let (centipawns_white, mate_white) = if next_is_terminal_checkmate {
        (None, Some(if ply_is_white { 1 } else { -1 }))
    } else if let Some(m) = next_eval.mate_white {
        let backed = if m == 0 {
            debug_assert!(false, "unexpected mate_white == 0 on non-terminal ply");
            None
        } else if ply_is_white && m > 0 {
            Some(m.saturating_add(1))
        } else if !ply_is_white && m < 0 {
            Some(m.saturating_sub(1))
        } else {
            Some(m)
        };
        (None, backed)
    } else {
        (next_eval.centipawns_white, None)
    };
    PositionEvalResult {
        centipawns_white,
        mate_white,
        best_uci: Some(forced_move_uci.to_owned()),
    }
}

fn fen_halfmove_clock(fen: &str) -> u32 {
    fen.split_whitespace()
        .nth(4)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(u32::MAX)
}

/// Processes up to one claimed game analysis job within remaining daily budgets.
/// Yields immediately if any interactive `audit_jobs` row is `QUEUED`.
pub async fn process_one_game_analysis_step(
    pool: &PgPool,
    evaluator: &dyn GamePositionEvaluator,
    worker_id: &str,
    lease_seconds: i32,
) -> Result<AnalysisStepOutcome, StorageError> {
    process_one_game_analysis_step_with_cache(pool, evaluator, worker_id, lease_seconds, None).await
}

/// Processes up to one claimed game analysis job using an optional process-local opening cache.
/// Yields immediately if any interactive `audit_jobs` row is `QUEUED`.
pub async fn process_one_game_analysis_step_with_cache(
    pool: &PgPool,
    evaluator: &dyn GamePositionEvaluator,
    worker_id: &str,
    lease_seconds: i32,
    opening_cache: Option<&OpeningEvalCache>,
) -> Result<AnalysisStepOutcome, StorageError> {
    if has_queued_audits(pool).await? {
        return Ok(AnalysisStepOutcome::YieldedToAudits);
    }

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;

    let mut tx = pool.begin().await?;
    // Stop jobs for erased or expired principals cleanly using bounded SKIP LOCKED ordering.
    sqlx::query(
        "WITH stale_principals AS (
           SELECT j.job_id
           FROM c2gm.game_analysis_jobs j
           JOIN c2gm.principals p ON p.principal_id = j.principal_id
           WHERE j.state IN ('QUEUED', 'WAITING_FOR_BUDGET', 'RUNNING')
             AND (
               p.erased_at IS NOT NULL
               OR (p.expires_at IS NOT NULL AND p.expires_at <= clock_timestamp())
               OR EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
             )
           ORDER BY j.job_id ASC
           LIMIT 100
           FOR UPDATE OF j SKIP LOCKED
         )
         UPDATE c2gm.game_analysis_jobs j
         SET state = 'CANCELLED',
             lease_owner = NULL,
             lease_until = NULL,
             lease_token = CASE WHEN j.state = 'RUNNING' THEN j.lease_token + 1 ELSE j.lease_token END,
             updated_at = clock_timestamp()
         FROM stale_principals
         WHERE j.job_id = stale_principals.job_id",
    )
    .execute(&mut *tx)
    .await?;

    let global_plies_today: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM c2gm.game_move_evals
         WHERE evaluated_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
    )
    .fetch_one(&mut *tx)
    .await?;

    if global_plies_today >= i64::from(cfg.plies_global_per_day) {
        sqlx::query(
            "WITH queued_batch AS (
               SELECT j.job_id
               FROM c2gm.game_analysis_jobs j
               WHERE j.state = 'QUEUED'
               ORDER BY j.job_id ASC
               LIMIT 100
               FOR UPDATE OF j SKIP LOCKED
             )
             UPDATE c2gm.game_analysis_jobs j
             SET state = 'WAITING_FOR_BUDGET',
                 lease_owner = NULL,
                 lease_until = NULL,
                 updated_at = clock_timestamp()
             FROM queued_batch
             WHERE j.job_id = queued_batch.job_id",
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(AnalysisStepOutcome::OverBudgetWaiting);
    }

    // Park a bounded batch of over-budget principals' queued or expired jobs in deterministic order
    // with SKIP LOCKED so concurrent workers cannot deadlock and stale RUNNING leases are fenced.
    sqlx::query(
        "WITH over_budget AS (
           SELECT j.job_id
           FROM c2gm.game_analysis_jobs j
           WHERE (
                   j.state = 'QUEUED'
                   OR (j.state = 'RUNNING' AND j.lease_until <= clock_timestamp())
                 )
             AND (
                   SELECT count(*)
                   FROM c2gm.game_move_evals gme
                   JOIN c2gm.source_games sg2 USING(source_game_id)
                   WHERE sg2.principal_id IN (SELECT c2gm.principal_scope(j.principal_id))
                     AND gme.evaluated_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
                 ) >= $1
           ORDER BY j.job_id ASC
           LIMIT 50
           FOR UPDATE OF j SKIP LOCKED
         )
         UPDATE c2gm.game_analysis_jobs j
         SET state = 'WAITING_FOR_BUDGET',
             lease_owner = NULL,
             lease_until = NULL,
             lease_token = CASE WHEN j.state = 'RUNNING' THEN j.lease_token + 1 ELSE j.lease_token END,
             updated_at = clock_timestamp()
         FROM over_budget
         WHERE j.job_id = over_budget.job_id",
    )
    .bind(i64::from(cfg.plies_per_player_per_day))
    .execute(&mut *tx)
    .await?;

    // Find next active candidate job whose principal still has daily ply budget remaining.
    let candidate = sqlx::query(
        "SELECT j.job_id::text, j.principal_id::text, j.source_game_id::text,
                j.config_version::text, j.lease_token,
                (
                  SELECT count(*)
                  FROM c2gm.game_move_evals gme
                  JOIN c2gm.source_games sg2 USING(source_game_id)
                  WHERE sg2.principal_id IN (SELECT c2gm.principal_scope(j.principal_id))
                    AND gme.evaluated_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
                ) AS player_plies_today
         FROM c2gm.game_analysis_jobs j
         WHERE (
                 j.state IN ('QUEUED', 'WAITING_FOR_BUDGET')
                 OR (j.state = 'RUNNING' AND j.lease_until <= clock_timestamp())
               )
           AND (
                 SELECT count(*)
                 FROM c2gm.game_move_evals gme
                 JOIN c2gm.source_games sg2 USING(source_game_id)
                 WHERE sg2.principal_id IN (SELECT c2gm.principal_scope(j.principal_id))
                   AND gme.evaluated_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
               ) < $1
         ORDER BY j.priority ASC, j.created_at ASC, j.job_id ASC
         LIMIT 1
         FOR UPDATE OF j SKIP LOCKED",
    )
    .bind(i64::from(cfg.plies_per_player_per_day))
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = candidate else {
        let has_waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM c2gm.game_analysis_jobs WHERE state = 'WAITING_FOR_BUDGET')",
        )
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(if has_waiting {
            AnalysisStepOutcome::OverBudgetWaiting
        } else {
            AnalysisStepOutcome::Idle
        });
    };

    let job_id: String = row.get("job_id");
    let principal_id: String = row.get("principal_id");
    let source_game_id: String = row.get("source_game_id");
    let config_version: String = row.get("config_version");
    let lease_token: i64 = row.get("lease_token");
    let player_plies_today: i64 = row.get("player_plies_today");

    if player_plies_today >= i64::from(cfg.plies_per_player_per_day) {
        sqlx::query(
            "UPDATE c2gm.game_analysis_jobs
             SET state = 'WAITING_FOR_BUDGET', lease_owner = NULL, lease_until = NULL, updated_at = clock_timestamp()
             WHERE job_id = $1
                OR (state = 'QUEUED' AND principal_id IN (SELECT c2gm.principal_scope($2)))",
        )
        .bind(&job_id)
        .bind(&principal_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(AnalysisStepOutcome::OverBudgetWaiting);
    }

    let next_token = lease_token + 1;
    sqlx::query(
        "UPDATE c2gm.game_analysis_jobs
         SET state = 'RUNNING',
             lease_owner = $2,
             lease_until = clock_timestamp() + make_interval(secs => $3),
             lease_token = $4,
             updated_at = clock_timestamp()
         WHERE job_id = $1",
    )
    .bind(&job_id)
    .bind(worker_id)
    .bind(lease_seconds)
    .bind(next_token)
    .execute(&mut *tx)
    .await?;

    let game_row = sqlx::query(
        "SELECT root_fen, moves, clocks_seconds, player_color, game_result
         FROM c2gm.source_games
         WHERE source_game_id = $1",
    )
    .bind(&source_game_id)
    .fetch_one(&mut *tx)
    .await?;

    let root_fen: String = game_row.get("root_fen");
    let moves: Vec<String> = serde_json::from_value(game_row.get::<Value, _>("moves"))
        .map_err(|_| StorageError::Invalid("INVALID_SOURCE_GAME_MOVES"))?;
    let clocks: Option<Vec<Option<f64>>> = game_row
        .get::<Option<Value>, _>("clocks_seconds")
        .and_then(|v| serde_json::from_value(v).ok());
    let player_is_white = game_row.get::<String, _>("player_color") == "w";
    let game_result: GameResult =
        serde_json::from_value(Value::String(game_row.get::<String, _>("game_result")))
            .unwrap_or(GameResult::Unknown);

    let existing_rows: Vec<(i32, Json<PlyPositionEval>)> = sqlx::query_as(
        "SELECT ply, eval FROM c2gm.game_move_evals
         WHERE source_game_id = $1 AND config_version = $2
         ORDER BY ply",
    )
    .bind(&source_game_id)
    .bind(&config_version)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut existing_plies: HashMap<usize, PositionEvalResult> =
        HashMap::with_capacity(existing_rows.len());
    for (ply_i32, Json(ev)) in existing_rows {
        if let Ok(ply_idx) = usize::try_from(ply_i32) {
            existing_plies.insert(
                ply_idx,
                PositionEvalResult {
                    centipawns_white: ev.centipawns_white,
                    mate_white: ev.mate_white,
                    best_uci: ev.best_uci,
                },
            );
        }
    }

    let total_plies = moves.len() + 1;
    let replayed = match replay(&ReplayRequest {
        root_fen: root_fen.clone(),
        moves: moves.clone(),
    }) {
        Ok(rep) if rep.first_illegal_ply.is_none() && rep.legal_fens.len() == total_plies => rep,
        _ => {
            mark_job_state(
                pool,
                &job_id,
                worker_id,
                next_token,
                "FAILED",
                Some("ILLEGAL_GAME_MOVES"),
            )
            .await?;
            return Ok(AnalysisStepOutcome::Progressed {
                job_id,
                completed: false,
                plies_evaluated: 0,
            });
        }
    };

    let mut pos_keys = Vec::with_capacity(total_plies);
    let mut halfmove_clocks = Vec::with_capacity(total_plies);
    let mut any_prior_repeat = Vec::with_capacity(total_plies);
    let mut is_forced = Vec::with_capacity(total_plies);
    let mut seen_pos = HashSet::with_capacity(total_plies);
    let mut seen_repeat = false;

    for (ply, fen) in replayed.legal_fens.iter().enumerate() {
        let pkey = match chess2gm_domain::position_key(fen) {
            Ok(key) => key,
            Err(_) => {
                mark_job_state(
                    pool,
                    &job_id,
                    worker_id,
                    next_token,
                    "FAILED",
                    Some("ILLEGAL_GAME_MOVES"),
                )
                .await?;
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated: 0,
                });
            }
        };
        if !seen_pos.insert(pkey.clone()) {
            seen_repeat = true;
        }
        pos_keys.push(pkey);
        halfmove_clocks.push(fen_halfmove_clock(fen));
        any_prior_repeat.push(seen_repeat);
        is_forced.push(
            ply < moves.len() && chess2gm_domain::has_single_legal_move(fen).unwrap_or(false),
        );
    }

    let mut dedup_copied = false;
    if existing_plies.is_empty() {
        let moves_json = serde_json::to_value(&moves)
            .map_err(|_| StorageError::Invalid("INVALID_SOURCE_GAME_MOVES"))?;
        let donor_game_id: Option<String> = sqlx::query_scalar(
            "SELECT j.source_game_id::text
             FROM c2gm.game_analysis_jobs j
             JOIN c2gm.source_games sg ON sg.source_game_id = j.source_game_id
             JOIN c2gm.principals p ON p.principal_id = j.principal_id
             WHERE j.principal_id IN (SELECT c2gm.principal_scope($1))
               AND j.config_version = $2
               AND j.state = 'COMPLETE'
               AND j.source_game_id <> $3
               AND sg.root_fen = $4
               AND sg.moves = $5::jsonb
               AND p.erased_at IS NULL
               AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
               AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
             ORDER BY j.created_at DESC
             LIMIT 1",
        )
        .bind(&principal_id)
        .bind(&config_version)
        .bind(&source_game_id)
        .bind(&root_fen)
        .bind(&moves_json)
        .fetch_optional(pool)
        .await?;

        if let Some(donor_id) = donor_game_id {
            let mut step_tx = pool.begin().await?;
            let lease_ok: Option<i32> = sqlx::query_scalar(
                "SELECT 1
                 FROM c2gm.game_analysis_jobs j
                 JOIN c2gm.principals p ON p.principal_id = j.principal_id
                 WHERE j.job_id = $1
                   AND j.state = 'RUNNING'
                   AND j.lease_owner = $2
                   AND j.lease_token = $3
                   AND p.erased_at IS NULL
                   AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
                   AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
                 FOR UPDATE OF j",
            )
            .bind(&job_id)
            .bind(worker_id)
            .bind(next_token)
            .fetch_optional(&mut *step_tx)
            .await?;
            if lease_ok.is_none() {
                step_tx.rollback().await?;
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated: 0,
                });
            }

            let inserted = sqlx::query(
                "INSERT INTO c2gm.game_move_evals(source_game_id, config_version, ply, eval)
                 SELECT $1, $2, ply, eval
                 FROM c2gm.game_move_evals
                 WHERE source_game_id = $3
                   AND config_version = $2
                   AND ply >= 0
                   AND ply < $4
                 ON CONFLICT (source_game_id, config_version, ply) DO NOTHING",
            )
            .bind(&source_game_id)
            .bind(&config_version)
            .bind(&donor_id)
            .bind(total_plies as i32)
            .execute(&mut *step_tx)
            .await?;

            if inserted.rows_affected() == total_plies as u64 {
                sqlx::query(
                    "UPDATE c2gm.game_analysis_jobs
                     SET plies_done = $2,
                         lease_until = clock_timestamp() + make_interval(secs => $3),
                         updated_at = clock_timestamp()
                     WHERE job_id = $1",
                )
                .bind(&job_id)
                .bind(total_plies as i32)
                .bind(lease_seconds)
                .execute(&mut *step_tx)
                .await?;
                step_tx.commit().await?;
                dedup_copied = true;
            } else {
                // Concurrent donor erasure or incomplete copy: roll back and evaluate normally.
                step_tx.rollback().await?;
            }
        }
    }

    let root_is_white = root_fen.split_whitespace().nth(1) != Some("b");
    let mut global_rem =
        u64::try_from((i64::from(cfg.plies_global_per_day) - global_plies_today).max(0))
            .unwrap_or(0);
    let mut player_rem =
        u64::try_from((i64::from(cfg.plies_per_player_per_day) - player_plies_today).max(0))
            .unwrap_or(0);
    let mut plies_evaluated = 0usize;

    if !dedup_copied {
        let mut ply = 0usize;
        while ply < total_plies {
            if existing_plies.contains_key(&ply) {
                ply += 1;
                continue;
            }

            let mut anchor = ply;
            while anchor < moves.len() && is_forced[anchor] && !existing_plies.contains_key(&anchor)
            {
                anchor += 1;
            }

            if has_queued_audits(pool).await? {
                mark_job_state(pool, &job_id, worker_id, next_token, "QUEUED", None).await?;
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated,
                });
            }
            if global_rem == 0 || player_rem == 0 {
                mark_job_state(
                    pool,
                    &job_id,
                    worker_id,
                    next_token,
                    "WAITING_FOR_BUDGET",
                    None,
                )
                .await?;
                if global_rem == 0 {
                    sqlx::query(
                        "UPDATE c2gm.game_analysis_jobs
                         SET state = 'WAITING_FOR_BUDGET', updated_at = clock_timestamp()
                         WHERE state = 'QUEUED'",
                    )
                    .execute(pool)
                    .await?;
                } else {
                    sqlx::query(
                        "UPDATE c2gm.game_analysis_jobs
                         SET state = 'WAITING_FOR_BUDGET', updated_at = clock_timestamp()
                         WHERE state = 'QUEUED' AND principal_id IN (SELECT c2gm.principal_scope($1))",
                    )
                    .bind(&principal_id)
                    .execute(pool)
                    .await?;
                }
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated,
                });
            }

            // Stop if principal erased mid-game.
            let still_active: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT FROM c2gm.principals p
                   WHERE p.principal_id = $1
                     AND p.erased_at IS NULL
                     AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
                     AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
                 )",
            )
            .bind(&principal_id)
            .fetch_one(pool)
            .await?;
            if !still_active {
                mark_job_state(pool, &job_id, worker_id, next_token, "CANCELLED", None).await?;
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated,
                });
            }

            let (anchor_eval, anchor_was_persisted) = if let Some(persisted) =
                existing_plies.get(&anchor)
            {
                (persisted.clone(), true)
            } else {
                let opening_cache_eligible = anchor <= OPENING_CACHE_MAX_PLY
                    && !any_prior_repeat[anchor]
                    && halfmove_clocks[anchor] < 80
                    && (anchor < moves.len() || replayed.terminal == Terminal::None);

                let cached = if opening_cache_eligible {
                    opening_cache.and_then(|c| c.get(&config_version, &pos_keys[anchor]))
                } else {
                    None
                };

                let eval = match cached {
                    Some(hit) => hit,
                    None => {
                        if !crate::budget::try_spend_pool(
                            pool,
                            crate::budget::BudgetFeature::GameAnalysis,
                            1,
                        )
                        .await?
                        {
                            mark_job_state(
                                pool,
                                &job_id,
                                worker_id,
                                next_token,
                                "WAITING_FOR_BUDGET",
                                None,
                            )
                            .await?;
                            sqlx::query(
                                    "UPDATE c2gm.game_analysis_jobs
                                     SET state = 'WAITING_FOR_BUDGET', updated_at = clock_timestamp()
                                     WHERE state = 'QUEUED'",
                                )
                                .execute(pool)
                                .await?;
                            return Ok(AnalysisStepOutcome::OverBudgetWaiting);
                        }

                        let computed = evaluator
                            .evaluate_position(&root_fen, &moves[..anchor], cfg.depth)
                            .await?;
                        if opening_cache_eligible && let Some(cache) = opening_cache {
                            cache.insert(&config_version, &pos_keys[anchor], computed.clone());
                        }
                        computed
                    }
                };
                (eval, false)
            };

            let mut backfilled = Vec::with_capacity(anchor - ply);
            let mut next_eval = anchor_eval.clone();
            let mut next_is_terminal_checkmate =
                anchor == moves.len() && replayed.terminal == Terminal::Checkmate;
            for k in (ply..anchor).rev() {
                let k_is_white = if k % 2 == 0 {
                    root_is_white
                } else {
                    !root_is_white
                };
                let eval_k = backfill_forced_ply_eval(
                    &next_eval,
                    next_is_terminal_checkmate,
                    k_is_white,
                    &moves[k],
                );
                backfilled.push((k, eval_k.clone()));
                next_eval = eval_k;
                next_is_terminal_checkmate = false;
            }
            backfilled.reverse();

            let mut to_insert = backfilled;
            if !anchor_was_persisted {
                to_insert.push((anchor, anchor_eval));
            }

            let mut step_tx = pool.begin().await?;
            let lease_ok: Option<i32> = sqlx::query_scalar(
                "SELECT 1
                 FROM c2gm.game_analysis_jobs j
                 JOIN c2gm.principals p ON p.principal_id = j.principal_id
                 WHERE j.job_id = $1
                   AND j.state = 'RUNNING'
                   AND j.lease_owner = $2
                   AND j.lease_token = $3
                   AND p.erased_at IS NULL
                   AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
                   AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
                 FOR UPDATE OF j",
            )
            .bind(&job_id)
            .bind(worker_id)
            .bind(next_token)
            .fetch_optional(&mut *step_tx)
            .await?;
            if lease_ok.is_none() {
                step_tx.rollback().await?;
                return Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: false,
                    plies_evaluated,
                });
            }

            for (row_ply, row_eval) in &to_insert {
                let payload = PlyPositionEval {
                    ply: *row_ply as u32,
                    centipawns_white: row_eval.centipawns_white,
                    mate_white: row_eval.mate_white,
                    best_uci: row_eval.best_uci.clone(),
                };
                sqlx::query(
                    "INSERT INTO c2gm.game_move_evals(source_game_id, config_version, ply, eval)
                     VALUES ($1, $2, $3, $4)
                     ON CONFLICT (source_game_id, config_version, ply) DO NOTHING",
                )
                .bind(&source_game_id)
                .bind(&config_version)
                .bind(*row_ply as i32)
                .bind(Json(&payload))
                .execute(&mut *step_tx)
                .await?;
            }

            sqlx::query(
                "UPDATE c2gm.game_analysis_jobs
                 SET plies_done = (
                   SELECT count(*) FROM c2gm.game_move_evals
                   WHERE source_game_id = $2 AND config_version = $3
                 ),
                 lease_until = clock_timestamp() + make_interval(secs => $4),
                 updated_at = clock_timestamp()
                 WHERE job_id = $1",
            )
            .bind(&job_id)
            .bind(&source_game_id)
            .bind(&config_version)
            .bind(lease_seconds)
            .execute(&mut *step_tx)
            .await?;
            step_tx.commit().await?;

            let inserted_count = to_insert.len();
            for (row_ply, row_eval) in to_insert {
                existing_plies.insert(row_ply, row_eval);
            }

            let inserted_u64 = u64::try_from(inserted_count).unwrap_or(u64::MAX);
            global_rem = global_rem.saturating_sub(inserted_u64);
            player_rem = player_rem.saturating_sub(inserted_u64);
            plies_evaluated += inserted_count;
            ply = anchor + 1;
        }
    }

    // Load complete ordered evaluations and materialize immutable game measures only when 100% complete.
    let eval_rows: Vec<Json<PlyPositionEval>> = sqlx::query_scalar(
        "SELECT eval FROM c2gm.game_move_evals
         WHERE source_game_id = $1 AND config_version = $2
         ORDER BY ply ASC",
    )
    .bind(&source_game_id)
    .bind(&config_version)
    .fetch_all(pool)
    .await?;

    if eval_rows.len() != total_plies {
        mark_job_state(pool, &job_id, worker_id, next_token, "QUEUED", None).await?;
        return Ok(AnalysisStepOutcome::Progressed {
            job_id,
            completed: false,
            plies_evaluated,
        });
    }

    let evals: Vec<PlyPositionEval> = eval_rows.into_iter().map(|j| j.0).collect();
    let mut measures = match compute_game_measures(
        &root_fen,
        &moves,
        clocks.as_deref(),
        player_is_white,
        game_result,
        &evals,
        &cfg,
        &config_version,
    ) {
        Ok(m) => m,
        Err(code) => {
            mark_job_state(pool, &job_id, worker_id, next_token, "FAILED", Some(code)).await?;
            return Err(StorageError::Invalid(code));
        }
    };

    let mut fin_tx = pool.begin().await?;
    let finalized: Option<String> = sqlx::query_scalar(
        "UPDATE c2gm.game_analysis_jobs j
         SET state = 'COMPLETE', plies_done = $2, lease_owner = NULL, lease_until = NULL, updated_at = clock_timestamp()
         FROM c2gm.principals p
         WHERE j.job_id = $1
           AND j.lease_owner = $3
           AND j.lease_token = $4
           AND j.state = 'RUNNING'
           AND p.principal_id = j.principal_id
           AND p.erased_at IS NULL
           AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
           AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
         RETURNING j.job_id::text",
    )
    .bind(&job_id)
    .bind(total_plies as i32)
    .bind(worker_id)
    .bind(next_token)
    .fetch_optional(&mut *fin_tx)
    .await?;
    if finalized.is_none() {
        fin_tx.rollback().await?;
        return Ok(AnalysisStepOutcome::Progressed {
            job_id,
            completed: false,
            plies_evaluated,
        });
    }

    let player_side = if player_is_white { "w" } else { "b" };
    let rep_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT position_key, move_uci
         FROM c2gm.repertoire_moves
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
           AND side = $2
           AND active = true",
    )
    .bind(&principal_id)
    .bind(player_side)
    .fetch_all(&mut *fin_tx)
    .await?;
    let mut rep_map: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for (pkey, uci) in rep_rows {
        rep_map.entry(pkey).or_default().insert(uci);
    }
    measures.depth_before_departure =
        match compute_depth_before_departure(&root_fen, &moves, player_is_white, &rep_map) {
            Ok(d) => d,
            Err(code) => {
                fin_tx.rollback().await?;
                mark_job_state(pool, &job_id, worker_id, next_token, "FAILED", Some(code)).await?;
                return Err(StorageError::Invalid(code));
            }
        };

    sqlx::query(
        "INSERT INTO c2gm.game_measures(source_game_id, config_version, measures)
         VALUES ($1, $2, $3)
         ON CONFLICT (source_game_id, config_version) DO UPDATE SET
           measures = EXCLUDED.measures,
           computed_at = clock_timestamp()",
    )
    .bind(&source_game_id)
    .bind(&config_version)
    .bind(json!(measures))
    .execute(&mut *fin_tx)
    .await?;

    fin_tx.commit().await?;

    Ok(AnalysisStepOutcome::Progressed {
        job_id,
        completed: true,
        plies_evaluated,
    })
}

async fn mark_job_state(
    pool: &PgPool,
    job_id: &str,
    worker_id: &str,
    token: i64,
    state: &str,
    error_code: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE c2gm.game_analysis_jobs
         SET state = $4, error_code = $5, lease_owner = NULL, lease_until = NULL, updated_at = clock_timestamp()
         WHERE job_id = $1 AND lease_owner = $2 AND lease_token = $3",
    )
    .bind(job_id)
    .bind(worker_id)
    .bind(token)
    .bind(state)
    .bind(error_code)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn supervise_game_analysis(
    pool: PgPool,
    evaluator: Arc<dyn GamePositionEvaluator>,
    poll: Duration,
    lease_seconds: i32,
    stop: watch::Receiver<bool>,
) {
    supervise_game_analysis_with_observe(pool, evaluator, poll, lease_seconds, stop, None).await;
}

pub async fn supervise_game_analysis_with_observe(
    pool: PgPool,
    evaluator: Arc<dyn GamePositionEvaluator>,
    poll: Duration,
    lease_seconds: i32,
    mut stop: watch::Receiver<bool>,
    observe: Option<Arc<ObserveHandle>>,
) {
    let worker_id: String = sqlx::query_scalar("SELECT gen_random_uuid()::text")
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|_| "game-worker".to_owned());
    let opening_cache = OpeningEvalCache::new(DEFAULT_OPENING_CACHE_CAPACITY);

    loop {
        if *stop.borrow() {
            return;
        }
        let started = std::time::Instant::now();
        let outcome = tokio::select! {
            biased;
            _ = stop.wait_for(|s| *s) => return,
            res = process_one_game_analysis_step_with_cache(
                &pool,
                evaluator.as_ref(),
                &worker_id,
                lease_seconds,
                Some(&opening_cache),
            ) => res,
        };
        if let Some(obs) = &observe {
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            match &outcome {
                Ok(AnalysisStepOutcome::Progressed {
                    job_id,
                    completed: true,
                    ..
                }) => {
                    obs.log_job_event(job_id, "game_analysis", "COMPLETE", Some(elapsed), None);
                    obs.record_job_outcome("game_analysis", "COMPLETE");
                }
                Ok(AnalysisStepOutcome::OverBudgetWaiting) => {
                    obs.record_job_outcome("game_analysis", "WAITING_FOR_BUDGET");
                }
                Err(_) => {
                    obs.record_job_outcome("game_analysis", "FAILED");
                }
                _ => {}
            }
        }
        let sleep_needed = match outcome {
            Ok(AnalysisStepOutcome::Progressed { .. }) => false,
            Ok(_) => true,
            Err(_) => true,
        };
        if sleep_needed {
            tokio::select! {
                biased;
                _ = stop.wait_for(|s| *s) => return,
                _ = time::sleep(poll) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mate_eval(mate_white: i32) -> PositionEvalResult {
        PositionEvalResult {
            centipawns_white: Some(999),
            mate_white: Some(mate_white),
            best_uci: Some("a1a2".to_owned()),
        }
    }

    #[test]
    fn backfill_covers_all_non_zero_mate_cases_and_saturation() {
        let w_mating = backfill_forced_ply_eval(&mate_eval(2), false, true, "e2e4");
        assert_eq!(w_mating.centipawns_white, None);
        assert_eq!(w_mating.mate_white, Some(3));
        assert_eq!(w_mating.best_uci.as_deref(), Some("e2e4"));

        let w_getting_mated = backfill_forced_ply_eval(&mate_eval(-2), false, true, "h1g2");
        assert_eq!(w_getting_mated.centipawns_white, None);
        assert_eq!(w_getting_mated.mate_white, Some(-2));
        assert_eq!(w_getting_mated.best_uci.as_deref(), Some("h1g2"));

        let b_mating = backfill_forced_ply_eval(&mate_eval(-2), false, false, "d7d5");
        assert_eq!(b_mating.centipawns_white, None);
        assert_eq!(b_mating.mate_white, Some(-3));
        assert_eq!(b_mating.best_uci.as_deref(), Some("d7d5"));

        let b_getting_mated = backfill_forced_ply_eval(&mate_eval(2), false, false, "h8g8");
        assert_eq!(b_getting_mated.centipawns_white, None);
        assert_eq!(b_getting_mated.mate_white, Some(2));
        assert_eq!(b_getting_mated.best_uci.as_deref(), Some("h8g8"));

        let max_sat = backfill_forced_ply_eval(&mate_eval(i32::MAX), false, true, "a1a8");
        assert_eq!(max_sat.centipawns_white, None);
        assert_eq!(max_sat.mate_white, Some(i32::MAX));

        let min_sat = backfill_forced_ply_eval(&mate_eval(i32::MIN), false, false, "a8a1");
        assert_eq!(min_sat.centipawns_white, None);
        assert_eq!(min_sat.mate_white, Some(i32::MIN));
    }

    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "unexpected mate_white == 0")
    )]
    fn backfill_handles_defensive_mate_zero_white_to_move() {
        let out = backfill_forced_ply_eval(&mate_eval(0), false, true, "a1a2");
        assert_eq!(out.centipawns_white, None);
        assert_eq!(out.mate_white, None);
        assert_eq!(out.best_uci.as_deref(), Some("a1a2"));
    }

    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "unexpected mate_white == 0")
    )]
    fn backfill_handles_defensive_mate_zero_black_to_move() {
        let out = backfill_forced_ply_eval(&mate_eval(0), false, false, "a8a7");
        assert_eq!(out.centipawns_white, None);
        assert_eq!(out.mate_white, None);
        assert_eq!(out.best_uci.as_deref(), Some("a8a7"));
    }

    #[test]
    fn backfill_chains_three_ply_forced_mate_into_terminal_checkmate() {
        let dummy = PositionEvalResult {
            centipawns_white: Some(0),
            mate_white: None,
            best_uci: None,
        };

        let w_m1 = backfill_forced_ply_eval(&dummy, true, true, "h1a8");
        assert_eq!(w_m1.centipawns_white, None);
        assert_eq!(w_m1.mate_white, Some(1));
        assert_eq!(w_m1.best_uci.as_deref(), Some("h1a8"));

        let b_mated_in_1 = backfill_forced_ply_eval(&w_m1, false, false, "g8h8");
        assert_eq!(b_mated_in_1.centipawns_white, None);
        assert_eq!(b_mated_in_1.mate_white, Some(1));
        assert_eq!(b_mated_in_1.best_uci.as_deref(), Some("g8h8"));

        let w_m2 = backfill_forced_ply_eval(&b_mated_in_1, false, true, "f7f8");
        assert_eq!(w_m2.centipawns_white, None);
        assert_eq!(w_m2.mate_white, Some(2));
        assert_eq!(w_m2.best_uci.as_deref(), Some("f7f8"));

        let b_m1 = backfill_forced_ply_eval(&dummy, true, false, "h8a1");
        assert_eq!(b_m1.centipawns_white, None);
        assert_eq!(b_m1.mate_white, Some(-1));

        let w_mated_in_1 = backfill_forced_ply_eval(&b_m1, false, true, "g1h1");
        assert_eq!(w_mated_in_1.centipawns_white, None);
        assert_eq!(w_mated_in_1.mate_white, Some(-1));

        let b_m2 = backfill_forced_ply_eval(&w_mated_in_1, false, false, "f2f1");
        assert_eq!(b_m2.centipawns_white, None);
        assert_eq!(b_m2.mate_white, Some(-2));
    }

    #[test]
    fn backfill_carries_over_centipawns_and_draw_unknown_evals() {
        let cp_eval = PositionEvalResult {
            centipawns_white: Some(-145),
            mate_white: None,
            best_uci: Some("a1a2".to_owned()),
        };
        let backed_cp = backfill_forced_ply_eval(&cp_eval, false, true, "h1g2");
        assert_eq!(backed_cp.centipawns_white, Some(-145));
        assert_eq!(backed_cp.mate_white, None);
        assert_eq!(backed_cp.best_uci.as_deref(), Some("h1g2"));

        let unknown_eval = PositionEvalResult {
            centipawns_white: None,
            mate_white: None,
            best_uci: Some("a1a2".to_owned()),
        };
        let backed_unknown = backfill_forced_ply_eval(&unknown_eval, false, false, "e8d8");
        assert_eq!(backed_unknown.centipawns_white, None);
        assert_eq!(backed_unknown.mate_white, None);
        assert_eq!(backed_unknown.best_uci.as_deref(), Some("e8d8"));
    }

    #[test]
    fn fen_halfmove_clock_parses_field_four_and_fails_closed() {
        assert_eq!(
            fen_halfmove_clock("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            0
        );
        assert_eq!(fen_halfmove_clock("8/8/8/8/8/4k3/8/4K3 w - - 79 40"), 79);
        assert_eq!(fen_halfmove_clock("8/8/8/8/8/4k3/8/4K3 w - -"), u32::MAX);
        assert_eq!(
            fen_halfmove_clock("8/8/8/8/8/4k3/8/4K3 w - - bad 1"),
            u32::MAX
        );
        assert_eq!(
            fen_halfmove_clock("8/8/8/8/8/4k3/8/4K3 w - - 4294967296 1"),
            u32::MAX
        );
    }
}
