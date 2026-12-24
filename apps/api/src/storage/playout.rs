use std::collections::BTreeMap;

use chess2gm_contracts::{
    ReplayRequest, Terminal,
    evidence::EvidenceMode,
    training::{
        SequenceActor, SequenceMark, SnapshotMoveMark, SnapshotResponse, TrainingHistory,
        TrainingNode, TrainingSnapshot,
    },
    views::RunPurpose,
};
use chess2gm_domain::replay;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Row, Transaction};

use crate::{
    billing::entitlements::require_pro_in_tx,
    grading::playout::PlayOutGrader,
    identity::random_hex,
    playout::{
        PlayOutConfig,
        ending::{PlayOutPurpose, decide_after_opponent_move, decide_after_player_move},
        engine_opponent::UnavailablePlayOutOpponent,
        opponent::{OpponentTurnOutcome, PlayOutBand, PlayOutOpponent, TargetBand},
    },
    settings,
    storage::{
        Repository, StorageError,
        commands::{check_receipt, command_digest, store_receipt, with_entitled_receipt},
        exposures::{ExposureSource, ShownBoard, record_shown},
        immediate::{load_playout_run, resolve_single_attempt, store_inline_attempt},
        lock_active_principal,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayOutMoveView {
    pub ply: i32,
    pub actor: String,
    pub uci: String,
    pub resulting_fen: String,
    pub band: String,
    pub mark: Option<String>,
    pub engine_banded: bool,
    pub in_tablebase: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayOutAttemptView {
    pub attempt_id: String,
    pub run_id: String,
    pub attempt_number: i32,
    pub purpose: String,
    pub state: String,
    pub stop_reason: Option<String>,
    pub current_fen: String,
    pub target_band: String,
    pub current_ply: i32,
    pub player_turn: bool,
    pub final_band: Option<String>,
    pub engine_banded: bool,
    pub retries_remaining: u32,
    pub moves: Vec<PlayOutMoveView>,
}

fn infer_target_band(truth: &Value, default_band: TargetBand) -> TargetBand {
    if let Some(raw) = truth
        .get("targetBand")
        .or_else(|| truth.get("band"))
        .and_then(Value::as_str)
        && let Some(parsed) = TargetBand::parse(raw)
    {
        return parsed;
    }
    default_band
}

async fn playout_config_in_tx(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<PlayOutConfig, StorageError> {
    let spec = settings::current_spec_conn(tx).await.unwrap_or_default();
    PlayOutConfig::from_settings_value(spec.playout.as_ref()).map_err(StorageError::Invalid)
}

pub async fn start_playout(
    repo: &Repository,
    principal_id: &str,
    run_id: &str,
    command_key: &str,
    requested_band: Option<TargetBand>,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!(["START_PLAYOUT", run_id, requested_band]))?;
    with_entitled_receipt(
        repo.pool(),
        principal_id,
        "PLAYOUT_START",
        command_key,
        &digest,
        async |tx| {
            let imm = load_playout_run(tx, run_id, principal_id).await?;
            require_pro_in_tx(tx, principal_id).await?;
            let cfg = playout_config_in_tx(tx).await?;

            let existing_count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM c2gm.playout_attempts WHERE run_id = $1")
                    .bind(run_id)
                    .fetch_one(&mut **tx)
                    .await?;
            if existing_count > 0 {
                return Err(StorageError::ConflictWith("PLAYOUT_ALREADY_STARTED"));
            }

            let purpose = if imm.purpose == RunPurpose::Benchmark {
                PlayOutPurpose::Assessment
            } else {
                PlayOutPurpose::Practice
            };
            let target_band = requested_band
                .unwrap_or_else(|| infer_target_band(&imm.exercise.truth, TargetBand::Hold));
            let attempt_id = format!(
                "po-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );

            sqlx::query(
                "INSERT INTO c2gm.playout_attempts(
                   attempt_id, run_id, principal_id, attempt_number, purpose, state,
                   starting_fen, current_fen, target_band, current_ply, player_turn, engine_banded
                 ) VALUES ($1, $2, $3, 1, $4, 'ACTIVE', $5, $5, $6, 0, true, true)",
            )
            .bind(&attempt_id)
            .bind(&imm.run_id)
            .bind(&imm.principal_id)
            .bind(purpose.as_str())
            .bind(&imm.root_fen)
            .bind(target_band.as_str())
            .execute(&mut **tx)
            .await?;

            let view = load_attempt_view_in_tx(tx, &attempt_id, &cfg).await?;
            serde_json::to_value(view).map_err(|_| StorageError::Conflict)
        },
    )
    .await
}

pub async fn retry_playout(
    repo: &Repository,
    principal_id: &str,
    run_id: &str,
    command_key: &str,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!(["RETRY_PLAYOUT", run_id]))?;
    with_entitled_receipt(
        repo.pool(),
        principal_id,
        "PLAYOUT_RETRY",
        command_key,
        &digest,
        async |tx| {
            let imm = load_playout_run(tx, run_id, principal_id).await?;
            require_pro_in_tx(tx, principal_id).await?;
            let cfg = playout_config_in_tx(tx).await?;
            if imm.purpose == RunPurpose::Benchmark || imm.block_open {
                return Err(StorageError::ConflictWith("BENCHMARK_RETRY_FORBIDDEN"));
            }

            let resolved: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = $1)")
                    .bind(&imm.run_id)
                    .fetch_one(&mut **tx)
                    .await?;
            if resolved {
                return Err(StorageError::RunAlreadyResolved);
            }

            let latest = sqlx::query(
                "SELECT attempt_number, purpose, state, stop_reason, starting_fen, target_band
                 FROM c2gm.playout_attempts
                 WHERE run_id = $1
                 ORDER BY attempt_number DESC
                 LIMIT 1
                 FOR UPDATE",
            )
            .bind(&imm.run_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let state: String = latest.get("state");
            if state == "ACTIVE" {
                return Err(StorageError::ConflictWith("PLAYOUT_STILL_ACTIVE"));
            }
            let purpose: String = latest.get("purpose");
            if purpose != "PRACTICE" {
                return Err(StorageError::ConflictWith("ASSESSMENT_RETRY_FORBIDDEN"));
            }
            let attempt_number: i32 = latest.get("attempt_number");
            if u32::try_from(attempt_number).unwrap_or(u32::MAX) >= cfg.retry_limit {
                return Err(StorageError::ConflictWith("RETRY_LIMIT_REACHED"));
            }
            let stop_reason: Option<String> = latest.get("stop_reason");
            if stop_reason.as_deref() != Some("CHANGED_IN_PRACTICE") && state != "LEFT" {
                return Err(StorageError::ConflictWith("RETRY_NOT_ALLOWED"));
            }

            let starting_fen: String = latest.get("starting_fen");
            let target_band: String = latest.get("target_band");
            let next_attempt_id = format!(
                "po-{}",
                random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );

            sqlx::query(
                "INSERT INTO c2gm.playout_attempts(
                   attempt_id, run_id, principal_id, attempt_number, purpose, state,
                   starting_fen, current_fen, target_band, current_ply, player_turn, engine_banded
                 ) VALUES ($1, $2, $3, $4, 'PRACTICE', 'ACTIVE', $5, $5, $6, 0, true, true)",
            )
            .bind(&next_attempt_id)
            .bind(&imm.run_id)
            .bind(&imm.principal_id)
            .bind(attempt_number + 1)
            .bind(&starting_fen)
            .bind(&target_band)
            .execute(&mut **tx)
            .await?;

            let view = load_attempt_view_in_tx(tx, &next_attempt_id, &cfg).await?;
            serde_json::to_value(view).map_err(|_| StorageError::Conflict)
        },
    )
    .await
}

pub async fn leave_playout(
    repo: &Repository,
    principal_id: &str,
    attempt_id: &str,
    command_key: &str,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!(["LEAVE_PLAYOUT", attempt_id]))?;
    with_entitled_receipt(
        repo.pool(),
        principal_id,
        "PLAYOUT_LEAVE",
        command_key,
        &digest,
        async |tx| {
            let run_id: String = sqlx::query_scalar(
                "SELECT run_id::text
                 FROM c2gm.playout_attempts
                 WHERE attempt_id = $1
                   AND principal_id IN (SELECT c2gm.principal_scope($2))",
            )
            .bind(attempt_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let imm = load_playout_run(tx, &run_id, principal_id).await?;
            let row = sqlx::query(
                "SELECT run_id::text, purpose, state, attempt_number
                 FROM c2gm.playout_attempts
                 WHERE attempt_id = $1
                   AND principal_id IN (SELECT c2gm.principal_scope($2))
                 FOR UPDATE",
            )
            .bind(attempt_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            require_pro_in_tx(tx, principal_id).await?;
            let cfg = playout_config_in_tx(tx).await?;

            let purpose: String = row.get("purpose");
            let state: String = row.get("state");
            let attempt_number: i32 = row.get("attempt_number");
            if purpose != "PRACTICE" {
                return Err(StorageError::ConflictWith("ASSESSMENT_LEAVE_FORBIDDEN"));
            }

            let superseded: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT FROM c2gm.playout_attempts
                   WHERE run_id = $1 AND attempt_number > $2
                 )",
            )
            .bind(&run_id)
            .bind(attempt_number)
            .fetch_one(&mut **tx)
            .await?;
            if superseded {
                return Err(StorageError::ConflictWith("STALE_PLAYOUT_ATTEMPT"));
            }

            let resolved: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = $1)")
                    .bind(&run_id)
                    .fetch_one(&mut **tx)
                    .await?;
            if resolved {
                return Err(StorageError::RunAlreadyResolved);
            }

            if state == "ACTIVE" {
                sqlx::query(
                    "UPDATE c2gm.playout_attempts
                     SET state = 'LEFT', stop_reason = 'LEFT', player_turn = false, ended_at = clock_timestamp()
                     WHERE attempt_id = $1",
                )
                .bind(attempt_id)
                .execute(&mut **tx)
                .await?;
                seal_attempt_in_tx(tx, &run_id, principal_id, attempt_id, false, Some("LEFT"), true)
                    .await?;
            } else {
                // Attempt already sealed as CHANGED_IN_PRACTICE; finalize resolution now.
                let prev_sub_id: Option<String> = sqlx::query_scalar(
                    "SELECT submission_id::text FROM c2gm.submissions WHERE run_id = $1 ORDER BY attempt_index DESC LIMIT 1",
                )
                .bind(&run_id)
                .fetch_optional(&mut **tx)
                .await?;
                let Some(sub_id) = prev_sub_id else {
                    seal_attempt_in_tx(tx, &run_id, principal_id, attempt_id, false, Some("LEFT"), true)
                        .await?;
                    let view = load_attempt_view_in_tx(tx, attempt_id, &cfg).await?;
                    return serde_json::to_value(view).map_err(|_| StorageError::Conflict);
                };
                let aud_id: Option<String> = sqlx::query_scalar(
                    "SELECT audit_id::text FROM c2gm.audits WHERE submission_id = $1 ORDER BY sequence DESC LIMIT 1",
                )
                .bind(&sub_id)
                .fetch_optional(&mut **tx)
                .await?;
                let verified = imm.exercise.verified && aud_id.is_some();
                let stored = crate::storage::immediate::StoredInlineAttempt {
                    submission_id: sub_id,
                    job_id: String::new(),
                    attempt_index: row.get("attempt_number"),
                    audit_id: aud_id,
                    verified,
                    has_faults: true,
                    key_result: crate::grading::key::KeyResult {
                        decision: chess2gm_contracts::outcome::OutcomeLevel::NotYet,
                        justification: None,
                        faults: Vec::new(),
                        fault_families: Vec::new(),
                        explanation_key: imm.exercise.exercise_version_id.clone(),
                        explanation: "Left practice play-out.".to_owned(),
                        accepted_moves: Vec::new(),
                        key_reply: None,
                        correct_answer: None,
                    },
                };
                resolve_single_attempt(tx, &imm, &stored).await?;
            }

            let view = load_attempt_view_in_tx(tx, attempt_id, &cfg).await?;
            serde_json::to_value(view).map_err(|_| StorageError::Conflict)
        },
    )
    .await
}

