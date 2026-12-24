//! PostgreSQL & HTTP checks for stage-safe learner projections (`T-012-04`).
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig, router,
    storage::{
        GuestCredentials, Repository,
        exposures::is_unseen,
        migrate,
        resolutions::{
            ResolutionInput, ResolutionOutcome, ResolutionVerification, insert_resolution,
        },
        review::{ReviewEventKind, insert_review_event},
    },
};
use chess2gm_contracts::{
    ReplayRequest,
    views::{LearnerReviewView, PinpointTier},
};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[path = "support/planning.rs"]
mod planning;

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated_db(name: &str) -> PgPool {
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
    let drop_sql = sqlx::AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"));
    sqlx::query(drop_sql).execute(&admin).await.unwrap();
    let create_sql = sqlx::AssertSqlSafe(format!("CREATE DATABASE {db_name}"));
    sqlx::query(create_sql).execute(&admin).await.unwrap();
    opts = opts.database(&db_name);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    pool
}

async fn drop_db(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let db_name = format!("c2gm_{name}_{}", std::process::id());
    let drop_sql = sqlx::AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db_name} WITH (FORCE)"));
    sqlx::query(drop_sql).execute(&admin).await.unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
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

async fn commit_attempt(
    app: &Router,
    secret: &str,
    run_id: &str,
    submission_id: &str,
    idempotency_key: &str,
    snapshot: String,
) -> String {
    let (status, bytes) = send(
        app,
        Method::POST,
        &format!("/api/runs/{run_id}/submissions"),
        secret,
        Some(json!({
            "submissionId": submission_id,
            "idempotencyKey": idempotency_key,
            "expectedPreviousSubmissionId": null,
            "snapshot": snapshot,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["jobId"].as_str().unwrap().to_owned()
}

async fn send(
    app: &Router,
    method: Method,
    path: &str,
    secret: &str,
    body: Option<Value>,
) -> (StatusCode, Vec<u8>) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {secret}"));
    let payload = if let Some(json_body) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(json_body.to_string())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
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

fn submitted_tree(run_id: &str, position_id: &str, drill: &str, best_move: &str) -> String {
    let fen1 = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec![best_move.into()],
    })
    .unwrap()
    .last_legal_fen;
    let fen2 = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec![best_move.into(), "e7e5".into()],
    })
    .unwrap()
    .last_legal_fen;
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": ROOT,
        "drill": drill,
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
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
                "ply": 1,
                "mode": "STANDARD",
                "move": best_move,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": fen1,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": ["n2"],
                "enteredAtMs": 1000,
                "input": "DRAG"
            },
            "n2": {
                "nodeId": "n2",
                "parentId": "n1",
                "ply": 2,
                "mode": "STANDARD",
                "move": "e7e5",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": fen2,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 2000,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 1000,
        "history": {
            "startFen": ROOT,
            "moves": [],
            "completeness": "COMPLETE"
        }
    })
    .to_string()
}

async fn seed_authored_setup(pool: &PgPool) {
    let manifest = "a".repeat(64);
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor)
         VALUES($1,'{\"purpose\":\"REVIEW_VIEW_TEST\"}') ON CONFLICT DO NOTHING",
    )
    .bind(&manifest)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('view-pos',$1,$2,'{}','SYNTHETIC',$3)
         ON CONFLICT DO NOTHING",
    )
    .bind(ROOT)
    .bind(json!({"startFen": ROOT, "moves": [], "completeness": "COMPLETE"}))
    .bind(position_key(ROOT).unwrap())
    .execute(pool)
    .await
    .unwrap();

    let mut conn = pool.acquire().await.unwrap();
    chess2gm_api::storage::exercises::insert_item(
        &mut conn,
        &chess2gm_api::storage::exercises::ExerciseItem {
            item_id: "view-item".into(),
            owner_principal_id: None,
            pool: chess2gm_contracts::exercise::ExercisePool::Training,
            source: chess2gm_contracts::exercise::ExerciseSource {
                source_id: "view-test".into(),
                rights_tag: chess2gm_contracts::exercise::ExerciseRights::Synthetic,
                locator: "review view fixture".into(),
            },
            access: chess2gm_api::storage::exercises::ItemAccess::Free,
        },
    )
    .await
    .unwrap();

    let rubric = json!({
        "kind": "RUBRIC",
        "rubric": {
            "rubricId": "rv-rubric",
            "version": "1",
            "positionId": "view-pos",
            "trainingSide": "w",
            "goal": "FIND_THE_WIN",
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
                "sourceId": "view-test",
                "rights": "SYNTHETIC",
                "locator": "review view fixture"
            },
            "bonusItems": [],
            "partialDecisionMoves": []
        }
    });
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
            'view-ev','view-pos',$1,'VALIDATED',$2,
            'view-item',1,'CALCULATION','alternatives','DEEP_ANALYSIS','RUBRIC','STAGED',
            'SINGLE','TREE',3,'SAME_THEME',false,'MIXED',$3
         ) ON CONFLICT DO NOTHING",
    )
    .bind(rubric)
    .bind("b".repeat(64))
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();
}

