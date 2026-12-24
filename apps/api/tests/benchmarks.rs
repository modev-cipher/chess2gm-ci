use std::collections::BTreeMap;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies,
    audit::stage::{end_exhausted_jobs_with_limit, reconcile_ended_jobs_with_limit},
    billing::entitlements::recompute_account_entitlement,
    erasure::process_pending_erasures,
    router,
    settings::{self, SettingsSpec},
    storage::{
        Repository,
        benchmarks::{abandon_expired_benchmarks, build_forms},
        exposures::{ExposureSource, ShownBoard, record_shown},
        migrate,
        sessions::{BlockKind, open_session},
    },
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const POS_T1: &str = "7k/8/8/8/8/8/P3Q3/4K3 w - - 0 1";
const POS_T2: &str = "7k/8/8/8/8/8/1P2Q3/4K3 w - - 0 1";
const POS_T3: &str = "7k/8/8/8/8/8/2P1Q3/4K3 w - - 0 1";
const POS_E1: &str = "7k/8/8/8/8/8/4R3/4K3 w - - 0 1";
const POS_E2: &str = "7k/8/8/8/8/8/P3R3/4K3 w - - 0 1";
const POS_E3: &str = "7k/8/8/8/8/8/1P2R3/4K3 w - - 0 1";
const POS_STRAT_ORPHAN: &str = "7k/8/8/8/8/8/4B3/4K3 w - - 0 1";
const POS_TRAIN: &str = "7k/8/8/8/8/8/4N3/4K3 w - - 0 1";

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
    sqlx::query(
        "INSERT INTO c2gm.account_principals(principal_id, account_id, role)
         VALUES($1, $2, 'PRIMARY')
         ON CONFLICT DO NOTHING",
    )
    .bind(principal_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1, $2, 'PRO', 'test pro benchmark', clock_timestamp() + interval '30 days')",
    )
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
async fn seed_bench_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    fen: &str,
    skill: &str,
    band: i32,
    pool_name: &str,
    rights_tag: &str,
    deep_analysis: bool,
    status: &str,
) -> String {
    let pkey = position_key(fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{\"source\":\"test\"}'::jsonb, $4, $5)",
    )
    .bind(pos_id)
    .bind(fen)
    .bind(json!({"startFen": fen, "moves": [], "completeness": "PARTIAL"}))
    .bind(rights_tag)
    .bind(&pkey)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag)
         VALUES($1, $2, $3, $4)",
    )
    .bind(item_id)
    .bind(pool_name)
    .bind(if rights_tag == "SYNTHETIC" {
        json!({"kind": "SYNTHETIC"})
    } else {
        json!({"kind": "PUBLIC"})
    })
    .bind(rights_tag)
    .execute(pool)
    .await
    .unwrap();

    let ev_id = format!("{item_id}-v1");
    let (depth, truth_src, policy, rubric) = if deep_analysis {
        (
            "DEEP_ANALYSIS",
            "RUBRIC",
            "DEFERRED",
            json!({
                "kind": "RUBRIC",
                "key": { "accepted": ["e1f1"], "explanation": "king step" }
            }),
        )
    } else {
        (
            "DECISION",
            "PREPARED_SOLUTION",
            "DEFERRED",
            json!({
                "kind": "PREPARED_SOLUTION",
                "move": "e2e7",
                "keyReply": null,
                "verification": {
                    "verificationId": format!("ver-{item_id}"),
                    "manifestSha256": MANIFEST_1,
                    "depth": 12,
                    "marginCp": 150,
                    "readings": []
                },
                "explanation": "mate or win"
            }),
        )
    };
    let prompt = json!({
        "question": "Find best continuation",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES($1, $2, $3, $4, $5, $6, 1, $7, 'tactic-theme', $8, $9, $10, 'SINGLE', 'ONE_PLY', $11, 'EXACT_POSITION', true, 'NEXT_MOVE', $12)",
    )
    .bind(&ev_id)
    .bind(pos_id)
    .bind(rubric)
    .bind(status)
    .bind(VERIFY_SHA)
    .bind(item_id)
    .bind(skill)
    .bind(depth)
    .bind(truth_src)
    .bind(policy)
    .bind(band)
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();
    ev_id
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
    let payload = if let Some(b) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(b.to_string())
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
    let val = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, val)
}

