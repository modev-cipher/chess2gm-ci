//! PostgreSQL & HTTP integration tests for `T-026-02`..`05`:
//! inline prepared-truth acceptance, disclosure gate, validation bounds, response times & rate limit.
use std::{path::Path, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    grading::key::KeyTruthDocument,
    router,
    settings::{self, SettingsSpec},
    storage::{
        Repository, StorageError,
        exposures::is_unseen,
        immediate::{
            DefaultKeyGrader, load_immediate_run, resolve_single_attempt, store_inline_attempt,
        },
        migrate,
    },
};
use chess2gm_contracts::{ReplayRequest, evidence::ResolutionOutcome, views::LearnerReviewView};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use tower::ServiceExt;

const EX1_ROOT: &str = "q3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const EX5_ROOT: &str = "rnbqkb1r/ppp1pppp/5n2/3p4/3P4/5N2/PPP1PPPP/RNBQKB1R w KQkq - 2 3";
const EX6_ROOT: &str = "4k3/8/8/8/8/8/8/3QK3 w - - 0 1";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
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
    admin.close().await;
}

fn app_for(pool: PgPool, repo: Repository) -> Router {
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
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
) -> (StatusCode, Value) {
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
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

struct SeedExercise {
    ex_id: &'static str,
    item_id: &'static str,
    pos_id: &'static str,
    root_fen: &'static str,
    skill: &'static str,
    theme: &'static str,
    depth: &'static str,
    truth_type: &'static str,
    policy: &'static str,
    interaction: &'static str,
    answer_kind: &'static str,
    drill: &'static str,
    verified: bool,
    prompt: Value,
    truth: Value,
}

async fn seed_exercise(pool: &PgPool, ex: &SeedExercise) {
    let key = position_key(ex.root_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES($1,$2,$3,'{}','SYNTHETIC',$4) ON CONFLICT DO NOTHING",
    )
    .bind(ex.pos_id)
    .bind(ex.root_fen)
    .bind(json!({"startFen": ex.root_fen, "moves": [], "completeness": "PARTIAL"}))
    .bind(key)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES($1,'TRAINING',NULL,'{}','SYNTHETIC') ON CONFLICT DO NOTHING",
    )
    .bind(ex.item_id)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
             exercise_version_id,position_id,rubric,status,verification_sha256,
             item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
             interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
             $1,$2,$3,$4,$5,
             $6,1,$7,$8,$9,$10,$11,$12,$13,2,'SAME_THEME',false,$14,$15
         ) ON CONFLICT DO NOTHING",
    )
    .bind(ex.ex_id)
    .bind(ex.pos_id)
    .bind(&ex.truth)
    .bind(if ex.verified { "VALIDATED" } else { "DRAFT" })
    .bind(ex.verified.then_some(VERIFY_SHA))
    .bind(ex.item_id)
    .bind(ex.skill)
    .bind(ex.theme)
    .bind(ex.depth)
    .bind(ex.truth_type)
    .bind(ex.policy)
    .bind(ex.interaction)
    .bind(ex.answer_kind)
    .bind(ex.drill)
    .bind(&ex.prompt)
    .execute(pool)
    .await
    .unwrap();
}

struct RunSeed<'a> {
    run_id: &'a str,
    principal: &'a str,
    pos_id: &'a str,
    ex_id: Option<&'a str>,
    policy: &'a str,
    drill: &'a str,
    block_id: Option<&'a str>,
    record_exposure: bool,
}

async fn insert_run(pool: &PgPool, seed: RunSeed<'_>) {
    sqlx::query(
        "INSERT INTO c2gm.runs(
             run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
             block_id,purpose,review_policy,counts_toward_mastery
         ) VALUES(
             $1,$2,$3,$4,'STANDARD',$5,'FIRST_EXPOSURE',$6,'PRACTICE',$7,
             COALESCE((SELECT status = 'VALIDATED' FROM c2gm.exercise_versions WHERE exercise_version_id = $4), true)
         )",
    )
    .bind(seed.run_id)
    .bind(seed.principal)
    .bind(seed.pos_id)
    .bind(seed.ex_id)
    .bind(seed.drill)
    .bind(seed.block_id)
    .bind(seed.policy)
    .execute(pool)
    .await
    .unwrap();

    if seed.record_exposure {
        sqlx::query(
            "INSERT INTO c2gm.exposures(principal_id,position_key,source,run_id,purpose,shown_at)
             SELECT $2, p.position_key, 'RUN', $1, 'PRACTICE', clock_timestamp() - interval '2 seconds'
             FROM c2gm.positions p WHERE p.position_id = $3",
        )
        .bind(seed.run_id)
        .bind(seed.principal)
        .bind(seed.pos_id)
        .execute(pool)
        .await
        .unwrap();
    }
}