async fn finish_submission_audit(
    pool: &PgPool,
    job_id: &str,
    audit_id: &str,
    status: &str,
    faults: Value,
    grade: Option<Value>,
    evidence: Value,
) {
    if status == "COMPLETE" {
        let (claimed, token): (String, i64) = sqlx::query_as(
            "SELECT job_id::text,lease_token FROM c2gm.claim_job('fixture-worker',30)",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(claimed, job_id);
        let digest = planning::populate_fixture_plan(pool, job_id).await;
        sqlx::query(
            "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1",
        )
        .bind(job_id)
        .bind(token)
        .execute(pool)
        .await
        .unwrap();
        assert!(
            sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'fixture-worker',$2,$3)")
                .bind(job_id)
                .bind(token)
                .bind(digest)
                .fetch_one(pool)
                .await
                .unwrap()
        );
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT c2gm.finish_audit($1,'fixture-worker',$2,$3,'COMPLETE',$4,$5,$6)",
            )
            .bind(job_id)
            .bind(token)
            .bind(audit_id)
            .bind(faults)
            .bind(grade)
            .bind(evidence)
            .fetch_one(pool)
            .await
            .unwrap()
        );
    } else if status == "FAILED" {
        sqlx::query(
            "UPDATE c2gm.audit_jobs SET state='FAILED',lease_owner=NULL,lease_until=NULL WHERE job_id=$1",
        )
        .bind(job_id)
        .execute(pool)
        .await
        .unwrap();
    }
}

fn authored_grade(sound: bool) -> Value {
    json!({
        "rubricId": "rv-rubric",
        "rubricVersion": "1",
        "maxBasePoints": 2.0,
        "basePoints": if sound { 2.0 } else { 0.0 },
        "bonusPoints": 0.0,
        "coveredBranches": if sound { 1 } else { 0 },
        "totalBranches": 1
    })
}

