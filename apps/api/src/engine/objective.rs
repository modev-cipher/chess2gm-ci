use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use chess2gm_contracts::Terminal;
use chess2gm_contracts::evidence::{ObjectiveScoreV2, ScorePerspective};
use chess2gm_contracts::worker::{
    WorkerRequestV2, WorkerResultV2, WorkerStatus, accept_worker_result, work_input_sha256,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::sync::watch;

use crate::{
    audit::{
        evaluator::{EvaluationContext, EvaluationFailure, Evaluator, UnitResult, WorkAssignment},
        planner::WorkKind,
    },
    games::analysis::{GamePositionEvaluator, PositionEvalResult},
    playout::opponent::{PlayOutEvaluator, PlayOutPositionEval},
    review::challenge::{
        ChallengeEvalError, ChallengeEvalOutput, ChallengePositionEvaluator,
        ChallengePositionRequest,
    },
    storage::{LEGALITY_RULES_VERSION, StorageError},
};

use super::{
    score::{ObjectiveEvidence, PreparedPosition, opposite_bound, prepare_score, search_complete},
    uci::{DepthEvaluation, RawScoreKind, RawSearchStatus, UciError, UciPool},
};

pub struct ObjectiveEvaluator {
    database: PgPool,
    engine: Arc<UciPool>,
}

impl ObjectiveEvaluator {
    pub fn new(database: PgPool, engine: Arc<UciPool>) -> Self {
        Self { database, engine }
    }

    async fn evaluate_position(
        &self,
        unit: &WorkAssignment,
        stop: watch::Receiver<bool>,
    ) -> Result<ObjectiveEvidence, &'static str> {
        let request = unit.objective_request().map_err(|_| "INVALID_WORK_INPUT")?;
        if !self
            .engine
            .accepts_objective_manifest(&request.evaluator_manifest_sha256)
        {
            return Err("EVALUATOR_UNAVAILABLE");
        }
        if !self.engine.matches_budget(&request) {
            return Err("INPUT_MISMATCH");
        }
        let descriptor = unit.descriptor.clone();
        let (request, position, key) = tokio::task::spawn_blocking(move || {
            let digest =
                work_input_sha256(&descriptor.to_string()).map_err(|_| "INPUT_MISMATCH")?;
            if digest != request.work_input_sha256 {
                return Err("INPUT_MISMATCH");
            }
            let position = prepare_score(&request).map_err(|error| error.code())?;
            let key = cache_key(&request, &position)?;
            Ok::<_, &'static str>((request, position, key))
        })
        .await
        .map_err(|_| "EVALUATION_FAILED")??;
        if *stop.borrow() {
            return Err("CANCELLED");
        }
        if position.is_terminal() {
            return position.finish(None).map_err(|error| error.code());
        }
        let root_is_white = position.root_is_white();
        if let Some(cached) = self.cached(unit, &request, &key, root_is_white).await {
            return Ok(position.cached(cached));
        }

        match crate::budget::try_spend_pool(
            &self.database,
            crate::budget::BudgetFeature::AuditObjective,
            1,
        )
        .await
        {
            Ok(true) => {}
            Ok(false) => return Err("WAITING_FOR_BUDGET"),
            Err(_) => return Err("BUDGET_UNAVAILABLE"),
        }

        let raw = self
            .engine
            .search(&request, stop.clone())
            .await
            .map_err(|error| error.code())?;
        let evidence = position.finish(Some(raw)).map_err(|error| error.code())?;
        if evidence.result.status == WorkerStatus::Complete && !*stop.borrow() {
            self.remember(&key, &evidence.result, root_is_white).await;
        }
        Ok(evidence)
    }

    async fn cached(
        &self,
        unit: &WorkAssignment,
        request: &WorkerRequestV2,
        key: &str,
        root_is_white: bool,
    ) -> Option<WorkerResultV2> {
        let payload: Value = sqlx::query_scalar(
            "SELECT result FROM c2gm.objective_cache WHERE cache_key=$1 AND manifest_sha256=$2",
        )
        .bind(key)
        .bind(&request.evaluator_manifest_sha256)
        .fetch_optional(&self.database)
        .await
        .ok()??;
        let mut result: WorkerResultV2 = serde_json::from_value(unit.correlate(payload)).ok()?;
        if !search_complete(
            result.achieved.nodes.get(),
            result.achieved.depth.get(),
            request.budget.nodes.get(),
            result.score.as_ref(),
        ) || result.status != WorkerStatus::Complete
            || !accept_worker_result(request, &result)
        {
            return None;
        }
        let score = result.score.as_mut()?;
        if matches!(score, ObjectiveScoreV2::Cp { perspective, .. } if *perspective != ScorePerspective::White)
        {
            return None;
        }
        orient_cache_score(score, root_is_white, ScorePerspective::RootSide);
        Some(result)
    }

    async fn remember(&self, key: &str, result: &WorkerResultV2, root_is_white: bool) {
        let Some(mut score) = result.score.clone() else {
            return;
        };
        orient_cache_score(&mut score, root_is_white, ScorePerspective::White);
        let payload = json!({
            "status":"COMPLETE",
            "terminal":null,
            "error":null,
            "score":score,
            "achieved":result.achieved,
        });
        let _ = sqlx::query(
            "INSERT INTO c2gm.objective_cache(cache_key,manifest_sha256,result) VALUES($1,$2,$3)
             ON CONFLICT (cache_key) DO NOTHING",
        )
        .bind(key)
        .bind(&result.evaluator_manifest_sha256)
        .bind(payload)
        .execute(&self.database)
        .await;
    }
}

