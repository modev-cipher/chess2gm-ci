use std::{future::Future, pin::Pin, str::FromStr, sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use chess2gm_api::{
    AppState, GuestConfig, HandoffCipher, TrustedProxies,
    billing::BillingConfig,
    erasure::{initiate_account_erasure, process_pending_erasures},
    export::{create_export_job, get_export_one_time},
    identity::sha256_hex,
    playout::{
        engine_opponent::EngineBandedOpponent,
        opponent::{PlayOutEvaluator, PlayOutPositionEval},
    },
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, StorageError, migrate},
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn fresh_db(db_name: &str) -> PgPool {
    let admin_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&admin_url).await.unwrap();
    let drop_sql = format!("DROP DATABASE IF EXISTS {db_name} WITH (FORCE)");
    sqlx::query(sqlx::AssertSqlSafe(drop_sql))
        .execute(&admin)
        .await
        .unwrap();
    let create_sql = format!("CREATE DATABASE {db_name}");
    sqlx::query(sqlx::AssertSqlSafe(create_sql))
        .execute(&admin)
        .await
        .unwrap();
    let opts = PgConnectOptions::from_str(&admin_url)
        .unwrap()
        .database(db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    pool
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let admin_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&admin_url).await.unwrap();
    let drop_sql = format!("DROP DATABASE IF EXISTS {db_name} WITH (FORCE)");
    sqlx::query(sqlx::AssertSqlSafe(drop_sql))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

struct StubEvaluator {
    eval_cp: i32,
    delay_ms: u64,
}

impl PlayOutEvaluator for StubEvaluator {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        let cp = self.eval_cp;
        let delay = self.delay_ms;
        let fen_str = fen.to_owned();
        Box::pin(async move {
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            // Any terrible blunder move where White pushed pawn to a4 or b4 drops below -equal_band_cp!
            let rank4 = fen_str.split('/').nth(4);
            let score = if matches!(rank4, Some("P7" | "1P6")) {
                -150
            } else {
                cp
            };
            Ok(PlayOutPositionEval {
                centipawns_white: Some(score),
                mate_white: None,
            })
        })
    }
}

