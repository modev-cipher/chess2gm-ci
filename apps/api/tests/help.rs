//! PostgreSQL & HTTP integration tests for Socratic help, hints, acknowledgements, and templates (`T-013-01`, `T-013-04`, `T-013-05`).
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    review::controller::classify,
    router,
    storage::{GuestCredentials, Repository, migrate},
};
use chess2gm_contracts::{
    ReplayRequest,
    views::{LearnerReviewView, PinpointTier},
};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use tower::ServiceExt;

#[path = "support/planning.rs"]
mod planning;

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    let mut opts = admin
        .connect_options()
        .as_ref()
        .clone()
        .database("postgres");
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
    opts = opts.database(&db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db_name)
}

async fn drop_db(pool: PgPool, db_name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}

fn test_app(pool: PgPool, repo: Repository, manifest: &str) -> Router {
    router(AppState {
        database: Some(pool),
        repository: Some(repo.with_default_manifest(manifest).unwrap()),
        guest: GuestConfig::default(),
        audit_engine_verified: true,
        ..AppState::default()
    })
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    secret: &str,
    body: Option<Value>,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {secret}"));
    let req_body = if let Some(json_body) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(json_body.to_string())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(builder.body(req_body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, bytes)
}

async fn seed_manifest_and_position(pool: &PgPool, pos_id: &str, ex_id: &str) -> String {
    let manifest = "a".repeat(64);
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor)
         VALUES($1,'{}') ON CONFLICT DO NOTHING",
    )
    .bind(&manifest)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES($1,$2,$3,'{}','SYNTHETIC',$4) ON CONFLICT DO NOTHING",
    )
    .bind(pos_id)
    .bind(ROOT)
    .bind(json!({"startFen": ROOT, "moves": [], "completeness": "PARTIAL"}))
    .bind(position_key(ROOT).unwrap())
    .execute(pool)
    .await
    .unwrap();
    let rubric = json!({
        "rubricId": "help-rubric-v2",
        "version": "2.0.0",
        "positionId": pos_id,
        "trainingSide": "w",
        "goal": "MIXED",
        "drawClaimPolicy": "OPTIMAL_CLAIM",
        "maxBasePoints": 2.0,
        "items": [{
            "itemId": "item-main",
            "points": 2.0,
            "required": true,
            "transpositionPolicy": "EXACT_HISTORY",
            "applicability": "ASSESSED",
            "alternatives": [{"moves": ["e2e4", "d7d5"], "verificationDigest": "b".repeat(64), "creditPoints": 1.0}],
            "requiredDefenses": [{
                "defenseId": "def-1",
                "points": 1.0,
                "alternatives": [{"moves": ["e2e4", "d7d5"], "verificationDigest": "c".repeat(64)}]
            }]
        }],
        "source": {"sourceId": "help-src", "rights": "USABLE", "locator": "help test"},
        "bonusItems": [],
        "partialDecisionMoves": []
    });
    chess2gm_api::storage::exercises::insert_item(
        pool.acquire().await.unwrap().as_mut(),
        &chess2gm_api::storage::exercises::ExerciseItem {
            item_id: "help-item".into(),
            owner_principal_id: None,
            pool: chess2gm_contracts::exercise::ExercisePool::Training,
            source: chess2gm_contracts::exercise::ExerciseSource {
                source_id: "help-src".into(),
                rights_tag: chess2gm_contracts::exercise::ExerciseRights::Synthetic,
                locator: "help test".into(),
            },
            access: chess2gm_api::storage::exercises::ItemAccess::Free,
        },
    )
    .await
    .unwrap();
    let prompt = json!({
        "question": "Find the strongest continuation.",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
            exercise_version_id,position_id,rubric,status,verification_sha256,
            item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
            interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
            $1,$2,$3,'VALIDATED',$4,
            'help-item',1,'CALCULATION','alternatives','DEEP_ANALYSIS','RUBRIC','STAGED',
            'SINGLE','TREE',3,'SAME_THEME',false,'MIXED',$5
         ) ON CONFLICT DO NOTHING",
    )
    .bind(ex_id)
    .bind(pos_id)
    .bind(rubric)
    .bind("d".repeat(64))
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();
    manifest
}

