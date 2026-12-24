use std::{future::Future, pin::Pin};

use chess2gm_contracts::{
    PositionHistory, ReplayRequest, Terminal,
    evidence::{ObjectiveScoreV2, ScoreBound, ScorePerspective, WinningColor},
    worker::{AchievedSearch, WorkerBudget, WorkerTerminal, work_input_sha256},
};
use chess2gm_domain::replay;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    audit::{evaluator::WorkAssignment, planner::WorkKind},
    engine::score::opposite_bound,
    review::controller::classify,
    storage::StorageError,
};

const DEFAULT_MARGIN_CP: i64 = 140;

#[derive(Debug)]
pub struct ChallengeEvalOutput {
    pub score: Option<ObjectiveScoreV2>,
    pub terminal: Option<WorkerTerminal>,
    pub achieved: AchievedSearch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeEvalError {
    Unavailable,
}

pub struct ChallengePositionRequest<'a> {
    pub manifest_sha256: &'a str,
    pub manifest_descriptor: &'a Value,
    pub root_fen: &'a str,
    pub moves_from_root: &'a [String],
    pub target_fen: &'a str,
    pub history: &'a PositionHistory,
    pub budget: &'a WorkerBudget,
    pub unit: &'a WorkAssignment,
}

pub trait ChallengePositionEvaluator: Send + Sync {
    fn evaluate<'a>(
        &'a self,
        request: &'a ChallengePositionRequest<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<ChallengeEvalOutput, ChallengeEvalError>> + Send + 'a>>;
}

#[derive(Debug)]
pub enum ChallengeVerificationResult {
    Verified {
        verification_id: String,
        remaining_fault_ids: Vec<String>,
        repaired: bool,
        resolved: bool,
        run_state: String,
    },
    Unavailable,
}

#[derive(sqlx::FromRow)]
struct ChallengeVerifyContext {
    run_id: String,
    source_submission_id: String,
    legal_ancestor_fen: String,
    manifest_sha256: String,
    descriptor: Value,
    fault_ids: Value,
    moves: Value,
}

