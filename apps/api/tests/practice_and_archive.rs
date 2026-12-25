use std::{path::Path, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies,
    billing::entitlements::recompute_account_entitlement,
    erasure::process_pending_erasures,
    router,
    storage::{Repository, migrate},
};
use chess2gm_contracts::{
    ReplayRequest,
    archive::ArchiveListView,
    views::{ImmediateReviewView, ReceiptView, RunStartView},
};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use tower::ServiceExt;

const EX1_ROOT: &str = "q3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const EX2_ROOT: &str = "7k/8/8/8/8/8/P3Q3/4K3 w - - 0 1";
const EX3_ROOT: &str = "7k/8/8/8/8/8/4R3/4K3 w - - 0 1";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db_name = format!("{prefix}_{:08x}", u32::from_le_bytes(b));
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
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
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

fn app_for(pool: PgPool, repo: Repository) -> Router {
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    })
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = if let Some(v) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let (parts, raw_body) = resp.into_parts();
    let bytes = raw_body.collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (parts.status, parts.headers, json)
}

async fn link_principals_for_test(pool: &PgPool, primary: &str, claimed: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.account_principals(principal_id, account_id, role)
         VALUES($1, $3, 'PRIMARY'), ($2, $3, 'CLAIMED')
         ON CONFLICT DO NOTHING",
    )
    .bind(primary)
    .bind(claimed)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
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
         VALUES($1, $2, 'PRIMARY') ON CONFLICT DO NOTHING",
    )
    .bind(principal_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1, $2, 'PRO', 'test pro', clock_timestamp() + interval '30 days')",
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