impl Evaluator for ObjectiveEvaluator {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _: EvaluationContext<'_>,
        stop: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        if !matches!(unit.kind, WorkKind::EnteredNode | WorkKind::RequiredReply) {
            return Ok(UnitResult::Failed("CAPABILITY_UNAVAILABLE"));
        }
        Ok(match self.evaluate_position(unit, stop).await {
            Ok(ObjectiveEvidence { result, draw }) => {
                UnitResult::ObjectiveWithDraw { result, draw }
            }
            Err("WAITING_FOR_BUDGET") => UnitResult::WaitingForBudget,
            Err(code) => UnitResult::Failed(code),
        })
    }
}

impl ChallengePositionEvaluator for ObjectiveEvaluator {
    fn evaluate<'a>(
        &'a self,
        request: &'a ChallengePositionRequest<'a>,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<ChallengeEvalOutput, ChallengeEvalError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            let (tx, rx) = watch::channel(false);
            let outcome = match Evaluator::evaluate(
                self,
                request.unit,
                EvaluationContext {
                    snapshot: request.manifest_descriptor,
                    exercise: None,
                    prior: &[],
                },
                rx,
            )
            .await
            {
                Ok(UnitResult::ObjectiveWithDraw { result, .. })
                | Ok(UnitResult::Objective(result)) => {
                    if matches!(
                        result.status,
                        WorkerStatus::Complete | WorkerStatus::Terminal
                    ) {
                        Ok(ChallengeEvalOutput {
                            score: result.score,
                            terminal: result.terminal,
                            achieved: result.achieved,
                        })
                    } else {
                        Err(ChallengeEvalError::Unavailable)
                    }
                }
                _ => Err(ChallengeEvalError::Unavailable),
            };
            let _ = tx.send(true);
            outcome
        })
    }
}

fn cache_key(
    request: &WorkerRequestV2,
    position: &PreparedPosition,
) -> Result<String, &'static str> {
    let moves: Vec<_> = request
        .history
        .moves
        .iter()
        .chain(&request.moves_from_root)
        .collect();
    let key = json!({
        "manifestSha256":request.evaluator_manifest_sha256,
        "rulesVersion":LEGALITY_RULES_VERSION,
        "fen":position.fen(),
        "startFen":request.history.start_fen,
        "moves":moves,
        "historyCompleteness":request.history.completeness,
    });
    let bytes = serde_json::to_vec(&key).map_err(|_| "INPUT_MISMATCH")?;
    let mut digest = Sha256::new();
    digest.update(b"chess2gm.objective-cache.v2\n");
    digest.update(bytes);
    Ok(format!("{:x}", digest.finalize()))
}

