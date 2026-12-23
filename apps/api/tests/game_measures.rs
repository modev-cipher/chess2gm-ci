//! Tests for `T-033-01..05`: game analysis budgets, audit priority, phase/clock/conversion measures,
//! time-control baselines, configuration version recomputation, Freemium quota & HTTP scope.
use std::{
    str::FromStr,
    sync::{Arc, Mutex},
};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    games::{
        TimeControlClass,
        analysis::{
            AnalysisStepOutcome, GamePositionEvaluator, PositionEvalResult, enqueue_game_analysis,
            process_one_game_analysis_step, process_one_game_analysis_step_with_cache,
        },
        baseline::{comparable, compute_or_fetch_baselines, enqueue_baseline_recomputation},
        cache::OpeningEvalCache,
        classify_time_control,
        measures::{PlyPositionEval, compute_game_measures},
    },
    router,
    settings::{GameAnalysisConfig, SettingsSpec},
    storage::{Repository, StorageError, migrate},
};
use chess2gm_contracts::game::GameResult;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const MANIFEST_2: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db_name}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;

    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

struct MockEvaluator {
    evals: Vec<i32>,
}

impl GamePositionEvaluator for MockEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        moves: &'a [String],
        _depth: u32,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>,
    > {
        let idx = moves.len().min(self.evals.len().saturating_sub(1));
        let cp = self.evals.get(idx).copied().unwrap_or(0);
        Box::pin(async move {
            Ok(PositionEvalResult {
                centipawns_white: Some(cp),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

#[test]
fn settings_rejects_baseline_recent_games_above_import_max_games() {
    let base: Value =
        serde_json::from_str(include_str!("../../../content/settings/current.json")).unwrap();
    let mut bad = base.clone();
    bad["importMaxGames"] = json!(10);
    bad["baselineRule"] = json!({
        "ruleVersion": "v1",
        "recentGames": 25,
        "windowDays": 90,
        "minGames": 5
    });
    assert!(SettingsSpec::parse_json_str(&bad.to_string()).is_err());

    let mut good = base;
    good["importMaxGames"] = json!(50);
    good["baselineRule"] = json!({
        "ruleVersion": "v1",
        "recentGames": 20,
        "windowDays": 90,
        "minGames": 5
    });
    assert!(SettingsSpec::parse_json_str(&good.to_string()).is_ok());

    assert_eq!(
        classify_time_control(Some("60+0")),
        TimeControlClass::Bullet
    );
    assert_eq!(
        classify_time_control(Some("180+2")),
        TimeControlClass::Blitz
    );
    assert_eq!(
        classify_time_control(Some("600+0")),
        TimeControlClass::Rapid
    );
    assert_eq!(
        classify_time_control(Some("1800+30")),
        TimeControlClass::Classical
    );
}

#[test]
fn game_measures_ten_golden_cases_cover_phases_clocks_mates_and_lost_at_10() {
    let cfg = GameAnalysisConfig::default();
    let cv = cfg.config_version(MANIFEST_1);
    let moves = vec![
        "e2e4".into(),
        "e7e5".into(),
        "g1f3".into(),
        "b8c6".into(),
        "f1b5".into(),
        "a7a6".into(),
    ];

    // 1. No clocks -> time_use == None
    let evals_no_win: Vec<PlyPositionEval> = (0..=moves.len())
        .map(|ply| PlyPositionEval {
            ply: ply as u32,
            centipawns_white: Some(25),
            mate_white: None,
            best_uci: None,
        })
        .collect();
    let m1 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        true,
        GameResult::Draw,
        &evals_no_win,
        &cfg,
        &cv,
    )
    .unwrap();
    assert!(m1.time_use.is_none());
    assert!(m1.conversion.is_none());
    assert_eq!(m1.judged_situations["validated"], json!(false));
    assert_eq!(m1.move_quality_by_phase.opening.moves, 3);
    assert_eq!(m1.move_quality_by_phase.opening.exact, 3);

    // 2. With clocks and low-clock error -> populated time_use
    let evals_loss = vec![
        PlyPositionEval {
            ply: 0,
            centipawns_white: Some(20),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 1,
            centipawns_white: Some(20),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 2,
            centipawns_white: Some(20),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 3,
            centipawns_white: Some(20),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 4,
            centipawns_white: Some(20),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 5,
            centipawns_white: Some(-200),
            mate_white: None,
            best_uci: None,
        }, // blunder (-220cp)
        PlyPositionEval {
            ply: 6,
            centipawns_white: Some(-200),
            mate_white: None,
            best_uci: None,
        },
    ];
    let clocks = vec![
        Some(100.0),
        Some(100.0),
        Some(80.0),
        Some(80.0),
        Some(12.0),
        Some(12.0),
    ];
    let m2 = compute_game_measures(
        START_FEN,
        &moves,
        Some(&clocks),
        true,
        GameResult::Black,
        &evals_loss,
        &cfg,
        &cv,
    )
    .unwrap();
    let tu = m2.time_use.unwrap();
    assert_eq!(tu.low_clock_errors, 1);
    assert_eq!(tu.loss_moves_timed, 1);
    assert_eq!(m2.move_quality_by_phase.opening.blunder, 1);

    // 3. Reached winning (+250) and held win -> conversion.held_win == true
    let mut evals_win = evals_no_win.clone();
    evals_win[4].centipawns_white = Some(260);
    let m3 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        true,
        GameResult::White,
        &evals_win,
        &cfg,
        &cv,
    )
    .unwrap();
    let c3 = m3.conversion.unwrap();
    assert!(c3.held_win);
    assert_eq!(c3.first_winning_ply, 4);

    // 4. Reached winning and dropped -> held_win == false
    let m4 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        true,
        GameResult::Draw,
        &evals_win,
        &cfg,
        &cv,
    )
    .unwrap();
    assert!(!m4.conversion.unwrap().held_win);

    // 5. Already lost at move 10 (or game end <= 10 moves) -> conversion == None even if earlier winning!
    let mut evals_lost10 = evals_win.clone();
    evals_lost10[6].centipawns_white = Some(-350);
    let m5 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        true,
        GameResult::Black,
        &evals_lost10,
        &cfg,
        &cv,
    )
    .unwrap();
    assert!(m5.conversion.is_none());

    // 6. Black perspective checks inversion accurately
    let mut evals_black_win = evals_no_win.clone();
    evals_black_win[5].centipawns_white = Some(-280);
    let m6 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        false,
        GameResult::Black,
        &evals_black_win,
        &cfg,
        &cv,
    )
    .unwrap();
    assert!(m6.conversion.unwrap().held_win);

    // 7. Mate band transitions stay banded without giant centipawn arithmetic
    let mut evals_mate = evals_no_win.clone();
    evals_mate[4].centipawns_white = Some(50);
    evals_mate[5].centipawns_white = None;
    evals_mate[5].mate_white = Some(-2); // White blundered into being mated!
    let m7 = compute_game_measures(
        START_FEN,
        &moves,
        None,
        true,
        GameResult::Black,
        &evals_mate,
        &cfg,
        &cv,
    )
    .unwrap();
    assert_eq!(m7.move_quality_by_phase.opening.mate_band_events, 1);
    assert_eq!(m7.move_quality_by_phase.opening.blunder, 1);

    // 8. Endgame material detection from K+P endgame FEN
    let end_fen = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
    let end_moves = vec!["e2e4".into(), "e8d7".into()];
    let end_evals = vec![
        PlyPositionEval {
            ply: 0,
            centipawns_white: Some(80),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 1,
            centipawns_white: Some(80),
            mate_white: None,
            best_uci: None,
        },
        PlyPositionEval {
            ply: 2,
            centipawns_white: Some(80),
            mate_white: None,
            best_uci: None,
        },
    ];
    let m8 = compute_game_measures(
        end_fen,
        &end_moves,
        None,
        true,
        GameResult::White,
        &end_evals,
        &cfg,
        &cv,
    )
    .unwrap();
    assert_eq!(m8.move_quality_by_phase.endgame.moves, 1);

    // 9 & 10. Incomplete evals or clock length mismatch return explicit validation error
    assert_eq!(
        compute_game_measures(
            end_fen,
            &end_moves,
            None,
            true,
            GameResult::White,
            &end_evals[..2],
            &cfg,
            &cv
        )
        .unwrap_err(),
        "INCOMPLETE_GAME_EVALS"
    );
    assert_eq!(
        compute_game_measures(
            end_fen,
            &end_moves,
            Some(&[Some(10.0)]),
            true,
            GameResult::White,
            &end_evals,
            &cfg,
            &cv
        )
        .unwrap_err(),
        "INVALID_CLOCKS_LENGTH"
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn game_analysis_budgets_audit_priority_baselines_versioning_and_http_guards() {
    let (pool, db_name) = isolated_db("game_measures_t033").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();

    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":1}'::jsonb),($2,'{\"v\":2}'::jsonb)")
        .bind(MANIFEST_1)
        .bind(MANIFEST_2)
        .execute(&pool)
        .await
        .unwrap();

    // Configure baselineRule & tight daily ply budget (`4` per player) via new settings version.
    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.game_analysis = Some(json!({
        "depth": 8,
        "pliesPerPlayerPerDay": 4,
        "pliesGlobalPerDay": 100,
        "exactMaxLossCp": 15,
        "inaccuracyMaxLossCp": 50,
        "mistakeMaxLossCp": 150,
        "winningThresholdCp": 200,
        "lowClockSeconds": 30.0
    }));
    spec.baseline_rule = Some(json!({
        "ruleVersion": "baseline-test-v1",
        "recentGames": 5,
        "windowDays": 90,
        "minGames": 2
    }));
    {
        let mut conn = pool.acquire().await.unwrap();
        chess2gm_api::settings::apply(&mut conn, &spec, "t033 budget 4")
            .await
            .unwrap();
    }

    let p1 = repo.create_guest(7).await.unwrap();
    let other = repo.create_guest(7).await.unwrap();

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // Seed an import_jobs row + 2 Blitz games + 1 Rapid game + 3 extra games to test Freemium 5/month quota!
    sqlx::query(
        "INSERT INTO c2gm.import_jobs(import_id, principal_id, platform, username, idempotency_key, state, counts, max_games)
         VALUES('imp-1', $1, 'LICHESS', 'alice_chess', 'k-imp-1', 'COMPLETE', '{\"stored\":6}'::jsonb, 50)",
    )
    .bind(&p1.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let moves_4 = json!(["e2e4", "e7e5", "g1f3", "b8c6"]); // 5 plies (0..=4)
    let mut game_ids = Vec::new();
    for i in 0..6 {
        let gid = format!("sg-t033-{i}");
        let tc = if i < 2 {
            "180+0"
        } else if i == 2 {
            "1800+0"
        } else {
            "600+0"
        };
        let rating = 1500 + i * 10;
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, player_rating, opponent_rating, time_control, game_result,
               variant, played_at, content_sha256
             ) VALUES (
               $1, $2, 'LICHESS', $3, $4, $5,
               'w', $6, 1500, $7, '1-0', 'STANDARD',
               clock_timestamp() - make_interval(hours => $8), $9
             )",
        )
        .bind(&gid)
        .bind(&p1.principal_id)
        .bind(format!("up-{i}"))
        .bind(START_FEN)
        .bind(&moves_4)
        .bind(rating)
        .bind(tc)
        .bind(6 - i)
        .bind(format!("{:0>64}", i))
        .execute(&pool)
        .await
        .unwrap();
        game_ids.push(gid);
    }

    // Freemium 5/month quota refuses 6th distinct game with 402 PAYMENT_REQUIRED!
    let resp_over_free = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/games/analyze")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "sourceGameIds": game_ids }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_over_free.status(), StatusCode::PAYMENT_REQUIRED);

    // Enqueue 2 blitz + 1 rapid game (3 <= 5) succeeds -> 202 Accepted!
    let blitz_and_rapid = vec![
        game_ids[0].clone(),
        game_ids[1].clone(),
        game_ids[2].clone(),
    ];
    let resp_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/games/analyze")
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "sourceGameIds": blitz_and_rapid }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_ok.status(), StatusCode::ACCEPTED);

    // Audit priority: insert a QUEUED interactive audit job -> worker yields!
    let pos_id = "pos-audit-prio";
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC')")
        .bind(pos_id)
        .bind(START_FEN)
        .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
        .execute(&pool)
        .await
        .unwrap();
    let run_id = "run-prio-1";
    sqlx::query("INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery, state) VALUES($1, $2, $3, 'STANDARD', 'NEXT_MOVE', 'FIRST_EXPOSURE', 'PRACTICE', 'STAGED', true, 'AUDITING')")
        .bind(run_id)
        .bind(&p1.principal_id)
        .bind(pos_id)
        .execute(&pool)
        .await
        .unwrap();
    let prio_snap = json!({
        "schemaVersion": "2.1.0",
        "runId": run_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED"
    })
    .to_string();
    let mut prio_tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.submissions(submission_id, run_id, principal_id, mode, attempt_index, initial_submission_id, idempotency_key, manifest_sha256, snapshot, canonical_bytes, snapshot_sha256)
         VALUES('sub-prio-1', $1, $2, 'STANDARD', 1, 'sub-prio-1', 'k-p-1', $3, $4::jsonb, convert_to($4, 'UTF8'), encode(sha256(convert_to(E'chess2gm.snapshot.v2\\n', 'UTF8') || convert_to($4, 'UTF8')), 'hex'))",
    )
    .bind(run_id)
    .bind(&p1.principal_id)
    .bind(MANIFEST_1)
    .bind(&prio_snap)
    .execute(&mut *prio_tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, state)
         SELECT 'aj-prio-1', submission_id, manifest_sha256, snapshot_sha256, 'QUEUED'
         FROM c2gm.submissions WHERE submission_id = 'sub-prio-1'",
    )
    .execute(&mut *prio_tx)
    .await
    .unwrap();
    prio_tx.commit().await.unwrap();

    let eval_mock = MockEvaluator {
        evals: vec![20, 20, 30, 10, 250],
    };
    assert_eq!(
        process_one_game_analysis_step(&pool, &eval_mock, "gw-1", 30)
            .await
            .unwrap(),
        AnalysisStepOutcome::YieldedToAudits
    );

    // Clear QUEUED audit job -> first 4 plies evaluated, then hits daily player limit (4), enters WAITING_FOR_BUDGET without emitting incomplete measures!
    sqlx::query("UPDATE c2gm.audit_jobs SET state = 'COMPLETE' WHERE job_id = 'aj-prio-1'")
        .execute(&pool)
        .await
        .unwrap();

    let step1 = process_one_game_analysis_step(&pool, &eval_mock, "gw-1", 30)
        .await
        .unwrap();
    assert_eq!(
        step1,
        AnalysisStepOutcome::Progressed {
            job_id: step1_job_id(&step1),
            completed: false,
            plies_evaluated: 4
        }
    );
    let state_after_budget: String =
        sqlx::query_scalar("SELECT state FROM c2gm.game_analysis_jobs WHERE source_game_id = $1")
            .bind(&game_ids[0])
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state_after_budget, "WAITING_FOR_BUDGET");
    let measure_count_partial: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.game_measures WHERE source_game_id = $1")
            .bind(&game_ids[0])
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(measure_count_partial, 0);

    // Cross-principal HTTP check -> 404!
    let cross = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/games/{}/measures", game_ids[0]))
                .header(header::AUTHORIZATION, format!("Bearer {}", other.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross.status(), StatusCode::NOT_FOUND);

    // Owner HTTP measures check while WAITING_FOR_BUDGET -> honest waiting state, null measures!
    let wait_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/games/{}/measures", game_ids[0]))
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wait_resp.status(), StatusCode::OK);
    let wait_body: Value =
        serde_json::from_slice(&wait_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(wait_body["analysisState"], "WAITING_FOR_BUDGET");
    assert_eq!(wait_body["measures"], Value::Null);

    // Raise daily player budget -> resumes cleanly and completes all 3 queued games!
    spec.game_analysis = Some(json!({
        "depth": 8,
        "pliesPerPlayerPerDay": 200,
        "pliesGlobalPerDay": 1000,
        "exactMaxLossCp": 15,
        "inaccuracyMaxLossCp": 50,
        "mistakeMaxLossCp": 150,
        "winningThresholdCp": 200,
        "lowClockSeconds": 30.0
    }));
    {
        let mut conn = pool.acquire().await.unwrap();
        chess2gm_api::settings::apply(&mut conn, &spec, "t033 budget 200")
            .await
            .unwrap();
    }

    for _ in 0..3 {
        let step = process_one_game_analysis_step(&pool, &eval_mock, "gw-1", 30)
            .await
            .unwrap();
        assert!(matches!(
            step,
            AnalysisStepOutcome::Progressed {
                completed: true,
                ..
            }
        ));
    }

    // Check baselines: BLITZ has 2 analyzed -> READY; RAPID has 3 unanalyzed -> AnalysisPending; CLASSICAL has 1 -> NotEnoughData!
    let ga_cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref()).unwrap();
    let cfg_v1 = ga_cfg.config_version(MANIFEST_1);
    let baselines = compute_or_fetch_baselines(&pool, &p1.principal_id, &cfg_v1)
        .await
        .unwrap();
    let blitz = baselines
        .iter()
        .find(|b| b.time_control_class == TimeControlClass::Blitz)
        .unwrap();
    let rapid = baselines
        .iter()
        .find(|b| b.time_control_class == TimeControlClass::Rapid)
        .unwrap();
    let classical = baselines
        .iter()
        .find(|b| b.time_control_class == TimeControlClass::Classical)
        .unwrap();
    assert_eq!(format!("{:?}", blitz.status), "Ready");
    assert_eq!(blitz.game_count, 2);
    assert_eq!(blitz.handle, "alice_chess");
    assert_eq!(format!("{:?}", rapid.status), "AnalysisPending");
    assert_eq!(rapid.game_count, 3);
    assert_eq!(format!("{:?}", classical.status), "NotEnoughData");
    assert_eq!(classical.game_count, 1);

    // Config version change (`MANIFEST_2`): comparable is false across versions, recomputation keeps v1 baseline + adds v2 baseline!
    let cfg_v2 = ga_cfg.config_version(MANIFEST_2);
    assert!(comparable(blitz, &cfg_v1));
    assert!(!comparable(blitz, &cfg_v2));

    let (_new_cv, queued_recompute) =
        enqueue_baseline_recomputation(&pool, &p1.principal_id, MANIFEST_2)
            .await
            .unwrap();
    assert_eq!(queued_recompute, 2);
    for _ in 0..2 {
        let step = process_one_game_analysis_step(&pool, &eval_mock, "gw-1", 30)
            .await
            .unwrap();
        assert!(matches!(
            step,
            AnalysisStepOutcome::Progressed {
                completed: true,
                ..
            }
        ));
    }
    let baselines_v2 = compute_or_fetch_baselines(&pool, &p1.principal_id, &cfg_v2)
        .await
        .unwrap();
    let blitz_v2 = baselines_v2
        .iter()
        .find(|b| b.time_control_class == TimeControlClass::Blitz)
        .unwrap();
    assert_eq!(format!("{:?}", blitz_v2.status), "Ready");
    assert_eq!(blitz_v2.period_start, blitz.period_start);
    assert_eq!(blitz_v2.period_end, blitz.period_end);

    let total_baseline_rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.game_baselines WHERE principal_id = $1")
            .bind(&p1.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(total_baseline_rows, 2);

    // Game feeding an unresolved personal exercise must NOT return measures on HTTP route (`T-033-05` Do not)
    let priv_pos = "priv-pos-1";
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id) VALUES($1, $2, $3, '{}'::jsonb, 'USABLE', $4)")
        .bind(priv_pos)
        .bind(START_FEN)
        .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
        .bind(&p1.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.position_sources(position_id, principal_id, source_game_id, ply, source_sha256) VALUES($1, $2, $3, 2, $4)")
        .bind(priv_pos)
        .bind(&p1.principal_id)
        .bind(&game_ids[0])
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery, state) VALUES('run-unres-src', $1, $2, 'STANDARD', 'NEXT_MOVE', 'FIRST_EXPOSURE', 'PRACTICE', 'STAGED', true, 'ANALYZING')")
        .bind(&p1.principal_id)
        .bind(priv_pos)
        .execute(&pool)
        .await
        .unwrap();

    let withheld_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/games/{}/measures", game_ids[0]))
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(withheld_resp.status(), StatusCode::OK);
    let withheld_body: Value = serde_json::from_slice(
        &withheld_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes(),
    )
    .unwrap();
    assert_eq!(withheld_body["withheldDueToUnresolvedExercise"], true);
    assert_eq!(withheld_body["measures"], Value::Null);

    // Cross-principal isolation: DB trigger blocks p2 from running p1's private position,
    // and p2's unresolved exercises on p2's own positions do not withhold p1's game_ids[1] measures.
    let p2 = repo.create_guest(7).await.unwrap();
    let cross_run = sqlx::query(
        "INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery, state)
         VALUES('run-cross-fail', $1, $2, 'STANDARD', 'NEXT_MOVE', 'FIRST_EXPOSURE', 'PRACTICE', 'STAGED', true, 'ANALYZING')",
    )
    .bind(&p2.principal_id)
    .bind(priv_pos)
    .execute(&pool)
    .await;
    assert!(cross_run.is_err());

    let p2_pos = "p2-priv-pos-1";
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id) VALUES($1, $2, $3, '{}'::jsonb, 'USABLE', $4)")
        .bind(p2_pos)
        .bind(START_FEN)
        .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
        .bind(&p2.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery, state) VALUES('run-p2-unres', $1, $2, 'STANDARD', 'NEXT_MOVE', 'FIRST_EXPOSURE', 'PRACTICE', 'STAGED', true, 'ANALYZING')")
        .bind(&p2.principal_id)
        .bind(p2_pos)
        .execute(&pool)
        .await
        .unwrap();

    let open_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/games/{}/measures", game_ids[1]))
                .header(header::AUTHORIZATION, format!("Bearer {}", p1.secret))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(open_resp.status(), StatusCode::OK);
    let open_body: Value =
        serde_json::from_slice(&open_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(open_body["withheldDueToUnresolvedExercise"], false);
    assert!(open_body["measures"].is_object());

    drop_db(pool, &db_name).await;
}