async fn seed_immediate_item(
    pool: &PgPool,
    item_id: &str,
    pos_id: &str,
    root_fen: &str,
    best_move: &str,
    skill: &str,
) -> String {
    let pkey = position_key(root_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', $4)
         ON CONFLICT DO NOTHING",
    )
    .bind(pos_id)
    .bind(root_fen)
    .bind(json!({"startFen": root_fen, "moves": [], "completeness": "PARTIAL"}))
    .bind(&pkey)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, source, rights_tag)
         VALUES($1, 'TRAINING', '{}'::jsonb, 'SYNTHETIC')
         ON CONFLICT DO NOTHING",
    )
    .bind(item_id)
    .execute(pool)
    .await
    .unwrap();

    let ev_id = format!("{item_id}-v1");
    let truth = json!({
        "kind": "PREPARED_SOLUTION",
        "move": best_move,
        "keyReply": null,
        "verification": {
            "verificationId": format!("ver-{item_id}"),
            "manifestSha256": VERIFY_SHA,
            "depth": 12,
            "marginCp": 150,
            "readings": []
        },
        "explanation": "Strongest move."
    });
    let prompt = json!({
        "question": "Find best move.",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES($1, $2, $3, 'VALIDATED', $4, $5, 1, $6, 'fork', 'DECISION', 'PREPARED_SOLUTION', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION', true, 'NEXT_MOVE', $7)",
    )
    .bind(&ev_id)
    .bind(pos_id)
    .bind(truth)
    .bind(VERIFY_SHA)
    .bind(item_id)
    .bind(skill)
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();
    ev_id
}

fn one_ply_snapshot(run_id: &str, pos_id: &str, root_fen: &str, mv: &str, mode: &str) -> String {
    let next_fen = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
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
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": mode, "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": mode, "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": next_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1000,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn archive_keyset_paging_barriers_scope_isolation_and_closed_wire() {
    let (pool, db_name) = isolated_db("archive_t017_07").await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let app = app_for(pool.clone(), repo.clone());

    let p1 = repo.create_guest(30).await.unwrap();
    let p2 = repo.create_guest(30).await.unwrap();
    let other = repo.create_guest(30).await.unwrap();

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES('pos-arch', $1, $2, '{}'::jsonb, 'SYNTHETIC', $3)",
    )
    .bind(EX1_ROOT)
    .bind(json!({"startFen": EX1_ROOT, "moves": [], "completeness": "PARTIAL"}))
    .bind(position_key(EX1_ROOT).unwrap())
    .execute(&pool)
    .await
    .unwrap();

    // Open block for p1 (`closed_at IS NULL`).
    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind)
         VALUES('blk-open', $1, 60000, 'TIMED_BLOCK')",
    )
    .bind(&p1.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    // 3 resolved runs for p1 at the EXACT same resolved_at, 1 older resolved run for p2 (linked later),
    // 1 unresolved run for p1, 1 resolved run inside open block for p1, and 1 resolved run for `other`.
    let same_ts = "2026-12-11T10:00:00.123456Z";
    let older_ts = "2026-12-10T09:00:00.000000Z";
    for (run_id, owner, drill, block_id, resolved_ts) in [
        (
            "arch-r-a",
            &p1.principal_id,
            "NEXT_MOVE",
            None,
            Some(same_ts),
        ),
        ("arch-r-b", &p1.principal_id, "MIXED", None, Some(same_ts)),
        (
            "arch-r-c",
            &p1.principal_id,
            "QUESTION",
            None,
            Some(same_ts),
        ),
        ("arch-r-unres", &p1.principal_id, "MIXED", None, None),
        (
            "arch-r-blk",
            &p1.principal_id,
            "TIMED_MIXED_BLOCK",
            Some("blk-open"),
            Some(same_ts),
        ),
        (
            "arch-r-p2",
            &p2.principal_id,
            "FIND_THE_WIN",
            None,
            Some(older_ts),
        ),
        (
            "arch-r-other",
            &other.principal_id,
            "MIXED",
            None,
            Some(same_ts),
        ),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin, block_id)
             VALUES($1, $2, 'pos-arch', 'STANDARD', $3, 'FIRST_EXPOSURE', $4)",
        )
        .bind(run_id)
        .bind(owner)
        .bind(drill)
        .bind(block_id)
        .execute(&pool)
        .await
        .unwrap();

        if let Some(ts) = resolved_ts {
            sqlx::query(
                "INSERT INTO c2gm.resolutions(run_id, outcome, verification_kind, resolved_at)
                 VALUES($1, 'GIVEN_UP', 'GIVE_UP', $2::timestamptz)",
            )
            .bind(run_id)
            .bind(ts)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query("UPDATE c2gm.runs SET state = 'RESOLVED' WHERE run_id = $1")
                .bind(run_id)
                .execute(&pool)
                .await
                .unwrap();
        }
    }

    // Malformed queries -> 400 INVALID_REQUEST.
    for bad_uri in [
        "/api/archive?limit=0",
        "/api/archive?limit=51",
        "/api/archive?limit=abc",
        "/api/archive?unknown=1",
        "/api/archive?cursor=",
        "/api/archive?cursor=not-valid-base64!",
        "/api/archive?cursor=e30", // `{}`
    ] {
        let (st_bad, _, err_bad) = req(&app, Method::GET, bad_uri, &p1.secret, None).await;
        assert_eq!(st_bad, StatusCode::BAD_REQUEST, "{bad_uri}: {err_bad}");
        assert_eq!(err_bad["error"]["code"], "INVALID_REQUEST");
    }

    // Page 1 (`limit=2`) across equal timestamps -> arch-r-c, arch-r-b (excludes unresolved, open block, other, and unlinked p2).
    let (st1, hdr1, page1) = req(&app, Method::GET, "/api/archive?limit=2", &p1.secret, None).await;
    assert_eq!(st1, StatusCode::OK, "{page1}");
    assert_eq!(hdr1[header::CACHE_CONTROL], "no-store");
    let parsed1: ArchiveListView = serde_json::from_value(page1.clone()).unwrap();
    assert_eq!(parsed1.items.len(), 2);
    assert_eq!(parsed1.items[0].run_id, "arch-r-c");
    assert_eq!(parsed1.items[1].run_id, "arch-r-b");
    let cursor1 = parsed1.next_cursor.expect("page 1 must have nextCursor");

    // Verify zero fault/grade/theme/position/sourceGame fields in serialized JSON.
    let raw1 = page1.to_string();
    for forbidden in ["fault", "grade", "theme", "position", "sourceGame"] {
        assert!(
            !raw1.contains(forbidden),
            "archive JSON leaked forbidden key '{forbidden}': {raw1}"
        );
    }

    // Page 2 (`limit=2`, cursor=cursor1) -> arch-r-a, nextCursor=null.
    let (st2, _, page2) = req(
        &app,
        Method::GET,
        &format!("/api/archive?limit=2&cursor={cursor1}"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st2, StatusCode::OK, "{page2}");
    let parsed2: ArchiveListView = serde_json::from_value(page2).unwrap();
    assert_eq!(parsed2.items.len(), 1);
    assert_eq!(parsed2.items[0].run_id, "arch-r-a");
    assert!(parsed2.next_cursor.is_none());

    // Closing the open block exposes `arch-r-blk`.
    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at = clock_timestamp() WHERE block_id = 'blk-open'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (st_blk, _, after_blk) =
        req(&app, Method::GET, "/api/archive?limit=10", &p1.secret, None).await;
    assert_eq!(st_blk, StatusCode::OK);
    let ids_after_blk: Vec<String> = serde_json::from_value::<ArchiveListView>(after_blk)
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.run_id)
        .collect();
    assert_eq!(
        ids_after_blk,
        vec!["arch-r-c", "arch-r-blk", "arch-r-b", "arch-r-a"]
    );

    // Cross-principal isolation: `other` sees only `arch-r-other`.
    let (_, _, other_arch) = req(&app, Method::GET, "/api/archive", &other.secret, None).await;
    let other_ids: Vec<String> = serde_json::from_value::<ArchiveListView>(other_arch)
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.run_id)
        .collect();
    assert_eq!(other_ids, vec!["arch-r-other"]);

    // Two-principal `link_principals_for_test`: p2's `arch-r-p2` becomes visible when reading as p1!
    link_principals_for_test(&pool, &p1.principal_id, &p2.principal_id, "acct-arch-link").await;
    let (_, _, linked_arch) =
        req(&app, Method::GET, "/api/archive?limit=10", &p1.secret, None).await;
    let linked_ids: Vec<String> = serde_json::from_value::<ArchiveListView>(linked_arch)
        .unwrap()
        .items
        .into_iter()
        .map(|i| i.run_id)
        .collect();
    assert_eq!(
        linked_ids,
        vec![
            "arch-r-c",
            "arch-r-blk",
            "arch-r-b",
            "arch-r-a",
            "arch-r-p2"
        ]
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn practice_sessions_plan_resume_immediate_summary_adhoc_guard_and_erasure() {
    let (pool, db_name) = isolated_db("sessions_t017_01").await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let app = app_for(pool.clone(), repo.clone());

    let p1 = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &p1.principal_id, "acct-sess-pro").await;
    let other = repo.create_guest(30).await.unwrap();

    let ev1 = seed_immediate_item(&pool, "it-s1", "pos-s1", EX1_ROOT, "d5c7", "TACTICS").await;
    let ev2 = seed_immediate_item(&pool, "it-s2", "pos-s2", EX2_ROOT, "e2e7", "ENDGAME").await;
    let _ev3 = seed_immediate_item(&pool, "it-s3", "pos-s3", EX3_ROOT, "e1f1", "ENDGAME").await;

    // Create a plan via POST /api/plans (2 slots from 6 minutes / 3 min per item).
    let (st_pl, _, pl_body) = req(
        &app,
        Method::POST,
        "/api/plans",
        &p1.secret,
        Some(json!({"commandKey": "sess-plan-1", "minutes": 6})),
    )
    .await;
    assert_eq!(st_pl, StatusCode::CREATED, "{pl_body}");
    let plan_id = pl_body["planId"].as_str().unwrap().to_owned();
    let slot_count = pl_body["slots"].as_array().unwrap().len();
    assert!(slot_count >= 2, "expected at least 2 slots in {pl_body}");

    // Unknown field or AD_HOC_GROUP with planId rejected; foreign planId -> 404.
    let (st_unk, _, _) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "s-unk", "kind": "DAILY", "mode": "STANDARD", "extra": 1})),
    )
    .await;
    assert_eq!(st_unk, StatusCode::BAD_REQUEST);

    let (st_adhoc_plan, _, _) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "s-bad-ah", "kind": "AD_HOC_GROUP", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_adhoc_plan, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_foreign_plan, _, _) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &other.secret,
        Some(json!({"commandKey": "s-for-pl", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_foreign_plan, StatusCode::NOT_FOUND);

    // Create DAILY session from plan + replay idempotency.
    let (st_cs, _, cs_body) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "cs-1", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_cs, StatusCode::CREATED, "{cs_body}");
    let session_id = cs_body["sessionId"].as_str().unwrap().to_owned();
    assert_eq!(cs_body["kind"], "DAILY");
    assert_eq!(cs_body["mode"], "STANDARD");
    assert_eq!(cs_body["nextSlotOrdinal"], 1);

    let (st_cs_rep, _, cs_rep) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "cs-1", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_cs_rep, StatusCode::CREATED);
    assert_eq!(cs_rep["sessionId"], session_id);

    let (st_cs_conf, _, _) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "cs-1", "kind": "DAILY", "mode": "GUIDED", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_cs_conf, StatusCode::CONFLICT);

    // Next -> creates slot 1 run.
    let (st_n1, _, n1_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "n-1"})),
    )
    .await;
    assert_eq!(st_n1, StatusCode::OK, "{n1_body}");
    let r1: RunStartView = serde_json::from_value(n1_body.clone()).unwrap();

    // Resuming after interruption with a new commandKey returns the SAME unfinished slot 1 run!
    let (st_n1_resume, _, n1_resume) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "n-1-resume"})),
    )
    .await;
    assert_eq!(st_n1_resume, StatusCode::OK, "{n1_resume}");
    assert_eq!(n1_resume["runId"], r1.run_id);

    // Summary while slot 1 is unfinished MUST omit all outcome/grade/fault/receipt fields!
    let (st_sum_unres, _, sum_unres) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{session_id}/summary"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_sum_unres, StatusCode::OK, "{sum_unres}");
    assert_eq!(sum_unres["runs"].as_array().unwrap().len(), 1);
    assert_eq!(sum_unres["runs"][0]["state"], "UNFINISHED");
    let sum_unres_raw = sum_unres["runs"][0].to_string();
    for forbidden in [
        "resolutionOutcome",
        "decisionLevel",
        "justificationLevel",
        "receiptPath",
        "fault",
        "grade",
    ] {
        assert!(
            !sum_unres_raw.contains(forbidden),
            "unfinished summary run leaked '{forbidden}': {sum_unres_raw}"
        );
    }

    // Resolve slot 1 via immediate submission: DAILY session defers NOTHING!
    let snap_move = match r1.position.position_id.as_str() {
        "pos-s1" => "d5c7",
        "pos-s2" => "e2e7",
        _ => "e1f1",
    };
    let (st_sub1, _, sub1_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{}/submissions", r1.run_id),
        &p1.secret,
        Some(json!({
            "submissionId": "sub-sess-1",
            "idempotencyKey": "k-sess-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&r1.run_id, &r1.position.position_id, &r1.position.root_fen, snap_move, "STANDARD"),
        })),
    )
    .await;
    assert_eq!(st_sub1, StatusCode::OK, "{sub1_body}");
    let imm1: ImmediateReviewView = serde_json::from_value({
        let mut obj = sub1_body;
        obj.as_object_mut().unwrap().remove("stage");
        obj
    })
    .unwrap();
    assert_eq!(imm1.run_id, r1.run_id);

    let (st_rc1, _, rc1_body) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{}/receipt", r1.run_id),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_rc1, StatusCode::OK, "{rc1_body}");
    let _: ReceiptView = serde_json::from_value({
        let mut obj = rc1_body;
        obj.as_object_mut().unwrap().remove("stage");
        obj
    })
    .unwrap();

    // GET session now advances nextSlotOrdinal to slot 2.
    let (st_gs1, _, gs1) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{session_id}"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_gs1, StatusCode::OK);
    assert_eq!(gs1["nextSlotOrdinal"], 2);
    assert_eq!(gs1["slots"][0]["resolved"], true);

    // Summary now includes slot 1 with resolutionOutcome, decisionLevel, justificationLevel, receiptPath.
    let (st_sum1, _, sum1) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{session_id}/summary"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_sum1, StatusCode::OK, "{sum1}");
    assert_eq!(sum1["runs"][0]["state"], "RESOLVED");
    assert_eq!(sum1["runs"][0]["resolutionOutcome"], "INITIAL_SUCCESS");
    assert_eq!(sum1["runs"][0]["decisionLevel"], "FULL");
    assert!(
        sum1["runs"][0]["justificationLevel"].is_null(),
        "ONE_MOVE fluency item has no justification level: {sum1}"
    );
    assert_eq!(
        sum1["runs"][0]["receiptPath"],
        format!("/api/runs/{}/receipt", r1.run_id)
    );

    // Next -> creates slot 2 run; guard_run forbids mutating session_id or session_ordinal!
    let (st_n2, _, n2_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "n-2"})),
    )
    .await;
    assert_eq!(st_n2, StatusCode::OK, "{n2_body}");
    let r2_id = n2_body["runId"].as_str().unwrap().to_owned();
    assert!(
        sqlx::query("UPDATE c2gm.runs SET session_ordinal = 99 WHERE run_id = $1")
            .bind(&r2_id)
            .execute(&pool)
            .await
            .is_err(),
        "guard_run must freeze session_ordinal"
    );
    assert!(
        sqlx::query(
            "UPDATE c2gm.runs SET session_id = NULL, session_ordinal = NULL WHERE run_id = $1"
        )
        .bind(&r2_id)
        .execute(&pool)
        .await
        .is_err(),
        "guard_run must freeze session_id"
    );

    // Resolve slot 2 (`r2_id`) -> session is complete -> next returns 409 SESSION_COMPLETE.
    let (st_sub2, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{r2_id}/submissions"),
        &p1.secret,
        Some(json!({
            "submissionId": "sub-sess-2",
            "idempotencyKey": "k-sess-2",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(
                &r2_id,
                n2_body["position"]["positionId"].as_str().unwrap(),
                n2_body["position"]["rootFen"].as_str().unwrap(),
                match n2_body["position"]["positionId"].as_str().unwrap() {
                    "pos-s1" => "d5c7",
                    "pos-s2" => "e2e7",
                    _ => "e1f1",
                },
                "STANDARD"
            ),
        })),
    )
    .await;
    assert_eq!(st_sub2, StatusCode::OK);
    let (st_comp, _, comp_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "n-complete"})),
    )
    .await;
    assert_eq!(st_comp, StatusCode::CONFLICT, "{comp_body}");
    assert_eq!(comp_body["error"]["code"], "SESSION_COMPLETE");

    // Cross-principal isolation on session routes -> 404.
    for (method, uri, body) in [
        (Method::GET, format!("/api/sessions/{session_id}"), None),
        (
            Method::GET,
            format!("/api/sessions/{session_id}/summary"),
            None,
        ),
        (
            Method::POST,
            format!("/api/sessions/{session_id}/next"),
            Some(json!({"commandKey": "for-next"})),
        ),
        (
            Method::POST,
            format!("/api/sessions/{session_id}/end"),
            Some(json!({"commandKey": "for-end"})),
        ),
    ] {
        let (st_for, _, _) = req(&app, method, &uri, &other.secret, body).await;
        assert_eq!(st_for, StatusCode::NOT_FOUND, "{uri}");
    }

    // Linked-principal read visibility on GET /api/sessions/{id} and /summary.
    let p_linked = repo.create_guest(30).await.unwrap();
    link_principals_for_test(
        &pool,
        &p1.principal_id,
        &p_linked.principal_id,
        "acct-sess-pro",
    )
    .await;
    let (st_lk_get, _, _) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{session_id}"),
        &p_linked.secret,
        None,
    )
    .await;
    assert_eq!(st_lk_get, StatusCode::OK);
    let (st_lk_sum, _, _) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{session_id}/summary"),
        &p_linked.secret,
        None,
    )
    .await;
    assert_eq!(st_lk_sum, StatusCode::OK);

    // End session -> endedAt set, nextSlotOrdinal = null, subsequent /next -> 409 SESSION_ENDED.
    let (st_end, _, end_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/end"),
        &p1.secret,
        Some(json!({"commandKey": "end-1"})),
    )
    .await;
    assert_eq!(st_end, StatusCode::OK, "{end_body}");
    assert!(end_body["endedAt"].is_string());
    assert!(end_body["nextSlotOrdinal"].is_null());

    let (st_after_end, _, after_end) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "n-after-end"})),
    )
    .await;
    assert_eq!(st_after_end, StatusCode::CONFLICT, "{after_end}");
    assert_eq!(after_end["error"]["code"], "SESSION_ENDED");

    // AD_HOC_GROUP session: ordinal starts at 0, increments to 1.
    let (st_ah, _, ah_body) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "ah-sess", "kind": "AD_HOC_GROUP", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_ah, StatusCode::CREATED, "{ah_body}");
    let ah_id = ah_body["sessionId"].as_str().unwrap().to_owned();
    let (st_ah_0, _, ah_0) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{ah_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "ah-n0", "positionId": "pos-s1", "drill": "MIXED"})),
    )
    .await;
    assert_eq!(st_ah_0, StatusCode::OK, "{ah_0}");
    let (st_ah_1, _, ah_1) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{ah_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "ah-n1", "positionId": "pos-s2", "drill": "NEXT_MOVE"})),
    )
    .await;
    assert_eq!(st_ah_1, StatusCode::OK, "{ah_1}");
    let (st_ah_get, _, ah_get) = req(
        &app,
        Method::GET,
        &format!("/api/sessions/{ah_id}"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_ah_get, StatusCode::OK, "{ah_get}");
    assert_eq!(ah_get["slots"][0]["ordinal"], 0);
    assert_eq!(ah_get["slots"][1]["ordinal"], 1);
    assert_eq!(ah_get["nextSlotOrdinal"], 0);

    // CALIBRATION ad-hoc session returns ImmediateReviewView at commit, ReceiptView after resolution, and countsTowardMastery = false.
    let (st_cal, _, cal_body) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "cal-sess", "kind": "CALIBRATION", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_cal, StatusCode::CREATED, "{cal_body}");
    let cal_id = cal_body["sessionId"].as_str().unwrap().to_owned();
    let (st_cn, _, cn_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{cal_id}/next"),
        &p1.secret,
        Some(json!({
            "commandKey": "cal-next-1",
            "positionId": "pos-s1",
            "exerciseVersionId": ev1,
            "drill": "NEXT_MOVE"
        })),
    )
    .await;
    assert_eq!(st_cn, StatusCode::OK, "{cn_body}");
    assert_eq!(cn_body["runContext"]["purpose"], "CALIBRATION");
    assert_eq!(cn_body["runContext"]["countsTowardMastery"], false);
    let cal_run_id = cn_body["runId"].as_str().unwrap().to_owned();
    let (st_csub, _, csub_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{cal_run_id}/submissions"),
        &p1.secret,
        Some(json!({
            "submissionId": "sub-cal-1",
            "idempotencyKey": "k-cal-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&cal_run_id, "pos-s1", EX1_ROOT, "d5c7", "STANDARD"),
        })),
    )
    .await;
    assert_eq!(st_csub, StatusCode::OK, "{csub_body}");
    assert_eq!(csub_body["stage"], "IMMEDIATE_REVIEW");
    let (st_crc, _, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{cal_run_id}/receipt"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_crc, StatusCode::OK);

    // Standalone ad-hoc run without a session remains unaffected.
    let (st_solo, _, solo_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &p1.secret,
        Some(json!({
            "commandKey": "solo-run",
            "positionId": "pos-s2",
            "exerciseVersionId": ev2,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    assert_eq!(st_solo, StatusCode::CREATED, "{solo_body}");
    let solo_sess: Option<String> =
        sqlx::query_scalar("SELECT session_id::text FROM c2gm.runs WHERE run_id = $1")
            .bind(solo_body["runId"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(solo_sess.is_none());

    // A withdrawn plan position is passed over, so the session goes on.
    let (st_wd_sess, _, wd_sess) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "wd-sess", "kind": "DAILY", "mode": "STANDARD", "planId": plan_id})),
    )
    .await;
    assert_eq!(st_wd_sess, StatusCode::CREATED);
    let wd_id = wd_sess["sessionId"].as_str().unwrap().to_owned();
    let stored_items: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(&plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let first_slot = stored_items
        .as_array()
        .unwrap()
        .iter()
        .min_by_key(|s| s["ordinal"].as_u64().unwrap())
        .unwrap();
    let first_slot_item = first_slot["itemId"].as_str().unwrap().to_owned();
    let first_slot_ev = first_slot["exerciseVersionId"].as_str().unwrap().to_owned();
    let (first_slot_pos, first_slot_skill): (String, String) = sqlx::query_as(
        "SELECT position_id::text, skill FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
    )
    .bind(&first_slot_ev)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt, withdrawn_from
         ) VALUES($1, $2, '{}'::jsonb, 'DRAFT', $3, 2, $4, 'fork', 'DECISION', 'PREPARED_SOLUTION', 'IMMEDIATE', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION', true, 'NEXT_MOVE', '{\"question\":\"q\",\"closedAnswer\":null,\"reasons\":[],\"freeTextReason\":false}'::jsonb, $5)",
    )
    .bind(format!("{first_slot_item}-v2"))
    .bind(&first_slot_pos)
    .bind(&first_slot_item)
    .bind(&first_slot_skill)
    .bind(&first_slot_ev)
    .execute(&pool)
    .await
    .unwrap();
    let (st_wd_next, _, wd_next) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{wd_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "wd-next"})),
    )
    .await;
    assert_eq!(st_wd_next, StatusCode::OK, "{wd_next}");
    assert_ne!(wd_next["position"]["positionId"], first_slot_pos.as_str());

    // Export includes practiceSessions, and erasure deletes runs -> practice_sessions -> session_plans in FK-safe order!
    let (st_exp, _, exp_created) =
        req(&app, Method::POST, "/api/account/export", &p1.secret, None).await;
    assert_eq!(st_exp, StatusCode::CREATED, "{exp_created}");
    let exp_id = exp_created["exportId"].as_str().unwrap();
    let (st_dl, _, dl_body) = req(
        &app,
        Method::GET,
        &format!("/api/account/export/{exp_id}"),
        &p1.secret,
        None,
    )
    .await;
    assert_eq!(st_dl, StatusCode::OK, "{dl_body}");
    assert_eq!(
        dl_body["archive"]["records"]["practiceSessions"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    sqlx::query(
        "INSERT INTO c2gm.erasure_jobs(erasure_id, owner_kind, owner_id, target_account_id, target_principals, state)
         VALUES('erase-sess', 'ACCOUNT', 'acct-sess-pro', 'acct-sess-pro', $1, 'PENDING_DELETE')",
    )
    .bind(json!([p1.principal_id]))
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(process_pending_erasures(&pool, 100).await.unwrap(), 1);
    let left_ps: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.practice_sessions WHERE principal_id = $1")
            .bind(&p1.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let left_sp: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.session_plans WHERE principal_id = $1")
            .bind(&p1.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((left_ps, left_sp), (0, 0));

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_0043_to_0044_preserves_existing_runs() {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db_name = format!("c2gm_upg44_{:08x}", u32::from_le_bytes(b));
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

    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(&db_name))
        .await
        .unwrap();
    let all = Migrator::new(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/migrations"
    )))
    .await
    .unwrap();
    let pre_44 = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 44)
            .cloned()
            .collect(),
    );
    pre_44.run(&pool).await.unwrap();

    sqlx::query(
        "INSERT INTO c2gm.principals(principal_id, kind, expires_at)
         VALUES('pre44-p', 'GUEST', clock_timestamp() + interval '1 day')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status)
         VALUES('pre44-pos', $1, $2, '{}'::jsonb, 'SYNTHETIC')",
    )
    .bind(EX1_ROOT)
    .bind(json!({"startFen": EX1_ROOT, "moves": [], "completeness": "PARTIAL"}))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id, principal_id, position_id, mode, drill, analysis_origin)
         VALUES('pre44-run', 'pre44-p', 'pre44-pos', 'STANDARD', 'MIXED', 'FIRST_EXPOSURE')",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&pool).await.unwrap();

    let (state, sid, sord): (String, Option<String>, Option<i32>) = sqlx::query_as(
        "SELECT state, session_id::text, session_ordinal FROM c2gm.runs WHERE run_id = 'pre44-run'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, "ANALYZING");
    assert!(sid.is_none());
    assert!(sord.is_none());

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn home_route_returns_resumable_session_and_isolates_principals() {
    let (pool, db_name) = isolated_db("home_t017_03").await;
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, '{}') ON CONFLICT DO NOTHING",
    )
    .bind(VERIFY_SHA)
    .execute(&pool)
    .await
    .unwrap();
    let repo = Repository::new(pool.clone(), 4, 16, 128)
        .unwrap()
        .with_default_manifest(VERIFY_SHA)
        .unwrap();
    let app = app_for(pool.clone(), repo.clone());

    let p1 = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &p1.principal_id, "acct-home-pro").await;
    let other = repo.create_guest(30).await.unwrap();

    // Empty state for p1.
    let (st_empty, hdr_empty, empty_home) =
        req(&app, Method::GET, "/api/home", &p1.secret, None).await;
    assert_eq!(st_empty, StatusCode::OK, "{empty_home}");
    assert_eq!(hdr_empty[header::CACHE_CONTROL], "no-store");
    assert!(empty_home["resumableSession"].is_null());
    assert_eq!(empty_home["dueReviews"]["total"], 0);
    assert_eq!(empty_home["dueReviews"]["retention"], 0);
    assert_eq!(empty_home["dueReviews"]["transfer"], 0);
    assert_eq!(empty_home["dueReviews"]["maintenance"], 0);
    assert_eq!(empty_home["dueReviews"]["items"], json!([]));
    assert_eq!(empty_home["goals"], json!([]));
    assert_eq!(empty_home["calibrationCompleted"], false);
    assert_eq!(empty_home["hasBenchmarkBaseline"], false);
    assert_eq!(empty_home["pendingRuns"], 0);
    assert_eq!(empty_home["consistency"]["enabled"], true);

    // Seed two items and create a 2-slot plan + open DAILY session for p1.
    let ev1 = seed_immediate_item(&pool, "it-h1", "pos-h1", EX1_ROOT, "d5c7", "TACTICS").await;
    let _ev2 = seed_immediate_item(&pool, "it-h2", "pos-h2", EX2_ROOT, "e2e7", "ENDGAME").await;

    let (st_pl, _, pl_body) = req(
        &app,
        Method::POST,
        "/api/plans",
        &p1.secret,
        Some(json!({"commandKey": "home-plan-1", "minutes": 6})),
    )
    .await;
    assert_eq!(st_pl, StatusCode::CREATED, "{pl_body}");
    let plan_id = pl_body["planId"].as_str().unwrap().to_owned();

    let (st_cs, _, cs_body) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({
            "commandKey": "home-sess-1",
            "kind": "DAILY",
            "mode": "STANDARD",
            "planId": plan_id
        })),
    )
    .await;
    assert_eq!(st_cs, StatusCode::CREATED, "{cs_body}");
    let session_id = cs_body["sessionId"].as_str().unwrap().to_owned();

    // GET /api/home offers the open session before any run is started.
    let (st_h1, _, h1) = req(&app, Method::GET, "/api/home", &p1.secret, None).await;
    assert_eq!(st_h1, StatusCode::OK, "{h1}");
    assert_eq!(h1["resumableSession"]["sessionId"], session_id);
    assert_eq!(h1["resumableSession"]["kind"], "DAILY");
    assert_eq!(h1["resumableSession"]["planId"], plan_id);
    assert_eq!(h1["resumableSession"]["completedSlots"], 0);
    assert_eq!(h1["resumableSession"]["totalSlots"], 2);
    assert_eq!(h1["resumableSession"]["nextSlotOrdinal"], 1);
    assert!(h1["resumableSession"]["startedAt"].is_string());

    // Ensure no upcoming-position themes or spoilers appear in /api/home.
    let h1_raw = h1.to_string();
    for forbidden in ["theme", "rootFen", "fault", "grade"] {
        assert!(
            !h1_raw.contains(forbidden),
            "home JSON leaked forbidden key '{forbidden}': {h1_raw}"
        );
    }

    // Start slot 1 and resolve it -> completedSlots increments to 1, nextSlotOrdinal becomes 2.
    let (st_n1, _, n1_body) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p1.secret,
        Some(json!({"commandKey": "home-n1"})),
    )
    .await;
    assert_eq!(st_n1, StatusCode::OK, "{n1_body}");
    let r1_id = n1_body["runId"].as_str().unwrap().to_owned();
    let r1_pos = n1_body["position"]["positionId"].as_str().unwrap();
    let r1_fen = n1_body["position"]["rootFen"].as_str().unwrap();
    let r1_mv = if r1_pos == "pos-h1" { "d5c7" } else { "e2e7" };

    let (st_sub1, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{r1_id}/submissions"),
        &p1.secret,
        Some(json!({
            "submissionId": "sub-home-1",
            "idempotencyKey": "k-home-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&r1_id, r1_pos, r1_fen, r1_mv, "STANDARD"),
        })),
    )
    .await;
    assert_eq!(st_sub1, StatusCode::OK);

    // Add a separate unresolved run with a submission (pendingRuns = 1) and an unsubmitted run (ignored).
    let (st_pend, _, pend_run) = req(
        &app,
        Method::POST,
        "/api/runs",
        &p1.secret,
        Some(json!({
            "commandKey": "home-pend-run",
            "positionId": "pos-h1",
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "MIXED",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    assert_eq!(st_pend, StatusCode::CREATED, "{pend_run}");
    let pend_id = pend_run["runId"].as_str().unwrap();
    let mut pend_snap: Value = serde_json::from_str(&one_ply_snapshot(
        pend_id, "pos-h1", EX1_ROOT, "d5c7", "STANDARD",
    ))
    .unwrap();
    pend_snap["schemaVersion"] = json!("2.0.0");
    pend_snap["drill"] = json!("MIXED");
    if let Some(obj) = pend_snap.as_object_mut() {
        obj.remove("response");
        obj.remove("reasonChoiceId");
        obj.remove("freeTextReason");
    }
    let (st_pend_sub, _, pend_sub) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{pend_id}/submissions"),
        &p1.secret,
        Some(json!({
            "submissionId": "sub-home-pend",
            "idempotencyKey": "k-home-pend",
            "expectedPreviousSubmissionId": null,
            "snapshot": pend_snap.to_string(),
        })),
    )
    .await;
    assert_eq!(st_pend_sub, StatusCode::ACCEPTED, "{pend_sub}");

    let (st_unsub, _, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &p1.secret,
        Some(json!({
            "commandKey": "home-unsub-run",
            "positionId": "pos-h1",
            "exerciseVersionId": ev1,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null,
            "purpose": "PRACTICE"
        })),
    )
    .await;
    assert_eq!(st_unsub, StatusCode::CREATED);

    let (st_h2, _, h2) = req(&app, Method::GET, "/api/home", &p1.secret, None).await;
    assert_eq!(st_h2, StatusCode::OK, "{h2}");
    assert_eq!(h2["resumableSession"]["sessionId"], session_id);
    assert_eq!(h2["resumableSession"]["completedSlots"], 1);
    assert_eq!(h2["resumableSession"]["totalSlots"], 2);
    assert_eq!(h2["resumableSession"]["nextSlotOrdinal"], 2);
    assert_eq!(h2["pendingRuns"], 1);
    assert!(h2["dueReviews"]["total"].as_u64().unwrap() >= 1);
    for item in h2["dueReviews"]["items"].as_array().unwrap() {
        let obj = item.as_object().unwrap();
        assert!(obj.contains_key("itemId"));
        assert!(obj.contains_key("kind"));
        assert_eq!(obj.len(), 2);
    }

    // Completed calibration session + closed benchmark block set boolean flags.
    let (st_cal, _, cal_body) = req(
        &app,
        Method::POST,
        "/api/sessions",
        &p1.secret,
        Some(json!({"commandKey": "home-cal", "kind": "CALIBRATION", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_cal, StatusCode::CREATED);
    let cal_id = cal_body["sessionId"].as_str().unwrap().to_owned();
    let (st_cal_end, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{cal_id}/end"),
        &p1.secret,
        Some(json!({"commandKey": "home-cal-end"})),
    )
    .await;
    assert_eq!(st_cal_end, StatusCode::OK);

    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id, principal_id, duration_ms, kind, closed_at)
         VALUES('blk-home-bench', $1, NULL, 'BENCHMARK', clock_timestamp())",
    )
    .bind(&p1.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (st_h3, _, h3) = req(&app, Method::GET, "/api/home", &p1.secret, None).await;
    assert_eq!(st_h3, StatusCode::OK, "{h3}");
    assert_eq!(h3["calibrationCompleted"], true);
    assert_eq!(h3["hasBenchmarkBaseline"], true);
    assert_eq!(h3["resumableSession"]["sessionId"], session_id);

    // Cross-principal isolation: `other` sees none of p1's state.
    let (st_other, _, other_home) = req(&app, Method::GET, "/api/home", &other.secret, None).await;
    assert_eq!(st_other, StatusCode::OK, "{other_home}");
    assert!(other_home["resumableSession"].is_null());
    assert_eq!(other_home["dueReviews"]["total"], 0);
    assert_eq!(other_home["calibrationCompleted"], false);
    assert_eq!(other_home["hasBenchmarkBaseline"], false);
    assert_eq!(other_home["pendingRuns"], 0);

    // Linked-principal visibility: p2 linked to p1's account sees read-only home state across
    // principal_scope, but NOT p1's open session as resumable (write ownership is single-principal
    // via runs_session_owner_fkey, so p2 cannot advance or end p1's session).
    let p2 = repo.create_guest(30).await.unwrap();
    link_principals_for_test(&pool, &p1.principal_id, &p2.principal_id, "acct-home-pro").await;
    let (st_p2, _, p2_home) = req(&app, Method::GET, "/api/home", &p2.secret, None).await;
    assert_eq!(st_p2, StatusCode::OK, "{p2_home}");
    assert!(p2_home["resumableSession"].is_null());
    assert_eq!(p2_home["calibrationCompleted"], true);
    assert_eq!(p2_home["hasBenchmarkBaseline"], true);
    assert_eq!(p2_home["pendingRuns"], 1);
    let (st_p2_next, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/sessions/{session_id}/next"),
        &p2.secret,
        Some(json!({"commandKey": "p2-cannot-resume-p1"})),
    )
    .await;
    assert_eq!(st_p2_next, StatusCode::NOT_FOUND);

    drop_db(pool, &db_name).await;
}