#[derive(Debug, PartialEq, Eq)]
struct BlindCheckProbe {
    review_bytes: Vec<u8>,
    job_bytes: Vec<u8>,
    cancel: (StatusCode, Vec<u8>),
    recover: (StatusCode, Vec<u8>),
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn blind_check_routes_are_byte_identical_across_audit_states_and_outcomes() {
    let mut responses: Vec<BlindCheckProbe> = Vec::new();
    let manifest = "a".repeat(64);
    for (idx, (sound, audit_state)) in [
        (true, "PENDING"),
        (true, "COMPLETE"),
        (true, "FAILED"),
        (false, "PENDING"),
        (false, "COMPLETE"),
        (false, "FAILED"),
    ]
    .into_iter()
    .enumerate()
    {
        let pool = isolated_db(&format!("blind_{idx}")).await;
        seed_authored_setup(&pool).await;
        let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
        let guest = repo.create_guest(1).await.unwrap();
        let app = test_app(pool.clone(), repo.clone(), &manifest);

        sqlx::query(
            "INSERT INTO c2gm.runs(
                run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
                purpose,review_policy,counts_toward_mastery
             ) VALUES('bc-fixed-run',$1,'view-pos','view-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
        )
        .bind(&guest.principal_id)
        .execute(&pool)
        .await
        .unwrap();

        let job_id = commit_attempt(
            &app,
            &guest.secret,
            "bc-fixed-run",
            "bc-fixed-sub",
            "bc-fixed-key",
            submitted_tree("bc-fixed-run", "view-pos", "MIXED", "e2e4"),
        )
        .await;

        let faults = if sound {
            json!([])
        } else {
            json!([{"faultId": "f1", "code": "AUTHORED_REQUIRED_SLOT_UNMET", "nodeId": "n1"}])
        };
        let audit_id = if sound { "bc-sound-a1" } else { "bc-flawed-a1" };
        finish_submission_audit(
            &pool,
            &job_id,
            audit_id,
            audit_state,
            faults,
            Some(authored_grade(sound)),
            json!({
                "coverage": {"required": ["main"], "assessed": ["main"]},
                "slotResults": [{
                    "slotId": "main",
                    "nodeId": "n1",
                    "required": true,
                    "status": if sound { "MATCHED" } else { "MISSING" },
                    "points": if sound { 2.0 } else { 0.0 },
                    "limitation": null
                }]
            }),
        )
        .await;

        let (review_status, review_bytes) = send(
            &app,
            Method::GET,
            "/api/runs/bc-fixed-run/review",
            &guest.secret,
            None,
        )
        .await;
        assert_eq!(review_status, StatusCode::OK);
        let view: LearnerReviewView = serde_json::from_slice(&review_bytes).unwrap();
        assert!(matches!(view, LearnerReviewView::BlindCheck(_)));

        let raw = std::str::from_utf8(&review_bytes).unwrap();
        for forbidden in [
            "n1",
            "n2",
            "e2e4",
            "e7e5",
            "AUTHORED_REQUIRED_SLOT_UNMET",
            "grade",
            "rubric",
            "fault",
        ] {
            assert!(!raw.contains(forbidden), "blind check leaked {forbidden}");
        }

        let (job_status, job_bytes) = send(
            &app,
            Method::GET,
            &format!("/api/jobs/{job_id}"),
            &guest.secret,
            None,
        )
        .await;
        assert_eq!(job_status, StatusCode::OK);

        let cancel = send(
            &app,
            Method::POST,
            &format!("/api/jobs/{job_id}/cancel"),
            &guest.secret,
            None,
        )
        .await;
        assert_eq!(cancel.0, StatusCode::CONFLICT);

        let recover = send(
            &app,
            Method::POST,
            "/api/submissions/bc-fixed-sub/recover",
            &guest.secret,
            Some(json!({"commandKey": "rec-key"})),
        )
        .await;
        assert_eq!(recover.0, StatusCode::CONFLICT);

        let review_exposures: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
        )
        .bind(&guest.principal_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(review_exposures, 0);

        responses.push(BlindCheckProbe {
            review_bytes,
            job_bytes,
            cancel,
            recover,
        });
        drop(app);
        drop_db(pool, &format!("blind_{idx}")).await;
    }

    for entry in &responses[1..] {
        assert_eq!(entry, &responses[0], "blind check routes differed");
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn review_projection_gates_stages_exposures_blocks_and_cross_principal_access() {
    let pool = isolated_db("review_stages").await;
    seed_authored_setup(&pool).await;
    let manifest = "a".repeat(64);
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let owner: GuestCredentials = repo.create_guest(1).await.unwrap();
    let other: GuestCredentials = repo.create_guest(1).await.unwrap();
    let app = test_app(pool.clone(), repo.clone(), &manifest);

    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('stage-run',$1,'view-pos','view-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    // 1. ANALYZING before any submission.
    let (status, body) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let view: LearnerReviewView = serde_json::from_slice(&body).unwrap();
    assert!(matches!(view, LearnerReviewView::Analyzing(_)));

    // Cross-principal returns 404.
    let (foreign_status, _) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &other.secret,
        None,
    )
    .await;
    assert_eq!(foreign_status, StatusCode::NOT_FOUND);

    // 2. Submit flawed Attempt 1 -> BLIND_CHECK, confirm -> SELF_CHECK.
    let job_id = commit_attempt(
        &app,
        &owner.secret,
        "stage-run",
        "stage-s1",
        "stage-sub-key",
        submitted_tree("stage-run", "view-pos", "MIXED", "e2e4"),
    )
    .await;
    let flaws = json!([{"faultId": "f1", "code": "AUTHORED_REQUIRED_SLOT_UNMET", "nodeId": "n1"}]);
    finish_submission_audit(
        &pool,
        &job_id,
        "stage-a1",
        "COMPLETE",
        flaws,
        Some(authored_grade(false)),
        json!({
            "coverage": {"required": ["main"], "assessed": ["main"]},
            "slotResults": [{
                "slotId": "main",
                "nodeId": "n1",
                "required": true,
                "status": "MISSING",
                "points": 0.0,
                "limitation": null
            }]
        }),
    )
    .await;

    let (confirm_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/stage-run/blind-check",
        &owner.secret,
        Some(json!({"commandKey": "bc-confirm", "action": "CONFIRM"})),
    )
    .await;
    assert_eq!(confirm_status, StatusCode::OK);

    let (sc_status, sc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(sc_status, StatusCode::OK);
    let sc_view: LearnerReviewView = serde_json::from_slice(&sc_bytes).unwrap();
    assert!(matches!(sc_view, LearnerReviewView::SelfCheck(_)));
    let sc_raw = std::str::from_utf8(&sc_bytes).unwrap();
    for forbidden in [
        "n1",
        "n2",
        "e2e4",
        "d2d4",
        "AUTHORED_REQUIRED_SLOT_UNMET",
        "grade",
    ] {
        assert!(!sc_raw.contains(forbidden), "self check leaked {forbidden}");
    }
    let exposures_after_self_check: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
    )
    .bind(&owner.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(exposures_after_self_check, 0);

    // 3. PINPOINT records breakdown node board once and deduplicates repeat reads.
    let mut tx = pool.begin().await.unwrap();
    insert_review_event(
        &mut tx,
        "stage-run",
        Some("stage-s1"),
        ReviewEventKind::HelpRequested,
    )
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
         VALUES('stage-help','stage-run','stage-s1','help-key','PINPOINT')",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE c2gm.runs SET state='PINPOINT',revision=revision+1 WHERE run_id='stage-run'",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let (pin_status, pin_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(pin_status, StatusCode::OK);
    let pin_view: LearnerReviewView = serde_json::from_slice(&pin_bytes).unwrap();
    let expected_fen = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec!["e2e4".into()],
    })
    .unwrap()
    .last_legal_fen;
    match &pin_view {
        LearnerReviewView::Pinpoint(p) => {
            assert_eq!(p.breakdown_node_id, "n1");
            assert_eq!(p.current_fen, expected_fen);
            assert_eq!(p.assistance_tier, PinpointTier::Pinpoint);
            assert!(p.highlight_squares.is_empty());
        }
        other => panic!("expected Pinpoint, got {other:?}"),
    }
    let exposures_after_pin1: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
    )
    .bind(&owner.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(exposures_after_pin1, 1);

    let (pin_status_2, _) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(pin_status_2, StatusCode::OK);
    let exposures_after_pin2: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
    )
    .bind(&owner.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(exposures_after_pin2, 1);

    // 4. SPARRING records challenge board and projects SparringView.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenges(challenge_id,run_id,source_audit_id,fault_ids,legal_ancestor_fen)
         VALUES('stage-ch','stage-run','stage-a1','[\"f1\"]',$1)",
    )
    .bind(&expected_fen)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE c2gm.runs SET state='SPARRING',revision=revision+1 WHERE run_id='stage-run'",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let (sp_status, sp_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/stage-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(sp_status, StatusCode::OK);
    let sp_view: LearnerReviewView = serde_json::from_slice(&sp_bytes).unwrap();
    assert!(matches!(sp_view, LearnerReviewView::Sparring(_)));

    // 5. Open block barrier hides stored solution & resolution and records zero exposures.
    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms)
         VALUES('open-block',$1,60000)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            block_id,purpose,review_policy,counts_toward_mastery
         ) VALUES('block-run',$1,'view-pos','view-ev','STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','open-block','PRACTICE','DEFERRED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let block_acc = repo
        .accept_submission(
            &owner.principal_id,
            "block-s1",
            "block-sub-key",
            &manifest,
            &submitted_tree("block-run", "view-pos", "TIMED_MIXED_BLOCK", "e2e4"),
        )
        .await
        .unwrap();
    finish_submission_audit(
        &pool,
        &block_acc.job_id,
        "block-sound-a1",
        "COMPLETE",
        json!([]),
        Some(authored_grade(true)),
        json!({"coverage": {"required": ["main"], "assessed": ["main"]}}),
    )
    .await;
    let mut tx = pool.begin().await.unwrap();
    insert_resolution(
        &mut tx,
        &ResolutionInput {
            run_id: "block-run",
            initial_submission_id: Some("block-s1"),
            initial_audit_id: Some("block-sound-a1"),
            final_submission_id: Some("block-s1"),
            outcome: ResolutionOutcome::InitialSuccess,
            verification: ResolutionVerification::Submission {
                audit_id: "block-sound-a1",
            },
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let d4_d5_fen = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec!["d2d4".into(), "d7d5".into()],
    })
    .unwrap()
    .last_legal_fen;
    let d4_d5_key = position_key(&d4_d5_fen).unwrap();
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        is_unseen(&mut conn, &owner.principal_id, Some(&d4_d5_key))
            .await
            .unwrap()
    );