async fn send(
    app: &axum::Router,
    method: Method,
    uri: &str,
    tok: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("Authorization", format!("Bearer {tok}"));
    let body = if let Some(b) = body {
        builder = builder.header("Content-Type", "application/json");
        Body::from(b.to_string())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let st = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(account_id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.account_principals(account_id,principal_id,role) VALUES($1,$2,'PRIMARY') ON CONFLICT DO NOTHING")
        .bind(account_id)
        .bind(principal_id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1, $2, 'PRO', 'test', clock_timestamp() + interval '30 days')
         ON CONFLICT DO NOTHING",
    )
    .bind(format!("grant-{account_id}"))
    .bind(account_id)
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_playout_exercise(
    pool: &PgPool,
    item_id: &str,
    ex_id: &str,
    pos_id: &str,
    fen: &str,
    pool_name: &str,
) {
    let key = position_key(fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key) VALUES($1,$2,$3,'{}','SYNTHETIC',$4)")
        .bind(pos_id)
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "COMPLETE"}))
        .bind(&key)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id,pool,source,rights_tag) VALUES($1,$2,'{\"sourceId\":\"po\",\"rightsTag\":\"SYNTHETIC\",\"locator\":\"l\"}','SYNTHETIC')")
        .bind(item_id)
        .bind(pool_name)
        .execute(pool)
        .await
        .unwrap();
    let truth = json!({
        "kind": "RUBRIC",
        "band": "EQUAL"
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES($1,$2,$3,'VALIDATED',$4,$5,1,'ENDGAME','king-pawn','DECISION','RUBRIC','DEFERRED','PLAY_OUT','MOVE_SEQUENCE',2,'EXACT_POSITION',false,'PLAY_OUT','{\"question\":\"Hold the endgame.\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}')",
    )
    .bind(ex_id)
    .bind(pos_id)
    .bind(&truth)
    .bind("a".repeat(64))
    .bind(item_id)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn playout_pro_gate_client_fen_guard_practice_retry_budget_timeout_benchmark_and_erasure() {
    let pool = fresh_db("playouts_suite").await;
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}')")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();

    // Update settings with tight budget & fast timeout for testing.
    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.playout = Some(json!({
        "moveLimit": 6,
        "retryLimit": 2,
        "replyRule": "KEEP_IN_BAND",
        "timeoutMs": 120,
        "budget": { "perPlayerPerDay": 2, "globalPerDay": 100 },
        "engine": { "depth": 4, "winCp": 200, "betterCp": 75, "equalBandCp": 60 }
    }));
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "playout tests")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let fen = "4k3/8/8/8/8/8/P7/4K3 w - - 0 1";
    seed_playout_exercise(&pool, "itm-po-p", "ev-po-p", "pos-po-p", fen, "TRAINING").await;

    sqlx::query(
        "INSERT INTO c2gm.principals(principal_id,kind,expires_at)
         VALUES('po-free','GUEST',clock_timestamp()+interval '1 hour'),
               ('po-pro','ACCOUNT',NULL),
               ('po-other','GUEST',clock_timestamp()+interval '1 hour')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let free_tok = format!("c2gm.guest.v1.{}", "11".repeat(32));
    let pro_tok = format!("c2gm.guest.v1.{}", "22".repeat(32));
    let other_tok = format!("c2gm.guest.v1.{}", "33".repeat(32));
    for (p, tok) in [
        ("po-free", &free_tok),
        ("po-pro", &pro_tok),
        ("po-other", &other_tok),
    ] {
        sqlx::query("INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at) VALUES($1,$2,clock_timestamp()+interval '1 hour')")
            .bind(sha256_hex(tok))
            .bind(p)
            .execute(&pool)
            .await
            .unwrap();
    }
    grant_pro(&pool, "po-pro", "acc-po-pro").await;

    let repo = Repository::new(pool.clone(), 4, 20, 100)
        .unwrap()
        .with_playout_opponent(Arc::new(EngineBandedOpponent::new(Arc::new(
            StubEvaluator {
                eval_cp: 0,
                delay_ms: 0,
            },
        ))));
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        guest: GuestConfig::default(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::default(),
        identity: None,
        billing: BillingConfig::default(),
        audit_engine_verified: true,
    });

    // 1. Free tier gets 402 PAYMENT_REQUIRED; run start on free creates run cleanly first.
    let (st, free_run) = send(
        &app,
        Method::POST,
        "/api/runs",
        &free_tok,
        Some(json!({
            "commandKey": "po-free-run",
            "positionId": "pos-po-p",
            "exerciseVersionId": "ev-po-p",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let free_run_id = free_run["runId"].as_str().unwrap();
    let (st, err) = send(
        &app,
        Method::POST,
        &format!("/api/runs/{free_run_id}/playout"),
        &free_tok,
        Some(json!({ "commandKey": "po-free-start" })),
    )
    .await;
    assert_eq!(st, StatusCode::PAYMENT_REQUIRED);
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");

    // 2. PRO start -> refuse direct immediate route (`409 PLAY_OUT_ROUTE_REQUIRED`), refuse client FEN.
    let (st, pro_run) = send(
        &app,
        Method::POST,
        "/api/runs",
        &pro_tok,
        Some(json!({
            "commandKey": "po-pro-run",
            "positionId": "pos-po-p",
            "exerciseVersionId": "ev-po-p",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pro_run_id = pro_run["runId"].as_str().unwrap().to_owned();

    let (st, started) = send(
        &app,
        Method::POST,
        &format!("/api/runs/{pro_run_id}/playout"),
        &pro_tok,
        Some(json!({ "commandKey": "po-pro-start" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let att1 = started["attemptId"].as_str().unwrap().to_owned();

    // Cross-principal attempt access -> 404.
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &other_tok,
        Some(json!({ "commandKey": "po-other-mv", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Client-supplied FEN rejected with 400 INVALID_REQUEST!
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-fen-cheat", "move": "e1d1", "fen": fen })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Illegal move rejected cleanly!
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-illegal", "move": "e1e8" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Valid holding move -> engine-banded opponent reply + idempotent replay + PlayOut exposures.
    let (st, mv1) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-mv-1", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mv1 error body: {mv1}");
    assert_eq!(mv1["state"], "ACTIVE", "mv1 unexpected state: {mv1}");
    assert_eq!(mv1["moves"].as_array().unwrap().len(), 2);
    assert_eq!(mv1["moves"][0]["mark"], "KEPT");
    assert_eq!(mv1["moves"][1]["actor"], "OPPONENT");
    assert_eq!(mv1["moves"][1]["engineBanded"], true);
    assert_eq!(mv1["moves"][1]["inTablebase"], false);

    let (st_rep, mv1_rep) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-mv-1", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st_rep, StatusCode::OK);
    assert_eq!(mv1_rep, mv1);

    let po_exp: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id='po-pro' AND source='PLAY_OUT'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(po_exp, 2);

    // 4. Blunder in practice stops immediately with CHANGED_IN_PRACTICE (no wasted opponent reply) -> Retry!
    let (st, mv2) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-mv-2", "move": "a2a4" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mv1 error body: {mv1}");
    assert_eq!(mv2["state"], "COMPLETED");
    assert_eq!(mv2["stopReason"], "CHANGED_IN_PRACTICE");
    assert_eq!(mv2["moves"].as_array().unwrap().len(), 3);
    assert_eq!(mv2["retriesRemaining"], 1);

    let (st, retried) = send(
        &app,
        Method::POST,
        &format!("/api/runs/{pro_run_id}/playout/retry"),
        &pro_tok,
        Some(json!({ "commandKey": "po-retry-1" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let att2 = retried["attemptId"].as_str().unwrap().to_owned();
    assert_eq!(retried["attemptNumber"], 2);

    // Leave explicitly finishes practice run.
    let (st, left) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{att2}/leave"),
        &pro_tok,
        Some(json!({ "commandKey": "po-leave-2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mv1 error body: {mv1}");
    assert_eq!(left["state"], "LEFT");
    let run_state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id=$1")
        .bind(&pro_run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(run_state, "RESOLVED");

    // 5. Daily reply budget limit (perPlayerPerDay = 2; 1 reply was used above) -> 2nd reply works, 3rd hits 429!
    let (st, r_bgt) = send(
        &app,
        Method::POST,
        "/api/runs",
        &pro_tok,
        Some(json!({
            "commandKey": "po-bgt-run",
            "positionId": "pos-po-p",
            "exerciseVersionId": "ev-po-p",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let r_bgt_id = r_bgt["runId"].as_str().unwrap().to_owned();
    let (_, b_att) = send(
        &app,
        Method::POST,
        &format!("/api/runs/{r_bgt_id}/playout"),
        &pro_tok,
        Some(json!({ "commandKey": "po-bgt-start" })),
    )
    .await;
    let b_att_id = b_att["attemptId"].as_str().unwrap().to_owned();
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{b_att_id}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-bgt-m1", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mv1 error body: {mv1}");
    let cur_fen_after: String =
        sqlx::query_scalar("SELECT current_fen FROM c2gm.playout_attempts WHERE attempt_id=$1")
            .bind(&b_att_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let rep_next = replay(&ReplayRequest {
        root_fen: cur_fen_after.clone(),
        moves: vec!["d1e1".to_owned()],
    });
    let mv_try = if rep_next.is_ok_and(|r| r.first_illegal_ply.is_none()) {
        "d1e1"
    } else {
        "d1c1"
    };
    let (st_lim, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{b_att_id}/moves"),
        &pro_tok,
        Some(json!({ "commandKey": "po-bgt-m2", "move": mv_try })),
    )
    .await;
    assert_eq!(st_lim, StatusCode::TOO_MANY_REQUESTS);

    // 6. Timeout yields NOT_ASSESSED cleanly without faking engine score.
    let slow_repo = Repository::new(pool.clone(), 4, 20, 100)
        .unwrap()
        .with_playout_opponent(Arc::new(EngineBandedOpponent::new(Arc::new(
            StubEvaluator {
                eval_cp: 0,
                delay_ms: 300,
            },
        ))));
    let slow_app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(slow_repo),
        guest: GuestConfig::default(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::default(),
        identity: None,
        billing: BillingConfig::default(),
        audit_engine_verified: true,
    });
    // Use another PRO principal so budget doesn't interfere.
    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('po-pro2','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    let pro2_tok = format!("c2gm.guest.v1.{}", "44".repeat(32));
    sqlx::query("INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at) VALUES($1,'po-pro2',clock_timestamp()+interval '1 hour')")
        .bind(sha256_hex(&pro2_tok))
        .execute(&pool)
        .await
        .unwrap();
    grant_pro(&pool, "po-pro2", "acc-po-pro2").await;

    let (_, r_to) = send(
        &slow_app,
        Method::POST,
        "/api/runs",
        &pro2_tok,
        Some(json!({
            "commandKey": "po-to-run",
            "positionId": "pos-po-p",
            "exerciseVersionId": "ev-po-p",
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    let r_to_id = r_to["runId"].as_str().unwrap().to_owned();
    let (_, to_att) = send(
        &slow_app,
        Method::POST,
        &format!("/api/runs/{r_to_id}/playout"),
        &pro2_tok,
        Some(json!({ "commandKey": "po-to-start" })),
    )
    .await;
    let to_att_id = to_att["attemptId"].as_str().unwrap().to_owned();
    let (st, to_mv) = send(
        &slow_app,
        Method::POST,
        &format!("/api/playouts/{to_att_id}/moves"),
        &pro2_tok,
        Some(json!({ "commandKey": "po-to-mv", "move": "e1d1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mv1 error body: {mv1}");
    assert_eq!(to_mv["state"], "NOT_ASSESSED");
    assert_eq!(to_mv["stopReason"], "ENGINE_TIMEOUT");
    let dec: String =
        sqlx::query_scalar("SELECT decision FROM c2gm.outcome_records WHERE run_id=$1")
            .bind(&r_to_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(dec, "NOT_ASSESSED");

    // 6b. BENCHMARK (ASSESSMENT) play-out does NOT stop early on CHANGED and forbids leave/retry.
    let fen_bm = "4k3/8/8/8/8/8/1P6/4K3 w - - 0 1";
    seed_playout_exercise(
        &pool,
        "itm-po-bm",
        "ev-po-bm",
        "pos-po-bm",
        fen_bm,
        "BENCHMARK",
    )
    .await;
    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms,kind,started_at)
         VALUES('blk-po-1','po-pro2',NULL,'BENCHMARK',clock_timestamp())",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery,block_id)
         VALUES('run-po-bm','po-pro2','pos-po-bm','ev-po-bm','STANDARD','PLAY_OUT','FIRST_EXPOSURE','BENCHMARK','DEFERRED',true,'blk-po-1')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (st, bm_start) = send(
        &app,
        Method::POST,
        "/api/runs/run-po-bm/playout",
        &pro2_tok,
        Some(json!({ "commandKey": "po-bm-start" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(bm_start["purpose"], "ASSESSMENT");
    let bm_att = bm_start["attemptId"].as_str().unwrap().to_owned();
    // Play suboptimal move changing band; check it stays ACTIVE and forbids leave/retry!
    let (st_lv, _) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{bm_att}/leave"),
        &pro2_tok,
        Some(json!({ "commandKey": "po-bm-leave" })),
    )
    .await;
    assert_eq!(st_lv, StatusCode::CONFLICT);
    let (st_rt, _) = send(
        &app,
        Method::POST,
        "/api/runs/run-po-bm/playout/retry",
        &pro2_tok,
        Some(json!({ "commandKey": "po-bm-retry" })),
    )
    .await;
    assert_eq!(st_rt, StatusCode::CONFLICT);
    let (st_bm_mv, bm_mv1) = send(
        &app,
        Method::POST,
        &format!("/api/playouts/{bm_att}/moves"),
        &pro2_tok,
        Some(json!({ "commandKey": "po-bm-m1", "move": "b2b4" })),
    )
    .await;
    assert_eq!(st_bm_mv, StatusCode::OK);
    assert_eq!(bm_mv1["moves"][0]["mark"], "CHANGED");
    assert_eq!(bm_mv1["state"], "ACTIVE");
    assert_eq!(bm_mv1["purpose"], "ASSESSMENT");

    // 7. Export + erasure clean up playout_moves & playout_attempts cleanly!
    let job = create_export_job(&pool, "ACCOUNT", "acc-po-pro", "po-pro")
        .await
        .unwrap();
    let arch = get_export_one_time(&pool, "ACCOUNT", "acc-po-pro", &job.export_id)
        .await
        .unwrap()
        .archive
        .unwrap();
    assert!(
        !arch["records"]["playoutAttempts"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !arch["records"]["playoutMoves"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    initiate_account_erasure(&pool, "acc-po-pro").await.unwrap();
    while process_pending_erasures(&pool, 100).await.unwrap() > 0 {}
    let rem_po: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.playout_attempts WHERE principal_id='po-pro'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rem_po, 0);

    drop(app);
    drop(slow_app);
    drop_db(pool, "playouts_suite").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn leave_playout_without_prior_audit_closes_without_empty_audit_fk() {
    let pool = fresh_db("c2gm_test_playouts_no_audit").await;
    let opp = Arc::new(EngineBandedOpponent::new(Arc::new(StubEvaluator {
        eval_cp: 0,
        delay_ms: 0,
    })));
    let repo = Repository::new(pool.clone(), 4, 20, 100)
        .unwrap()
        .with_playout_opponent(opp);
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

    sqlx::query("INSERT INTO c2gm.principals(principal_id,kind) VALUES('po-na-pro','ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();
    let tok = format!("c2gm.guest.v1.{}", "55".repeat(32));
    sqlx::query("INSERT INTO c2gm.credentials(credential_sha256,principal_id,expires_at) VALUES($1,'po-na-pro',clock_timestamp()+interval '1 hour')")
        .bind(sha256_hex(&tok))
        .execute(&pool)
        .await
        .unwrap();
    grant_pro(&pool, "po-na-pro", "acc-po-na").await;

    let fen = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
    seed_playout_exercise(&pool, "itm-po-na", "ev-po-na", "pos-po-na", fen, "TRAINING").await;
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}'::jsonb) ON CONFLICT DO NOTHING")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery)
         VALUES('run-po-na','po-na-pro','pos-po-na','ev-po-na','STANDARD','PLAY_OUT','FIRST_EXPOSURE','PRACTICE','DEFERRED',true)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let snap = json!({
        "schemaVersion": "2.1.0",
        "treeId": "tr-po-na",
        "runId": "run-po-na",
        "positionId": "pos-po-na",
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": fen,
        "drill": "PLAY_OUT",
        "history": { "startFen": fen, "moves": [], "completeness": "COMPLETE" },
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "strictlyLegal": true,
                "strictFen": fen,
                "children": ["n1"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "ply": 1,
                "mode": "STANDARD",
                "move": "e2e3",
                "strictlyLegal": true,
                "strictFen": "4k3/8/8/8/8/4P3/8/4K3 b - - 0 1",
                "children": [],
                "enteredAtMs": 100,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 1000,
        "response": {
            "type": "MOVE_SEQUENCE",
            "marks": [{ "nodeId": "n1", "by": "PLAYER", "mark": "CHANGED" }]
        }
    });
    let snap_bytes = serde_json::to_vec(&snap).unwrap();
    let mut sha_in = b"chess2gm.snapshot.v2\n".to_vec();
    sha_in.extend_from_slice(&snap_bytes);
    let snap_sha = sha256_hex(&String::from_utf8(sha_in).unwrap());
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.submissions(submission_id,run_id,principal_id,mode,attempt_index,initial_submission_id,idempotency_key,manifest_sha256,snapshot,canonical_bytes,snapshot_sha256)
         VALUES('sub-po-na','run-po-na','po-na-pro','STANDARD',1,'sub-po-na','ik-po-na',$1,$2,$3,$4)",
    )
    .bind(MANIFEST_1)
    .bind(&snap)
    .bind(&snap_bytes)
    .bind(&snap_sha)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,state)
         VALUES('job-po-na','sub-po-na',$1,$2,'CANCELLED')",
    )
    .bind(MANIFEST_1)
    .bind(&snap_sha)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.playout_attempts(attempt_id,run_id,principal_id,attempt_number,purpose,state,stop_reason,starting_fen,current_fen,target_band,current_ply,player_turn,final_band,engine_banded,submission_id,ended_at)
         VALUES('att-po-na','run-po-na','po-na-pro',1,'PRACTICE','COMPLETED','CHANGED_IN_PRACTICE',$1,$1,'WIN',1,false,'WORSE',true,'sub-po-na',clock_timestamp())",
    )
    .bind(fen)
    .execute(&pool)
    .await
    .unwrap();

    let (st, leave_body) = send(
        &app,
        Method::POST,
        "/api/playouts/att-po-na/leave",
        &tok,
        Some(json!({ "commandKey": "po-na-leave" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{leave_body}");

    let (outcome, final_aud): (String, Option<String>) = sqlx::query_as(
        "SELECT outcome, final_audit_id::text FROM c2gm.resolutions WHERE run_id = 'run-po-na'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(outcome, "CLOSED_NOT_ASSESSED");
    assert_eq!(final_aud, None);

    drop(app);
    drop_db(pool, "c2gm_test_playouts_no_audit").await;
}