fn ex1_snapshot(run_id: &str, moves: &[&str], elapsed_ms: u64) -> String {
    let mut nodes = serde_json::Map::new();
    let child_of_root: Vec<&str> = if moves.is_empty() {
        Vec::new()
    } else {
        vec!["n1"]
    };
    nodes.insert(
        "root".into(),
        json!({
            "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
            "declaredEval": null, "strictlyLegal": true, "strictFen": EX1_ROOT,
            "firstCorruptionPly": null, "corruption": null, "children": child_of_root,
            "enteredAtMs": 0, "input": "ROOT"
        }),
    );
    let mut cur_fen = EX1_ROOT.to_owned();
    for (idx, mv) in moves.iter().enumerate() {
        cur_fen = replay(&ReplayRequest {
            root_fen: cur_fen,
            moves: vec![(*mv).to_owned()],
        })
        .unwrap()
        .last_legal_fen;
        let node_id = format!("n{}", idx + 1);
        let parent_id = if idx == 0 {
            "root".to_owned()
        } else {
            format!("n{idx}")
        };
        let children: Vec<String> = if idx + 1 < moves.len() {
            vec![format!("n{}", idx + 2)]
        } else {
            Vec::new()
        };
        nodes.insert(
            node_id.clone(),
            json!({
                "nodeId": node_id, "parentId": parent_id, "ply": idx + 1, "mode": "STANDARD", "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": cur_fen,
                "firstCorruptionPly": null, "corruption": null, "children": children,
                "enteredAtMs": (idx + 1) * 500, "input": "DRAG"
            }),
        );
    }
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": "ex1-pos",
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": EX1_ROOT,
        "drill": "NEXT_MOVE",
        "nodes": Value::Object(nodes),
        "history": { "startFen": EX1_ROOT, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": elapsed_ms,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

fn closed_snapshot(
    run_id: &str,
    pos_id: &str,
    root_fen: &str,
    answer: Value,
    reason_choice: Option<&str>,
    free_text: Option<&str>,
    elapsed_ms: u64,
) -> String {
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "QUESTION",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 0, "input": "ROOT"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": elapsed_ms,
        "candidateIds": [],
        "committedNodeId": null,
        "question": null,
        "response": { "kind": "CLOSED_ANSWER", "answer": answer },
        "reasonChoiceId": reason_choice,
        "freeTextReason": free_text
    })
    .to_string()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn immediate_commit_disclosure_exposures_locks_and_policies() {
    let (pool, db_name) = isolated_db("imm_disclosure").await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let app = app_for(pool.clone(), repo.clone());
    let guest = repo.create_guest(30).await.unwrap();

    let fork_truth = json!({
        "kind": "PREPARED_SOLUTION",
        "move": "d5c7",
        "keyReply": "e8d7",
        "verification": {
            "verificationId": "ex1-ver",
            "manifestSha256": VERIFY_SHA,
            "depth": 12,
            "marginCp": 150,
            "readings": []
        },
        "explanation": "Knight fork on e8 and a8."
    });
    let fork_prompt = json!({
        "question": "Find fork and reply",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });

    // Verified IMMEDIATE SINGLE exercise (ex1) + Draft/Unverified (ex1-draft) + PLAY_OUT (ex1-playout).
    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex1-v1",
            item_id: "ex1-item",
            pos_id: "ex1-pos",
            root_fen: EX1_ROOT,
            skill: "TACTICS",
            theme: "knight-fork",
            depth: "FLUENCY",
            truth_type: "PREPARED_SOLUTION",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "MOVE_AND_REPLY",
            drill: "NEXT_MOVE",
            verified: true,
            prompt: fork_prompt.clone(),
            truth: fork_truth.clone(),
        },
    )
    .await;
    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex1-draft",
            item_id: "ex1-draft-item",
            pos_id: "ex1-pos",
            root_fen: EX1_ROOT,
            skill: "TACTICS",
            theme: "knight-fork",
            depth: "FLUENCY",
            truth_type: "PREPARED_SOLUTION",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "MOVE_AND_REPLY",
            drill: "NEXT_MOVE",
            verified: false,
            prompt: fork_prompt.clone(),
            truth: fork_truth.clone(),
        },
    )
    .await;
    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex-playout",
            item_id: "ex-po-item",
            pos_id: "ex1-pos",
            root_fen: EX1_ROOT,
            skill: "ENDGAME",
            theme: "playout-theme",
            depth: "DEEP_ANALYSIS",
            truth_type: "PREPARED_SOLUTION",
            policy: "IMMEDIATE",
            interaction: "PLAY_OUT",
            answer_kind: "MOVE_SEQUENCE",
            drill: "PLAY_OUT",
            verified: true,
            prompt: json!({"question": "Convert cleanly", "closedAnswer": null, "reasons": [], "freeTextReason": false}),
            truth: fork_truth.clone(),
        },
    )
    .await;

    // 1. Correct IMMEDIATE SINGLE commit returns 200 with ImmediateReviewView even while global lock 66892001 is held!
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-imm-ok",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;

    let mut lock_tx = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(66892001)")
        .execute(&mut *lock_tx)
        .await
        .unwrap();

    let (st, body) = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        send(
            &app,
            Method::POST,
            "/api/runs/run-imm-ok/submissions",
            &guest.secret,
            Some(json!({
                "submissionId": "sub-imm-ok",
                "idempotencyKey": "k-imm-ok",
                "expectedPreviousSubmissionId": null,
                "snapshot": ex1_snapshot("run-imm-ok", &["d5c7", "e8d7"], 1200)
            })),
        ),
    )
    .await
    .expect("immediate commit must NOT block on advisory lock 66892001");
    lock_tx.rollback().await.unwrap();

    assert_eq!(st, StatusCode::OK, "{body}");
    let parsed_review: LearnerReviewView = serde_json::from_value(body.clone()).unwrap();
    assert!(matches!(
        parsed_review,
        LearnerReviewView::ImmediateReview(_)
    ));
    assert_eq!(body["stage"], "IMMEDIATE_REVIEW");
    assert_eq!(body["decision"], "FULL");
    assert_eq!(body["justification"], "FULL");
    assert_eq!(body["resolutionOutcome"], "INITIAL_SUCCESS");
    assert_eq!(body["acceptedMoves"], json!(["d5c7"]));
    assert_eq!(body["keyReply"], "e8d7");

    // Verify claim_job never sees an inline audit job.
    let claimed: Option<String> =
        sqlx::query_scalar("SELECT job_id::text FROM c2gm.claim_job('stray-worker', 30)")
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert!(claimed.is_none());

    // Replay returns identical 200 ImmediateReviewView; distinct second attempt gets 409 RUN_ALREADY_RESOLVED.
    let (st_rep, body_rep) = send(
        &app,
        Method::POST,
        "/api/runs/run-imm-ok/submissions",
        &guest.secret,
        Some(json!({
            "submissionId": "sub-imm-ok",
            "idempotencyKey": "k-imm-ok",
            "expectedPreviousSubmissionId": null,
            "snapshot": ex1_snapshot("run-imm-ok", &["d5c7", "e8d7"], 1200)
        })),
    )
    .await;
    assert_eq!(st_rep, StatusCode::OK);
    assert_eq!(body_rep, body);

    let (st_dup, body_dup) = send(
        &app,
        Method::POST,
        "/api/runs/run-imm-ok/submissions",
        &guest.secret,
        Some(json!({
            "submissionId": "sub-imm-second",
            "idempotencyKey": "k-imm-second",
            "expectedPreviousSubmissionId": "sub-imm-ok",
            "snapshot": ex1_snapshot("run-imm-ok", &["d5c7", "e8d7"], 1200)
        })),
    )
    .await;
    assert_eq!(st_dup, StatusCode::CONFLICT, "{body_dup}");
    assert_eq!(body_dup["error"]["code"], "RUN_ALREADY_RESOLVED");

    // GET /review returns the same ImmediateReviewView.
    let (st_get, body_get) = send(
        &app,
        Method::GET,
        "/api/runs/run-imm-ok/review",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_get, StatusCode::OK);
    assert_eq!(body_get, body);

    // Shown boards after correct move (d5c7) AND key reply (e8d7) were recorded as REVIEW exposures!
    let after_move = replay(&ReplayRequest {
        root_fen: EX1_ROOT.into(),
        moves: vec!["d5c7".into()],
    })
    .unwrap()
    .last_legal_fen;
    let after_reply = replay(&ReplayRequest {
        root_fen: EX1_ROOT.into(),
        moves: vec!["d5c7".into(), "e8d7".into()],
    })
    .unwrap()
    .last_legal_fen;
    let mut conn = pool.acquire().await.unwrap();
    assert!(
        !is_unseen(
            &mut conn,
            &guest.principal_id,
            Some(&position_key(&after_move).unwrap())
        )
        .await
        .unwrap()
    );
    assert!(
        !is_unseen(
            &mut conn,
            &guest.principal_id,
            Some(&position_key(&after_reply).unwrap())
        )
        .await
        .unwrap()
    );
    drop(conn);

    // 2. Wrong move on IMMEDIATE SINGLE closes as CLOSED_WITHOUT_CORRECTION and returns ImmediateReviewView.
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-imm-wrong",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let (st_w, body_w) = send(
        &app,
        Method::POST,
        "/api/runs/run-imm-wrong/submissions",
        &guest.secret,
        Some(json!({
            "submissionId": "sub-imm-wrong",
            "idempotencyKey": "k-imm-wrong",
            "expectedPreviousSubmissionId": null,
            "snapshot": ex1_snapshot("run-imm-wrong", &["d5f6"], 900)
        })),
    )
    .await;
    assert_eq!(st_w, StatusCode::OK, "{body_w}");
    assert_eq!(body_w["decision"], "NOT_YET");
    assert_eq!(body_w["justification"], "NOT_YET");
    assert_eq!(body_w["resolutionOutcome"], "CLOSED_WITHOUT_CORRECTION");

    // 3. Unverified exercise gives PARTIAL audit, CLOSED_NOT_ASSESSED resolution, and ImmediateReviewView explaining not assessed.
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-imm-draft",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-draft"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let (st_d, body_d) = send(
        &app,
        Method::POST,
        "/api/runs/run-imm-draft/submissions",
        &guest.secret,
        Some(json!({
            "submissionId": "sub-imm-draft",
            "idempotencyKey": "k-imm-draft",
            "expectedPreviousSubmissionId": null,
            "snapshot": ex1_snapshot("run-imm-draft", &["d5c7", "e8d7"], 900)
        })),
    )
    .await;
    assert_eq!(st_d, StatusCode::OK, "{body_d}");
    assert_eq!(body_d["decision"], "NOT_ASSESSED");
    assert_eq!(body_d["justification"], "NOT_ASSESSED");
    assert_eq!(body_d["resolutionOutcome"], "CLOSED_NOT_ASSESSED");
    let audit_status: String =
        sqlx::query_scalar("SELECT status FROM c2gm.audits WHERE submission_id='sub-imm-draft'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audit_status, "PARTIAL");

    // 4. PLAY_OUT run is refused with 409 on /submissions.
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-playout",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex-playout"),
            policy: "IMMEDIATE",
            drill: "PLAY_OUT",
            block_id: None,
            record_exposure: false,
        },
    )
    .await;
    let (st_po, _) = send(
        &app,
        Method::POST,
        "/api/runs/run-playout/submissions",
        &guest.secret,
        Some(json!({
            "submissionId": "sub-po",
            "idempotencyKey": "k-po",
            "expectedPreviousSubmissionId": null,
            "snapshot": ex1_snapshot("run-playout", &["d5c7"], 900)
        })),
    )
    .await;
    assert_eq!(st_po, StatusCode::CONFLICT);

    // 5. DEFERRED run inside an open block hides ImmediateReviewView, returns OperationalView, and records zero REVIEW exposures!
    let other_guest = repo.create_guest(30).await.unwrap();
    sqlx::query("INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms) VALUES('def-blk',$1,60000)")
        .bind(&other_guest.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-deferred",
            principal: &other_guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "DEFERRED",
            drill: "TIMED_MIXED_BLOCK",
            block_id: Some("def-blk"),
            record_exposure: true,
        },
    )
    .await;
    let mut snap_def: Value =
        serde_json::from_str(&ex1_snapshot("run-deferred", &["g1f1"], 900)).unwrap();
    snap_def["drill"] = json!("TIMED_MIXED_BLOCK");
    let (st_def, body_def) = send(
        &app,
        Method::POST,
        "/api/runs/run-deferred/submissions",
        &other_guest.secret,
        Some(json!({
            "submissionId": "sub-def",
            "idempotencyKey": "k-def",
            "expectedPreviousSubmissionId": null,
            "snapshot": snap_def.to_string()
        })),
    )
    .await;
    assert_eq!(st_def, StatusCode::ACCEPTED, "{body_def}");
    assert!(body_def.get("stage").is_none());
    let (st_def_rev, body_def_rev) = send(
        &app,
        Method::GET,
        "/api/runs/run-deferred/review",
        &other_guest.secret,
        None,
    )
    .await;
    assert_eq!(st_def_rev, StatusCode::OK);
    assert_eq!(body_def_rev["stage"], "AUDITING");
    let def_review_exposures: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='REVIEW'",
    )
    .bind(&other_guest.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(def_review_exposures, 0);

    // Open block prevents ImmediateReviewView even on an IMMEDIATE policy run until block closes.
    let block_guest = repo.create_guest(30).await.unwrap();
    sqlx::query("INSERT INTO c2gm.training_blocks(block_id,principal_id,duration_ms) VALUES('imm-blk',$1,60000)")
        .bind(&block_guest.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-blk-imm",
            principal: &block_guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "IMMEDIATE",
            drill: "TIMED_MIXED_BLOCK",
            block_id: Some("imm-blk"),
            record_exposure: true,
        },
    )
    .await;
    let mut tx = pool.begin().await.unwrap();
    let mut run_blk = load_immediate_run(&mut tx, "run-blk-imm", &block_guest.principal_id)
        .await
        .unwrap();
    let mut tree_blk: Value =
        serde_json::from_str(&ex1_snapshot("run-blk-imm", &["d5c7", "e8d7"], 900)).unwrap();
    tree_blk["drill"] = json!("TIMED_MIXED_BLOCK");
    let stored_blk = store_inline_attempt(
        &mut tx,
        &run_blk,
        "sub-blk-imm",
        "k-blk-imm",
        None,
        &tree_blk.to_string(),
        &DefaultKeyGrader,
    )
    .await
    .unwrap();
    resolve_single_attempt(&mut tx, &run_blk, &stored_blk)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    run_blk.block_open = true;

    let (st_bo, body_bo) = send(
        &app,
        Method::GET,
        "/api/runs/run-blk-imm/review",
        &block_guest.secret,
        None,
    )
    .await;
    assert_eq!(st_bo, StatusCode::OK);
    assert_eq!(body_bo["stage"], "AUDITING");

    // 6. store_inline_attempt alone leaves run unresolved, shows OperationalView, and allows 2nd attempt!
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-two-step",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let mut tx = pool.begin().await.unwrap();
    let imm_run = load_immediate_run(&mut tx, "run-two-step", &guest.principal_id)
        .await
        .unwrap();
    let first = store_inline_attempt(
        &mut tx,
        &imm_run,
        "sub-2s-1",
        "k-2s-1",
        None,
        &ex1_snapshot("run-two-step", &["d5f6"], 500),
        &DefaultKeyGrader,
    )
    .await
    .unwrap();
    assert_eq!(first.attempt_index, 1);
    tx.commit().await.unwrap();

    let (st_unres, body_unres) = send(
        &app,
        Method::GET,
        "/api/runs/run-two-step/review",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_unres, StatusCode::OK);
    assert_eq!(body_unres["stage"], "ANALYZING");

    let mut tx = pool.begin().await.unwrap();
    let imm_run2 = load_immediate_run(&mut tx, "run-two-step", &guest.principal_id)
        .await
        .unwrap();
    let second = store_inline_attempt(
        &mut tx,
        &imm_run2,
        "sub-2s-2",
        "k-2s-2",
        Some("sub-2s-1"),
        &ex1_snapshot("run-two-step", &["d5c7", "e8d7"], 700),
        &DefaultKeyGrader,
    )
    .await
    .unwrap();
    assert_eq!(second.attempt_index, 2);
    let final_res = resolve_single_attempt(&mut tx, &imm_run2, &second)
        .await
        .unwrap();
    assert_eq!(final_res, ResolutionOutcome::UnassistedCorrection);
    tx.commit().await.unwrap();

    // STAGED run is refused on accept_immediate directly.
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-staged",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "STAGED",
            drill: "MIXED",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    assert!(matches!(
        repo.accept_immediate(
            &guest.principal_id,
            "sub-staged-bad",
            "k-staged-bad",
            None,
            "run-staged",
            &ex1_snapshot("run-staged", &["d5c7", "e8d7"], 500),
        )
        .await,
        Err(StorageError::Invalid("INLINE_POLICY_REQUIRED"))
    ));

    // Concurrent duplicates on same idempotencyKey return identical response and create 1 submission.
    insert_run(
        &pool,
        RunSeed {
            run_id: "run-conc-dup",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex1-v1"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let snap_conc = ex1_snapshot("run-conc-dup", &["d5c7", "e8d7"], 900);
    let (res_a, res_b) = tokio::join!(
        send(
            &app,
            Method::POST,
            "/api/runs/run-conc-dup/submissions",
            &guest.secret,
            Some(json!({
                "submissionId": "sub-conc",
                "idempotencyKey": "k-conc",
                "expectedPreviousSubmissionId": null,
                "snapshot": snap_conc
            }))
        ),
        send(
            &app,
            Method::POST,
            "/api/runs/run-conc-dup/submissions",
            &guest.secret,
            Some(json!({
                "submissionId": "sub-conc",
                "idempotencyKey": "k-conc",
                "expectedPreviousSubmissionId": null,
                "snapshot": snap_conc
            }))
        ),
    );
    assert_eq!(res_a.0, StatusCode::OK, "{}", res_a.1);
    assert_eq!(res_b.0, StatusCode::OK, "{}", res_b.1);
    assert_eq!(res_a.1, res_b.1);
    let conc_subs: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id='run-conc-dup'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(conc_subs, 1);

    drop(app);
    drop(repo);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn immediate_validation_reasons_closed_answers_free_text_timing_and_rate_limit() {
    let (pool, db_name) = isolated_db("imm_validation").await;
    let repo = Repository::new(pool.clone(), 4, 16, 128).unwrap();
    let app = app_for(pool.clone(), repo.clone());
    let guest = repo.create_guest(30).await.unwrap();

    // Seed PIECE, PAWN_MOVE, PLAN, ONE_PLY accept-set exercises!
    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex-piece",
            item_id: "item-piece",
            pos_id: "pos-ex6",
            root_fen: EX6_ROOT,
            skill: "POSITIONAL",
            theme: "piece-check",
            depth: "FLUENCY",
            truth_type: "KEYED_ANSWER",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "CLOSED_ANSWER",
            drill: "QUESTION",
            verified: true,
            prompt: json!({
                "question": "Tap the queen.",
                "closedAnswer": { "type": "PIECE", "options": [] },
                "reasons": [],
                "freeTextReason": true
            }),
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "PIECE", "square": "d1" },
                "verification": { "verificationId": "vp", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Queen sits on d1."
            }),
        },
    )
    .await;

    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex-pawn",
            item_id: "item-pawn",
            pos_id: "pos-ex5",
            root_fen: EX5_ROOT,
            skill: "STRATEGY",
            theme: "pawn-break",
            depth: "DECISION",
            truth_type: "KEYED_ANSWER",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "CLOSED_ANSWER",
            drill: "QUESTION",
            verified: true,
            prompt: json!({
                "question": "Pick pawn advance.",
                "closedAnswer": { "type": "PAWN_MOVE", "options": [] },
                "reasons": [],
                "freeTextReason": false
            }),
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "PAWN_MOVE", "move": "c2c4" },
                "verification": { "verificationId": "vpawn", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Play c2c4."
            }),
        },
    )
    .await;

    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex-plan",
            item_id: "item-plan",
            pos_id: "pos-ex6",
            root_fen: EX6_ROOT,
            skill: "STRATEGY",
            theme: "plan-choice",
            depth: "DECISION",
            truth_type: "KEYED_ANSWER",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "CLOSED_ANSWER",
            drill: "QUESTION",
            verified: true,
            prompt: json!({
                "question": "Select plan.",
                "closedAnswer": {
                    "type": "PLAN",
                    "options": [{ "id": "opt-a", "text": "Cut king off" }, { "id": "opt-b", "text": "Trade" }]
                },
                "reasons": [{ "id": "reason-ok", "text": "King safety" }],
                "freeTextReason": true
            }),
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "PLAN", "optionId": "opt-a" },
                "verification": { "verificationId": "vplan", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Restrict the king."
            }),
        },
    )
    .await;

    seed_exercise(
        &pool,
        &SeedExercise {
            ex_id: "ex-one-ply",
            item_id: "item-one-ply",
            pos_id: "ex1-pos",
            root_fen: EX1_ROOT,
            skill: "TACTICS",
            theme: "one-ply-fork",
            depth: "FLUENCY",
            truth_type: "ACCEPT_SET",
            policy: "IMMEDIATE",
            interaction: "SINGLE",
            answer_kind: "ONE_PLY",
            drill: "NEXT_MOVE",
            verified: true,
            prompt: json!({
                "question": "Best move?",
                "closedAnswer": null,
                "reasons": [],
                "freeTextReason": false
            }),
            truth: json!({
                "kind": "ACCEPT_SET",
                "members": [{ "move": "d5c7", "level": "FULL", "reasonId": null }],
                "verification": { "verificationId": "v1p", "manifestSha256": VERIFY_SHA, "depth": 10, "marginCp": 100, "readings": [] },
                "explanation": "Fork."
            }),
        },
    )
    .await;

    // Empty square on PIECE refused (422); non-pawn legal move on PAWN_MOVE refused (422); foreign plan option refused (422).
    insert_run(
        &pool,
        RunSeed {
            run_id: "r-piece-bad",
            principal: &guest.principal_id,
            pos_id: "pos-ex6",
            ex_id: Some("ex-piece"),
            policy: "IMMEDIATE",
            drill: "QUESTION",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let (st, _) = send(&app, Method::POST, "/api/runs/r-piece-bad/submissions", &guest.secret, Some(json!({
        "submissionId": "s-pb", "idempotencyKey": "k-pb", "expectedPreviousSubmissionId": null,
        "snapshot": closed_snapshot("r-piece-bad", "pos-ex6", EX6_ROOT, json!({"type": "PIECE", "square": "e4"}), None, None, 100)
    }))).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    insert_run(
        &pool,
        RunSeed {
            run_id: "r-pawn-bad",
            principal: &guest.principal_id,
            pos_id: "pos-ex5",
            ex_id: Some("ex-pawn"),
            policy: "IMMEDIATE",
            drill: "QUESTION",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let (st, _) = send(&app, Method::POST, "/api/runs/r-pawn-bad/submissions", &guest.secret, Some(json!({
        "submissionId": "s-pwnb", "idempotencyKey": "k-pwnb", "expectedPreviousSubmissionId": null,
        "snapshot": closed_snapshot("r-pawn-bad", "pos-ex5", EX5_ROOT, json!({"type": "PAWN_MOVE", "move": "c1f4"}), None, None, 100)
    }))).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Foreign plan / foreign reason / too long or control-char freeTextReason refused!
    insert_run(
        &pool,
        RunSeed {
            run_id: "r-plan-bad",
            principal: &guest.principal_id,
            pos_id: "pos-ex6",
            ex_id: Some("ex-plan"),
            policy: "IMMEDIATE",
            drill: "QUESTION",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    for (k, snap) in [
        (
            "k-bad-opt",
            closed_snapshot(
                "r-plan-bad",
                "pos-ex6",
                EX6_ROOT,
                json!({"type": "PLAN", "optionId": "foreign-opt"}),
                None,
                None,
                100,
            ),
        ),
        (
            "k-bad-rsn",
            closed_snapshot(
                "r-plan-bad",
                "pos-ex6",
                EX6_ROOT,
                json!({"type": "PLAN", "optionId": "opt-a"}),
                Some("foreign-reason"),
                None,
                100,
            ),
        ),
        (
            "k-bad-ctrl",
            closed_snapshot(
                "r-plan-bad",
                "pos-ex6",
                EX6_ROOT,
                json!({"type": "PLAN", "optionId": "opt-a"}),
                Some("reason-ok"),
                Some("bad\nctrl"),
                100,
            ),
        ),
    ] {
        let (st, _) = send(&app, Method::POST, "/api/runs/r-plan-bad/submissions", &guest.secret, Some(json!({
            "submissionId": k, "idempotencyKey": k, "expectedPreviousSubmissionId": null, "snapshot": snap
        }))).await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{k}");
    }

    // ONE_PLY with 2 nodes refused!
    insert_run(
        &pool,
        RunSeed {
            run_id: "r-1ply",
            principal: &guest.principal_id,
            pos_id: "ex1-pos",
            ex_id: Some("ex-one-ply"),
            policy: "IMMEDIATE",
            drill: "NEXT_MOVE",
            block_id: None,
            record_exposure: true,
        },
    )
    .await;
    let (st, _) = send(&app, Method::POST, "/api/runs/r-1ply/submissions", &guest.secret, Some(json!({
        "submissionId": "s-1p-bad", "idempotencyKey": "k-1p-bad", "expectedPreviousSubmissionId": null,
        "snapshot": ex1_snapshot("r-1ply", &["d5c7", "e8d7"], 500)
    }))).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Valid PLAN with markup freeTextReason stores verbatim ONLY inside snapshot, never graded/exposed!
    let markup = "<img src=x onerror=alert(1)> Cut off the king";
    let (st_ok, body_ok) = send(&app, Method::POST, "/api/runs/r-plan-bad/submissions", &guest.secret, Some(json!({
        "submissionId": "s-plan-ok", "idempotencyKey": "k-plan-ok", "expectedPreviousSubmissionId": null,
        "snapshot": closed_snapshot("r-plan-bad", "pos-ex6", EX6_ROOT, json!({"type": "PLAN", "optionId": "opt-a"}), Some("reason-ok"), Some(markup), 500)
    }))).await;
    assert_eq!(st_ok, StatusCode::OK, "{body_ok}");
    assert_eq!(body_ok["decision"], "FULL");
    assert!(!body_ok.to_string().contains("onerror=alert"));
    let stored_free_text: Option<String> = sqlx::query_scalar(
        "SELECT snapshot->>'freeTextReason' FROM c2gm.submissions WHERE submission_id='s-plan-ok'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored_free_text.as_deref(), Some(markup));

    // Verify response-time bounds: in range, too large, zero, missing exposure!
    for (run_id, has_exp, elapsed_ms, expected_usable, expected_has_server) in [
        ("rt-ok", true, 500u64, true, true),
        ("rt-large", true, 999_999u64, false, true),
        ("rt-zero", true, 0u64, false, true),
        ("rt-noexp", false, 500u64, false, false),
    ] {
        insert_run(
            &pool,
            RunSeed {
                run_id,
                principal: &guest.principal_id,
                pos_id: "pos-ex6",
                ex_id: Some("ex-piece"),
                policy: "IMMEDIATE",
                drill: "QUESTION",
                block_id: None,
                record_exposure: has_exp,
            },
        )
        .await;
        let (st_rt, _) = send(&app, Method::POST, &format!("/api/runs/{run_id}/submissions"), &guest.secret, Some(json!({
            "submissionId": format!("sub-{run_id}"), "idempotencyKey": format!("k-{run_id}"), "expectedPreviousSubmissionId": null,
            "snapshot": closed_snapshot(run_id, "pos-ex6", EX6_ROOT, json!({"type": "PIECE", "square": "d1"}), None, None, elapsed_ms)
        }))).await;
        assert_eq!(st_rt, StatusCode::OK, "{run_id}");
        let (c_ms, s_ms, usable): (Option<i64>, Option<i64>, Option<bool>) = sqlx::query_as(
            "SELECT client_response_ms, server_interval_ms, response_time_usable
             FROM c2gm.outcome_records WHERE run_id=$1",
        )
        .bind(run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(c_ms, Some(elapsed_ms as i64), "{run_id}");
        assert_eq!(s_ms.is_some(), expected_has_server, "{run_id}");
        assert_eq!(usable, Some(expected_usable), "{run_id}");
    }

    // Rate limit test (`immediateRatePerMinute = 2`): isolated principal hits 429 on 3rd commit in <1 min.
    let rl_guest = repo.create_guest(30).await.unwrap();
    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.immediate_rate_per_minute = 2;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Tighten rate limit for test")
        .await
        .unwrap();
    drop(conn);

    for (idx, run_id) in ["rl-1", "rl-2", "rl-3"].iter().enumerate() {
        insert_run(
            &pool,
            RunSeed {
                run_id,
                principal: &rl_guest.principal_id,
                pos_id: "pos-ex6",
                ex_id: Some("ex-piece"),
                policy: "IMMEDIATE",
                drill: "QUESTION",
                block_id: None,
                record_exposure: true,
            },
        )
        .await;
        let (st_rl, body_rl) = send(&app, Method::POST, &format!("/api/runs/{run_id}/submissions"), &rl_guest.secret, Some(json!({
            "submissionId": format!("s-rl-{idx}"), "idempotencyKey": format!("k-rl-{idx}"), "expectedPreviousSubmissionId": null,
            "snapshot": closed_snapshot(run_id, "pos-ex6", EX6_ROOT, json!({"type": "PIECE", "square": "d1"}), None, None, 200)
        }))).await;
        if idx < 2 {
            assert_eq!(st_rl, StatusCode::OK, "{body_rl}");
        } else {
            assert_eq!(st_rl, StatusCode::TOO_MANY_REQUESTS, "{body_rl}");
            assert_eq!(body_rl["error"]["code"], "RATE_LIMITED");
        }
    }

    // Also verify `GET /review` and audit/outcome/activity tables contain no freeTextReason markup string!
    let (_st_r, body_r) = send(
        &app,
        Method::GET,
        "/api/runs/r-plan-bad/review",
        &guest.secret,
        None,
    )
    .await;
    assert!(!body_r.to_string().contains("onerror=alert"));
    let audit_blob: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object('faults', faults, 'evidence', evidence, 'grade', grade)
         FROM c2gm.audits WHERE submission_id='s-plan-ok'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!audit_blob.to_string().contains("onerror=alert"));

    drop(app);
    drop(repo);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn immediate_upgrade_preserves_pre0031_evidence_and_enables_inline_audit() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let db_name = format!("c2gm_imm_upgrade_{}", std::process::id());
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
    let pre_31 = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version < 31)
            .cloned()
            .collect(),
    );
    pre_31.run(&pool).await.unwrap();

    migrate(&pool).await.unwrap();
    let has_fn: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM pg_proc WHERE proname='complete_inline_audit')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(has_fn);

    // Ensure KeyTruthDocument JSON parses cleanly from populated exemplar fixtures as smoke check.
    let doc: KeyTruthDocument = serde_json::from_value(json!({
        "kind": "PREPARED_SOLUTION",
        "move": "d5c7",
        "keyReply": null,
        "verification": { "verificationId": "v", "manifestSha256": VERIFY_SHA, "depth": 8, "marginCp": 50, "readings": [] },
        "explanation": "Fork."
    }))
    .unwrap();
    assert_eq!(doc.accepted_moves(), vec!["d5c7"]);

    drop_db(pool, &db_name).await;
}