fn orient_cache_score(
    score: &mut ObjectiveScoreV2,
    root_is_white: bool,
    perspective: ScorePerspective,
) {
    match score {
        ObjectiveScoreV2::Cp {
            cp,
            perspective: current,
            bound,
        } => {
            if !root_is_white {
                *cp = -*cp;
                *bound = opposite_bound(*bound);
            }
            *current = perspective;
        }
        ObjectiveScoreV2::Mate { bound, .. } if !root_is_white => {
            *bound = opposite_bound(*bound);
        }
        ObjectiveScoreV2::Mate { .. } => {}
    }
}

const DEFAULT_DEPTH_TIMEOUT: Duration = Duration::from_secs(10);

pub struct UciDepthEvaluator {
    engine: Arc<UciPool>,
    timeout: Duration,
    background: bool,
    stop: watch::Receiver<bool>,
    _hold: Option<Arc<watch::Sender<bool>>>,
}

impl UciDepthEvaluator {
    pub fn new(engine: Arc<UciPool>) -> Self {
        let (hold, stop) = watch::channel(false);
        Self {
            engine,
            timeout: DEFAULT_DEPTH_TIMEOUT,
            background: false,
            stop,
            _hold: Some(Arc::new(hold)),
        }
    }

    pub fn with_stop(engine: Arc<UciPool>, stop: watch::Receiver<bool>) -> Self {
        Self {
            engine,
            timeout: DEFAULT_DEPTH_TIMEOUT,
            background: false,
            stop,
            _hold: None,
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout.clamp(Duration::from_millis(250), Duration::from_secs(30));
        self
    }

    pub fn background(mut self) -> Self {
        self.background = true;
        self
    }

    async fn evaluate_white(
        &self,
        root_fen: &str,
        moves: &[String],
        depth: u32,
    ) -> Result<PositionEvalResult, StorageError> {
        let res = if self.background {
            self.engine
                .evaluate_background_depth(root_fen, moves, depth, self.timeout, self.stop.clone())
                .await
        } else {
            self.engine
                .evaluate_depth(root_fen, moves, depth, self.timeout, self.stop.clone())
                .await
        };
        match res {
            Ok(eval) => depth_eval_to_white(eval),
            Err(UciError::InvalidRequest) => Err(StorageError::Invalid("INVALID_FEN")),
            Err(UciError::InvalidMove) => Err(StorageError::Invalid("INVALID_MOVE")),
            Err(_) => Err(StorageError::EvaluatorUnavailable),
        }
    }
}

fn depth_eval_to_white(eval: DepthEvaluation) -> Result<PositionEvalResult, StorageError> {
    match eval.terminal {
        Terminal::Checkmate => {
            // Non-zero signed mate matches `to_player_band` and `classify_player_band`.
            let mate = if eval.side_to_move_is_white { -1 } else { 1 };
            return Ok(PositionEvalResult {
                centipawns_white: None,
                mate_white: Some(mate),
                best_uci: None,
            });
        }
        Terminal::Stalemate | Terminal::Draw => {
            return Ok(PositionEvalResult {
                centipawns_white: Some(0),
                mate_white: None,
                best_uci: None,
            });
        }
        Terminal::None => {}
    }
    if eval.status != RawSearchStatus::Finished {
        return Err(StorageError::EvaluatorUnavailable);
    }
    let score = eval.score.ok_or(StorageError::EvaluatorUnavailable)?;
    let flip = if eval.side_to_move_is_white { 1 } else { -1 };
    let (centipawns_white, mate_white) = match score.kind {
        RawScoreKind::Centipawns => (Some(score.value.saturating_mul(flip)), None),
        RawScoreKind::Mate => {
            if score.value == 0 {
                return Err(StorageError::EvaluatorUnavailable);
            }
            (None, Some(score.value.saturating_mul(flip)))
        }
    };
    Ok(PositionEvalResult {
        centipawns_white,
        mate_white,
        best_uci: eval.best_move,
    })
}

impl GamePositionEvaluator for UciDepthEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        root_fen: &'a str,
        moves: &'a [String],
        depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        Box::pin(self.evaluate_white(root_fen, moves, depth))
    }
}