fn one_ply_snapshot(run_id: &str, pos_id: &str, fen: &str, mv: &str, mode: &str) -> String {
    let cur_fen = replay(&ReplayRequest {
        root_fen: fen.to_owned(),
        moves: vec![mv.to_owned()],
    })
    .unwrap()
    .last_legal_fen;
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": mode,
        "drill": "NEXT_MOVE",
        "lifecycle": "SUBMITTED",
        "rootFen": fen,
        "history": { "startFen": fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1200,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null,
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": mode, "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": fen,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": mode, "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": cur_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        }
    })
    .to_string()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn benchmark_guards_forms_barrier_recovery_close_and_comparability() {
    let (pool, db_name) = isolated_db("bench_t032").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{\"v\":1}'::jsonb)")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();

    // Seed PRO player and FREE guest.
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-pro-1").await;
    let free = repo.create_guest(30).await.unwrap();

    // Seed benchmark items: 2 TACTICS (keyed), 2 ENDGAME (deep analysis), 1 STRATEGY orphan, 1 TRAINING item.
    let ev_t1 = seed_bench_item(
        &pool,
        "b-t1",
        "bp-t1",
        POS_T1,
        "TACTICS",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _ev_t2 = seed_bench_item(
        &pool,
        "b-t2",
        "bp-t2",
        POS_T2,
        "TACTICS",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _ev_e1 = seed_bench_item(
        &pool,
        "b-e1",
        "bp-e1",
        POS_E1,
        "ENDGAME",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        true,
        "VALIDATED",
    )
    .await;
    let _ev_e2 = seed_bench_item(
        &pool,
        "b-e2",
        "bp-e2",
        POS_E2,
        "ENDGAME",
        2,
        "BENCHMARK",
        "USABLE",
        true,
        "VALIDATED",
    )
    .await;
    let _ev_orphan = seed_bench_item(
        &pool,
        "b-s1",
        "bp-s1",
        POS_STRAT_ORPHAN,
        "STRATEGY",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let ev_train = seed_bench_item(
        &pool,
        "tr-1",
        "tp-1",
        POS_TRAIN,
        "TACTICS",
        2,
        "TRAINING",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;

    // 1. `T-032-01` DB guards on training_blocks & runs.
    let mut tx = pool.begin().await.unwrap();
    open_session(
        &mut tx,
        "blk-guard",
        &pro.principal_id,
        BlockKind::Benchmark,
        None,
    )
    .await
    .unwrap();
    assert!(sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,block_id,purpose,review_policy,counts_toward_mastery) VALUES('bad-1',$1,'bp-t1',$2,'STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','blk-guard','BENCHMARK','DEFERRED',true)")
        .bind(&pro.principal_id).bind(&ev_t1).execute(&mut *tx).await.is_err());
    tx.rollback().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    open_session(
        &mut tx,
        "blk-guard",
        &pro.principal_id,
        BlockKind::Benchmark,
        None,
    )
    .await
    .unwrap();
    assert!(sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,block_id,purpose,review_policy,counts_toward_mastery) VALUES('bad-2',$1,'tp-1',$2,'STANDARD','NEXT_MOVE','FIRST_EXPOSURE','blk-guard','PRACTICE','DEFERRED',true)")
        .bind(&pro.principal_id).bind(&ev_train).execute(&mut *tx).await.is_err());
    tx.rollback().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    assert!(sqlx::query("INSERT INTO c2gm.runs(run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,purpose,review_policy,counts_toward_mastery) VALUES('bad-3',$1,'bp-t1',$2,'STANDARD','NEXT_MOVE','FIRST_EXPOSURE','BENCHMARK','DEFERRED',true)")
        .bind(&pro.principal_id).bind(&ev_t1).execute(&mut *tx).await.is_err());
    tx.rollback().await.unwrap();

    // 2. `T-032-02` Form builder & guards.
    let report = build_forms(&pool, "m6-v1", None, None, false)
        .await
        .unwrap();
    assert_eq!(report.forms_created.len(), 2, "{report:?}");
    assert_eq!(report.unfilled.len(), 1);
    assert_eq!(
        report.unfilled[0].available_by_skill.get("STRATEGY"),
        Some(&1)
    );

    // Training item cannot enter benchmark_form_items; duplicate item cannot enter a second form.
    let dup_form_res = sqlx::query("INSERT INTO c2gm.benchmark_form_items(form_id, item_id, exercise_version_id, ordinal) VALUES($1, 'b-t1', $2, 99)")
        .bind(&report.forms_created[0].form_id).bind(&ev_t1).execute(&pool).await;
    assert!(dup_form_res.is_err());
    let train_form_res = sqlx::query("INSERT INTO c2gm.benchmark_form_items(form_id, item_id, exercise_version_id, ordinal) VALUES($1, 'tr-1', $2, 99)")
        .bind(&report.forms_created[0].form_id).bind(&ev_train).execute(&pool).await;
    assert!(train_form_res.is_err());

    // Zero interval for immediate retest testing, 100% share check later in second block.
    let spec = SettingsSpec {
        benchmark_min_interval_days: 0,
        ..Default::default()
    };
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Allow immediate retest in test")
        .await
        .unwrap();
    drop(conn);

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // FREE account refused with 402 PAYMENT_REQUIRED.
    let (st_free, _) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &free.secret,
        Some(json!({"commandKey":"f1","mode":"STANDARD"})),
    )
    .await;
    assert_eq!(st_free, StatusCode::PAYMENT_REQUIRED);

    // Capture GET /api/progression baseline bytes before opening benchmark!
    let (st_p0, val_p0) = req(&app, Method::GET, "/api/progression", &pro.secret, None).await;
    assert_eq!(st_p0, StatusCode::OK);

    // 3. Open first benchmark (`T-032-03`): returns item 1 ONLY, 1 run, 1 exposure; replay is idempotent.
    let (st_start, start_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-1","mode":"STANDARD","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_start, StatusCode::CREATED, "{start_body}");
    let blk1 = start_body["session"]["blockId"]
        .as_str()
        .unwrap()
        .to_owned();
    let run1 = start_body["run"]["runId"].as_str().unwrap().to_owned();
    let pos1 = start_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let fen1 = start_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();

    let (st_start_dup, start_dup_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-1","mode":"STANDARD","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_start_dup, StatusCode::CREATED);
    assert_eq!(start_dup_body, start_body);

    let runs_after_start: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.runs WHERE block_id = $1")
            .bind(&blk1)
            .fetch_one(&pool)
            .await
            .unwrap();
    let exposures_after_start: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.exposures WHERE principal_id = $1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(runs_after_start, 1);
    assert_eq!(exposures_after_start, 1);

    // Calling next before answering returns same item 1 and adds zero runs/exposures.
    let (st_next_early, next_early_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk1}/next"),
        &pro.secret,
        Some(json!({"commandKey":"early-next-1"})),
    )
    .await;
    assert_eq!(st_next_early, StatusCode::OK);
    assert_eq!(next_early_body["run"]["runId"], run1);
    let runs_after_early: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.runs WHERE block_id = $1")
            .bind(&blk1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(runs_after_early, 1);

    // Submit answer to item 1 (either keyed or deep-analysis, check BOTH in sequence!):
    // Verify operational view on /review and /receipt, help/give-up refused, progression unchanged!
    let mv1 = if pos1.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_sub1, sub1_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run1}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "bsub-1",
            "idempotencyKey": "bkey-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&run1, &pos1, &fen1, mv1, "STANDARD")
        })),
    )
    .await;
    assert_eq!(st_sub1, StatusCode::ACCEPTED, "{sub1_body}");
    assert!(sub1_body.get("decision").is_none() && sub1_body.get("faults").is_none());

    // Second submission on same benchmark run refused with 409!
    let (st_sub1_dup2, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run1}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "bsub-1b",
            "idempotencyKey": "bkey-1b",
            "expectedPreviousSubmissionId": "bsub-1",
            "snapshot": one_ply_snapshot(&run1, &pos1, &fen1, mv1, "STANDARD")
        })),
    )
    .await;
    assert_eq!(st_sub1_dup2, StatusCode::CONFLICT);

    // Review & Receipt return operational view only while session open!
    let (st_rev1, rev1_body) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run1}/review"),
        &pro.secret,
        None,
    )
    .await;
    let (st_rc1, rc1_body) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run1}/receipt"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_rev1, StatusCode::OK);
    assert_eq!(st_rc1, StatusCode::OK);
    assert_eq!(rev1_body["stage"], "AUDITING");
    assert_eq!(rc1_body["stage"], "AUDITING");
    assert!(!rev1_body.to_string().contains("explanation"));
    assert!(!rev1_body.to_string().contains("GIVE_UP"));

    // Help & Give-Up refused with 409!
    let (st_gu, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run1}/give-up"),
        &pro.secret,
        Some(json!({"commandKey":"gu1"})),
    )
    .await;
    let (st_help, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run1}/help"),
        &pro.secret,
        Some(json!({"commandKey":"hp1","expectedSubmissionId":"bsub-1","tier":"PINPOINT"})),
    )
    .await;
    assert_eq!(st_gu, StatusCode::CONFLICT);
    assert_eq!(st_help, StatusCode::CONFLICT);

    // Progression is byte-identical during open benchmark!
    let (st_p_mid, val_p_mid) = req(&app, Method::GET, "/api/progression", &pro.secret, None).await;
    assert_eq!(st_p_mid, StatusCode::OK);
    assert_eq!(val_p_mid, val_p0);

    // Next serves item 2!
    let (st_next2, next2_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk1}/next"),
        &pro.secret,
        Some(json!({"commandKey":"next-2"})),
    )
    .await;
    assert_eq!(st_next2, StatusCode::OK);
    assert_eq!(next2_body["done"], false);
    let run2 = next2_body["run"]["runId"].as_str().unwrap().to_owned();
    let pos2 = next2_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let fen2 = next2_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let mv2 = if pos2.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };

    let (st_sub2, sub2_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run2}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "bsub-2",
            "idempotencyKey": "bkey-2",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&run2, &pos2, &fen2, mv2, "STANDARD")
        })),
    )
    .await;
    assert_eq!(st_sub2, StatusCode::ACCEPTED, "{sub2_body}");

    let (st_next3, next3_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk1}/next"),
        &pro.secret,
        Some(json!({"commandKey":"next-3"})),
    )
    .await;
    assert_eq!(st_next3, StatusCode::OK);
    assert_eq!(next3_body["done"], true);

    // Request close BEFORE deep-analysis audit resolves -> 202 CLOSING_PENDING_AUDITS!
    let (st_close_wait, close_wait_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk1}/close"),
        &pro.secret,
        Some(json!({"commandKey":"close-1","abandoned":false})),
    )
    .await;
    assert_eq!(st_close_wait, StatusCode::ACCEPTED, "{close_wait_body}");
    assert_eq!(close_wait_body["state"], "CLOSING_PENDING_AUDITS");

    // Simulate lease exhaustion on the deep-analysis benchmark run -> recovery queued atomically in `end_exhausted_jobs_with_limit`, then complete recovery audit -> closes block & writes BASELINE result!
    let _deep_run_id = if pos1.starts_with("bp-e") {
        &run1
    } else {
        &run2
    };
    let deep_sub_id = if pos1.starts_with("bp-e") {
        "bsub-1"
    } else {
        "bsub-2"
    };
    let (init_job_id, max_attempts): (String, i32) = sqlx::query_as(
        "SELECT job_id::text, max_attempts FROM c2gm.audit_jobs WHERE submission_id=$1",
    )
    .bind(deep_sub_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    for _ in 0..max_attempts {
        let (claimed, _): (String, i64) =
            sqlx::query_as("SELECT job_id::text, lease_token FROM c2gm.claim_job('w-exhaust', 60)")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(claimed, init_job_id);
        sqlx::query(
            "UPDATE c2gm.audit_jobs SET lease_until = clock_timestamp() - interval '10 seconds' WHERE job_id=$1",
        )
        .bind(&claimed)
        .execute(&pool)
        .await
        .unwrap();
    }
    let ended = end_exhausted_jobs_with_limit(&pool, 10, 2).await.unwrap();
    assert_eq!(ended, 1);

    // Verify RECOVERY job started inside that same transaction, and block is STILL open!
    let rec_job_id: String = sqlx::query_scalar(
        "SELECT job_id::text FROM c2gm.audit_jobs WHERE submission_id=$1 AND kind='RECOVERY' AND state='QUEUED'",
    )
    .bind(deep_sub_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let still_open: bool =
        sqlx::query_scalar("SELECT closed_at IS NULL FROM c2gm.training_blocks WHERE block_id=$1")
            .bind(&blk1)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(still_open);

    // Complete recovery job as COMPLETE full score -> reconcile_ended_jobs closes session & publishes BASELINE!
    let (claimed_rec, lease_token): (String, i64) =
        sqlx::query_as("SELECT job_id::text, lease_token FROM c2gm.claim_job('w-rec', 60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(claimed_rec, rec_job_id);
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE', result='{}', accepted_lease_token=$2 WHERE job_id=$1",
    )
    .bind(&claimed_rec)
    .bind(lease_token)
    .execute(&pool)
    .await
    .unwrap();
    let sealed: bool = sqlx::query_scalar("SELECT c2gm.seal_plan($1, 'w-rec', $2, $3)")
        .bind(&claimed_rec)
        .bind(lease_token)
        .bind("e".repeat(64))
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(sealed);
    let rec_audit_id = format!("aud-{deep_sub_id}");
    sqlx::query("SELECT c2gm.finish_audit($1, 'w-rec', $2, $3, 'COMPLETE', '[]'::jsonb, $4, $5, NULL)")
        .bind(&claimed_rec)
        .bind(lease_token)
        .bind(&rec_audit_id)
        .bind(json!({
            "rubricId": "bench-rubric",
            "rubricVersion": "1",
            "maxBasePoints": 2.0,
            "basePoints": 2.0,
            "bonusPoints": 0.0,
            "coveredBranches": 1,
            "totalBranches": 1
        }))
        .bind(json!({"decision":"FULL","coverage":{"required":["main"],"assessed":["main"]},"familyResults":{}}))
        .execute(&pool)
        .await
        .unwrap();
    let reconciled = reconcile_ended_jobs_with_limit(&pool, 10, 2).await.unwrap();
    assert!(reconciled >= 1);

    // Block is now closed, progression changed, and receipt is available after close!
    let (st_p1, val_p1) = req(&app, Method::GET, "/api/progression", &pro.secret, None).await;
    assert_eq!(st_p1, StatusCode::OK);
    assert_ne!(val_p1, val_p0);
    let (st_rc_after, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run1}/receipt"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_rc_after, StatusCode::OK);

    // Check status & baseline result!
    let (st_stat1, stat1) = req(
        &app,
        Method::GET,
        "/api/benchmarks/status",
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_stat1, StatusCode::OK);
    assert_eq!(stat1["baselineExists"], true);
    assert_eq!(stat1["unseenFormAvailable"], true);

    let (st_res1, res1) = req(
        &app,
        Method::GET,
        "/api/benchmarks/results",
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_res1, StatusCode::OK);
    assert_eq!(res1["results"][0]["kind"], "BASELINE");
    assert!(
        res1["results"][0]["labels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "positions not shown before on chess2gm")
    );
    // Does not contain "playing strength" claim as active label
    assert!(
        !res1["results"][0]["labels"]
            .to_string()
            .contains("playing strength")
    );

    // 4. Second form under GUIDED -> RETEST, NOT comparableWith STANDARD baseline (`T-032-06`)!
    let (st_s2, s2_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-2","mode":"GUIDED","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_s2, StatusCode::CREATED);
    let blk2 = s2_body["session"]["blockId"].as_str().unwrap().to_owned();
    let r2_1 = s2_body["run"]["runId"].as_str().unwrap().to_owned();
    let p2_1 = s2_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f2_1 = s2_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m2_1 = if p2_1.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_sub2_1, _) = req(
        &app, Method::POST, &format!("/api/runs/{r2_1}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b2-s1","idempotencyKey":"b2-k1","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r2_1,&p2_1,&f2_1,m2_1,"GUIDED")})),
    ).await;
    assert_eq!(st_sub2_1, StatusCode::ACCEPTED);

    let (_, n2_2) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk2}/next"),
        &pro.secret,
        Some(json!({"commandKey":"b2-n2"})),
    )
    .await;
    let r2_2 = n2_2["run"]["runId"].as_str().unwrap().to_owned();
    let p2_2 = n2_2["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f2_2 = n2_2["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m2_2 = if p2_2.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_sub2_2, _) = req(
        &app, Method::POST, &format!("/api/runs/{r2_2}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b2-s2","idempotencyKey":"b2-k2","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r2_2,&p2_2,&f2_2,m2_2,"GUIDED")})),
    ).await;
    assert_eq!(st_sub2_2, StatusCode::ACCEPTED);

    // Fail deep-analysis item in block 2 with recovery limit = 0 -> NOT_ASSESSED -> makes ENDGAME skill share 0 < 0.75 -> INCOMPLETE!
    let deep2_sub = if p2_1.starts_with("bp-e") {
        "b2-s1"
    } else {
        "b2-s2"
    };
    let (claimed_fail, fail_tok): (String, i64) =
        sqlx::query_as("SELECT job_id::text, lease_token FROM c2gm.claim_job('w-fail', 60)")
            .fetch_one(&pool)
            .await
            .unwrap();
    let job_sub: String =
        sqlx::query_scalar("SELECT submission_id::text FROM c2gm.audit_jobs WHERE job_id=$1")
            .bind(&claimed_fail)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(job_sub, deep2_sub);
    sqlx::query("SELECT c2gm.finish_audit($1, 'w-fail', $2, 'aud-b2-fail', 'FAILED', '[]'::jsonb, NULL, '{}'::jsonb, NULL)")
        .bind(&claimed_fail)
        .bind(fail_tok)
        .execute(&pool)
        .await
        .unwrap();
    // recovery_limit = 0 marks NOT_ASSESSED + CLOSED_NOT_ASSESSED!
    let rec2 = reconcile_ended_jobs_with_limit(&pool, 10, 0).await.unwrap();
    assert!(rec2 >= 1);

    let (st_close2, close2_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk2}/close"),
        &pro.secret,
        Some(json!({"commandKey":"close-2","abandoned":false})),
    )
    .await;
    assert_eq!(st_close2, StatusCode::OK, "{close2_body}");
    assert_eq!(
        close2_body["result"]["kind"], "INCOMPLETE",
        "Thin skill share below benchmarkMinAssessedShare must be INCOMPLETE"
    );

    // No unseen form remains -> 409 NO_FORM_AVAILABLE and status retestAllowedNow = false!
    let (st_none, none_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-3","mode":"STANDARD"})),
    )
    .await;
    assert_eq!(st_none, StatusCode::CONFLICT, "{none_body}");
    assert_eq!(none_body["error"]["code"], "NO_FORM_AVAILABLE");

    let (_, stat2) = req(
        &app,
        Method::GET,
        "/api/benchmarks/status",
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(stat2["unseenFormAvailable"], false);
    assert_eq!(stat2["retestAllowedNow"], false);

    // 5. Build one more matched form and test repeat exposure + withdrawal + abandonment + comparability!
    let ev_t3 = seed_bench_item(
        &pool,
        "b-t3",
        "bp-t3",
        POS_T3,
        "TACTICS",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _ev_e3 = seed_bench_item(
        &pool,
        "b-e3",
        "bp-e3",
        POS_E3,
        "ENDGAME",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let f3_rep = build_forms(
        &pool,
        "m6-v1",
        Some(2),
        Some(BTreeMap::from([
            ("TACTICS".into(), 1),
            ("ENDGAME".into(), 1),
        ])),
        true,
    )
    .await
    .unwrap();
    assert_eq!(f3_rep.forms_created.len(), 1);

    // Same STANDARD + DESKTOP retest -> comparableWith INCLUDES first BASELINE!
    let (st_s3, s3_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-4","mode":"STANDARD","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_s3, StatusCode::CREATED);
    let blk3 = s3_body["session"]["blockId"].as_str().unwrap().to_owned();
    let r3_1 = s3_body["run"]["runId"].as_str().unwrap().to_owned();
    let p3_1 = s3_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f3_1 = s3_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m3_1 = if p3_1 == "bp-t3" { "e2e7" } else { "e1f1" };
    req(&app, Method::POST, &format!("/api/runs/{r3_1}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b3-s1","idempotencyKey":"b3-k1","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r3_1,&p3_1,&f3_1,m3_1,"STANDARD")}))).await;

    // Between item 1 and item 2, suppose the other board is shown in a practice review -> counts as REPEAT_EXPOSURE on next!
    let other_fen = if p3_1 == "bp-t3" { POS_E3 } else { POS_T3 };
    let mut tx_ex = pool.begin().await.unwrap();
    record_shown(
        &mut tx_ex,
        &pro.principal_id,
        &[ShownBoard {
            root_fen: other_fen,
            lines: &[],
        }],
        ExposureSource::Review,
    )
    .await
    .unwrap();
    tx_ex.commit().await.unwrap();

    let (_, n3_2) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk3}/next"),
        &pro.secret,
        Some(json!({"commandKey":"b3-n2"})),
    )
    .await;
    let r3_2 = n3_2["run"]["runId"].as_str().unwrap().to_owned();
    let p3_2 = n3_2["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f3_2 = n3_2["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let origin_r3_2: String =
        sqlx::query_scalar("SELECT analysis_origin FROM c2gm.runs WHERE run_id=$1")
            .bind(&r3_2)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(origin_r3_2, "REPEAT_EXPOSURE");
    req(&app, Method::POST, &format!("/api/runs/{r3_2}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b3-s2","idempotencyKey":"b3-k2","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r3_2,&p3_2,&f3_2,"e1f1","STANDARD")}))).await;
    let (_, close3) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk3}/close"),
        &pro.secret,
        Some(json!({"commandKey":"c3","abandoned":false})),
    )
    .await;
    assert_eq!(
        close3["result"]["kind"], "INCOMPLETE",
        "Repeat > 0 must mark INCOMPLETE"
    );

    // Two complete STANDARD sessions produce symmetric `comparableWith`,
    // whereas GUIDED has none, AND withdrawing member 2 returns `409 FORM_RETIRED` on `/next`!
    let _ev_t4 = seed_bench_item(
        &pool,
        "b-t4",
        "bp-t4",
        "7k/8/8/8/8/8/P1P1Q3/4K3 w - - 0 1",
        "TACTICS",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _ev_e4 = seed_bench_item(
        &pool,
        "b-e4",
        "bp-e4",
        "7k/8/8/8/8/8/P1P1R3/4K3 w - - 0 1",
        "ENDGAME",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _f4 = build_forms(
        &pool,
        "m6-v1",
        Some(2),
        Some(BTreeMap::from([
            ("TACTICS".into(), 1),
            ("ENDGAME".into(), 1),
        ])),
        true,
    )
    .await
    .unwrap();
    let (st_s4, s4_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-5","mode":"STANDARD","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_s4, StatusCode::CREATED);
    let blk4 = s4_body["session"]["blockId"].as_str().unwrap().to_owned();
    let r4_1 = s4_body["run"]["runId"].as_str().unwrap().to_owned();
    let p4_1 = s4_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f4_1 = s4_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m4_1 = if p4_1.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_s4_1, b4_1) = req(&app, Method::POST, &format!("/api/runs/{r4_1}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b4-s1","idempotencyKey":"b4-k1","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r4_1,&p4_1,&f4_1,m4_1,"STANDARD")}))).await;
    assert_eq!(st_s4_1, StatusCode::ACCEPTED, "{b4_1}");
    let (_, n4_2) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk4}/next"),
        &pro.secret,
        Some(json!({"commandKey":"b4-n2"})),
    )
    .await;
    let r4_2 = n4_2["run"]["runId"].as_str().unwrap().to_owned();
    let p4_2 = n4_2["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f4_2 = n4_2["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m4_2 = if p4_2.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_s4_2, b4_2) = req(&app, Method::POST, &format!("/api/runs/{r4_2}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b4-s2","idempotencyKey":"b4-k2","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r4_2,&p4_2,&f4_2,m4_2,"STANDARD")}))).await;
    assert_eq!(st_s4_2, StatusCode::ACCEPTED, "{b4_2}");

    let (_, close4) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk4}/close"),
        &pro.secret,
        Some(json!({"commandKey":"c4","abandoned":false})),
    )
    .await;
    assert_eq!(close4["result"]["kind"], "RETEST");
    let (_, res_cmp) = req(
        &app,
        Method::GET,
        "/api/benchmarks/results",
        &pro.secret,
        None,
    )
    .await;
    let arr = res_cmp["results"].as_array().unwrap();
    let base_res = arr.iter().find(|v| v["kind"] == "BASELINE").unwrap();
    let ret_res = arr.iter().find(|v| v["kind"] == "RETEST").unwrap();
    assert_eq!(base_res["comparableWith"], json!([ret_res["resultId"]]));
    assert_eq!(ret_res["comparableWith"], json!([base_res["resultId"]]));

    // Withdrawing member 2 mid-session via superseding version -> /next refuses with 409 FORM_RETIRED!
    let _ev_t5 = seed_bench_item(
        &pool,
        "b-t5",
        "bp-t5",
        "7k/8/8/8/8/8/PP2Q3/4K3 w - - 0 1",
        "TACTICS",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let _ev_e5 = seed_bench_item(
        &pool,
        "b-e5",
        "bp-e5",
        "7k/8/8/8/8/8/PP2R3/4K3 w - - 0 1",
        "ENDGAME",
        2,
        "BENCHMARK",
        "SYNTHETIC",
        false,
        "VALIDATED",
    )
    .await;
    let f5_rep = build_forms(
        &pool,
        "m6-v1",
        Some(2),
        Some(BTreeMap::from([
            ("TACTICS".into(), 1),
            ("ENDGAME".into(), 1),
        ])),
        true,
    )
    .await
    .unwrap();
    let f5_id = &f5_rep.forms_created[0].form_id;
    let (st_s5, s5_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro.secret,
        Some(json!({"commandKey":"bench-start-6","mode":"STANDARD","deviceClass":"DESKTOP"})),
    )
    .await;
    assert_eq!(st_s5, StatusCode::CREATED);
    let blk5 = s5_body["session"]["blockId"].as_str().unwrap().to_owned();
    let r5_1 = s5_body["run"]["runId"].as_str().unwrap().to_owned();
    let p5_1 = s5_body["run"]["position"]["positionId"]
        .as_str()
        .unwrap()
        .to_owned();
    let f5_1 = s5_body["run"]["position"]["rootFen"]
        .as_str()
        .unwrap()
        .to_owned();
    let m5_1 = if p5_1.starts_with("bp-t") {
        "e2e7"
    } else {
        "e1f1"
    };
    let (st_s5_1, b5_1) = req(&app, Method::POST, &format!("/api/runs/{r5_1}/submissions"), &pro.secret,
        Some(json!({"submissionId":"b5-s1","idempotencyKey":"b5-k1","expectedPreviousSubmissionId":null,"snapshot":one_ply_snapshot(&r5_1,&p5_1,&f5_1,m5_1,"STANDARD")}))).await;
    assert_eq!(st_s5_1, StatusCode::ACCEPTED, "{b5_1}");
    let (item2_id, item2_pos, item2_ev, item2_skill, item2_band, item2_drill): (String, String, String, String, i32, String) = sqlx::query_as(
        "SELECT bfi.item_id::text, ev.position_id::text, bfi.exercise_version_id::text, ev.skill, ev.difficulty_band::integer, ev.drill
         FROM c2gm.benchmark_form_items bfi
         JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
         WHERE bfi.form_id=$1 AND bfi.ordinal=2",
    )
    .bind(f5_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt, withdrawn_from
         ) VALUES($1, $2, '{\"kind\":\"RUBRIC\",\"key\":{\"accepted\":[\"e1f1\"],\"explanation\":\"x\"}}'::jsonb, 'DRAFT', $3, $4, 2, $5, 'tactic-theme', 'DECISION', 'RUBRIC', 'DEFERRED', 'SINGLE', 'ONE_PLY', $6, 'EXACT_POSITION', true, $7, '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb, $8)",
    )
    .bind(format!("{item2_id}-v2"))
    .bind(&item2_pos)
    .bind(VERIFY_SHA)
    .bind(&item2_id)
    .bind(&item2_skill)
    .bind(item2_band)
    .bind(&item2_drill)
    .bind(&item2_ev)
    .execute(&pool)
    .await
    .unwrap();
    let (st_retired, retired_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk5}/next"),
        &pro.secret,
        Some(json!({"commandKey":"b5-n2"})),
    )
    .await;
    assert_eq!(st_retired, StatusCode::CONFLICT, "{retired_body}");
    assert_eq!(retired_body["error"]["code"], "FORM_RETIRED");
    let (st_ab5, ab5_body) = req(
        &app,
        Method::POST,
        &format!("/api/benchmarks/{blk5}/close"),
        &pro.secret,
        Some(json!({"commandKey":"b5-c","abandoned":true})),
    )
    .await;
    assert_eq!(st_ab5, StatusCode::OK);
    assert_eq!(ab5_body["result"]["kind"], "INCOMPLETE");
    assert_eq!(ab5_body["result"]["servedMembers"], 1);
    assert!(ab5_body["result"]["figures"].is_null());

    // Verify abandon_expired_benchmarks and erasure work cleanly!
    // Create one open session under another PRO user and expire it.
    let pro2 = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro2.principal_id, "acct-pro-2").await;
    let (st_p2s, p2s_body) = req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &pro2.secret,
        Some(json!({"commandKey":"p2-s1","mode":"STANDARD","deviceClass":"MOBILE"})),
    )
    .await;
    assert_eq!(st_p2s, StatusCode::CREATED);
    let blk_exp = p2s_body["session"]["blockId"].as_str().unwrap().to_owned();
    let now_future_ms = 4_102_444_800_000i64; // year 2100
    let ab_count = abandon_expired_benchmarks(&pool, Some(now_future_ms), 10)
        .await
        .unwrap();
    assert_eq!(ab_count, 1);
    let ab_fig: Option<Value> =
        sqlx::query_scalar("SELECT figures FROM c2gm.benchmark_results WHERE block_id=$1")
            .bind(&blk_exp)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        ab_fig.is_none(),
        "Abandoned benchmark must have NULL figures"
    );

    // Erase pro1 & run process_pending_erasures cleanly!
    sqlx::query("INSERT INTO c2gm.erasure_jobs(erasure_id, owner_kind, owner_id, target_account_id, target_principals, state) VALUES('erase-b1','ACCOUNT','acct-pro-1','acct-pro-1',$1,'PENDING_DELETE')")
        .bind(json!([pro.principal_id]))
        .execute(&pool)
        .await
        .unwrap();
    let erased = process_pending_erasures(&pool, 100).await.unwrap();
    assert_eq!(erased, 1);
    let rem_res: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.benchmark_results WHERE principal_id=$1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(rem_res, 0);

    // Silence unused warning on ev_t3.
    let _ = ev_t3;
    drop_db(pool, &db_name).await;
}

async fn seed_themed_bench_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    fen: &str,
    skill: &str,
    theme: &str,
    band: i32,
) {
    let pkey = position_key(fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{\"source\":\"test\"}'::jsonb, 'SYNTHETIC', $4)",
    )
    .bind(pos_id)
    .bind(fen)
    .bind(json!({"startFen": fen, "moves": [], "completeness": "COMPLETE"}))
    .bind(&pkey)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag)
         VALUES($1, 'BENCHMARK', '{\"sourceId\":\"test\"}'::jsonb, 'SYNTHETIC')",
    )
    .bind(item_id)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES($1, $2, '{\"kind\":\"RUBRIC\"}'::jsonb, 'VALIDATED', $3, $4, 1, $5, $6, 'DECISION', 'RUBRIC', 'DEFERRED', 'SINGLE', 'ONE_PLY', $7, 'EXACT_POSITION', false, 'NEXT_MOVE', '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb)",
    )
    .bind(format!("{item_id}-v1"))
    .bind(pos_id)
    .bind(VERIFY_SHA)
    .bind(item_id)
    .bind(skill)
    .bind(theme)
    .bind(band)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn build_forms_stratifies_themes_balances_sides_and_caps_surplus() {
    let (pool, db_name) = isolated_db("bench_strat").await;

    // 3 items in theme-a + 3 items in theme-b for TACTICS (mix=2), plus 2 ENDGAME (mix=1)
    // yields exactly forms_in_band = 2, with 2 TACTICS items returned as LEFTOVER_UNMATCHED_ITEMS.
    let tactics = [
        ("t-a1", "theme-a", "7k/8/8/8/8/8/P4Q2/4K3 w - - 0 1"),
        ("t-a2", "theme-a", "7k/8/8/8/8/8/1P3Q2/4K3 b - - 0 1"),
        ("t-a3", "theme-a", "7k/8/8/8/8/8/2P2Q2/4K3 w - - 0 1"),
        ("t-b1", "theme-b", "7k/8/8/8/8/8/3P1Q2/4K3 w - - 0 1"),
        ("t-b2", "theme-b", "7k/8/8/8/8/8/4PQ2/4K3 b - - 0 1"),
        ("t-b3", "theme-b", "7k/8/8/8/8/8/5QP1/4K3 b - - 0 1"),
    ];
    for (id, theme, fen) in tactics {
        seed_themed_bench_item(&pool, id, &format!("p-{id}"), fen, "TACTICS", theme, 2).await;
    }
    seed_themed_bench_item(
        &pool,
        "e-1",
        "p-e-1",
        "7k/8/8/8/8/8/P3R3/4K3 w - - 0 1",
        "ENDGAME",
        "rook-endgame",
        2,
    )
    .await;
    seed_themed_bench_item(
        &pool,
        "e-2",
        "p-e-2",
        "7k/8/8/8/8/8/1P2R3/4K3 b - - 0 1",
        "ENDGAME",
        "rook-endgame",
        2,
    )
    .await;

    let report = build_forms(
        &pool,
        "strat-v1",
        Some(2),
        Some(BTreeMap::from([
            ("TACTICS".into(), 2),
            ("ENDGAME".into(), 1),
        ])),
        false,
    )
    .await
    .unwrap();

    assert_eq!(report.forms_created.len(), 2, "{report:?}");
    assert_eq!(report.unfilled.len(), 1, "{report:?}");
    assert_eq!(report.unfilled[0].reason, "LEFTOVER_UNMATCHED_ITEMS");
    assert_eq!(
        report.unfilled[0].available_by_skill.get("TACTICS"),
        Some(&2)
    );
    assert!(
        !report.unfilled[0]
            .available_by_skill
            .contains_key("ENDGAME")
    );

    // Verify each form got 1 item from theme-a, 1 from theme-b, 1W+1B in TACTICS, and |W-B| <= 1 overall.
    let mut all_assigned = std::collections::BTreeSet::new();
    for form in &report.forms_created {
        assert_eq!(form.item_ids.len(), 3);
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT bfi.item_id::text, ev.skill, ev.theme::text, p.root_fen
             FROM c2gm.benchmark_form_items bfi
             JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
             JOIN c2gm.positions p ON p.position_id = ev.position_id
             WHERE bfi.form_id = $1
             ORDER BY bfi.ordinal ASC",
        )
        .bind(&form.form_id)
        .fetch_all(&pool)
        .await
        .unwrap();

        let mut tactics_themes = std::collections::BTreeSet::new();
        let mut t_white = 0usize;
        let mut t_black = 0usize;
        let mut white = 0usize;
        let mut black = 0usize;
        for (item_id, skill, theme, fen) in rows {
            assert!(all_assigned.insert(item_id), "duplicate item across forms");
            let is_white = fen.split_whitespace().nth(1) == Some("w");
            if is_white {
                white += 1;
            } else {
                black += 1;
            }
            if skill == "TACTICS" {
                tactics_themes.insert(theme);
                if is_white {
                    t_white += 1;
                } else {
                    t_black += 1;
                }
            }
        }
        assert_eq!(tactics_themes.len(), 2, "expected both themes in form");
        assert_eq!(
            (t_white, t_black),
            (1, 1),
            "expected balanced TACTICS sides"
        );
        assert!(
            white.abs_diff(black) <= 1,
            "expected balanced overall form sides"
        );
    }
    assert_eq!(all_assigned.len(), 6);

    // Uneven theme distribution (4 in alpha, 1 in beta) for band 3 with mix TACTICS=2, ENDGAME=1.
    for (id, theme, fen) in [
        ("u-a1", "alpha", "6k1/8/8/8/8/8/P4Q2/4K3 w - - 0 1"),
        ("u-a2", "alpha", "6k1/8/8/8/8/8/1P3Q2/4K3 b - - 0 1"),
        ("u-a3", "alpha", "6k1/8/8/8/8/8/2P2Q2/4K3 b - - 0 1"),
        ("u-a4", "alpha", "6k1/8/8/8/8/8/3P1Q2/4K3 w - - 0 1"),
        ("u-b1", "beta", "6k1/8/8/8/8/8/4PQ2/4K3 w - - 0 1"),
    ] {
        seed_themed_bench_item(&pool, id, &format!("p-{id}"), fen, "TACTICS", theme, 3).await;
    }
    seed_themed_bench_item(
        &pool,
        "ue-1",
        "p-ue-1",
        "6k1/8/8/8/8/8/P3R3/4K3 w - - 0 1",
        "ENDGAME",
        "rook-endgame",
        3,
    )
    .await;
    seed_themed_bench_item(
        &pool,
        "ue-2",
        "p-ue-2",
        "6k1/8/8/8/8/8/1P2R3/4K3 b - - 0 1",
        "ENDGAME",
        "rook-endgame",
        3,
    )
    .await;

    let report_uneven = build_forms(
        &pool,
        "strat-uneven-v1",
        Some(3),
        Some(BTreeMap::from([
            ("TACTICS".into(), 2),
            ("ENDGAME".into(), 1),
        ])),
        false,
    )
    .await
    .unwrap();
    assert_eq!(report_uneven.forms_created.len(), 2);
    assert_eq!(report_uneven.unfilled.len(), 1);
    assert_eq!(report_uneven.unfilled[0].reason, "LEFTOVER_UNMATCHED_ITEMS");
    assert_eq!(
        report_uneven.unfilled[0].available_by_skill.get("TACTICS"),
        Some(&1)
    );
    for form in &report_uneven.forms_created {
        assert_eq!(form.item_ids.len(), 3);
    }

    // Regression: [W, W, B] + [W, W, B] sorted by item_id with forms_in_band = 2 must produce (1, 1) on both forms.
    for (id, theme, fen) in [
        ("wwb-a1", "theme-a", "4k3/8/8/8/8/8/P4Q2/4K3 w - - 0 1"),
        ("wwb-a2", "theme-a", "4k3/8/8/8/8/8/1P3Q2/4K3 w - - 0 1"),
        ("wwb-a3", "theme-a", "4k3/8/8/8/8/8/2P2Q2/4K3 b - - 0 1"),
        ("wwb-b1", "theme-b", "4k3/8/8/8/8/8/3P1Q2/4K3 w - - 0 1"),
        ("wwb-b2", "theme-b", "4k3/8/8/8/8/8/4PQ2/4K3 w - - 0 1"),
        ("wwb-b3", "theme-b", "4k3/8/8/8/8/8/5QP1/4K3 b - - 0 1"),
    ] {
        seed_themed_bench_item(&pool, id, &format!("p-{id}"), fen, "TACTICS", theme, 4).await;
    }
    seed_themed_bench_item(
        &pool,
        "wwbe-1",
        "p-wwbe-1",
        "4k3/8/8/8/8/8/P2R4/4K3 w - - 0 1",
        "ENDGAME",
        "rook-endgame",
        4,
    )
    .await;
    seed_themed_bench_item(
        &pool,
        "wwbe-2",
        "p-wwbe-2",
        "4k3/8/8/8/8/8/1PR5/4K3 b - - 0 1",
        "ENDGAME",
        "rook-endgame",
        4,
    )
    .await;
    let report_wwb = build_forms(
        &pool,
        "strat-wwb-v1",
        Some(4),
        Some(BTreeMap::from([
            ("TACTICS".into(), 2),
            ("ENDGAME".into(), 1),
        ])),
        false,
    )
    .await
    .unwrap();
    assert_eq!(report_wwb.forms_created.len(), 2, "{report_wwb:?}");
    for form in &report_wwb.forms_created {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT ev.skill, ev.theme::text, p.root_fen
             FROM c2gm.benchmark_form_items bfi
             JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = bfi.exercise_version_id
             JOIN c2gm.positions p ON p.position_id = ev.position_id
             WHERE bfi.form_id = $1",
        )
        .bind(&form.form_id)
        .fetch_all(&pool)
        .await
        .unwrap();
        let tactics_rows: Vec<_> = rows.iter().filter(|(s, _, _)| s == "TACTICS").collect();
        let themes: std::collections::BTreeSet<_> =
            tactics_rows.iter().map(|(_, t, _)| t.as_str()).collect();
        let w = tactics_rows
            .iter()
            .filter(|(_, _, f)| f.split_whitespace().nth(1) == Some("w"))
            .count();
        let b = tactics_rows
            .iter()
            .filter(|(_, _, f)| f.split_whitespace().nth(1) == Some("b"))
            .count();
        assert_eq!(themes.len(), 2, "expected both themes in form");
        assert_eq!((w, b), (1, 1), "expected (1, 1) balance on [W, W, B] pool");
    }

    drop_db(pool, &db_name).await;
}