    let (blk_status, blk_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/block-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(blk_status, StatusCode::OK);
    let blk_view: LearnerReviewView = serde_json::from_slice(&blk_bytes).unwrap();
    assert!(matches!(blk_view, LearnerReviewView::Auditing(_)));
    assert!(
        is_unseen(&mut conn, &owner.principal_id, Some(&d4_d5_key))
            .await
            .unwrap()
    );

    // Closing the block reveals ReceiptView and records solution/bestLine exposures.
    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='open-block'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (rc_status, rc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/block-run/review",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(rc_status, StatusCode::OK);
    let rc_view: LearnerReviewView = serde_json::from_slice(&rc_bytes).unwrap();
    match &rc_view {
        LearnerReviewView::Receipt(receipt) => {
            assert_eq!(
                receipt.best_line.as_deref(),
                Some(["d2d4".into(), "d7d5".into(), "c2c4".into()].as_slice())
            );
            assert!(!receipt.player_lines.is_empty());
        }
        other => panic!("expected Receipt, got {other:?}"),
    }
    assert!(
        !is_unseen(&mut conn, &owner.principal_id, Some(&d4_d5_key))
            .await
            .unwrap()
    );
    drop(conn);
    drop_db(pool, "review_stages").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn give_up_and_receipt_enforce_barriers_late_audits_and_exposures() {
    use chess2gm_contracts::{
        evidence::{ResolutionOutcome, ResolutionVerificationV2},
        views::ReceiptView,
    };

    let pool = isolated_db("giveup_receipt").await;
    seed_authored_setup(&pool).await;
    let manifest = "a".repeat(64);
    let alt_manifest = "e".repeat(64);
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor)
         VALUES($1,'{\"purpose\":\"REPROCESS_TEST\"}') ON CONFLICT DO NOTHING",
    )
    .bind(&alt_manifest)
    .execute(&pool)
    .await
    .unwrap();
    let repo = Repository::new(pool.clone(), 4, 20, 100).unwrap();
    let owner = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();
    let app = test_app(pool.clone(), repo.clone(), &manifest);

    // 1. Precommit give-up: receipt 404 before resolution records nothing; receipt after records best line.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('gu-pre',$1,'view-pos','view-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (pre_rc_status, _) = send(
        &app,
        Method::GET,
        "/api/runs/gu-pre/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(pre_rc_status, StatusCode::NOT_FOUND);
    let rev_exp: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
    )
    .bind(&owner.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rev_exp, 0);