pub async fn submit_playout_move(
    repo: &Repository,
    principal_id: &str,
    attempt_id: &str,
    command_key: &str,
    player_uci: &str,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!(["PLAYOUT_MOVE", attempt_id, player_uci]))?;

    // Fast idempotent replay check without acquiring opponent locks or repeating engine search.
    {
        let mut conn = repo.pool().acquire().await?;
        if let Some(cached) = check_receipt(
            &mut conn,
            principal_id,
            "PLAYOUT_MOVE",
            command_key,
            &digest,
        )
        .await?
        {
            return Ok(cached);
        }
    }

    // Phase 1: short read transaction (no lock held across engine probe).
    let (
        cfg,
        owner_principal_id,
        run_id,
        purpose,
        expected_ply,
        starting_fen,
        target_band,
        prior_moves,
        stop_on_changed,
    ) = {
        let mut tx = repo.pool().begin().await?;
        let att = sqlx::query(
            "SELECT a.principal_id::text AS owner_principal_id,
                    a.run_id::text, a.purpose, a.state, a.current_ply, a.player_turn,
                    a.starting_fen, a.target_band
             FROM c2gm.playout_attempts a
             WHERE a.attempt_id = $1
               AND a.principal_id IN (SELECT c2gm.principal_scope($2))",
        )
        .bind(attempt_id)
        .bind(principal_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StorageError::NotFound)?;

        let owner_principal_id: String = att.get("owner_principal_id");
        if owner_principal_id != principal_id {
            // Claimed guest runs remain read-only (`T-037-05`); check before probing the engine.
            return Err(StorageError::NotFound);
        }

        require_pro_in_tx(&mut tx, principal_id).await?;
        let cfg = playout_config_in_tx(&mut tx).await?;

        let state: String = att.get("state");
        if state != "ACTIVE" {
            return Err(StorageError::ConflictWith("PLAYOUT_NOT_ACTIVE"));
        }
        let player_turn: bool = att.get("player_turn");
        if !player_turn {
            return Err(StorageError::ConflictWith("NOT_PLAYER_TURN"));
        }
        check_daily_reply_budget(&mut tx, &owner_principal_id, &cfg).await?;

        let prior_moves: Vec<String> = sqlx::query_scalar(
            "SELECT uci FROM c2gm.playout_moves WHERE attempt_id = $1 ORDER BY ply ASC",
        )
        .bind(attempt_id)
        .fetch_all(&mut *tx)
        .await?;

        let purpose_str: String = att.get("purpose");
        let purpose = if purpose_str == "ASSESSMENT" {
            PlayOutPurpose::Assessment
        } else {
            PlayOutPurpose::Practice
        };
        let target_band = TargetBand::parse(&att.get::<String, _>("target_band"))
            .ok_or(StorageError::Conflict)?;
        (
            cfg,
            owner_principal_id,
            att.get::<String, _>("run_id"),
            purpose,
            att.get::<i32, _>("current_ply"),
            att.get::<String, _>("starting_fen"),
            target_band,
            prior_moves,
            purpose == PlayOutPurpose::Practice,
        )
    };

    // Deterministic server-side legality check; client FEN is never accepted.
    let mut seq_after_player = prior_moves.clone();
    seq_after_player.push(player_uci.to_owned());
    let player_replay = replay(&ReplayRequest {
        root_fen: starting_fen.clone(),
        moves: seq_after_player,
    })
    .map_err(|_| StorageError::Invalid("ILLEGAL_PLAYOUT_MOVE"))?;
    if player_replay.first_illegal_ply.is_some() {
        return Err(StorageError::Invalid("ILLEGAL_PLAYOUT_MOVE"));
    }

    let fen_after_player = player_replay.last_legal_fen;
    let player_is_white = starting_fen.split_whitespace().nth(1) != Some("b");
    let ply_after_player = expected_ply + 1;

    // Phase 2: async opponent probe strictly OUTSIDE database row locks!
    let probe = if player_replay.terminal == Terminal::Checkmate {
        OpponentTurnOutcome::Evaluated {
            player_band_after_move: PlayOutBand::Win,
            reply: None,
            engine_banded: true,
        }
    } else if matches!(player_replay.terminal, Terminal::Stalemate | Terminal::Draw) {
        OpponentTurnOutcome::Evaluated {
            player_band_after_move: PlayOutBand::Draw,
            reply: None,
            engine_banded: true,
        }
    } else {
        let fallback = UnavailablePlayOutOpponent;
        let opp: &dyn PlayOutOpponent = if let Some(configured) = repo.playout_opponent() {
            if !crate::budget::try_spend_pool(repo.pool(), crate::budget::BudgetFeature::PlayOut, 1)
                .await?
            {
                let retry_after_seconds =
                    crate::budget::seconds_until_next_utc_day_pool(repo.pool()).await?;
                return Err(StorageError::EngineBudgetExhausted {
                    retry_after_seconds,
                });
            }
            configured.as_ref()
        } else {
            &fallback
        };
        opp.evaluate_and_reply(
            attempt_id,
            ply_after_player,
            &fen_after_player,
            player_is_white,
            target_band,
            stop_on_changed,
            &cfg,
        )
        .await
    };

    // Phase 3: atomic commit under run/attempt lock with ply race guard & budget lock.
    let mut tx = repo.pool().begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;

    if let Some(cached) =
        check_receipt(&mut tx, principal_id, "PLAYOUT_MOVE", command_key, &digest).await?
    {
        tx.commit().await?;
        return Ok(cached);
    }

    let locked = sqlx::query(
        "SELECT state, current_ply, attempt_number
         FROM c2gm.playout_attempts
         WHERE attempt_id = $1 FOR UPDATE",
    )
    .bind(attempt_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    if locked.get::<String, _>("state") != "ACTIVE"
        || locked.get::<i32, _>("current_ply") != expected_ply
    {
        return Err(StorageError::ConflictWith("STALE_PLAYOUT_STATE"));
    }
    let attempt_number: i32 = locked.get("attempt_number");

    match probe {
        OpponentTurnOutcome::NotAssessed { reason } => {
            sqlx::query(
                "UPDATE c2gm.playout_attempts
                 SET state = 'NOT_ASSESSED', stop_reason = $2, player_turn = false, ended_at = clock_timestamp()
                 WHERE attempt_id = $1",
            )
            .bind(attempt_id)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
            seal_attempt_in_tx(
                &mut tx,
                &run_id,
                principal_id,
                attempt_id,
                true,
                Some(reason),
                true,
            )
            .await?;
        }
        OpponentTurnOutcome::Evaluated {
            player_band_after_move,
            reply,
            ..
        } => {
            let player_mark = target_band.mark_for(player_band_after_move);
            let mark_str = match player_mark {
                SequenceMark::Kept => "KEPT",
                SequenceMark::Changed => "CHANGED",
            };

            sqlx::query(
                "INSERT INTO c2gm.playout_moves(attempt_id, ply, actor, uci, resulting_fen, band, mark, engine_banded, in_tablebase)
                 VALUES($1, $2, 'PLAYER', $3, $4, $5, $6, true, false)",
            )
            .bind(attempt_id)
            .bind(ply_after_player)
            .bind(player_uci)
            .bind(&fen_after_player)
            .bind(player_band_after_move.as_str())
            .bind(mark_str)
            .execute(&mut *tx)
            .await?;

            record_shown(
                &mut tx,
                &owner_principal_id,
                &[ShownBoard {
                    root_fen: &fen_after_player,
                    lines: &[],
                }],
                ExposureSource::PlayOut,
            )
            .await?;

            let after_player = decide_after_player_move(
                purpose,
                player_mark,
                player_replay.terminal,
                ply_after_player as u32,
                cfg.move_limit,
            );

            if after_player.finished {
                sqlx::query(
                    "UPDATE c2gm.playout_attempts
                     SET state = $2, stop_reason = $3, current_fen = $4, current_ply = $5,
                         player_turn = false, final_band = $6, ended_at = clock_timestamp()
                     WHERE attempt_id = $1",
                )
                .bind(attempt_id)
                .bind(after_player.final_state.unwrap_or("COMPLETED"))
                .bind(after_player.stop_reason)
                .bind(&fen_after_player)
                .bind(ply_after_player)
                .bind(player_band_after_move.as_str())
                .execute(&mut *tx)
                .await?;

                let should_resolve = purpose == PlayOutPurpose::Assessment
                    || after_player.stop_reason != Some("CHANGED_IN_PRACTICE")
                    || u32::try_from(attempt_number).unwrap_or(u32::MAX) >= cfg.retry_limit;
                seal_attempt_in_tx(
                    &mut tx,
                    &run_id,
                    principal_id,
                    attempt_id,
                    false,
                    after_player.stop_reason,
                    should_resolve,
                )
                .await?;
            } else if let Some(rep) = reply {
                // Serialize daily budget check across concurrent moves on this principal.
                sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('c2gm.playout_budget:' || $1))")
                    .bind(&owner_principal_id)
                    .execute(&mut *tx)
                    .await?;
                check_daily_reply_budget(&mut tx, &owner_principal_id, &cfg).await?;

                let ply_after_opp = ply_after_player + 1;
                let reply_replay = replay(&ReplayRequest {
                    root_fen: fen_after_player.clone(),
                    moves: vec![rep.uci.clone()],
                })
                .map_err(|_| StorageError::Invalid("INVALID_OPPONENT_MOVE"))?;
                if reply_replay.first_illegal_ply.is_some()
                    || reply_replay.last_legal_fen != rep.resulting_fen
                {
                    return Err(StorageError::Invalid("INVALID_OPPONENT_MOVE"));
                }

                sqlx::query(
                    "INSERT INTO c2gm.playout_moves(attempt_id, ply, actor, uci, resulting_fen, band, mark, engine_banded, in_tablebase)
                     VALUES($1, $2, 'OPPONENT', $3, $4, $5, NULL, $6, $7)",
                )
                .bind(attempt_id)
                .bind(ply_after_opp)
                .bind(&rep.uci)
                .bind(&rep.resulting_fen)
                .bind(rep.player_band_after.as_str())
                .bind(rep.engine_banded)
                .bind(rep.in_tablebase)
                .execute(&mut *tx)
                .await?;

                record_shown(
                    &mut tx,
                    &owner_principal_id,
                    &[ShownBoard {
                        root_fen: &rep.resulting_fen,
                        lines: &[],
                    }],
                    ExposureSource::PlayOut,
                )
                .await?;

                let after_opp = decide_after_opponent_move(
                    reply_replay.terminal,
                    ply_after_opp as u32,
                    cfg.move_limit,
                );
                if after_opp.finished {
                    sqlx::query(
                        "UPDATE c2gm.playout_attempts
                         SET state = $2, stop_reason = $3, current_fen = $4, current_ply = $5,
                             player_turn = false, final_band = $6, ended_at = clock_timestamp()
                         WHERE attempt_id = $1",
                    )
                    .bind(attempt_id)
                    .bind(after_opp.final_state.unwrap_or("COMPLETED"))
                    .bind(after_opp.stop_reason)
                    .bind(&rep.resulting_fen)
                    .bind(ply_after_opp)
                    .bind(rep.player_band_after.as_str())
                    .execute(&mut *tx)
                    .await?;
                    seal_attempt_in_tx(
                        &mut tx,
                        &run_id,
                        principal_id,
                        attempt_id,
                        false,
                        after_opp.stop_reason,
                        true,
                    )
                    .await?;
                } else {
                    sqlx::query(
                        "UPDATE c2gm.playout_attempts
                         SET current_fen = $2, current_ply = $3, player_turn = true
                         WHERE attempt_id = $1",
                    )
                    .bind(attempt_id)
                    .bind(&rep.resulting_fen)
                    .bind(ply_after_opp)
                    .execute(&mut *tx)
                    .await?;
                }
            } else {
                // No legal opponent reply (treated as completed cleanly).
                sqlx::query(
                    "UPDATE c2gm.playout_attempts
                     SET state = 'COMPLETED', stop_reason = 'TERMINAL', current_fen = $2,
                         current_ply = $3, player_turn = false, final_band = $4, ended_at = clock_timestamp()
                     WHERE attempt_id = $1",
                )
                .bind(attempt_id)
                .bind(&fen_after_player)
                .bind(ply_after_player)
                .bind(player_band_after_move.as_str())
                .execute(&mut *tx)
                .await?;
                seal_attempt_in_tx(
                    &mut tx,
                    &run_id,
                    principal_id,
                    attempt_id,
                    false,
                    Some("TERMINAL"),
                    true,
                )
                .await?;
            }
        }
    }

    let view = load_attempt_view_in_tx(&mut tx, attempt_id, &cfg).await?;
    let result = serde_json::to_value(view).map_err(|_| StorageError::Conflict)?;
    store_receipt(
        &mut tx,
        principal_id,
        "PLAYOUT_MOVE",
        command_key,
        &digest,
        &result,
    )
    .await?;
    tx.commit().await?;
    Ok(result)
}

