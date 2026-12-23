use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use chess2gm_api::{
    AppState, router,
    storage::{GuestCredentials, Repository, migrate},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use std::str::FromStr;
use tower::ServiceExt;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const AFTER_E4_FEN: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

async fn isolated_database(name: &str) -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let create: String = sqlx::query_scalar("SELECT format('CREATE DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(create))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let options = PgConnectOptions::from_str(&url).unwrap().database(name);
    PgPool::connect_with(options).await.unwrap()
}

async fn drop_isolated_database(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let drop_database: String = sqlx::query_scalar("SELECT format('DROP DATABASE %I',$1::text)")
        .bind(name)
        .fetch_one(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(drop_database))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

async fn setup(name: &str) -> (Router, PgPool, Repository) {
    let pool = isolated_database(name).await;
    migrate(&pool).await.unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        ..AppState::default()
    });
    (app, pool, repo)
}

async fn seed_position(pool: &PgPool, position_id: &str) {
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,owner_principal_id)
         VALUES($1,$2,$3,'{}','SYNTHETIC',NULL)",
    )
    .bind(position_id)
    .bind(START_FEN)
    .bind(json!({"startFen":START_FEN,"moves":[],"completeness":"PARTIAL"}))
    .execute(pool)
    .await
    .unwrap();
}