fn step1_job_id(step: &AnalysisStepOutcome) -> String {
    match step {
        AnalysisStepOutcome::Progressed { job_id, .. } => job_id.clone(),
        _ => panic!("expected Progressed"),
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn over_budget_player_does_not_starve_other_players_game_analysis() {
    use chess2gm_api::games::analysis::enqueue_game_analysis;

    let (pool, db_name) = isolated_db("game_analysis_no_hol_starvation").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{\"v\":1}'::jsonb)",
    )
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();

    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.game_analysis = Some(json!({
        "depth": 8,
        "pliesPerPlayerPerDay": 2,
        "pliesGlobalPerDay": 100,
        "exactMaxLossCp": 15,
        "inaccuracyMaxLossCp": 50,
        "mistakeMaxLossCp": 150,
        "winningThresholdCp": 200,
        "lowClockSeconds": 30.0
    }));
    {
        let mut conn = pool.acquire().await.unwrap();
        chess2gm_api::settings::apply(&mut conn, &spec, "hol starvation test")
            .await
            .unwrap();
    }

    let p1 = repo.create_guest(7).await.unwrap();
    let p2 = repo.create_guest(7).await.unwrap();

    let p1_game = "sg-hol-p1".to_owned();
    let p2_game = "sg-hol-p2".to_owned();
    for (gid, pid, up, moves, hash_char) in [
        (
            &p1_game,
            &p1.principal_id,
            "p1-hol-1",
            json!(["e2e4", "e7e5", "g1f3", "b8c6"]),
            "a",
        ),
        (
            &p2_game,
            &p2.principal_id,
            "p2-hol-1",
            json!(["d2d4", "d7d5"]),
            "b",
        ),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, player_rating, opponent_rating, time_control, game_result,
               variant, played_at, content_sha256
             ) VALUES (
               $1, $2, 'CHESS_COM', $3, $4, $5,
               'w', 1600, 1600, '600+0', '1-0', 'STANDARD',
               clock_timestamp(), $6
             )",
        )
        .bind(gid)
        .bind(pid)
        .bind(up)
        .bind(START_FEN)
        .bind(&moves)
        .bind(hash_char.repeat(64))
        .execute(&pool)
        .await
        .unwrap();
    }

    // Enqueue p1 first (older job), then p2 second.
    let p1_jobs = enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        std::slice::from_ref(&p1_game),
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let p2_jobs = enqueue_game_analysis(
        &pool,
        &p2.principal_id,
        std::slice::from_ref(&p2_game),
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();

    let eval_mock = MockEvaluator {
        evals: vec![20, 20, 30, 10, 250],
    };

    // Step 1 exhausts p1's 2-ply daily budget (parks p1 partially done).
    let step1 = process_one_game_analysis_step(&pool, &eval_mock, "gw-hol", 30)
        .await
        .unwrap();
    assert_eq!(step1_job_id(&step1), p1_jobs[0].job_id);

    // Simulate p1's job holding an expired RUNNING lease while over budget; parking it
    // must fence the stale lease by incrementing lease_token.
    let token_before: i64 = sqlx::query_scalar(
        "UPDATE c2gm.game_analysis_jobs
         SET state = 'RUNNING',
             lease_owner = 'stale-worker',
             lease_until = clock_timestamp() - interval '5 minutes'
         WHERE job_id = $1
         RETURNING lease_token",
    )
    .bind(&p1_jobs[0].job_id)
    .fetch_one(&pool)
    .await
    .unwrap();

    // Step 2 MUST park expired over-budget p1 (bumping lease_token) and advance p2's newer job.
    let step2 = process_one_game_analysis_step(&pool, &eval_mock, "gw-hol", 30)
        .await
        .unwrap();
    assert!(
        matches!(
            &step2,
            AnalysisStepOutcome::Progressed { job_id, .. } if job_id == &p2_jobs[0].job_id
        ),
        "expected p2 job to progress instead of starving behind p1; got {step2:?}"
    );

    let (p1_state, token_after): (String, i64) =
        sqlx::query_as("SELECT state, lease_token FROM c2gm.game_analysis_jobs WHERE job_id = $1")
            .bind(&p1_jobs[0].job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(p1_state, "WAITING_FOR_BUDGET");
    assert!(
        token_after > token_before,
        "revoking expired RUNNING lease on over-budget park must bump lease_token ({token_before} -> {token_after})"
    );

    drop_db(pool, &db_name).await;
}

struct CountingEvaluator {
    calls: Arc<Mutex<Vec<usize>>>,
    cp_offset: i32,
}

impl CountingEvaluator {
    fn new(cp_offset: i32) -> (Self, Arc<Mutex<Vec<usize>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                calls: Arc::clone(&calls),
                cp_offset,
            },
            calls,
        )
    }
}

