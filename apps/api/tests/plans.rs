use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies,
    billing::entitlements::recompute_account_entitlement,
    erasure::process_pending_erasures,
    router,
    storage::{
        Repository,
        exposures::{ExposureSource, ShownBoard, record_shown},
        migrate,
    },
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;

const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let suffix = format!("{:08x}", rand_u32());
    let db = format!("{prefix}_{suffix}");
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&admin)
        .await
        .unwrap();
    let db_url = replace_db(&url, &db);
    let pool = PgPoolOptions::new()
        .max_connections(6)
        .connect(&db_url)
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    (pool, db)
}

async fn drop_db(pool: PgPool, db: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {db} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
}

fn replace_db(url: &str, name: &str) -> String {
    let base = url.split('?').next().unwrap_or(url);
    let prefix = base.rsplit_once('/').map(|(p, _)| p).unwrap_or(base);
    format!("{prefix}/{name}")
}

fn rand_u32() -> u32 {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    u32::from_le_bytes(b)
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

#[allow(clippy::too_many_arguments)]
async fn seed_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    fen: &str,
    skill: &str,
    depth: &str,
    pool_name: &str,
    owner: Option<&str>,
    status: &str,
) {
    let pkey = position_key(fen).unwrap();
    sqlx::query("INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4, $5)")
        .bind(pos_id)
        .bind(fen)
        .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(owner)
        .bind(&pkey)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag) VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC')")
        .bind(item_id)
        .bind(pool_name)
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES($1, $2, '{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e2e7\"],\"explanation\":\"x\"}}'::jsonb, $3, $4, $5, 1, $6, 'fork', $7, 'RUBRIC', 'STAGED', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION', true, 'NEXT_MOVE', '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
    )
    .bind(format!("{item_id}-v1"))
    .bind(pos_id)
    .bind(status)
    .bind(VERIFY_SHA)
    .bind(item_id)
    .bind(skill)
    .bind(depth)
    .execute(pool)
    .await
    .unwrap();
}

