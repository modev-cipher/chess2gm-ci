use chess2gm_api::{
    AppState, GuestConfig, LogRedactor, LogSink, ObserveHandle, StderrJsonSink,
    audit::supervisor::{WorkerTiming, supervise_with_observe},
    engine::{
        manifest::VerifiedEngine,
        objective::{ObjectiveEvaluator, UciDepthEvaluator},
        uci::UciPool,
    },
    grading::{
        assess::RubricAssessor,
        detectors::{DetectorRegistry, board_update, candidates},
    },
    import::{
        source::FixtureGameSource,
        worker::{ImportWorkerTiming, supervise_imports_with_observe},
    },
    playout::engine_opponent::EngineBandedOpponent,
    router_with_observe,
    settings::{self, SettingsSpec},
    storage::{Repository, migrate},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::postgres::PgPoolOptions;
use std::{
    env, fs,
    net::SocketAddr,
    num::{NonZeroU32, NonZeroUsize},
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const SAMPLE_PGN: &str = r#"[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.10.12"]
[White "e2e_club"]
[Black "opponent_club"]
[Result "1-0"]
[WhiteElo "1820"]
[BlackElo "1805"]
[TimeControl "600+5"]
[Link "https://www.chess.com/game/live/999000111"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Na5 10. Bc2 c5 11. d4 Qc7 1-0
"#;

struct TempDirGuard(PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(bytes);
    format!("{:x}", digest.finalize())
}

fn build_deterministic_uci_engine(
    detectors: &Arc<DetectorRegistry>,
) -> Result<(TempDirGuard, VerifiedEngine), Box<dyn std::error::Error>> {
    let unique = format!(
        "c2gm_live_e2e_uci_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let dir = TempDirGuard(env::temp_dir().join(unique));
    fs::create_dir_all(&dir.0)?;

    let script = concat!(
        "#!/bin/sh\n",
        "mode=\"start\"\n",
        "while IFS= read -r line; do\n",
        "  case \"$line\" in\n",
        "    uci) echo \"id name LiveE2EFakeUCI\"; echo \"uciok\" ;;\n",
        "    isready) echo \"readyok\" ;;\n",
        "    position\\ fen\\ *)\n",
        "      case \"$line\" in\n",
        "        *\" moves e7e5\"*) mode=\"after_e5\" ;;\n",
        "        *\" moves e2e4\"*|*\" b \"*) mode=\"after_e4\" ;;\n",
        "        *) mode=\"start\" ;;\n",
        "      esac\n",
        "      ;;\n",
        "    setoption*|ucinewgame|position*) ;;\n",
        "    go*)\n",
        "      case \"$mode\" in\n",
        "        after_e4)\n",
        "          echo \"info depth 10 nodes 10000 time 10 score cp -30 pv e7e5\"\n",
        "          echo \"bestmove e7e5\" ;;\n",
        "        after_e5)\n",
        "          echo \"info depth 10 nodes 10000 time 10 score cp 30 pv g1f3\"\n",
        "          echo \"bestmove g1f3\" ;;\n",
        "        *)\n",
        "          echo \"info depth 10 nodes 10000 time 10 score cp 30 pv d2d4\"\n",
        "          echo \"bestmove d2d4\" ;;\n",
        "      esac\n",
        "      ;;\n",
        "    quit) exit 0 ;;\n",
        "  esac\n",
        "done\n",
    );
    let nnue_bytes = b"live-e2e-fake-nnue";
    let binary_path = dir.0.join("fake-uci");
    let nnue_path = dir.0.join("fake.nnue");
    fs::write(&binary_path, script)?;
    fs::write(&nnue_path, nnue_bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&binary_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&binary_path, perms)?;
    }

    let lock = json!({
        "engine": "LiveE2EFakeUCI",
        "version": "1",
        "target": "live-e2e",
        "binary": { "sha256": sha256_hex(script.as_bytes()), "bytes": script.len() },
        "network": { "name": "fake.nnue", "sha256": sha256_hex(nnue_bytes), "bytes": nnue_bytes.len() },
        "uci": { "UCI_Chess960": false, "UCI_ShowWDL": false },
        "budget": { "timeMs": 500, "nodes": 10000, "threads": 1, "hashMiB": 16, "multiPv": 1 }
    })
    .to_string();

    let verified = VerifiedEngine::open_locked_for_test(&binary_path, &lock)
        .map_err(|err| format!("open_locked_for_test failed: {err:?}"))?
        .with_rubric_assessment(detectors)
        .map_err(|err| format!("with_rubric_assessment failed: {err:?}"))?;
    Ok((dir, verified))
}

async fn seed_e2e_training_data(pool: &sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))?;
    {
        let mut conn = pool.acquire().await?;
        settings::apply(&mut conn, &spec, "live e2e seed").await?;
    }

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, position_key, history, provenance, rights_status)
         VALUES('pos-1', $1, $2, $3, '{}'::jsonb, 'SYNTHETIC')
         ON CONFLICT (position_id) DO NOTHING",
    )
    .bind(START_FEN)
    .bind("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -")
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
    .execute(pool)
    .await?;

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, rights_tag, source)
         VALUES('e2e-item-1', 'TRAINING', 'SYNTHETIC', $1)
         ON CONFLICT (item_id) DO NOTHING",
    )
    .bind(json!({
        "sourceId": "live-e2e",
        "rightsTag": "SYNTHETIC",
        "locator": "live-e2e-seed"
    }))
    .execute(pool)
    .await?;

    let rubric = json!({
        "kind": "RUBRIC",
        "rubric": {
            "rubricId": "e2e-rubric-1",
            "version": "1",
            "positionId": "pos-1",
            "trainingSide": "w",
            "goal": "MIXED",
            "drawClaimPolicy": "OPTIMAL_CLAIM",
            "maxBasePoints": 2.0,
            "items": [{
                "itemId": "main",
                "points": 2.0,
                "required": true,
                "transpositionPolicy": "EXACT_HISTORY",
                "applicability": "ASSESSED",
                "requiredDefenses": [],
                "alternatives": [{
                    "moves": ["d2d4", "d7d5", "c2c4"],
                    "verificationDigest": "c".repeat(64),
                    "creditPoints": 2.0
                }]
            }],
            "source": {
                "sourceId": "live-e2e",
                "rights": "SYNTHETIC",
                "locator": "live-e2e-seed"
            },
            "bonusItems": [],
            "partialDecisionMoves": []
        }
    });
    let prompt = json!({
        "question": "Find the strongest central continuation.",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id, position_id, rubric, status, verification_sha256,
            item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
            interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES(
            'e2e-ev-1', 'pos-1', $1, 'VALIDATED', $2,
            'e2e-item-1', 1, 'CALCULATION', 'alternatives', 'DEEP_ANALYSIS', 'RUBRIC', 'STAGED',
            'SINGLE', 'TREE', 3, 'SAME_THEME', false, 'MIXED', $3
         ) ON CONFLICT (exercise_version_id) DO NOTHING",
    )
    .bind(rubric)
    .bind("b".repeat(64))
    .bind(prompt)
    .execute(pool)
    .await?;

    let mate_fen = "6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1";
    sqlx::query(
        "WITH position AS (
           INSERT INTO c2gm.positions(position_id, root_fen, position_key, history, provenance, rights_status)
           VALUES('pos-2', $1, '6k1/5ppp/8/8/8/8/8/3R2K1 w - -',
                  jsonb_build_object('startFen', $1, 'moves', '[]'::jsonb, 'completeness', 'PARTIAL'),
                  '{}'::jsonb, 'SYNTHETIC')
         )
         INSERT INTO c2gm.items(item_id, pool, rights_tag, source)
         VALUES('e2e-item-2', 'TRAINING', 'SYNTHETIC',
                '{\"sourceId\":\"live-e2e\",\"rightsTag\":\"SYNTHETIC\",\"locator\":\"live-e2e-seed\"}')",
    )
    .bind(mate_fen)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id, position_id, rubric, status, verification_sha256,
            item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
            interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES(
            'e2e-ev-2', 'pos-2', $1, 'VALIDATED', $2,
            'e2e-item-2', 1, 'TACTICS', 'back-rank-mate', 'FLUENCY', 'PREPARED_SOLUTION', 'IMMEDIATE',
            'SINGLE', 'ONE_PLY', 3, 'SAME_THEME', false, 'NEXT_MOVE', $3
         )",
    )
    .bind(json!({
        "kind": "PREPARED_SOLUTION",
        "move": "d1d8",
        "keyReply": null,
        "verification": {
            "verificationId": "e2e-mate", "manifestSha256": "b".repeat(64),
            "depth": 20, "marginCp": 100, "readings": []
        },
        "explanation": "Rd8 is checkmate."
    }))
    .bind("b".repeat(64))
    .bind(json!({"question": null, "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(pool)
    .await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database_url = env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must be set to a disposable PostgreSQL database")?;
    let address: SocketAddr = env::var("CHESS2GM_BIND")
        .unwrap_or_else(|_| "127.0.0.1:3001".to_owned())
        .parse()?;
    let allowed_origins =
        env::var("CHESS2GM_ALLOWED_ORIGINS").unwrap_or_else(|_| "http://127.0.0.1:5173".to_owned());

    let http_pool = PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await?;
    let worker_pool = PgPoolOptions::new()
        .max_connections(12)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await?;

    migrate(&http_pool).await?;

    let use_real_engine = match env::var("CHESS2GM_E2E_USE_REAL_ENGINE").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(env::VarError::NotPresent) => false,
        Ok(_) => return Err("CHESS2GM_E2E_USE_REAL_ENGINE must be 0 or 1".into()),
        Err(env::VarError::NotUnicode(_)) => {
            return Err("Invalid CHESS2GM_E2E_USE_REAL_ENGINE encoding".into());
        }
    };

    let mut rules = board_update::rules();
    rules.extend(candidates::rules());
    let parallelism = NonZeroUsize::new(2).ok_or("invalid parallelism")?;
    let detectors = Arc::new(
        DetectorRegistry::new(rules, parallelism, Duration::from_secs(1))
            .map_err(|_| "invalid detector registry")?,
    );
    let (_engine_dir, verified_engine) = if use_real_engine {
        let engine_path = env::var_os("CHESS2GM_ENGINE_PATH")
            .filter(|value| !value.is_empty())
            .ok_or("CHESS2GM_ENGINE_PATH must be set when CHESS2GM_E2E_USE_REAL_ENGINE=1")?;
        let engine = VerifiedEngine::open(&PathBuf::from(engine_path))
            .map_err(|err| format!("VerifiedEngine::open failed: {err:?}"))?
            .with_rubric_assessment(&detectors)
            .map_err(|err| format!("with_rubric_assessment failed: {err:?}"))?;
        (None, engine)
    } else {
        let (dir, engine) = build_deterministic_uci_engine(&detectors)?;
        (Some(dir), engine)
    };
    let manifest_sha = verified_engine.manifest_sha256().to_owned();
    let base_repo = Repository::new(http_pool.clone(), 4, 32, 256)?
        .with_recovery_limit(3)
        .with_default_manifest(&manifest_sha)?;
    let registered = base_repo.register_engine_manifest(&verified_engine).await?;
    if !registered {
        return Err("evaluator manifest descriptor conflict in c2gm.evaluator_manifests".into());
    }

    let uci_pool = Arc::new(if use_real_engine {
        UciPool::configured(verified_engine)
            .map_err(|err| format!("failed to build real UCI pool: {}", err.code()))?
    } else {
        UciPool::new(verified_engine, NonZeroU32::new(2).unwrap())
            .map_err(|err| format!("failed to build UCI pool: {}", err.code()))?
    });
    let assessor = RubricAssessor::new(detectors, parallelism, &manifest_sha)
        .ok_or("failed to build RubricAssessor")?;

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let challenge_evaluator =
        Arc::new(ObjectiveEvaluator::new(http_pool.clone(), uci_pool.clone()));
    let mut repo = base_repo.with_challenge_evaluator(challenge_evaluator);
    if use_real_engine {
        let playout_eval = Arc::new(
            UciDepthEvaluator::with_stop(uci_pool.clone(), shutdown_rx.clone())
                .with_timeout(Duration::from_millis(2000)),
        );
        let soundness_eval = Arc::new(
            UciDepthEvaluator::with_stop(uci_pool.clone(), shutdown_rx.clone())
                .with_timeout(Duration::from_millis(3000)),
        );
        repo = repo
            .with_playout_opponent(Arc::new(EngineBandedOpponent::new(playout_eval)))
            .with_soundness_evaluator(soundness_eval, Some(manifest_sha.clone()));
    }

    seed_e2e_training_data(&http_pool).await?;

    let log_sink: Arc<dyn LogSink> = Arc::new(StderrJsonSink);
    let observe = Arc::new(ObserveHandle::new(log_sink, LogRedactor::ephemeral()));
    let guest = GuestConfig::new(7, &allowed_origins, true)?;

    let audit_pool = worker_pool.clone();
    let audit_uci = uci_pool.clone();
    let audit_observe = observe.clone();
    let audit_stop = shutdown_rx.clone();
    let audit_task = tokio::spawn(async move {
        let timing =
            WorkerTiming::new(15, Duration::from_millis(100)).expect("valid worker timing");
        let evaluator = ObjectiveEvaluator::new(audit_pool.clone(), audit_uci);
        supervise_with_observe(
            audit_pool,
            1,
            timing,
            evaluator,
            assessor,
            audit_stop,
            Some(audit_observe),
        )
        .await;
    });

    let import_pool = worker_pool.clone();
    let import_observe = observe.clone();
    let import_stop = shutdown_rx.clone();
    let import_task = tokio::spawn(async move {
        let timing =
            ImportWorkerTiming::new(30, Duration::from_millis(150)).expect("valid import timing");
        let source = FixtureGameSource::new(vec![vec![SAMPLE_PGN.to_owned()]]);
        let _ = supervise_imports_with_observe(
            import_pool,
            source,
            timing,
            import_stop,
            Some(import_observe),
        )
        .await;
    });

    let listener = tokio::net::TcpListener::bind(address).await?;
    eprintln!("live-e2e-server listening on http://{address} (real_engine={use_real_engine})");
    let signal = shutdown_tx.clone();
    let served = axum::serve(
        listener,
        router_with_observe(
            AppState {
                database: Some(http_pool.clone()),
                repository: Some(repo),
                guest,
                audit_engine_verified: true,
                ..AppState::default()
            },
            observe,
        )
        .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        #[cfg(unix)]
        {
            let mut terminate =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("register SIGTERM");
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        signal.send_replace(true);
    })
    .await;

    shutdown_tx.send_replace(true);
    let _ = audit_task.await;
    let _ = import_task.await;
    uci_pool.shutdown().await;
    http_pool.close().await;
    worker_pool.close().await;
    Ok(served?)
}