impl PlayOutEvaluator for UciDepthEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        Box::pin(async move {
            let eval = self.evaluate_white(fen, &[], depth).await?;
            Ok(PlayOutPositionEval {
                centipawns_white: eval.centipawns_white,
                mate_white: eval.mate_white,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::manifest::VerifiedEngine,
        storage::{Repository, migrate},
    };
    use chess2gm_contracts::ReplayRequest;
    use chess2gm_domain::replay;
    use std::{num::NonZeroU32, path::PathBuf};

    const INITIAL: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const FIRST_LINE: &[&str] = &["g1f3", "g8f6", "b1c3", "b8c6"];
    const SECOND_LINE: &[&str] = &["b1c3", "b8c6", "g1f3", "g8f6"];

    fn assignment(
        engine: &VerifiedEngine,
        root: &str,
        line: &[&str],
        root_at: usize,
    ) -> WorkAssignment {
        let fen = |line: &[&str]| {
            replay(&ReplayRequest {
                root_fen: root.into(),
                moves: line.iter().map(|&mv| mv.into()).collect(),
            })
            .unwrap()
            .last_legal_fen
        };
        let descriptor = json!({
            "kind":"ENTERED_NODE","evaluatorManifestSha256":engine.manifest_sha256(),"nodeId":"fixture",
            "history":{"startFen":root,"moves":line[..root_at],"completeness":"COMPLETE"},
            "rootFen":fen(&line[..root_at]),"movesFromRoot":line[root_at..],"fen":fen(line),
            "rulesVersion":LEGALITY_RULES_VERSION,"budget":engine.descriptor()["budget"],
        });
        let identity = json!({
            "schemaVersion":"2.0.0","jobId":"job","workUnitId":"unit","submissionId":"submission","coverageKey":"node",
            "inputSha256":"a".repeat(64),"workInputSha256":work_input_sha256(&descriptor.to_string()).unwrap(),
            "evaluatorManifestSha256":engine.manifest_sha256(),"leaseToken":1,
        });
        WorkAssignment::new(WorkKind::EnteredNode, descriptor, identity)
    }

    #[tokio::test]
    #[ignore = "Requires verified Stockfish and disposable PostgreSQL; see README.md"]
    async fn real_stockfish_postgres_cache_reuses_equal_history_without_reusing_root_perspective() {
        let path = PathBuf::from(std::env::var_os("CHESS2GM_ENGINE_PATH").unwrap());
        let engine = VerifiedEngine::open(&path).unwrap();
        let first = assignment(&engine, INITIAL, FIRST_LINE, 0);
        let same_history = assignment(&engine, INITIAL, FIRST_LINE, 1);
        let other_history = assignment(&engine, INITIAL, SECOND_LINE, 0);
        assert_eq!(first.descriptor["fen"], other_history.descriptor["fen"]);
        let mate = assignment(&engine, "7k/8/Q4K2/8/8/8/8/8 w - - 0 1", &[], 0);

        let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
            .await
            .unwrap();
        migrate(&pool).await.unwrap();
        let repository = Repository::new(pool.clone(), 2, 4, 64).unwrap();
        assert!(repository.register_engine_manifest(&engine).await.unwrap());
        let engine = Arc::new(UciPool::new(engine, NonZeroU32::MIN).unwrap());
        let evaluator = ObjectiveEvaluator::new(pool.clone(), engine.clone());
        let (_hold, stop) = watch::channel(false);
        let fresh = evaluator
            .evaluate_position(&first, stop.clone())
            .await
            .unwrap();
        assert_eq!(fresh.result.status, WorkerStatus::Complete);

        let proven_mate = evaluator
            .evaluate_position(&mate, stop.clone())
            .await
            .unwrap();
        assert_eq!(proven_mate.result.status, WorkerStatus::Complete);
        assert!(proven_mate.result.achieved.nodes < mate.objective_request().unwrap().budget.nodes);
        let cache: Vec<Value> = sqlx::query_scalar(
            "SELECT result FROM c2gm.objective_cache ORDER BY result#>>'{score,kind}'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(cache.len(), 2);
        assert_eq!(cache[0]["score"]["perspective"], "WHITE");
        assert_eq!(cache[1]["score"]["kind"], "MATE");
        assert!(cache.iter().all(|entry| entry.get("workUnitId").is_none()));

        engine.shutdown().await;
        let cached = evaluator
            .evaluate_position(&same_history, stop.clone())
            .await
            .unwrap();
        let Some(ObjectiveScoreV2::Cp {
            cp: first_cp,
            bound: first_bound,
            ..
        }) = fresh.result.score
        else {
            panic!("Expected centipawn evidence");
        };
        let Some(ObjectiveScoreV2::Cp {
            cp: cached_cp,
            perspective,
            bound,
        }) = cached.result.score
        else {
            panic!("Expected cached centipawn evidence");
        };
        assert_eq!(cached.result.status, WorkerStatus::Complete);
        assert_eq!(cached_cp, -first_cp);
        assert_eq!(bound, opposite_bound(first_bound));
        assert_eq!(perspective, ScorePerspective::RootSide);
        assert_eq!(
            cached.result.work_input_sha256,
            same_history.objective_request().unwrap().work_input_sha256
        );
        assert_eq!(
            evaluator
                .evaluate_position(&other_history, stop.clone())
                .await
                .err(),
            Some("ENGINE_POOL_CLOSED")
        );

        let mut wrong = other_history;
        wrong.descriptor["fen"] = json!(INITIAL);
        assert_eq!(
            evaluator
                .evaluate_position(&wrong, stop.clone())
                .await
                .err(),
            Some("INPUT_MISMATCH")
        );
        let mut identity = wrong.correlate(json!({}));
        identity["workInputSha256"] =
            json!(work_input_sha256(&wrong.descriptor.to_string()).unwrap());
        let wrong = WorkAssignment::new(wrong.kind, wrong.descriptor, identity);
        assert_eq!(
            evaluator.evaluate_position(&wrong, stop).await.err(),
            Some("INPUT_MISMATCH")
        );
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut digest = Sha256::new();
        digest.update(bytes);
        format!("{:x}", digest.finalize())
    }

    struct TempDirGuard(std::path::PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn uci_depth_evaluator_orients_scores_handles_terminals_and_errors() {
        use std::{
            fs,
            os::unix::fs::PermissionsExt,
            time::{SystemTime, UNIX_EPOCH},
        };

        let unique = format!(
            "c2gm_fake_uci_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = TempDirGuard(std::env::temp_dir().join(unique));
        fs::create_dir_all(&dir.0).unwrap();

        let script = concat!(
            "#!/bin/sh\n",
            "last_pos=\"\"\n",
            "while IFS= read -r line; do\n",
            "  case \"$line\" in\n",
            "    uci) echo \"id name FakeUCI\"; echo \"uciok\" ;;\n",
            "    isready) echo \"readyok\" ;;\n",
            "    setoption*|ucinewgame) ;;\n",
            "    position*) last_pos=\"$line\" ;;\n",
            "    go*)\n",
            "      case \"$line\" in\n",
            "        *\"movetime \"*) ;;\n",
            "        *) echo \"info depth 1 score cp 999 pv a2a3\"; echo \"bestmove a2a3\"; continue ;;\n",
            "      esac\n",
            "      case \"$last_pos\" in\n",
            "        *\" moves e2e4\"*)\n",
            "          echo \"info depth 10 score cp 120 pv e7e5\"\n",
            "          echo \"bestmove e7e5\" ;;\n",
            "        *\"8/8/8/8/8/8/4K3/4k2q b\"*)\n",
            "          echo \"info depth 10 score mate -2 pv h1g2\"\n",
            "          echo \"bestmove h1g2\" ;;\n",
            "        *\"8/8/8/8/8/3Q4/8/4k2K w\"*)\n",
            "          echo \"info depth 10 score mate 0 pv d3e3\"\n",
            "          echo \"bestmove d3e3\" ;;\n",
            "        *\" b \"*)\n",
            "          echo \"info depth 10 score mate 2 pv d8h4\"\n",
            "          echo \"bestmove d8h4\" ;;\n",
            "        *)\n",
            "          echo \"info depth 10 score cp 45 pv e2e4\"\n",
            "          echo \"bestmove e2e4\" ;;\n",
            "      esac ;;\n",
            "    quit) exit 0 ;;\n",
            "  esac\n",
            "done\n",
        );
        let nnue_bytes = b"fake-nnue-fixture";
        let binary_path = dir.0.join("fake-uci");
        let nnue_path = dir.0.join("fake.nnue");
        fs::write(&binary_path, script).unwrap();
        fs::write(&nnue_path, nnue_bytes).unwrap();
        let mut perms = fs::metadata(&binary_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&binary_path, perms).unwrap();

        let lock = serde_json::json!({
            "engine": "FakeUCI",
            "version": "1",
            "target": "test",
            "binary": { "sha256": sha256_hex(script.as_bytes()), "bytes": script.len() },
            "network": { "name": "fake.nnue", "sha256": sha256_hex(nnue_bytes), "bytes": nnue_bytes.len() },
            "uci": { "UCI_Chess960": false, "UCI_ShowWDL": false },
            "budget": { "timeMs": 500, "nodes": 10000, "threads": 1, "hashMiB": 16, "multiPv": 1 }
        })
        .to_string();

        let verified = VerifiedEngine::open_locked_for_test(&binary_path, &lock).unwrap();
        let pool = Arc::new(UciPool::new(verified, NonZeroU32::MIN).unwrap());
        let evaluator = UciDepthEvaluator::new(pool.clone()).with_timeout(Duration::from_secs(3));

        let white_root = <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
            &evaluator,
            INITIAL,
            &[],
            10,
        )
        .await
        .unwrap();
        assert_eq!(white_root.centipawns_white, Some(45));
        assert_eq!(white_root.mate_white, None);
        assert_eq!(white_root.best_uci.as_deref(), Some("e2e4"));

        let black_via_move = <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
            &evaluator,
            INITIAL,
            &["e2e4".into()],
            10,
        )
        .await
        .unwrap();
        assert_eq!(black_via_move.centipawns_white, Some(-120));
        assert_eq!(black_via_move.mate_white, None);
        assert_eq!(black_via_move.best_uci.as_deref(), Some("e7e5"));

        let black_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let playout_eval =
            <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(&evaluator, black_fen, 10)
                .await
                .unwrap();
        assert_eq!(playout_eval.centipawns_white, None);
        assert_eq!(playout_eval.mate_white, Some(-2));

        let black_losing_mate_fen = "8/8/8/8/8/8/4K3/4k2q b - - 0 1";
        let white_wins_from_black_turn =
            <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
                &evaluator,
                black_losing_mate_fen,
                10,
            )
            .await
            .unwrap();
        assert_eq!(white_wins_from_black_turn.mate_white, Some(2));

        let mate_zero_fen = "8/8/8/8/8/3Q4/8/4k2K w - - 0 1";
        assert!(matches!(
            <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
                &evaluator,
                mate_zero_fen,
                10,
            )
            .await,
            Err(StorageError::EvaluatorUnavailable)
        ));

        let fools_mate_white_mated =
            "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        let mated = <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
            &evaluator,
            fools_mate_white_mated,
            &[],
            10,
        )
        .await
        .unwrap();
        assert_eq!(mated.mate_white, Some(-1));
        assert_eq!(mated.best_uci, None);

        let scholars_mate_moves: Vec<String> =
            ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"]
                .into_iter()
                .map(str::to_owned)
                .collect();
        let black_mated = <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
            &evaluator,
            INITIAL,
            &scholars_mate_moves,
            10,
        )
        .await
        .unwrap();
        assert_eq!(black_mated.mate_white, Some(1));

        let stalemate_fen = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
        let stalemate = <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
            &evaluator,
            stalemate_fen,
            10,
        )
        .await
        .unwrap();
        assert_eq!(stalemate.centipawns_white, Some(0));
        assert_eq!(stalemate.mate_white, None);

        assert!(matches!(
            <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
                &evaluator,
                "invalid fen\nquit",
                10,
            )
            .await,
            Err(StorageError::Invalid("INVALID_FEN"))
        ));

        assert!(matches!(
            <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
                &evaluator,
                INITIAL,
                &["e2e5".into()],
                10,
            )
            .await,
            Err(StorageError::Invalid("INVALID_MOVE"))
        ));
        assert!(matches!(
            <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
                &evaluator,
                INITIAL,
                &["e2e4\nquit".into()],
                10,
            )
            .await,
            Err(StorageError::Invalid("INVALID_MOVE"))
        ));

        let (cancel_tx, cancel_rx) = watch::channel(true);
        let canceled_eval = UciDepthEvaluator::with_stop(pool.clone(), cancel_rx).background();
        assert!(matches!(
            <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
                &canceled_eval,
                INITIAL,
                &[],
                10,
            )
            .await,
            Err(StorageError::EvaluatorUnavailable)
        ));
        drop(cancel_tx);

        pool.shutdown().await;
    }

    #[tokio::test]
    #[ignore = "Requires approved Stockfish and NNUE; see README.md"]
    async fn real_stockfish_evaluate_depth_orients_scores_mates_and_movetime() {
        let path = PathBuf::from(std::env::var_os("CHESS2GM_ENGINE_PATH").unwrap());
        let verified = VerifiedEngine::open(&path).unwrap();
        let pool = Arc::new(UciPool::new(verified, NonZeroU32::MIN).unwrap());

        let eval = UciDepthEvaluator::new(pool.clone()).with_timeout(Duration::from_secs(3));
        let white_start =
            <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(&eval, INITIAL, &[], 8)
                .await
                .unwrap();
        assert!(white_start.centipawns_white.is_some());
        assert!(white_start.best_uci.is_some());

        let white_mates_in_one = "4k3/7Q/4K3/8/8/8/8/8 w - - 0 1";
        let wm = <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
            &eval,
            white_mates_in_one,
            6,
        )
        .await
        .unwrap();
        assert_eq!(wm.mate_white, Some(1));

        let black_mates_in_one = "8/8/8/8/8/4k3/7q/4K3 b - - 0 1";
        let bm = <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
            &eval,
            black_mates_in_one,
            6,
        )
        .await
        .unwrap();
        assert_eq!(bm.mate_white, Some(-1));

        // Capped `movetime` must stop depth 30 cleanly instead of timing out the child process.
        let capped = UciDepthEvaluator::new(pool.clone()).with_timeout(Duration::from_millis(250));
        let timed_out_gracefully = <UciDepthEvaluator as GamePositionEvaluator>::evaluate_position(
            &capped,
            INITIAL,
            &["e2e4".into()],
            30,
        )
        .await
        .unwrap();
        assert!(
            timed_out_gracefully.centipawns_white.is_some()
                || timed_out_gracefully.mate_white.is_some()
        );
        assert!(timed_out_gracefully.best_uci.is_some());

        let follow_up = <UciDepthEvaluator as PlayOutEvaluator>::evaluate_position(
            &eval,
            white_mates_in_one,
            6,
        )
        .await
        .unwrap();
        assert_eq!(follow_up.mate_white, Some(1));

        pool.shutdown().await;
    }
}