async fn post_json(app: &Router, guest: &GuestCredentials, path: &str, body: &Value) -> Response {
    app.clone()
        .oneshot(
            Request::post(path)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn put_json(app: &Router, guest: &GuestCredentials, path: &str, body: &Value) -> Response {
    app.clone()
        .oneshot(
            Request::put(path)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {}", guest.secret))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn response_body(response: Response) -> Value {
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

async fn start_run(
    app: &Router,
    guest: &GuestCredentials,
    command_key: &str,
    position_id: &str,
    mode: &str,
) -> String {
    let response = post_json(
        app,
        guest,
        "/api/runs",
        &json!({
            "commandKey": command_key,
            "positionId": position_id,
            "exerciseVersionId": null,
            "mode": mode,
            "drill": "MIXED",
            "linkedRunId": null,
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    response_body(response).await["runId"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn legal_draft_snapshot(run_id: &str, position_id: &str, mode: &str) -> Value {
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": mode,
        "lifecycle": "DRAFT",
        "rootFen": START_FEN,
        "drill": "MIXED",
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": mode,
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": START_FEN,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n1"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "ply": 1,
                "mode": mode,
                "move": "e2e4",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": AFTER_E4_FEN,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 100,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": null,
        "question": null,
        "elapsedMs": 100,
        "history": {
            "startFen": START_FEN,
            "moves": [],
            "completeness": "PARTIAL"
        }
    })
}

fn strict_corrupted_draft_snapshot(run_id: &str, position_id: &str) -> Value {
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": "STRICT_OTB",
        "lifecycle": "DRAFT",
        "rootFen": START_FEN,
        "drill": "MIXED",
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STRICT_OTB",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": START_FEN,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n1", "n_bad"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "ply": 1,
                "mode": "STRICT_OTB",
                "move": "e2e4",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": AFTER_E4_FEN,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 100,
                "input": "DRAG"
            },
            "n_bad": {
                "nodeId": "n_bad",
                "parentId": "root",
                "ply": 1,
                "mode": "STRICT_OTB",
                "move": "e3e4",
                "declaredEval": null,
                "strictlyLegal": false,
                "strictFen": null,
                "firstCorruptionPly": 1,
                "corruption": "GHOST_ORIGIN",
                "children": [],
                "enteredAtMs": 200,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1", "n_bad"],
        "committedNodeId": null,
        "question": null,
        "elapsedMs": 200,
        "history": {
            "startFen": START_FEN,
            "moves": [],
            "completeness": "PARTIAL"
        }
    })
}

async fn save_draft(
    app: &Router,
    guest: &GuestCredentials,
    run_id: &str,
    command_key: &str,
    snapshot: &Value,
) -> i64 {
    let response = put_json(
        app,
        guest,
        &format!("/api/runs/{run_id}/draft"),
        &json!({
            "commandKey": command_key,
            "draftId": null,
            "expectedRevision": 0,
            "snapshot": snapshot.to_string(),
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    response_body(response).await["revision"].as_i64().unwrap()
}

fn accurate_e4_delta() -> Value {
    json!({
        "movedPieces": [{"from": "e2", "to": "e4"}],
        "removedSquares": [],
        "pawnFilesChanged": ["e"]
    })
}

fn inaccurate_e4_delta() -> Value {
    json!({
        "movedPieces": [{"from": "e2", "to": "e5"}],
        "removedSquares": [],
        "pawnFilesChanged": ["e"]
    })
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn checkpoints_enforce_mode_verification_and_disclosure_boundaries() {
    let db = "checkpoints_modes_and_disclosure";
    let (app, pool, repo) = setup(db).await;
    let guest = repo.create_guest(1).await.unwrap();
    let pos = "cp-pos-1";
    seed_position(&pool, pos).await;

    // 1. Guided mode: returns `passed: true` and `passed: false`, storing both inputs and assessments.
    let guided_run = start_run(&app, &guest, "run-guided", pos, "GUIDED").await;
    let guided_rev = save_draft(
        &app,
        &guest,
        &guided_run,
        "draft-guided",
        &legal_draft_snapshot(&guided_run, pos, "GUIDED"),
    )
    .await;

    let cp_guided_ok = post_json(
        &app,
        &guest,
        &format!("/api/runs/{guided_run}/checkpoints"),
        &json!({
            "commandKey": "cp-guided-ok",
            "nodeId": "n1",
            "draftRevision": guided_rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(cp_guided_ok.status(), StatusCode::OK);
    let body_guided_ok = response_body(cp_guided_ok).await;
    assert_eq!(body_guided_ok["passed"], json!(true));
    assert!(body_guided_ok.get("recorded").is_none());
    let cp_guided_ok_id = body_guided_ok["checkpointId"].as_str().unwrap().to_owned();

    let cp_guided_bad = post_json(
        &app,
        &guest,
        &format!("/api/runs/{guided_run}/checkpoints"),
        &json!({
            "commandKey": "cp-guided-bad",
            "nodeId": "n1",
            "draftRevision": guided_rev,
            "declaredDelta": inaccurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(cp_guided_bad.status(), StatusCode::OK);
    let body_guided_bad = response_body(cp_guided_bad).await;
    assert_eq!(body_guided_bad["passed"], json!(false));
    let cp_guided_bad_id = body_guided_bad["checkpointId"].as_str().unwrap().to_owned();

    let guided_assessments: Vec<(String, bool)> = sqlx::query_as(
        "SELECT checkpoint_id::text, passed FROM c2gm.checkpoint_assessments
         WHERE checkpoint_id IN ($1, $2) ORDER BY assessed_at",
    )
    .bind(&cp_guided_ok_id)
    .bind(&cp_guided_bad_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        guided_assessments,
        vec![(cp_guided_ok_id, true), (cp_guided_bad_id, false)]
    );

    // 2. Standard mode: stores both input and assessment, returns {"checkpointId": ..., "recorded": true} with NO "passed" field.
    let std_run = start_run(&app, &guest, "run-standard", pos, "STANDARD").await;
    let std_rev = save_draft(
        &app,
        &guest,
        &std_run,
        "draft-std",
        &legal_draft_snapshot(&std_run, pos, "STANDARD"),
    )
    .await;

    let cp_std = post_json(
        &app,
        &guest,
        &format!("/api/runs/{std_run}/checkpoints"),
        &json!({
            "commandKey": "cp-std-1",
            "nodeId": "n1",
            "draftRevision": std_rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(cp_std.status(), StatusCode::OK);
    let body_std = response_body(cp_std).await;
    let cp_std_id = body_std["checkpointId"].as_str().unwrap().to_owned();
    assert_eq!(
        body_std,
        json!({"checkpointId": cp_std_id, "recorded": true})
    );
    assert!(body_std.get("passed").is_none());

    let std_passed: bool = sqlx::query_scalar(
        "SELECT passed FROM c2gm.checkpoint_assessments WHERE checkpoint_id = $1",
    )
    .bind(&cp_std_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(std_passed);

    // 3. Strict OTB: legal node stores assessment + returns {"recorded": true}; corrupted node stores input ONLY (0 assessments) + returns {"recorded": true}.
    let strict_run = start_run(&app, &guest, "run-strict", pos, "STRICT_OTB").await;
    let strict_rev = save_draft(
        &app,
        &guest,
        &strict_run,
        "draft-strict",
        &strict_corrupted_draft_snapshot(&strict_run, pos),
    )
    .await;

    let cp_strict_legal = post_json(
        &app,
        &guest,
        &format!("/api/runs/{strict_run}/checkpoints"),
        &json!({
            "commandKey": "cp-strict-legal",
            "nodeId": "n1",
            "draftRevision": strict_rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(cp_strict_legal.status(), StatusCode::OK);
    let body_strict_legal = response_body(cp_strict_legal).await;
    let cp_strict_legal_id = body_strict_legal["checkpointId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        body_strict_legal,
        json!({"checkpointId": cp_strict_legal_id, "recorded": true})
    );
    assert!(body_strict_legal.get("passed").is_none());
    let strict_legal_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.checkpoint_assessments WHERE checkpoint_id = $1",
    )
    .bind(&cp_strict_legal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(strict_legal_count, 1);

    let cp_strict_corrupt = post_json(
        &app,
        &guest,
        &format!("/api/runs/{strict_run}/checkpoints"),
        &json!({
            "commandKey": "cp-strict-corrupt",
            "nodeId": "n_bad",
            "draftRevision": strict_rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(cp_strict_corrupt.status(), StatusCode::OK);
    let body_strict_corrupt = response_body(cp_strict_corrupt).await;
    let cp_strict_corrupt_id = body_strict_corrupt["checkpointId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        body_strict_corrupt,
        json!({"checkpointId": cp_strict_corrupt_id, "recorded": true})
    );
    assert!(body_strict_corrupt.get("passed").is_none());

    let corrupt_input_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.checkpoint_inputs WHERE checkpoint_id = $1")
            .bind(&cp_strict_corrupt_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let corrupt_assessment_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.checkpoint_assessments WHERE checkpoint_id = $1",
    )
    .bind(&cp_strict_corrupt_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(corrupt_input_count, 1);
    assert_eq!(corrupt_assessment_count, 0);

    drop(app);
    drop_isolated_database(pool, db).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn checkpoints_enforce_ownership_idempotency_validation_and_resolution_lock() {
    let db = "checkpoints_strict_and_boundaries";
    let (app, pool, repo) = setup(db).await;
    let owner = repo.create_guest(1).await.unwrap();
    let foreign = repo.create_guest(1).await.unwrap();
    let pos = "cp-pos-2";
    seed_position(&pool, pos).await;

    let run_id = start_run(&app, &owner, "run-owner", pos, "GUIDED").await;
    let rev = save_draft(
        &app,
        &owner,
        &run_id,
        "draft-owner",
        &legal_draft_snapshot(&run_id, pos, "GUIDED"),
    )
    .await;

    let payload = json!({
        "commandKey": "cp-replay-key",
        "nodeId": "n1",
        "draftRevision": rev,
        "declaredDelta": accurate_e4_delta(),
    });

    // Foreign principal gets 404
    let foreign_res = post_json(
        &app,
        &foreign,
        &format!("/api/runs/{run_id}/checkpoints"),
        &payload,
    )
    .await;
    assert_eq!(foreign_res.status(), StatusCode::NOT_FOUND);

    // Unknown field gets 400 INVALID_REQUEST
    let mut bad_payload = payload.clone();
    bad_payload["extraField"] = json!("rejected");
    let invalid_res = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &bad_payload,
    )
    .await;
    assert_eq!(invalid_res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        response_body(invalid_res).await["error"]["code"],
        "INVALID_REQUEST"
    );

    // Missing draft revision -> 422
    let missing_rev = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &json!({
            "commandKey": "cp-missing-rev",
            "nodeId": "n1",
            "draftRevision": 99,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(missing_rev.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(missing_rev).await["error"]["code"],
        "CHECKPOINT_DRAFT_NOT_FOUND"
    );

    // Missing nodeId -> 422
    let missing_node = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &json!({
            "commandKey": "cp-missing-node",
            "nodeId": "missing-node",
            "draftRevision": rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(missing_node.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        response_body(missing_node).await["error"]["code"],
        "CHECKPOINT_NODE_NOT_FOUND"
    );

    // Idempotent replay with same commandKey returns identical response & creates 1 row
    let first = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &payload,
    )
    .await;
    assert_eq!(first.status(), StatusCode::OK);
    let first_body = response_body(first).await;

    let replay = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &payload,
    )
    .await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(response_body(replay).await, first_body);

    let input_rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.checkpoint_inputs WHERE run_id = $1")
            .bind(&run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(input_rows, 1);

    // Same commandKey with different delta -> 409 IDEMPOTENCY_CONFLICT
    let mut conflict_payload = payload.clone();
    conflict_payload["declaredDelta"] = inaccurate_e4_delta();
    let conflict = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &conflict_payload,
    )
    .await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        response_body(conflict).await["error"]["code"],
        "IDEMPOTENCY_CONFLICT"
    );

    // Resolve the run, then declaring a new checkpoint returns 409
    let give_up = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/give-up"),
        &json!({ "commandKey": "give-up-run" }),
    )
    .await;
    assert_eq!(give_up.status(), StatusCode::OK);

    let after_resolve = post_json(
        &app,
        &owner,
        &format!("/api/runs/{run_id}/checkpoints"),
        &json!({
            "commandKey": "cp-after-resolve",
            "nodeId": "n1",
            "draftRevision": rev,
            "declaredDelta": accurate_e4_delta(),
        }),
    )
    .await;
    assert_eq!(after_resolve.status(), StatusCode::CONFLICT);

    drop(app);
    drop_isolated_database(pool, db).await;
}