fn submitted_tree(run_id: &str, pos_id: &str, drill: &str, first_move: &str) -> String {
    let fen1 = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec![first_move.into()],
    })
    .unwrap()
    .last_legal_fen;
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": "STANDARD",
        "drill": drill,
        "lifecycle": "SUBMITTED",
        "rootFen": ROOT,
        "history": {"startFen": ROOT, "moves": [], "completeness": "PARTIAL"},
        "committedNodeId": "n1",
        "candidateIds": ["n1"],
        "question": null,
        "elapsedMs": 1200,
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "move": null,
                "ply": 0,
                "mode": "STANDARD",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": ROOT,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n1"],
                "enteredAtMs": 0,
                "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1",
                "parentId": "root",
                "move": first_move,
                "ply": 1,
                "mode": "STANDARD",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": fen1,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 1000,
                "input": "DRAG"
            }
        }
    })
    .to_string()
}

async fn insert_complete_audit(
    pool: &PgPool,
    sub_id: &str,
    job_id: &str,
    audit_id: &str,
    faults: Value,
    evidence: Value,
) {
    let run_id: String =
        sqlx::query_scalar("SELECT run_id::text FROM c2gm.submissions WHERE submission_id=$1")
            .bind(sub_id)
            .fetch_one(pool)
            .await
            .unwrap();
    let (claimed, token): (String, i64) =
        sqlx::query_as("SELECT job_id::text,lease_token FROM c2gm.claim_job('w1',30)")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(claimed, job_id);
    let plan_sha = planning::populate_fixture_plan(pool, job_id).await;
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE', result='{}', accepted_lease_token=$2 WHERE job_id=$1",
    )
    .bind(job_id)
    .bind(token)
    .execute(pool)
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'w1',$2,$3)")
            .bind(job_id)
            .bind(token)
            .bind(&plan_sha)
            .fetch_one(pool)
            .await
            .unwrap()
    );
    let mut full_evidence = evidence;
    if let Value::Object(ref mut map) = full_evidence {
        map.entry("coverage")
            .or_insert_with(|| json!({"required": ["plan"], "assessed": ["plan"]}));
    }
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'w1',$2,$3,'COMPLETE',$4,NULL,$5)",
        )
        .bind(job_id)
        .bind(token)
        .bind(audit_id)
        .bind(faults)
        .bind(full_evidence)
        .fetch_one(pool)
        .await
        .unwrap()
    );
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM c2gm.runs WHERE run_id=$1 FOR UPDATE")
        .bind(&run_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    classify(&mut tx, &run_id).await.unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn pinpoint_and_geometric_hint_refusals_order_ack_and_replay() {
    let (pool, db_name) = isolated_db("help_lifecycle").await;
    let manifest = seed_manifest_and_position(&pool, "help-pos", "help-ev").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    let owner: GuestCredentials = repo.create_guest(7).await.unwrap();
    let outsider: GuestCredentials = repo.create_guest(7).await.unwrap();
    let app = test_app(pool.clone(), repo.clone(), &manifest);

    // 1. Seed run in STAGED policy; help before audit completion -> 409.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,
            analysis_origin,purpose,review_policy,counts_toward_mastery
         ) VALUES('h-run',$1,'help-pos','help-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (status, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "early-help",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (st, sub1_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "h-sub-1",
            "idempotencyKey": "h-sub-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": submitted_tree("h-run", "help-pos", "MIXED", "e2e4")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let job1 = serde_json::from_slice::<Value>(&sub1_bytes).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();

    // While BLIND_CHECK is pending -> 409 BLIND_CHECK_PENDING.
    let (st, err_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "blind-check-help",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&err_bytes).unwrap()["error"]["code"],
        "BLIND_CHECK_PENDING"
    );

    // Confirm blind check -> enters AUDITING, still before self-check -> 409 HELP_UNAVAILABLE.
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/blind-check",
        &owner.secret,
        Some(json!({
            "commandKey": "h-bc-confirm",
            "action": "CONFIRM"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, err_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "auditing-help",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&err_bytes).unwrap()["error"]["code"],
        "HELP_UNAVAILABLE"
    );

    // Complete flawed audit -> transitions to SELF_CHECK (with SELF_CHECK_OFFERED).
    insert_complete_audit(
        &pool,
        "h-sub-1",
        &job1,
        "h-audit-1",
        json!([{"faultId":"f-reply","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
        json!({"primaryFault":"f-reply","highlightSquares":["d7","d5"]}),
    )
    .await;

    // Cross-principal -> 404.
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &outsider.secret,
        Some(json!({
            "commandKey": "outsider-help",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Disallowed tier EVAL_BAR -> 400.
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "eval-bar-disallowed",
            "expectedSubmissionId": "h-sub-1",
            "tier": "EVAL_BAR"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // GEOMETRIC_HINT before PINPOINT -> 409 HELP_UNAVAILABLE.
    let (st, err_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "geom-before-pinpoint",
            "expectedSubmissionId": "h-sub-1",
            "tier": "GEOMETRIC_HINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&err_bytes).unwrap()["error"]["code"],
        "HELP_UNAVAILABLE"
    );

    // Stale expectedSubmissionId -> 409 STALE_SUBMISSION, reveals nothing.
    let (st, err_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "stale-sub-help",
            "expectedSubmissionId": "old-sub-id",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&err_bytes).unwrap()["error"]["code"],
        "STALE_SUBMISSION"
    );

    // Request PINPOINT -> 200 OK, sets state PINPOINT, stores HELP_REQUESTED + help_commands BEFORE returning.
    let (st, pin_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "pinpoint-k1",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pin_view: LearnerReviewView = serde_json::from_slice(&pin_bytes).unwrap();
    let LearnerReviewView::Pinpoint(ref pin) = pin_view else {
        panic!("expected Pinpoint view, got {pin_view:?}");
    };
    assert_eq!(pin.assistance_tier, PinpointTier::Pinpoint);
    assert_eq!(pin.breakdown_node_id, "n1");
    assert!(pin.highlight_squares.is_empty());
    assert!(!pin.question.contains("d7d5"));
    pin_view.validate().unwrap();
    let pinpoint_event_id = pin.assistance_event_id.clone();

    let state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id='h-run'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "PINPOINT");

    // Replay with same commandKey returns identical payload without adding another help event.
    let (st, replay_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "pinpoint-k1",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(replay_bytes, pin_bytes);
    let help_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.help_commands WHERE run_id='h-run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(help_count, 1);

    // Different payload on same commandKey -> 409 IDEMPOTENCY_CONFLICT.
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "pinpoint-k1",
            "expectedSubmissionId": "h-sub-1",
            "tier": "GEOMETRIC_HINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Now request GEOMETRIC_HINT -> 200 OK, grounded squares, no moves in question.
    let (st, geom_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "geom-k1",
            "expectedSubmissionId": "h-sub-1",
            "tier": "GEOMETRIC_HINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let geom_view: LearnerReviewView = serde_json::from_slice(&geom_bytes).unwrap();
    let LearnerReviewView::Pinpoint(ref geom) = geom_view else {
        panic!("expected Pinpoint(GeometricHint), got {geom_view:?}");
    };
    assert_eq!(geom.assistance_tier, PinpointTier::GeometricHint);
    assert_eq!(geom.highlight_squares, vec!["d7", "d5"]);
    assert!(!geom.question.contains("d7d5"));
    geom_view.validate().unwrap();

    // Ack cross-principal -> 404; owner empty body -> 200, idempotent.
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/help/{pinpoint_event_id}/ack"),
        &outsider.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, ack1) = send(
        &app,
        Method::POST,
        &format!("/api/help/{pinpoint_event_id}/ack"),
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, ack2) = send(
        &app,
        Method::POST,
        &format!("/api/help/{pinpoint_event_id}/ack"),
        &owner.secret,
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ack1, ack2);

    // 2. Crash-after-commit scenario + classification must stay ASSISTED (Attempt 2 sound after pinpoint without ack of geom hint).
    let (st, sub2_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "h-sub-2",
            "idempotencyKey": "h-sub-k2",
            "expectedPreviousSubmissionId": "h-sub-1",
            "snapshot": submitted_tree("h-run", "help-pos", "MIXED", "d2d4")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let job2 = serde_json::from_slice::<Value>(&sub2_bytes).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    insert_complete_audit(&pool, "h-sub-2", &job2, "h-audit-2", json!([]), json!({})).await;

    let outcome: String =
        sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id='h-run'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(outcome, "ASSISTED_CORRECTION");

    // Ack AFTER resolution still succeeds (`CORE_EXECUTION_REVIEW.md:80`), while new help request fails 409.
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/help/{}/ack", geom.assistance_event_id),
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "post-res-help",
            "expectedSubmissionId": "h-sub-2",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    // Replaying earlier pinpoint still works cleanly even after resolution.
    let (st, post_res_replay) = send(
        &app,
        Method::POST,
        "/api/runs/h-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "pinpoint-k1",
            "expectedSubmissionId": "h-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(post_res_replay, pin_bytes);

    // 3. Open block refusal + fault without board-grounded fact -> "none available" response cleanly.
    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms)
         VALUES('h-open-block',$1,60000)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            block_id,purpose,review_policy,counts_toward_mastery
         ) VALUES('h-block-run',$1,'help-pos','STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','h-open-block','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let (st, b_sub) = send(
        &app,
        Method::POST,
        "/api/runs/h-block-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "hb-sub-1",
            "idempotencyKey": "hb-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": submitted_tree("h-block-run", "help-pos", "TIMED_MIXED_BLOCK", "e2e4")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let hb_job = serde_json::from_slice::<Value>(&b_sub).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    insert_complete_audit(
        &pool,
        "hb-sub-1",
        &hb_job,
        "hb-audit-1",
        json!([{"faultId":"f-root","code":"AUTHORED_REQUIRED_SLOT_UNMET","nodeId":"root"}]),
        json!({"primaryFault":"f-root"}),
    )
    .await;
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-block-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "blocked-help",
            "expectedSubmissionId": "hb-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Close block, pinpoint then request GEOMETRIC_HINT on fault with NO board-grounded fact -> says unavailable.
    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='h-open-block'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-block-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "unblocked-pin",
            "expectedSubmissionId": "hb-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, no_hint_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-block-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "unblocked-geom",
            "expectedSubmissionId": "hb-sub-1",
            "tier": "GEOMETRIC_HINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let no_hint_view: LearnerReviewView = serde_json::from_slice(&no_hint_bytes).unwrap();
    let LearnerReviewView::Pinpoint(ref nh) = no_hint_view else {
        panic!("expected Pinpoint(GeometricHint), got {no_hint_view:?}");
    };
    assert_eq!(nh.assistance_tier, PinpointTier::GeometricHint);
    assert!(nh.highlight_squares.is_empty());
    assert!(
        nh.question
            .to_ascii_lowercase()
            .contains("no board-grounded hint")
    );

    // 4. Rubric-grounded GEOMETRIC_HINT derives defense squares without evidence.highlightSquares and never leaks moves.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,
            analysis_origin,purpose,review_policy,counts_toward_mastery
         ) VALUES('h-rubric-run',$1,'help-pos','help-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let (st, rb_sub) = send(
        &app,
        Method::POST,
        "/api/runs/h-rubric-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "hr-sub-1",
            "idempotencyKey": "hr-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": submitted_tree("h-rubric-run", "help-pos", "MIXED", "e2e4")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    let hr_job = serde_json::from_slice::<Value>(&rb_sub).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-rubric-run/blind-check",
        &owner.secret,
        Some(json!({
            "commandKey": "hr-bc-confirm",
            "action": "CONFIRM"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    insert_complete_audit(
        &pool,
        "hr-sub-1",
        &hr_job,
        "hr-audit-1",
        json!([{"faultId":"f-def","code":"AUTHORED_REQUIRED_SLOT_UNMET","nodeId":"n1"}]),
        json!({"primaryFault":"f-def"}),
    )
    .await;
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/h-rubric-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "hr-pin",
            "expectedSubmissionId": "hr-sub-1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, hr_geom_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/h-rubric-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "hr-geom",
            "expectedSubmissionId": "hr-sub-1",
            "tier": "GEOMETRIC_HINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let LearnerReviewView::Pinpoint(ref hr_geom) = serde_json::from_slice(&hr_geom_bytes).unwrap()
    else {
        panic!("expected Pinpoint(GeometricHint)");
    };
    assert_eq!(hr_geom.highlight_squares, vec!["d7", "d5"]);
    assert!(!hr_geom.question.contains("d7d5"));
    drop(app);
    drop(repo);
    drop_db(pool, &db_name).await;
}