async fn req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = if let Some(v) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let resp = app.clone().oneshot(b.body(payload).unwrap()).await.unwrap();
    let st = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn session_plans_pro_gate_selection_exclusion_override_and_erasure() {
    let (pool, db_name) = isolated_db("plans_t035").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-plan-pro").await;
    let free = repo.create_guest(30).await.unwrap();

    // Seed: validated training TACTICS & ENDGAME, seen TACTICS (excluded), DRAFT TACTICS (excluded), BENCHMARK (excluded), personal owned (excluded).
    seed_item(
        &pool,
        "t-1",
        "p-t1",
        "7k/8/8/8/8/8/P3Q3/4K3 w - - 0 1",
        "TACTICS",
        "DECISION",
        "TRAINING",
        None,
        "VALIDATED",
    )
    .await;
    seed_item(
        &pool,
        "t-seen",
        "p-tseen",
        "7k/8/8/8/8/8/1P2Q3/4K3 w - - 0 1",
        "TACTICS",
        "DECISION",
        "TRAINING",
        None,
        "VALIDATED",
    )
    .await;
    seed_item(
        &pool,
        "t-draft",
        "p-tdraft",
        "7k/8/8/8/8/8/2P1Q3/4K3 w - - 0 1",
        "TACTICS",
        "DECISION",
        "TRAINING",
        None,
        "DRAFT",
    )
    .await;
    seed_item(
        &pool,
        "e-1",
        "p-e1",
        "7k/8/8/8/8/8/4R3/4K3 w - - 0 1",
        "ENDGAME",
        "FLUENCY",
        "TRAINING",
        None,
        "VALIDATED",
    )
    .await;
    seed_item(
        &pool,
        "bench-x",
        "p-bx",
        "7k/8/8/8/8/8/P3R3/4K3 w - - 0 1",
        "STRATEGY",
        "DECISION",
        "BENCHMARK",
        None,
        "VALIDATED",
    )
    .await;
    seed_item(
        &pool,
        "pers-x",
        "p-px",
        "7k/8/8/8/8/8/1P2R3/4K3 w - - 0 1",
        "OPENING",
        "FLUENCY",
        "TRAINING",
        Some(&pro.principal_id),
        "VALIDATED",
    )
    .await;

    let mut tx_ex = pool.begin().await.unwrap();
    record_shown(
        &mut tx_ex,
        &pro.principal_id,
        &[ShownBoard {
            root_fen: "7k/8/8/8/8/8/1P2Q3/4K3 w - - 0 1",
            lines: &[],
        }],
        ExposureSource::Review,
    )
    .await
    .unwrap();
    tx_ex.commit().await.unwrap();

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // Free denied with 402.
    let (st_free, _) = req(
        &app,
        Method::POST,
        "/api/plans",
        &free.secret,
        Some(json!({"commandKey":"p-free","minutes":15})),
    )
    .await;
    assert_eq!(st_free, StatusCode::PAYMENT_REQUIRED);

    // PRO creates plan; replay returns identical plan.
    let (st_p1, p1_body) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey":"plan-k1","minutes":9})),
    )
    .await;
    assert_eq!(st_p1, StatusCode::CREATED, "{p1_body}");
    let (st_p1_dup, p1_dup) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey":"plan-k1","minutes":9})),
    )
    .await;
    assert_eq!(st_p1_dup, StatusCode::CREATED);
    assert_eq!(p1_body["planId"], p1_dup["planId"]);

    let slots = p1_body["slots"].as_array().unwrap();
    assert!(
        p1_body.get("allocation").is_none() && p1_body.get("reasons").is_none(),
        "plan response hides allocation and reasons: {p1_body}"
    );
    assert!(
        slots.iter().all(|s| {
            s.as_object()
                .is_some_and(|o| o.len() == 1 && o.contains_key("ordinal"))
        }),
        "plan response slots expose only ordinal: {p1_body}"
    );

    let plan_id = p1_body["planId"].as_str().unwrap();
    let stored_items: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let slot_ids: Vec<&str> = stored_items
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["itemId"].as_str())
        .collect();
    assert!(!slot_ids.contains(&"t-seen"), "seen item excluded");
    assert!(!slot_ids.contains(&"t-draft"), "draft item excluded");
    assert!(!slot_ids.contains(&"bench-x"), "benchmark item excluded");
    assert!(!slot_ids.contains(&"pers-x"), "personal item excluded");
    assert!(
        stored_items
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("rootFen").is_none() && s.get("positionId").is_none()),
        "no position leaked in plan"
    );

    // Override asking only for STRATEGY (which has only BENCHMARK, zero TRAINING) -> 422 NO_CONTENT_FOR_OVERRIDE, parent unchanged!
    let (st_ov_empty, ov_empty) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/override"),
        &pro.secret,
        Some(json!({"commandKey":"ov-empty","skills":["STRATEGY"]})),
    )
    .await;
    assert_eq!(st_ov_empty, StatusCode::UNPROCESSABLE_ENTITY, "{ov_empty}");
    assert_eq!(ov_empty["error"]["code"], "NO_CONTENT_FOR_OVERRIDE");

    // Override asking for TACTICS + DECISION -> 201 child referencing parent with PLAYER_OVERRIDE reason!
    let (st_ov, ov_body) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/override"),
        &pro.secret,
        Some(json!({"commandKey":"ov-ok","skills":["TACTICS"],"depths":["DECISION"]})),
    )
    .await;
    assert_eq!(st_ov, StatusCode::CREATED, "{ov_body}");
    assert_eq!(ov_body["parentPlanId"], plan_id);
    assert!(ov_body.get("allocation").is_none() && ov_body.get("reasons").is_none());
    assert_eq!(
        ov_body["override"],
        json!({"skills": ["TACTICS"], "depths": ["DECISION"], "difficultyBand": null})
    );
    let ov_plan_id = ov_body["planId"].as_str().unwrap();
    let ov_stored: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(ov_plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ov_stored[0]["kind"], "FIXED");
    assert_eq!(ov_stored[0]["itemId"], "t-1");
    assert!(
        ov_stored[0]["reasons"]
            .to_string()
            .contains("PLAYER_OVERRIDE")
    );

    // Erasure cleans parent & child session_plans safely (`NOT EXISTS child`)!
    sqlx::query("INSERT INTO c2gm.erasure_jobs(erasure_id, owner_kind, owner_id, target_account_id, target_principals, state) VALUES('erase-pl','ACCOUNT','acct-plan-pro','acct-plan-pro',$1,'PENDING_DELETE')")
        .bind(json!([pro.principal_id]))
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(process_pending_erasures(&pool, 100).await.unwrap(), 1);
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.session_plans WHERE principal_id=$1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(left, 0);

    drop_db(pool, &db_name).await;
}
