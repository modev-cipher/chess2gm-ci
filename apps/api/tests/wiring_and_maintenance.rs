use std::{future::Future, num::NonZeroU32, pin::Pin, str::FromStr, sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig, HandoffCipher, TrustedProxies,
    billing::{BillingConfig, entitlements::recompute_account_entitlement},
    erasure::sweep_expired_guests,
    games::analysis::{GamePositionEvaluator, PositionEvalResult, supervise_game_analysis},
    maintenance::{MaintenanceTiming, run_maintenance_pass, supervise_maintenance},
    playout::{
        engine_opponent::EngineBandedOpponent,
        opponent::{PlayOutEvaluator, PlayOutPositionEval},
    },
    router,
    settings::SettingsSpec,
    storage::{Repository, StorageError, migrate},
};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::{sync::watch, time};
use tower::ServiceExt;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const ENDGAME_FEN: &str = "4k3/8/8/8/8/8/P7/4K3 w - - 0 1";
const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db = format!("{prefix}_{:08x}", u32::from_le_bytes(b));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db)
}

async fn drop_db(pool: PgPool, db: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {db} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = if let Some(v) = body {
        builder = builder.header("Content-Type", "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.account_principals(principal_id, account_id, role) VALUES($1, $2, 'PRIMARY') ON CONFLICT DO NOTHING")
        .bind(principal_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at) VALUES($1, $2, 'PRO', 'test', clock_timestamp() + interval '30 days')")
        .bind(format!("grant-{account_id}"))
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

struct StubPlayOutEval;

impl PlayOutEvaluator for StubPlayOutEval {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        let cp = if fen.contains("3P4") { 20 } else { 25 };
        Box::pin(async move {
            Ok(PlayOutPositionEval {
                centipawns_white: Some(cp),
                mate_white: None,
            })
        })
    }
}

struct StubGameEval;

impl GamePositionEvaluator for StubGameEval {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        moves: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        let cp = match moves.len() {
            0 => 20,
            1 => 15,
            2 => 10,
            _ => 5,
        };
        Box::pin(async move {
            Ok(PositionEvalResult {
                centipawns_white: Some(cp),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn maintenance_pass_and_supervisor_sweep_expired_guests_erasures_and_abandoned_runs() {
    let (pool, db_name) = isolated_db("wiring_maint").await;
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES('maint-pos', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)",
    )
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "COMPLETE"}))
    .bind(position_key(START_FEN).unwrap())
    .execute(&pool)
    .await
    .unwrap();

    let expired_guest_1 = repo.create_guest(1).await.unwrap();
    let expired_guest_2 = repo.create_guest(1).await.unwrap();
    let claimed_guest = repo.create_guest(1).await.unwrap();
    let held_guest = repo.create_guest(1).await.unwrap();
    let active_user = repo.create_guest(30).await.unwrap();

    grant_pro(&pool, &claimed_guest.principal_id, "acct-claimed").await;
    sqlx::query(
        "UPDATE c2gm.principals
         SET expires_at = clock_timestamp() - interval '2 days'
         WHERE principal_id = ANY($1)",
    )
    .bind(&[
        expired_guest_1.principal_id.clone(),
        expired_guest_2.principal_id.clone(),
        claimed_guest.principal_id.clone(),
        held_guest.principal_id.clone(),
    ])
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE c2gm.principals SET retention_hold_at = clock_timestamp() WHERE principal_id = $1",
    )
    .bind(&held_guest.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    // Seed one old unresolved run eligible for abandonment closure.
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, purpose, review_policy, counts_toward_mastery)
         VALUES('maint-abandoned-run', $1, 'maint-pos', 'STANDARD', 'MIXED', 'FIRST_EXPOSURE', 'PRACTICE', 'STAGED', false)",
    )
    .bind(&active_user.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let snap = json!({
        "schemaVersion": "2.1.0",
        "runId": "maint-abandoned-run",
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED"
    })
    .to_string();
    let mut sub_tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.submissions(
            submission_id, run_id, principal_id, mode, attempt_index, initial_submission_id,
            idempotency_key, manifest_sha256, snapshot, canonical_bytes, snapshot_sha256, created_at
         )
         VALUES(
            'maint-sub-1', 'maint-abandoned-run', $1, 'STANDARD', 1, 'maint-sub-1',
            'k-maint-1', $2, $3::jsonb, convert_to($3, 'UTF8'),
            encode(sha256(convert_to(E'chess2gm.snapshot.v2\\n', 'UTF8') || convert_to($3, 'UTF8')), 'hex'),
            clock_timestamp() - interval '30 days'
         )",
    )
    .bind(&active_user.principal_id)
    .bind(MANIFEST_1)
    .bind(&snap)
    .execute(&mut *sub_tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id, submission_id, manifest_sha256, input_sha256, state)
         SELECT 'maint-aj-1', submission_id, manifest_sha256, snapshot_sha256, 'QUEUED'
         FROM c2gm.submissions WHERE submission_id = 'maint-sub-1'",
    )
    .execute(&mut *sub_tx)
    .await
    .unwrap();
    sub_tx.commit().await.unwrap();
    sqlx::query("UPDATE c2gm.audit_jobs SET state = 'COMPLETE' WHERE job_id = 'maint-aj-1'")
        .execute(&pool)
        .await
        .unwrap();

    // 1. Non-owner pass closes abandoned runs without running owner-only erasures.
    let non_owner_outcome = run_maintenance_pass(&pool, 50, false).await;
    assert!(!non_owner_outcome.owner_steps_forbidden);
    assert_eq!(non_owner_outcome.swept_guests, 0);
    assert_eq!(non_owner_outcome.processed_erasures, 0);
    assert_eq!(non_owner_outcome.closed_abandoned, 1);

    let run_state: String =
        sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id = 'maint-abandoned-run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(run_state, "RESOLVED");

    let g1_erased_before: Option<bool> = sqlx::query_scalar(
        "SELECT erased_at IS NOT NULL FROM c2gm.principals WHERE principal_id = $1",
    )
    .bind(&expired_guest_1.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(g1_erased_before, Some(false));

    // 2. Direct sweep respects limits, claim ownership, and retention holds.
    assert_eq!(sweep_expired_guests(&pool, 1).await.unwrap(), 1);

    // 3. Periodic supervisor finishes the remaining expired guest and stops promptly on signal.
    let (shutdown, stop) = watch::channel(false);
    let timing = MaintenanceTiming::default()
        .with_interval_seconds(NonZeroU32::MIN)
        .with_batch_limit(50);
    let handle = tokio::spawn(supervise_maintenance(pool.clone(), timing, stop));

    time::timeout(Duration::from_secs(5), async {
        loop {
            let remaining: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM c2gm.principals
                 WHERE principal_id = ANY($1) AND erased_at IS NULL",
            )
            .bind(&[
                expired_guest_1.principal_id.clone(),
                expired_guest_2.principal_id.clone(),
            ])
            .fetch_one(&pool)
            .await
            .unwrap();
            if remaining == 0 {
                break;
            }
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("supervise_maintenance should erase expired guests");

    let untouched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.principals
         WHERE principal_id = ANY($1) AND erased_at IS NULL",
    )
    .bind(&[
        claimed_guest.principal_id.clone(),
        held_guest.principal_id.clone(),
    ])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(untouched, 2);

    shutdown.send_replace(true);
    time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("supervise_maintenance should exit on shutdown")
        .unwrap();

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn supervise_game_analysis_evaluates_queued_game_and_shuts_down() {
    let (pool, db_name) = isolated_db("wiring_game_sup").await;
    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.game_analysis = Some(json!({
        "depth": 6,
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
        chess2gm_api::settings::apply(&mut conn, &spec, "wiring test")
            .await
            .unwrap();
    }

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 4, 20, 100)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();
    let user = repo.create_guest(30).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        audit_engine_verified: true,
        ..AppState::default()
    });

    sqlx::query(
        "INSERT INTO c2gm.import_jobs(import_id, principal_id, platform, username, idempotency_key, state, counts, max_games)
         VALUES('imp-wire', $1, 'LICHESS', 'wire_user', 'k-wire-imp', 'COMPLETE', '{\"stored\":1}'::jsonb, 50)",
    )
    .bind(&user.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, player_rating, opponent_rating, time_control, game_result,
           variant, played_at, content_sha256
         ) VALUES (
           'sg-wire-1', $1, 'LICHESS', 'up-wire-1', $2, $3,
           'w', 1600, 1590, '180+0', '1-0', 'STANDARD', clock_timestamp(), $4
         )",
    )
    .bind(&user.principal_id)
    .bind(START_FEN)
    .bind(json!(["e2e4", "e7e5", "g1f3", "b8c6"]))
    .bind("b".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let (st, enq_body) = req(
        &app,
        Method::POST,
        "/api/games/analyze",
        &user.secret,
        Some(json!({ "sourceGameIds": ["sg-wire-1"] })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED, "{enq_body}");

    let (shutdown, stop) = watch::channel(false);
    let handle = tokio::spawn(supervise_game_analysis(
        pool.clone(),
        Arc::new(StubGameEval),
        Duration::from_millis(25),
        30,
        stop,
    ));

    time::timeout(Duration::from_secs(5), async {
        loop {
            let state: String = sqlx::query_scalar(
                "SELECT state FROM c2gm.game_analysis_jobs WHERE source_game_id = 'sg-wire-1'",
            )
            .fetch_one(&pool)
            .await
            .unwrap();
            if state == "COMPLETE" {
                break;
            }
            time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("supervise_game_analysis should complete queued game");

    let measure_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.game_measures WHERE source_game_id = 'sg-wire-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(measure_count, 1);

    let persisted_evals: Vec<Value> = sqlx::query_scalar(
        "SELECT eval FROM c2gm.game_move_evals WHERE source_game_id = 'sg-wire-1' ORDER BY ply ASC",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let cps: Vec<i64> = persisted_evals
        .iter()
        .map(|ev| ev["centipawnsWhite"].as_i64().unwrap())
        .collect();
    assert_eq!(cps, vec![20, 15, 10, 5, 5]);

    shutdown.send_replace(true);
    time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("supervise_game_analysis should stop promptly")
        .unwrap();

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn wired_repository_routes_playout_opponent_and_repertoire_soundness() {
    let (pool, db_name) = isolated_db("wiring_repo_evals").await;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{}'::jsonb)",
    )
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();

    let eval = Arc::new(StubPlayOutEval);
    let repo = Repository::new(pool.clone(), 4, 20, 100)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap()
        .with_playout_opponent(Arc::new(EngineBandedOpponent::new(eval.clone())))
        .with_soundness_evaluator(eval, Some(MANIFEST_1.to_owned()));

    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-wiring-pro").await;

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        guest: GuestConfig::default(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::default(),
        identity: None,
        billing: BillingConfig::default(),
        audit_engine_verified: true,
    });

    // 1. Seed a play-out exercise and verify wired `EngineBandedOpponent` replies.
    let key = position_key(ENDGAME_FEN).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key) VALUES('pos-wire-po', $1, $2, '{}', 'SYNTHETIC', $3)")
        .bind(ENDGAME_FEN)
        .bind(json!({"startFen": ENDGAME_FEN, "moves": [], "completeness": "COMPLETE"}))
        .bind(&key)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, source, rights_tag) VALUES('itm-wire-po', 'TRAINING', '{\"sourceId\":\"w\",\"rightsTag\":\"SYNTHETIC\",\"locator\":\"l\"}', 'SYNTHETIC')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES('ev-wire-po', 'pos-wire-po', '{\"kind\":\"RUBRIC\",\"band\":\"EQUAL\"}', 'VALIDATED', $1, 'itm-wire-po', 1, 'ENDGAME', 'king-pawn', 'DECISION', 'RUBRIC', 'DEFERRED', 'PLAY_OUT', 'MOVE_SEQUENCE', 2, 'EXACT_POSITION', false, 'PLAY_OUT', '{\"question\":\"Hold\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}')",
    )
    .bind("a".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let (st, po_run) = req(
        &app,
        Method::POST,
        "/api/runs",
        &pro.secret,
        Some(json!({
            "commandKey": "wire-po-run",
            "positionId": "pos-wire-po",
            "exerciseVersionId": "ev-wire-po",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{po_run}");
    let po_run_id = po_run["runId"].as_str().unwrap();

    let (st, started) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{po_run_id}/playout"),
        &pro.secret,
        Some(json!({ "commandKey": "wire-po-start" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{started}");
    let attempt_id = started["attemptId"].as_str().unwrap();

    let (st, mv) = req(
        &app,
        Method::POST,
        &format!("/api/playouts/{attempt_id}/moves"),
        &pro.secret,
        Some(json!({ "commandKey": "wire-po-mv", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{mv}");
    assert_eq!(mv["moves"][1]["actor"], "OPPONENT");
    assert_eq!(mv["moves"][1]["engineBanded"], true);

    // 2. Seed repertoire move `e2e4` and verify off-repertoire `d2d4` invokes wired `soundness_evaluator`.
    let (st_put, put_mv) = req(
        &app,
        Method::PUT,
        "/api/repertoire/moves",
        &pro.secret,
        Some(json!({"side": "w", "rootFen": START_FEN, "moveUci": "e2e4"})),
    )
    .await;
    assert_eq!(st_put, StatusCode::CREATED, "{put_mv}");

    let (st_rec, rec_body) = req(
        &app,
        Method::POST,
        "/api/repertoire/recall",
        &pro.secret,
        Some(json!({
            "commandKey": "wire-rec-1",
            "side": "w",
            "positionKey": START_FEN,
            "mode": "STANDARD"
        })),
    )
    .await;
    assert_eq!(st_rec, StatusCode::CREATED, "{rec_body}");
    let rid = rec_body["runId"].as_str().unwrap();
    let pid = rec_body["position"]["positionId"].as_str().unwrap();

    let rep = replay(&chess2gm_contracts::ReplayRequest {
        root_fen: START_FEN.to_owned(),
        moves: vec!["d2d4".to_owned()],
    })
    .unwrap();
    let child_fen = &rep.legal_fens[1];
    let snapshot = json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{rid}"),
        "runId": rid,
        "positionId": pid,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": START_FEN,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": START_FEN,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": "STANDARD", "move": "d2d4",
                "declaredEval": null, "strictlyLegal": true, "strictFen": child_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "history": { "startFen": START_FEN, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1000,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string();

    let (st_sub, sub_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{rid}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-wire-sound",
            "idempotencyKey": "k-wire-sound",
            "expectedPreviousSubmissionId": null,
            "snapshot": snapshot,
        })),
    )
    .await;
    assert_eq!(st_sub, StatusCode::OK, "{sub_body}");
    assert_eq!(sub_body["decision"], "NOT_YET");
    assert_eq!(sub_body["recallSoundness"]["evaluatedMoveUci"], "d2d4");
    assert_eq!(sub_body["recallSoundness"]["assessment"], "SOUND");
    assert_eq!(sub_body["recallSoundness"]["cpLoss"], 5);

    drop_db(pool, &db_name).await;
}