impl GamePositionEvaluator for CountingEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        moves: &'a [String],
        _depth: u32,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>,
    > {
        let ply = moves.len();
        self.calls.lock().unwrap().push(ply);
        let cp = self.cp_offset + ply as i32 * 5;
        Box::pin(async move {
            Ok(PositionEvalResult {
                centipawns_white: Some(cp),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

async fn seed_analysis_test_settings(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, '{\"v\":1}'::jsonb), ($2, '{\"v\":2}'::jsonb)",
    )
    .bind(MANIFEST_1)
    .bind(MANIFEST_2)
    .execute(pool)
    .await
    .unwrap();

    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.game_analysis = Some(json!({
        "depth": 8,
        "pliesPerPlayerPerDay": 200,
        "pliesGlobalPerDay": 1000,
        "exactMaxLossCp": 15,
        "inaccuracyMaxLossCp": 50,
        "mistakeMaxLossCp": 150,
        "winningThresholdCp": 200,
        "lowClockSeconds": 30.0
    }));
    let mut conn = pool.acquire().await.unwrap();
    chess2gm_api::settings::apply(&mut conn, &spec, "pass1 integration test")
        .await
        .unwrap();
}

struct TestGame<'a> {
    game_id: &'a str,
    principal_id: &'a str,
    platform: &'a str,
    upstream_id: &'a str,
    root_fen: &'a str,
    moves: &'a [&'a str],
    time_control: &'a str,
    hash_char: char,
}

async fn insert_test_game(pool: &PgPool, game: TestGame<'_>) {
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, player_rating, opponent_rating, time_control, game_result,
           variant, played_at, content_sha256
         ) VALUES (
           $1, $2, $3, $4, $5, $6,
           'w', 1600, 1600, $7, '1-0', 'STANDARD',
           clock_timestamp(), $8
         )",
    )
    .bind(game.game_id)
    .bind(game.principal_id)
    .bind(game.platform)
    .bind(game.upstream_id)
    .bind(game.root_fen)
    .bind(json!(game.moves))
    .bind(game.time_control)
    .bind(game.hash_char.to_string().repeat(64))
    .execute(pool)
    .await
    .unwrap();
}