    let (foreign_gu, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-pre/give-up",
        &other.secret,
        Some(json!({"commandKey": "foreign-gu"})),
    )
    .await;
    assert_eq!(foreign_gu, StatusCode::NOT_FOUND);

    let (gu_status, gu_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/gu-pre/give-up",
        &owner.secret,
        Some(json!({"commandKey": "pre-gu"})),
    )
    .await;
    assert_eq!(gu_status, StatusCode::OK);
    let gu_body: Value = serde_json::from_slice(&gu_bytes).unwrap();
    assert_eq!(gu_body["outcome"], "GIVEN_UP");

    // Replay returns identical bytes; a fresh commandKey on a resolved run returns 409.
    let (replay_status, replay_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/gu-pre/give-up",
        &owner.secret,
        Some(json!({"commandKey": "pre-gu"})),
    )
    .await;
    assert_eq!(replay_status, StatusCode::OK);
    assert_eq!(replay_bytes, gu_bytes);

    let (dup_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-pre/give-up",
        &owner.secret,
        Some(json!({"commandKey": "second-gu"})),
    )
    .await;
    assert_eq!(dup_status, StatusCode::CONFLICT);

    let sub_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id='gu-pre'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(sub_count, 0);

    let (foreign_rc, _) = send(
        &app,
        Method::GET,
        "/api/runs/gu-pre/receipt",
        &other.secret,
        None,
    )
    .await;
    assert_eq!(foreign_rc, StatusCode::NOT_FOUND);