pub async fn ensure_attempt_verified(
    pool: &PgPool,
    evaluator: Option<&dyn ChallengePositionEvaluator>,
    challenge_id: &str,
    attempt_id: &str,
) -> Result<ChallengeVerificationResult, StorageError> {
    if let Some(existing) = load_existing_verification(pool, challenge_id, attempt_id).await? {
        return Ok(existing);
    }

    let Some(evaluator) = evaluator else {
        return Ok(ChallengeVerificationResult::Unavailable);
    };

    let ctx: ChallengeVerifyContext = sqlx::query_as(
        "SELECT c.run_id::text AS run_id,
                a.submission_id::text AS source_submission_id,
                c.legal_ancestor_fen,
                a.manifest_sha256,
                m.descriptor,
                c.fault_ids,
                ca.moves
         FROM c2gm.challenges c
         JOIN c2gm.audits a ON a.audit_id = c.source_audit_id
         JOIN c2gm.evaluator_manifests m ON m.manifest_sha256 = a.manifest_sha256
         JOIN c2gm.challenge_attempts ca
           ON ca.challenge_id = c.challenge_id AND ca.attempt_id = $2
         WHERE c.challenge_id = $1",
    )
    .bind(challenge_id)
    .bind(attempt_id)
    .fetch_optional(pool)
    .await?
    .ok_or(StorageError::NotFound)?;

    let fault_ids: Vec<String> =
        serde_json::from_value(ctx.fault_ids.clone()).map_err(|_| StorageError::Conflict)?;
    let moves: Vec<String> =
        serde_json::from_value(ctx.moves.clone()).map_err(|_| StorageError::Conflict)?;

    let replayed = replay(&ReplayRequest {
        root_fen: ctx.legal_ancestor_fen.clone(),
        moves: moves.clone(),
    })
    .map_err(|error| StorageError::Invalid(error.code()))?;
    if replayed.first_illegal_ply.is_some() || replayed.legal_fens.len() != moves.len() + 1 {
        return Err(StorageError::Invalid("ILLEGAL_CHALLENGE_MOVE"));
    }

    let root_side = side_to_move(&ctx.legal_ancestor_fen).ok_or(StorageError::Conflict)?;
    let margin_cp = manifest_margin_cp(&ctx.descriptor);
    let budget = manifest_budget(&ctx.descriptor)?;
    let history = PositionHistory {
        start_fen: ctx.legal_ancestor_fen.clone(),
        moves: Vec::new(),
        completeness: "PARTIAL".into(),
    };

    let verify_deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    let before_eval = tokio::time::timeout_at(
        verify_deadline,
        evaluate_one(
            evaluator,
            &ctx,
            attempt_id,
            &history,
            &budget,
            &[],
            &ctx.legal_ancestor_fen,
            "before",
        ),
    )
    .await;
    let Ok(Ok(before_output)) = before_eval else {
        return Ok(ChallengeVerificationResult::Unavailable);
    };
    let Some(before_score) = score_from_output(&ctx.legal_ancestor_fen, &before_output, root_side)
    else {
        return Ok(ChallengeVerificationResult::Unavailable);
    };

    let mut checkpoints: Vec<usize> = (1..=moves.len()).filter(|ply| ply % 2 == 1).collect();
    if checkpoints.last().copied() != Some(moves.len()) {
        checkpoints.push(moves.len());
    }

    let mut sound = true;
    let mut checkpoint_evidence = Vec::with_capacity(checkpoints.len());
    for (idx, ply) in checkpoints.into_iter().enumerate() {
        let target_fen = &replayed.legal_fens[ply];
        let prefix = &moves[..ply];
        let label = format!("ply-{ply}-{idx}");
        let eval_res = tokio::time::timeout_at(
            verify_deadline,
            evaluate_one(
                evaluator, &ctx, attempt_id, &history, &budget, prefix, target_fen, &label,
            ),
        )
        .await;
        let Ok(Ok(output)) = eval_res else {
            return Ok(ChallengeVerificationResult::Unavailable);
        };
        let Some(after_score) = score_from_output(target_fen, &output, root_side) else {
            return Ok(ChallengeVerificationResult::Unavailable);
        };
        let ok = match loss_within_margin(before_score, after_score, margin_cp) {
            Some(passed) => passed,
            None => return Ok(ChallengeVerificationResult::Unavailable),
        };
        checkpoint_evidence.push(json!({
            "ply": ply,
            "targetFen": target_fen,
            "score": output.score,
            "terminal": output.terminal,
            "sound": ok,
        }));
        if !ok {
            sound = false;
            break;
        }
    }

    let remaining = if sound { Vec::new() } else { fault_ids };
    let evidence = json!({
        "manifestSha256": ctx.manifest_sha256,
        "marginCp": margin_cp,
        "baseline": {
            "fen": ctx.legal_ancestor_fen,
            "score": before_output.score,
            "terminal": before_output.terminal,
        },
        "checkpoints": checkpoint_evidence,
        "repaired": remaining.is_empty(),
    });

    let mut tx = pool.begin().await?;
    let run_locked: Option<bool> = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = $1)
         FROM c2gm.runs WHERE run_id = $1 FOR UPDATE",
    )
    .bind(&ctx.run_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(already_resolved) = run_locked else {
        return Err(StorageError::NotFound);
    };

    let latest_sub: Option<String> = sqlx::query_scalar(
        "SELECT submission_id::text FROM c2gm.submissions
         WHERE run_id = $1 ORDER BY attempt_index DESC LIMIT 1",
    )
    .bind(&ctx.run_id)
    .fetch_optional(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO c2gm.challenge_verifications(
            verification_id, challenge_id, accepted_attempt_id,
            manifest_sha256, remaining_fault_ids, evidence
         ) VALUES(gen_random_uuid()::text, $1, $2, $3, $4, $5)
         ON CONFLICT (challenge_id, accepted_attempt_id) DO NOTHING",
    )
    .bind(challenge_id)
    .bind(attempt_id)
    .bind(&ctx.manifest_sha256)
    .bind(json!(&remaining))
    .bind(&evidence)
    .execute(&mut *tx)
    .await?;

    if !already_resolved && latest_sub.as_deref() == Some(ctx.source_submission_id.as_str()) {
        classify(&mut tx, &ctx.run_id).await?;
    }

    let row = sqlx::query(
        "SELECT v.verification_id::text AS verification_id,
                v.remaining_fault_ids,
                r.state AS run_state,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
         FROM c2gm.challenge_verifications v
         JOIN c2gm.challenges c USING(challenge_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE v.challenge_id = $1 AND v.accepted_attempt_id = $2",
    )
    .bind(challenge_id)
    .bind(attempt_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    let stored_remaining: Vec<String> = serde_json::from_value(row.try_get("remaining_fault_ids")?)
        .map_err(|_| StorageError::Conflict)?;
    let repaired = stored_remaining.is_empty();
    Ok(ChallengeVerificationResult::Verified {
        verification_id: row.try_get("verification_id")?,
        remaining_fault_ids: stored_remaining,
        repaired,
        resolved: row.try_get("resolved")?,
        run_state: row.try_get("run_state")?,
    })
}

async fn load_existing_verification(
    pool: &PgPool,
    challenge_id: &str,
    attempt_id: &str,
) -> Result<Option<ChallengeVerificationResult>, StorageError> {
    let row = sqlx::query(
        "SELECT v.verification_id::text AS verification_id,
                v.remaining_fault_ids,
                r.state AS run_state,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
         FROM c2gm.challenge_verifications v
         JOIN c2gm.challenges c USING(challenge_id)
         JOIN c2gm.runs r USING(run_id)
         WHERE v.challenge_id = $1 AND v.accepted_attempt_id = $2",
    )
    .bind(challenge_id)
    .bind(attempt_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let remaining_fault_ids: Vec<String> =
        serde_json::from_value(row.try_get("remaining_fault_ids")?)
            .map_err(|_| StorageError::Conflict)?;
    let repaired = remaining_fault_ids.is_empty();
    Ok(Some(ChallengeVerificationResult::Verified {
        verification_id: row.try_get("verification_id")?,
        remaining_fault_ids,
        repaired,
        resolved: row.try_get("resolved")?,
        run_state: row.try_get("run_state")?,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn evaluate_one(
    evaluator: &dyn ChallengePositionEvaluator,
    ctx: &ChallengeVerifyContext,
    attempt_id: &str,
    history: &PositionHistory,
    budget: &WorkerBudget,
    moves_from_root: &[String],
    target_fen: &str,
    suffix: &str,
) -> Result<ChallengeEvalOutput, ChallengeEvalError> {
    let descriptor = json!({
        "kind": "ENTERED_NODE",
        "history": history,
        "rootFen": ctx.legal_ancestor_fen,
        "movesFromRoot": moves_from_root,
        "fen": target_fen,
        "budget": budget,
    });
    let Ok(work_input_sha256) = work_input_sha256(&descriptor.to_string()) else {
        return Err(ChallengeEvalError::Unavailable);
    };
    let work_unit_id = format!("{attempt_id}-{suffix}");
    let identity = json!({
        "schemaVersion": "2.0.0",
        "jobId": attempt_id,
        "workUnitId": work_unit_id,
        "submissionId": ctx.source_submission_id,
        "inputSha256": ctx.manifest_sha256,
        "workInputSha256": work_input_sha256,
        "evaluatorManifestSha256": ctx.manifest_sha256,
        "leaseToken": 1,
        "coverageKey": format!("challenge:{suffix}"),
    });
    let unit = WorkAssignment::new(WorkKind::EnteredNode, descriptor, identity);
    let request = ChallengePositionRequest {
        manifest_sha256: &ctx.manifest_sha256,
        manifest_descriptor: &ctx.descriptor,
        root_fen: &ctx.legal_ancestor_fen,
        moves_from_root,
        target_fen,
        history,
        budget,
        unit: &unit,
    };
    evaluator.evaluate(&request).await
}

fn manifest_margin_cp(descriptor: &Value) -> i64 {
    descriptor
        .get("detectors")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().find(|entry| {
                entry.get("id").and_then(Value::as_str) == Some("OMITTED_FORCING_REPLY")
            })
        })
        .and_then(|entry| entry.get("parameters"))
        .and_then(|params| params.get("marginCp"))
        .and_then(Value::as_i64)
        .filter(|&cp| cp > 0)
        .unwrap_or(DEFAULT_MARGIN_CP)
}

fn manifest_budget(descriptor: &Value) -> Result<WorkerBudget, StorageError> {
    if let Some(budget_val) = descriptor.get("budget")
        && let Ok(budget) = serde_json::from_value::<WorkerBudget>(budget_val.clone())
        && budget.validate().is_ok()
    {
        return Ok(budget);
    }
    serde_json::from_value(json!({
        "timeMs": 500,
        "nodes": 100000,
        "threads": 1,
        "hashMiB": 16,
        "multiPv": 1
    }))
    .map_err(|_| StorageError::Conflict)
}

#[derive(Clone, Copy)]
enum EvalScore {
    Cp(i64, ScoreBound),
    Mate(bool),
}

fn score_from_output(
    target_fen: &str,
    output: &ChallengeEvalOutput,
    root: WinningColor,
) -> Option<EvalScore> {
    match output.terminal {
        Some(WorkerTerminal::Stalemate | WorkerTerminal::Draw) => {
            return Some(EvalScore::Cp(0, ScoreBound::Exact));
        }
        Some(WorkerTerminal::Checkmate) => {
            return Some(EvalScore::Mate(side_to_move(target_fen)? != root));
        }
        None => {}
    }
    if let Ok(replayed) = replay(&ReplayRequest {
        root_fen: target_fen.to_owned(),
        moves: Vec::new(),
    }) {
        match replayed.terminal {
            Terminal::Stalemate | Terminal::Draw => {
                return Some(EvalScore::Cp(0, ScoreBound::Exact));
            }
            Terminal::Checkmate => {
                return Some(EvalScore::Mate(side_to_move(target_fen)? != root));
            }
            Terminal::None => {}
        }
    }
    match *output.score.as_ref()? {
        ObjectiveScoreV2::Cp {
            cp,
            perspective: ScorePerspective::White,
            bound,
        } if root == WinningColor::B => Some(EvalScore::Cp(-cp, opposite_bound(bound))),
        ObjectiveScoreV2::Cp { cp, bound, .. } => Some(EvalScore::Cp(cp, bound)),
        ObjectiveScoreV2::Mate {
            winning_color,
            bound: ScoreBound::Exact,
            ..
        } => Some(EvalScore::Mate(winning_color == root)),
        ObjectiveScoreV2::Mate { .. } => None,
    }
}

fn loss_within_margin(before: EvalScore, after: EvalScore, margin: i64) -> Option<bool> {
    match (before, after) {
        (EvalScore::Cp(before_cp, before_bound), EvalScore::Cp(after_cp, after_bound)) => {
            let loss = before_cp - after_cp;
            if loss <= margin
                && before_bound != ScoreBound::Lower
                && after_bound != ScoreBound::Upper
            {
                Some(true)
            } else if loss > margin
                && before_bound != ScoreBound::Upper
                && after_bound != ScoreBound::Lower
            {
                Some(false)
            } else {
                None
            }
        }
        (EvalScore::Mate(true), EvalScore::Mate(true)) => Some(true),
        (EvalScore::Mate(true), EvalScore::Mate(false)) => Some(false),
        (EvalScore::Mate(true), EvalScore::Cp(_, _)) => Some(false),
        (EvalScore::Cp(_, _), EvalScore::Mate(true)) => Some(true),
        (EvalScore::Cp(before_cp, _), EvalScore::Mate(false)) => Some(before_cp < -9000),
        (EvalScore::Mate(false), EvalScore::Cp(_, _)) => Some(true),
        (EvalScore::Mate(false), EvalScore::Mate(true)) => Some(true),
        (EvalScore::Mate(false), EvalScore::Mate(false)) => Some(true),
    }
}

fn side_to_move(fen: &str) -> Option<WinningColor> {
    match fen.split_whitespace().nth(1)? {
        "w" => Some(WinningColor::W),
        "b" => Some(WinningColor::B),
        _ => None,
    }
}