async fn check_daily_reply_budget(
    tx: &mut Transaction<'_, Postgres>,
    principal_id: &str,
    cfg: &PlayOutConfig,
) -> Result<(), StorageError> {
    let player_today: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM c2gm.playout_moves pm
         JOIN c2gm.playout_attempts pa USING(attempt_id)
         WHERE pa.principal_id IN (SELECT c2gm.principal_scope($1))
           AND pm.actor = 'OPPONENT'
           AND pm.recorded_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
    )
    .bind(principal_id)
    .fetch_one(&mut **tx)
    .await?;
    if player_today >= i64::from(cfg.budget.per_player_per_day) {
        return Err(StorageError::RateLimited);
    }

    let global_today: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM c2gm.playout_moves pm
         WHERE pm.actor = 'OPPONENT'
           AND pm.recorded_at >= date_trunc('day', clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
    )
    .fetch_one(&mut **tx)
    .await?;
    if global_today >= i64::from(cfg.budget.global_per_day) {
        return Err(StorageError::RateLimited);
    }
    Ok(())
}

async fn seal_attempt_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
    principal_id: &str,
    attempt_id: &str,
    not_assessed: bool,
    stop_reason: Option<&str>,
    resolve: bool,
) -> Result<(), StorageError> {
    let mut imm = load_playout_run(tx, run_id, principal_id).await?;
    if not_assessed {
        imm.exercise.verified = false;
    }

    let already_sealed: Option<String> = sqlx::query_scalar(
        "SELECT submission_id::text FROM c2gm.playout_attempts WHERE attempt_id = $1",
    )
    .bind(attempt_id)
    .fetch_one(&mut **tx)
    .await?;
    if already_sealed.is_some() {
        return Ok(());
    }

    let moves_rows = sqlx::query(
        "SELECT ply, actor, uci, resulting_fen, mark
         FROM c2gm.playout_moves
         WHERE attempt_id = $1
         ORDER BY ply ASC",
    )
    .bind(attempt_id)
    .fetch_all(&mut **tx)
    .await?;

    let mode_str = match imm.mode {
        EvidenceMode::Guided => "GUIDED",
        EvidenceMode::Standard => "STANDARD",
        EvidenceMode::StrictOtb => "STRICT_OTB",
    };

    let mut nodes = BTreeMap::new();
    let first_child = if moves_rows.is_empty() {
        Vec::new()
    } else {
        vec!["n1".to_owned()]
    };
    nodes.insert(
        "root".to_owned(),
        TrainingNode {
            node_id: "root".to_owned(),
            parent_id: None,
            ply: 0,
            mode: mode_str.to_owned(),
            r#move: None,
            declared_eval: None,
            strictly_legal: true,
            strict_fen: Some(imm.root_fen.clone()),
            first_corruption_ply: None,
            corruption: None,
            children: first_child,
            entered_at_ms: 0,
            input: "ROOT".to_owned(),
        },
    );

    let mut marks = Vec::with_capacity(moves_rows.len());
    for (idx, r) in moves_rows.iter().enumerate() {
        let ply: i32 = r.get("ply");
        let actor_str: String = r.get("actor");
        let uci: String = r.get("uci");
        let fen: String = r.get("resulting_fen");
        let mark_str: Option<String> = r.get("mark");
        let node_id = format!("n{}", idx + 1);
        let parent_id = if idx == 0 {
            "root".to_owned()
        } else {
            format!("n{idx}")
        };
        let children = if idx + 1 < moves_rows.len() {
            vec![format!("n{}", idx + 2)]
        } else {
            Vec::new()
        };
        nodes.insert(
            node_id.clone(),
            TrainingNode {
                node_id: node_id.clone(),
                parent_id: Some(parent_id),
                ply: u32::try_from(ply).unwrap_or(1),
                mode: mode_str.to_owned(),
                r#move: Some(uci),
                declared_eval: None,
                strictly_legal: true,
                strict_fen: Some(fen),
                first_corruption_ply: None,
                corruption: None,
                children,
                entered_at_ms: ((idx + 1) as u64) * 100,
                input: "DRAG".to_owned(),
            },
        );
        marks.push(SnapshotMoveMark {
            node_id,
            by: if actor_str == "PLAYER" {
                SequenceActor::Player
            } else {
                SequenceActor::Opponent
            },
            mark: match mark_str.as_deref() {
                Some("KEPT") => Some(SequenceMark::Kept),
                Some("CHANGED") => Some(SequenceMark::Changed),
                _ => None,
            },
        });
    }

    let snapshot = TrainingSnapshot {
        schema_version: "2.1.0".to_owned(),
        tree_id: format!("tr-{attempt_id}"),
        run_id: imm.run_id.clone(),
        position_id: imm.position_id.clone(),
        mode: mode_str.to_owned(),
        lifecycle: "SUBMITTED".to_owned(),
        root_fen: imm.root_fen.clone(),
        drill: "PLAY_OUT".to_owned(),
        history: TrainingHistory {
            start_fen: imm.history.start_fen.clone(),
            moves: imm.history.moves.clone(),
            completeness: imm.history.completeness.clone(),
        },
        nodes,
        candidate_ids: if moves_rows.is_empty() {
            Vec::new()
        } else {
            vec!["n1".to_owned()]
        },
        committed_node_id: if moves_rows.is_empty() {
            None
        } else {
            Some("n1".to_owned())
        },
        question: None,
        elapsed_ms: 1_000,
        response: Some(SnapshotResponse::MoveSequence { marks }),
        reason_choice_id: None,
        free_text_reason: None,
    };
    let snapshot_json =
        serde_json::to_string(&snapshot).map_err(|_| StorageError::Invalid("INVALID_SNAPSHOT"))?;

    let prev_sub: Option<String> = sqlx::query_scalar(
        "SELECT submission_id::text FROM c2gm.submissions WHERE run_id = $1 ORDER BY attempt_index DESC LIMIT 1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;

    let sub_id = format!(
        "sub-{}",
        random_hex(16).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let grader = PlayOutGrader {
        not_assessed,
        stop_reason: stop_reason.map(str::to_owned),
    };
    let stored = store_inline_attempt(
        tx,
        &imm,
        &sub_id,
        &format!("playout-seal-{attempt_id}"),
        prev_sub.as_deref(),
        &snapshot_json,
        &grader,
    )
    .await?;

    sqlx::query("UPDATE c2gm.playout_attempts SET submission_id = $2 WHERE attempt_id = $1")
        .bind(attempt_id)
        .bind(&stored.submission_id)
        .execute(&mut **tx)
        .await?;

    if resolve {
        resolve_single_attempt(tx, &imm, &stored).await?;
        let block_id: Option<String> =
            sqlx::query_scalar("SELECT block_id::text FROM c2gm.runs WHERE run_id = $1")
                .bind(run_id)
                .fetch_one(&mut **tx)
                .await?;
        if let Some(bid) = block_id {
            crate::storage::benchmarks::try_finalize_benchmark_close(tx, &bid).await?;
        }
    }

    Ok(())
}

async fn load_attempt_view_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    attempt_id: &str,
    cfg: &PlayOutConfig,
) -> Result<PlayOutAttemptView, StorageError> {
    let row = sqlx::query(
        "SELECT attempt_id::text, run_id::text, attempt_number, purpose, state, stop_reason,
                current_fen, target_band, current_ply, player_turn, final_band, engine_banded
         FROM c2gm.playout_attempts
         WHERE attempt_id = $1",
    )
    .bind(attempt_id)
    .fetch_one(&mut **tx)
    .await?;

    let move_rows = sqlx::query(
        "SELECT ply, actor, uci, resulting_fen, band, mark, engine_banded, in_tablebase
         FROM c2gm.playout_moves
         WHERE attempt_id = $1
         ORDER BY ply ASC",
    )
    .bind(attempt_id)
    .fetch_all(&mut **tx)
    .await?;

    let moves = move_rows
        .into_iter()
        .map(|m| PlayOutMoveView {
            ply: m.get("ply"),
            actor: m.get("actor"),
            uci: m.get("uci"),
            resulting_fen: m.get("resulting_fen"),
            band: m.get("band"),
            mark: m.get("mark"),
            engine_banded: m.get("engine_banded"),
            in_tablebase: m.get("in_tablebase"),
        })
        .collect();

    let attempt_num: i32 = row.get("attempt_number");
    let purpose: String = row.get("purpose");
    let retries_remaining = if purpose == "PRACTICE" {
        cfg.retry_limit
            .saturating_sub(u32::try_from(attempt_num).unwrap_or(0))
    } else {
        0
    };

    Ok(PlayOutAttemptView {
        attempt_id: row.get("attempt_id"),
        run_id: row.get("run_id"),
        attempt_number: attempt_num,
        purpose,
        state: row.get("state"),
        stop_reason: row.get("stop_reason"),
        current_fen: row.get("current_fen"),
        target_band: row.get("target_band"),
        current_ply: row.get("current_ply"),
        player_turn: row.get("player_turn"),
        final_band: row.get("final_band"),
        engine_banded: row.get("engine_banded"),
        retries_remaining,
        moves,
    })
}