async fn budget_units_used(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(sum(units_used), 0)::bigint FROM c2gm.engine_budget")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn forced_move_checkmate_backfills_mate_algebra_and_reduces_engine_calls() {
    let (pool, db_name) = isolated_db("pass1_forced_mate").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    seed_analysis_test_settings(&pool).await;

    let p1 = repo.create_guest(7).await.unwrap();
    let root_fen = "3r3k/6pp/8/8/8/6P1/1Pp5/K6Q w - - 0 1";
    let moves = ["g3g4", "d8a8", "h1a8"];
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-forced-mate",
            principal_id: &p1.principal_id,
            platform: "LICHESS",
            upstream_id: "up-fm-1",
            root_fen,
            moves: &moves,
            time_control: "600+0",
            hash_char: '1',
        },
    )
    .await;

    let jobs = enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        &["sg-forced-mate".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();

    let (eval, calls) = CountingEvaluator::new(10);
    let step = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-fm", 30, None)
        .await
        .unwrap();
    assert_eq!(
        step,
        AnalysisStepOutcome::Progressed {
            job_id: jobs[0].job_id.clone(),
            completed: true,
            plies_evaluated: 4,
        }
    );

    assert_eq!(*calls.lock().unwrap(), vec![0, 1, 3]);
    assert_eq!(budget_units_used(&pool).await, 3);

    let rows: Vec<(i32, sqlx::types::Json<PlyPositionEval>)> = sqlx::query_as(
        "SELECT ply, eval FROM c2gm.game_move_evals
         WHERE source_game_id = 'sg-forced-mate'
         ORDER BY ply ASC",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2].0, 2);
    assert_eq!(rows[2].1.0.centipawns_white, None);
    assert_eq!(rows[2].1.0.mate_white, Some(1));
    assert_eq!(rows[2].1.0.best_uci.as_deref(), Some("h1a8"));

    let (state, plies_done): (String, i32) =
        sqlx::query_as("SELECT state, plies_done FROM c2gm.game_analysis_jobs WHERE job_id = $1")
            .bind(&jobs[0].job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "COMPLETE");
    assert_eq!(plies_done, 4);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn forced_run_resume_reuses_prepersisted_anchor_without_recomputing() {
    let (pool, db_name) = isolated_db("pass1_forced_resume").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    seed_analysis_test_settings(&pool).await;

    let p1 = repo.create_guest(7).await.unwrap();
    let root_fen = "4k3/8/8/8/8/6P1/7P/r6K w - - 0 1";
    let moves = ["h1g2", "a1a2"];
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-forced-resume",
            principal_id: &p1.principal_id,
            platform: "LICHESS",
            upstream_id: "up-fr-1",
            root_fen,
            moves: &moves,
            time_control: "600+0",
            hash_char: '2',
        },
    )
    .await;

    let jobs = enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        &["sg-forced-resume".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();

    let anchor_payload = PlyPositionEval {
        ply: 1,
        centipawns_white: Some(-123),
        mate_white: None,
        best_uci: Some("a1a2".to_owned()),
    };
    sqlx::query(
        "INSERT INTO c2gm.game_move_evals(source_game_id, config_version, ply, eval)
         VALUES('sg-forced-resume', $1, 1, $2)",
    )
    .bind(&jobs[0].config_version)
    .bind(sqlx::types::Json(&anchor_payload))
    .execute(&pool)
    .await
    .unwrap();

    let (eval, calls) = CountingEvaluator::new(40);
    let step = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-fr", 30, None)
        .await
        .unwrap();
    assert_eq!(
        step,
        AnalysisStepOutcome::Progressed {
            job_id: jobs[0].job_id.clone(),
            completed: true,
            plies_evaluated: 2,
        }
    );

    assert_eq!(*calls.lock().unwrap(), vec![2]);
    assert_eq!(budget_units_used(&pool).await, 1);

    let rows: Vec<(i32, sqlx::types::Json<PlyPositionEval>)> = sqlx::query_as(
        "SELECT ply, eval FROM c2gm.game_move_evals
         WHERE source_game_id = 'sg-forced-resume'
         ORDER BY ply ASC",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].1.0.centipawns_white, Some(-123));
    assert_eq!(rows[0].1.0.mate_white, None);
    assert_eq!(rows[0].1.0.best_uci.as_deref(), Some("h1g2"));
    assert_eq!(rows[1].1.0.centipawns_white, Some(-123));
    assert_eq!(rows[1].1.0.best_uci.as_deref(), Some("a1a2"));

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn opening_cache_hits_transpositions_isolates_config_and_skips_prior_repeats() {
    let (pool, db_name) = isolated_db("pass1_opening_cache").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    seed_analysis_test_settings(&pool).await;

    let p1 = repo.create_guest(7).await.unwrap();
    let p2 = repo.create_guest(7).await.unwrap();
    let p3 = repo.create_guest(7).await.unwrap();

    let game_a_moves = ["e2e4", "e7e5", "g1f3", "b8c6"];
    let game_b_moves = ["g1f3", "b8c6", "e2e4", "e7e5"];
    let repeat_moves = [
        "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "e2e4", "e7e5",
    ];

    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-cache-a",
            principal_id: &p1.principal_id,
            platform: "LICHESS",
            upstream_id: "up-ca",
            root_fen: START_FEN,
            moves: &game_a_moves,
            time_control: "600+0",
            hash_char: 'a',
        },
    )
    .await;
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-cache-b",
            principal_id: &p2.principal_id,
            platform: "LICHESS",
            upstream_id: "up-cb",
            root_fen: START_FEN,
            moves: &game_b_moves,
            time_control: "600+0",
            hash_char: 'b',
        },
    )
    .await;
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-cache-d",
            principal_id: &p3.principal_id,
            platform: "LICHESS",
            upstream_id: "up-cd",
            root_fen: START_FEN,
            moves: &repeat_moves,
            time_control: "600+0",
            hash_char: 'd',
        },
    )
    .await;

    let cache = OpeningEvalCache::new(64);
    let (eval, calls) = CountingEvaluator::new(0);

    enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        &["sg-cache-a".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step_a = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-c", 30, Some(&cache))
        .await
        .unwrap();
    assert!(matches!(
        step_a,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(*calls.lock().unwrap(), vec![0, 1, 2, 3, 4]);
    assert_eq!(budget_units_used(&pool).await, 5);

    calls.lock().unwrap().clear();
    enqueue_game_analysis(
        &pool,
        &p2.principal_id,
        &["sg-cache-b".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step_b = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-c", 30, Some(&cache))
        .await
        .unwrap();
    assert!(matches!(
        step_b,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(*calls.lock().unwrap(), vec![1, 2, 3]);
    assert_eq!(budget_units_used(&pool).await, 8);

    calls.lock().unwrap().clear();
    enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        &["sg-cache-a".to_owned()],
        MANIFEST_2,
        10,
    )
    .await
    .unwrap();
    let step_c = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-c", 30, Some(&cache))
        .await
        .unwrap();
    assert!(matches!(
        step_c,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(*calls.lock().unwrap(), vec![0, 1, 2, 3, 4]);
    assert_eq!(budget_units_used(&pool).await, 13);

    calls.lock().unwrap().clear();
    enqueue_game_analysis(
        &pool,
        &p3.principal_id,
        &["sg-cache-d".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step_d = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-c", 30, Some(&cache))
        .await
        .unwrap();
    assert!(matches!(
        step_d,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(*calls.lock().unwrap(), vec![2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(budget_units_used(&pool).await, 22);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn tenant_dedup_fast_copies_within_principal_scope_and_isolates_other_principals() {
    let (pool, db_name) = isolated_db("pass1_tenant_dedup").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    seed_analysis_test_settings(&pool).await;

    let p1 = repo.create_guest(7).await.unwrap();
    let p2 = repo.create_guest(7).await.unwrap();
    let p3 = repo.create_guest(7).await.unwrap();

    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES('acct-dedup-1')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.account_principals(account_id, principal_id, role)
         VALUES('acct-dedup-1', $1, 'PRIMARY'), ('acct-dedup-1', $2, 'CLAIMED')",
    )
    .bind(&p1.principal_id)
    .bind(&p2.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let moves = ["e2e4", "e7e5", "g1f3", "b8c6"];
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-dedup-1",
            principal_id: &p1.principal_id,
            platform: "LICHESS",
            upstream_id: "up-d1",
            root_fen: START_FEN,
            moves: &moves,
            time_control: "600+0",
            hash_char: 'a',
        },
    )
    .await;
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-dedup-2",
            principal_id: &p2.principal_id,
            platform: "CHESS_COM",
            upstream_id: "up-d2",
            root_fen: START_FEN,
            moves: &moves,
            time_control: "900+10",
            hash_char: 'b',
        },
    )
    .await;
    insert_test_game(
        &pool,
        TestGame {
            game_id: "sg-dedup-3",
            principal_id: &p3.principal_id,
            platform: "LICHESS",
            upstream_id: "up-d3",
            root_fen: START_FEN,
            moves: &moves,
            time_control: "600+0",
            hash_char: 'c',
        },
    )
    .await;

    let (eval, calls) = CountingEvaluator::new(25);

    enqueue_game_analysis(
        &pool,
        &p1.principal_id,
        &["sg-dedup-1".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step1 = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-d", 30, None)
        .await
        .unwrap();
    assert!(matches!(
        step1,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(calls.lock().unwrap().len(), 5);
    assert_eq!(budget_units_used(&pool).await, 5);

    calls.lock().unwrap().clear();
    let jobs2 = enqueue_game_analysis(
        &pool,
        &p2.principal_id,
        &["sg-dedup-2".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step2 = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-d", 30, None)
        .await
        .unwrap();
    assert_eq!(
        step2,
        AnalysisStepOutcome::Progressed {
            job_id: jobs2[0].job_id.clone(),
            completed: true,
            plies_evaluated: 0,
        }
    );
    assert!(calls.lock().unwrap().is_empty());
    assert_eq!(budget_units_used(&pool).await, 5);

    let copied_evals: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.game_move_evals WHERE source_game_id = 'sg-dedup-2'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(copied_evals, 5);
    let copied_measures: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.game_measures WHERE source_game_id = 'sg-dedup-2'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(copied_measures, 1);

    calls.lock().unwrap().clear();
    enqueue_game_analysis(
        &pool,
        &p3.principal_id,
        &["sg-dedup-3".to_owned()],
        MANIFEST_1,
        10,
    )
    .await
    .unwrap();
    let step3 = process_one_game_analysis_step_with_cache(&pool, &eval, "gw-d", 30, None)
        .await
        .unwrap();
    assert!(matches!(
        step3,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(calls.lock().unwrap().len(), 5);
    assert_eq!(budget_units_used(&pool).await, 10);

    drop_db(pool, &db_name).await;
}