    let (rc_status, rc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/gu-pre/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(rc_status, StatusCode::OK);
    let receipt: ReceiptView = serde_json::from_slice(&rc_bytes).unwrap();
    assert_eq!(receipt.resolution.outcome, ResolutionOutcome::GivenUp);
    assert!(matches!(
        receipt.resolution.verification,
        ResolutionVerificationV2::GiveUp {}
    ));
    assert!(receipt.resolution.initial_submission_id.is_none());
    assert!(receipt.resolution.initial_audit_id.is_none());
    assert!(receipt.resolution.final_submission_id.is_none());
    assert!(receipt.initial_audit.is_none() && receipt.final_audit.is_none());
    assert!(receipt.summary.contains("not a success"));
    assert_eq!(
        receipt.best_line.as_deref(),
        Some(["d2d4".into(), "d7d5".into(), "c2c4".into()].as_slice())
    );
    let d4_d5_fen = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: vec!["d2d4".into(), "d7d5".into()],
    })
    .unwrap()
    .last_legal_fen;
    let d4_d5_key = position_key(&d4_d5_fen).unwrap();
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        !is_unseen(&mut conn, &owner.principal_id, Some(&d4_d5_key))
            .await
            .unwrap()
    );

    // 2. Pending-audit give-up leaves live job intact and ignores late audit in receipt.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('gu-pending',$1,'view-pos','view-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let pending_job = commit_attempt(
        &app,
        &owner.secret,
        "gu-pending",
        "gu-p-s1",
        "gu-p-k1",
        submitted_tree("gu-pending", "view-pos", "MIXED", "e2e4"),
    )
    .await;

    let (p_gu_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-pending/give-up",
        &owner.secret,
        Some(json!({"commandKey": "p-gu"})),
    )
    .await;
    assert_eq!(p_gu_status, StatusCode::OK);
    let job_state: String = sqlx::query_scalar("SELECT state FROM c2gm.audit_jobs WHERE job_id=$1")
        .bind(&pending_job)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(job_state, "QUEUED");

    finish_submission_audit(
        &pool,
        &pending_job,
        "gu-p-late-a1",
        "COMPLETE",
        json!([]),
        Some(authored_grade(true)),
        json!({"coverage": {"required": ["main"], "assessed": ["main"]}}),
    )
    .await;
    let mut tx = pool.begin().await.unwrap();
    chess2gm_api::audit::stage::on_job_ended(&mut tx, "gu-pending")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let (p_rc_status, p_rc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/gu-pending/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(p_rc_status, StatusCode::OK);
    let p_receipt: ReceiptView = serde_json::from_slice(&p_rc_bytes).unwrap();
    assert_eq!(
        p_receipt.resolution.final_submission_id.as_deref(),
        Some("gu-p-s1")
    );
    assert!(p_receipt.initial_audit.is_none());
    assert!(p_receipt.final_audit.is_none());

    // 3. Give-up after self-check retains pinned baseline even when a reprocess audit exists.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('gu-sc',$1,'view-pos','view-ev','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let sc_job = commit_attempt(
        &app,
        &owner.secret,
        "gu-sc",
        "gu-sc-s1",
        "gu-sc-k1",
        submitted_tree("gu-sc", "view-pos", "MIXED", "e2e4"),
    )
    .await;
    finish_submission_audit(
        &pool,
        &sc_job,
        "gu-sc-a1",
        "COMPLETE",
        json!([{"faultId": "f1", "code": "AUTHORED_REQUIRED_SLOT_UNMET", "nodeId": "n1"}]),
        Some(authored_grade(false)),
        json!({"coverage": {"required": ["main"], "assessed": ["main"]}}),
    )
    .await;
    let (conf_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-sc/blind-check",
        &owner.secret,
        Some(json!({"commandKey": "gu-sc-conf", "action": "CONFIRM"})),
    )
    .await;
    assert_eq!(conf_status, StatusCode::OK);

    let reprocess_job: String = sqlx::query_scalar(
        "INSERT INTO c2gm.audit_jobs(job_id,submission_id,manifest_sha256,input_sha256,kind)
         SELECT gen_random_uuid()::text,submission_id,$1,snapshot_sha256,'REPROCESS'
         FROM c2gm.submissions WHERE submission_id='gu-sc-s1' RETURNING job_id::text",
    )
    .bind(&alt_manifest)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.work_units(work_unit_id,job_id,coverage_key,kind,input,required)
         VALUES('gu-reprocess-unit',$1,'gu-reprocess-rubric','RUBRIC','{}',true)",
    )
    .bind(&reprocess_job)
    .execute(&pool)
    .await
    .unwrap();
    let (rep_claimed, rep_token): (String, i64) = sqlx::query_as(
        "SELECT job_id::text,lease_token FROM c2gm.claim_job('reprocess-worker',30)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rep_claimed, reprocess_job);
    sqlx::query(
        "UPDATE c2gm.work_units SET state='COMPLETE',result='{}',accepted_lease_token=$2 WHERE job_id=$1",
    )
    .bind(&reprocess_job)
    .bind(rep_token)
    .execute(&pool)
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT c2gm.seal_plan($1,'reprocess-worker',$2,$3)")
            .bind(&reprocess_job)
            .bind(rep_token)
            .bind("f".repeat(64))
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'reprocess-worker',$2,'gu-sc-reprocess','COMPLETE','[]',$3,$4,'gu-sc-a1')",
        )
        .bind(&reprocess_job)
        .bind(rep_token)
        .bind(authored_grade(true))
        .bind(json!({"coverage": {"required": ["main"], "assessed": ["main"]}}))
        .fetch_one(&pool)
        .await
        .unwrap()
    );

    let (sc_gu_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-sc/give-up",
        &owner.secret,
        Some(json!({"commandKey": "sc-gu"})),
    )
    .await;
    assert_eq!(sc_gu_status, StatusCode::OK);
    let (sc_rc_status, sc_rc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/gu-sc/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(sc_rc_status, StatusCode::OK);
    let sc_receipt: ReceiptView = serde_json::from_slice(&sc_rc_bytes).unwrap();
    assert_eq!(
        sc_receipt
            .initial_audit
            .as_ref()
            .map(|a| a.audit_id.as_str()),
        Some("gu-sc-a1")
    );
    assert_eq!(
        sc_receipt
            .initial_audit
            .as_ref()
            .map(|a| a.evaluator_manifest_sha256.as_str()),
        Some(manifest.as_str())
    );

    // 4. Give-up in an open block is stored immediately, while receipt stays 404 until closed.
    sqlx::query(
        "INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms)
         VALUES('gu-block',$1,60000)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
            block_id,purpose,review_policy,counts_toward_mastery
         ) VALUES('gu-blk-run',$1,'view-pos','view-ev','STANDARD','TIMED_MIXED_BLOCK','FIRST_EXPOSURE','gu-block','PRACTICE','DEFERRED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let _ = commit_attempt(
        &app,
        &owner.secret,
        "gu-blk-run",
        "gu-blk-s1",
        "gu-blk-k1",
        submitted_tree("gu-blk-run", "view-pos", "TIMED_MIXED_BLOCK", "e2e4"),
    )
    .await;
    let (blk_gu_status, _) = send(
        &app,
        Method::POST,
        "/api/runs/gu-blk-run/give-up",
        &owner.secret,
        Some(json!({"commandKey": "blk-gu"})),
    )
    .await;
    assert_eq!(blk_gu_status, StatusCode::OK);
    let (blk_rc_open, _) = send(
        &app,
        Method::GET,
        "/api/runs/gu-blk-run/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(blk_rc_open, StatusCode::NOT_FOUND);

    sqlx::query(
        "UPDATE c2gm.training_blocks SET closed_at=clock_timestamp() WHERE block_id='gu-block'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (blk_rc_closed, blk_rc_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/gu-blk-run/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(blk_rc_closed, StatusCode::OK);
    let blk_receipt: ReceiptView = serde_json::from_slice(&blk_rc_bytes).unwrap();
    assert_eq!(blk_receipt.resolution.outcome, ResolutionOutcome::GivenUp);
    assert_eq!(
        blk_receipt.resolution.final_submission_id.as_deref(),
        Some("gu-blk-s1")
    );
    drop(conn);
    drop_db(pool, "giveup_receipt").await;
}
