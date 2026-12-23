//! PostgreSQL & HTTP integration tests for sparring challenges, move entry, engine verification, and CHALLENGES resolution (`T-013-02`, `T-013-03`).
use std::{
    collections::HashMap,
    future::Future,
    path::Path,
    pin::Pin,
    str::FromStr,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    review::{
        challenge::{
            ChallengeEvalError, ChallengeEvalOutput, ChallengePositionEvaluator,
            ChallengePositionRequest,
        },
        controller::classify,
    },
    router,
    storage::{GuestCredentials, Repository, migrate},
};
use chess2gm_contracts::{
    ReplayRequest,
    evidence::{ObjectiveScoreV2, SafeInt, ScoreBound, ScorePerspective},
    views::{LearnerReviewView, ReceiptView},
    worker::AchievedSearch,
};
use chess2gm_domain::replay;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, migrate::Migrator, postgres::PgConnectOptions};
use tower::ServiceExt;

#[path = "support/planning.rs"]
mod planning;

const ROOT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

#[derive(Default)]
struct StubEvaluator {
    available: Mutex<bool>,
    scores: Mutex<HashMap<String, i64>>,
    calls: Mutex<usize>,
}

impl StubEvaluator {
    fn with_scores(scores: Vec<(&str, i64)>) -> Arc<Self> {
        let map = scores
            .into_iter()
            .map(|(fen, cp)| (fen.to_owned(), cp))
            .collect();
        Arc::new(Self {
            available: Mutex::new(true),
            scores: Mutex::new(map),
            calls: Mutex::new(0),
        })
    }

    fn set_available(&self, value: bool) {
        *self.available.lock().unwrap() = value;
    }

    fn call_count(&self) -> usize {
        *self.calls.lock().unwrap()
    }
}

impl ChallengePositionEvaluator for StubEvaluator {
    fn evaluate<'a>(
        &'a self,
        request: &'a ChallengePositionRequest<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<ChallengeEvalOutput, ChallengeEvalError>> + Send + 'a>>
    {
        Box::pin(async move {
            *self.calls.lock().unwrap() += 1;
            if !*self.available.lock().unwrap() {
                return Err(ChallengeEvalError::Unavailable);
            }
            let cp = *self
                .scores
                .lock()
                .unwrap()
                .get(request.target_fen)
                .unwrap_or(&-400);
            Ok(ChallengeEvalOutput {
                score: Some(ObjectiveScoreV2::Cp {
                    cp,
                    perspective: ScorePerspective::RootSide,
                    bound: ScoreBound::Exact,
                }),
                terminal: None,
                achieved: AchievedSearch {
                    nodes: SafeInt::try_from(1000).unwrap(),
                    depth: SafeInt::try_from(10).unwrap(),
                    elapsed_ms: SafeInt::try_from(15).unwrap(),
                },
            })
        })
    }
}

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

fn app_with(
    pool: PgPool,
    repo: Repository,
    manifest: &str,
    eval: Option<Arc<dyn ChallengePositionEvaluator>>,
) -> Router {
    let mut r = repo.with_default_manifest(manifest).unwrap();
    if let Some(eval) = eval {
        r = r.with_challenge_evaluator(eval);
    }
    router(AppState {
        database: Some(pool),
        repository: Some(r),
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

async fn seed_world(pool: &PgPool, pos_id: &str) -> String {
    let descriptor = json!({
        "engine": "Stockfish",
        "version": "19",
        "budget": {"timeMs": 500, "nodes": 100000, "threads": 1, "hashMiB": 16, "multiPv": 1},
        "detectors": [{"id": "OMITTED_FORCING_REPLY", "version": "1", "parameters": {"marginCp": 140}}]
    });
    let manifest = "e".repeat(64);
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor)
         VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(&manifest)
    .bind(&descriptor)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES($1,$2,$3,'{}','SYNTHETIC') ON CONFLICT DO NOTHING",
    )
    .bind(pos_id)
    .bind(ROOT)
    .bind(json!({"startFen": ROOT, "moves": [], "completeness": "PARTIAL"}))
    .execute(pool)
    .await
    .unwrap();
    manifest
}

fn tree(run_id: &str, pos_id: &str, mode: &str, moves: &[&str]) -> String {
    let replayed = replay(&ReplayRequest {
        root_fen: ROOT.into(),
        moves: moves.iter().map(|s| (*s).to_owned()).collect(),
    })
    .unwrap();
    let mut nodes = json!({
        "root": {
            "nodeId": "root",
            "parentId": null,
            "move": null,
            "ply": 0,
            "mode": mode,
            "declaredEval": null,
            "strictlyLegal": true,
            "strictFen": ROOT,
            "firstCorruptionPly": null,
            "corruption": null,
            "children": [],
            "enteredAtMs": 0,
            "input": "ROOT"
        }
    });
    let mut prev = "root".to_owned();
    let mut candidates = Vec::new();
    for (idx, mv) in moves.iter().enumerate() {
        let id = format!("n{}", idx + 1);
        if idx == 0 {
            candidates.push(id.clone());
        }
        nodes[&prev]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(id));
        nodes[&id] = json!({
            "nodeId": id,
            "parentId": prev,
            "move": mv,
            "ply": idx + 1,
            "mode": mode,
            "declaredEval": null,
            "strictlyLegal": true,
            "strictFen": replayed.legal_fens[idx + 1],
            "firstCorruptionPly": null,
            "corruption": null,
            "children": [],
            "enteredAtMs": (idx + 1) * 1000,
            "input": "DRAG"
        });
        prev = id;
    }
    json!({
        "schemaVersion": "2.0.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": mode,
        "drill": "MIXED",
        "lifecycle": "SUBMITTED",
        "rootFen": ROOT,
        "history": {"startFen": ROOT, "moves": [], "completeness": "PARTIAL"},
        "committedNodeId": candidates.first(),
        "candidateIds": candidates,
        "question": null,
        "elapsedMs": 1000,
        "nodes": nodes
    })
    .to_string()
}

async fn finish_audit(pool: &PgPool, sub_id: &str, job_id: &str, audit_id: &str, faults: Value) {
    finish_audit_with_evidence(
        pool,
        sub_id,
        job_id,
        audit_id,
        faults,
        json!({"coverage": {"required": ["plan"], "assessed": ["plan"]}}),
    )
    .await;
}

async fn finish_audit_with_evidence(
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
    assert!(
        sqlx::query_scalar::<_, bool>(
            "SELECT c2gm.finish_audit($1,'w1',$2,$3,'COMPLETE',$4,NULL,$5)",
        )
        .bind(job_id)
        .bind(token)
        .bind(audit_id)
        .bind(faults)
        .bind(evidence)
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
async fn challenge_creation_move_entry_all_modes_exposures_and_history() {
    let (pool, db_name) = isolated_db("challenges_entry").await;
    let manifest = seed_world(&pool, "ch-pos").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    let owner: GuestCredentials = repo.create_guest(7).await.unwrap();
    let app = app_with(pool.clone(), repo.clone(), &manifest, None);

    for (run_id, mode) in [("ch-guided", "GUIDED"), ("ch-strict", "STRICT_OTB")] {
        sqlx::query(
            "INSERT INTO c2gm.runs(
                run_id,principal_id,position_id,mode,drill,analysis_origin,
                purpose,review_policy,counts_toward_mastery
             ) VALUES($1,$2,'ch-pos',$3::c2gm.mode,'MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
        )
        .bind(run_id)
        .bind(&owner.principal_id)
        .bind(mode)
        .execute(&pool)
        .await
        .unwrap();

        let sub1 = format!("{run_id}-s1");
        let (st, s1_body) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            &owner.secret,
            Some(json!({
                "submissionId": sub1,
                "idempotencyKey": format!("{run_id}-k1"),
                "expectedPreviousSubmissionId": null,
                "snapshot": tree(run_id, "ch-pos", mode, &["e2e4"])
            })),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED);
        let job1 = serde_json::from_slice::<Value>(&s1_body).unwrap()["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        finish_audit(
            &pool,
            &sub1,
            &job1,
            &format!("{run_id}-a1"),
            json!([{"faultId":"f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
        )
        .await;

        // Before pinpoint -> 409.
        let (st, _) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/challenges"),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-ch-nohelp"),
                "helpEventId": "00000000-0000-0000-0000-000000000001",
                "faultIds": ["f1"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT);

        // Pinpoint help -> 200.
        let (st, help_bytes) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/help"),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-help"),
                "expectedSubmissionId": sub1,
                "tier": "PINPOINT"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let LearnerReviewView::Pinpoint(pin) = serde_json::from_slice(&help_bytes).unwrap() else {
            panic!("expected Pinpoint");
        };
        assert_eq!(pin.fault_ids, vec!["f1".to_owned()]);

        // Invalid fault ID -> 422; valid create -> 200 SparringView at legal_ancestor_fen = AFTER_E4.
        let (st, _) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/challenges"),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-ch-badfault"),
                "helpEventId": pin.assistance_event_id,
                "faultIds": ["unknown-fault"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

        let (st, ch_bytes) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/challenges"),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-ch-k1"),
                "helpEventId": pin.assistance_event_id,
                "faultIds": ["f1"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let LearnerReviewView::Sparring(sp) = serde_json::from_slice(&ch_bytes).unwrap() else {
            panic!("expected Sparring");
        };
        assert_eq!(sp.current_fen, AFTER_E4);

        // Replay create -> exact same bytes, single challenge row.
        let (st, ch_replay) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/challenges"),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-ch-k1"),
                "helpEventId": pin.assistance_event_id,
                "faultIds": ["f1"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(ch_replay, ch_bytes);

        // Illegal move refused in BOTH GUIDED and STRICT_OTB!
        let (st, _) = send(
            &app,
            Method::POST,
            &format!("/api/challenges/{}/attempts", sp.challenge_id),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-att-illegal"),
                "moves": ["e7e4"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

        // Over move limit (>32 moves) -> 422 CHALLENGE_MOVE_LIMIT.
        let too_many: Vec<&str> = std::iter::repeat_n("d7d5", 33).collect();
        let (st, _) = send(
            &app,
            Method::POST,
            &format!("/api/challenges/{}/attempts", sp.challenge_id),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-att-limit"),
                "moves": too_many
            })),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

        // Legal move stored without engine -> returns legal=true & UNAVAILABLE retry message, records OWN_LINE exposure, does NOT mutate submissions.
        let (st, att_bytes) = send(
            &app,
            Method::POST,
            &format!("/api/challenges/{}/attempts", sp.challenge_id),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-att-ok"),
                "moves": ["d7d5", "e4d5"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let att_val: Value = serde_json::from_slice(&att_bytes).unwrap();
        assert_eq!(att_val["legal"], true);
        assert_eq!(att_val["verified"], false);
        assert_eq!(att_val["verificationStatus"], "UNAVAILABLE");
        assert_eq!(att_val["retryable"], true);
        let own_line_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM c2gm.exposures WHERE principal_id=$1 AND source='OWN_LINE'",
        )
        .bind(&owner.principal_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(own_line_count >= 2);
        let sub_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id=$1")
                .bind(run_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(sub_count, 1);

        // Newer submission preserves old challenge as history and blocks new attempt on old challenge -> 409 STALE_SUBMISSION.
        let (st, s2_bytes) = send(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            &owner.secret,
            Some(json!({
                "submissionId": format!("{run_id}-s2"),
                "idempotencyKey": format!("{run_id}-k2"),
                "expectedPreviousSubmissionId": sub1,
                "snapshot": tree(run_id, "ch-pos", mode, &["d2d4"])
            })),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED);
        let job2 = serde_json::from_slice::<Value>(&s2_bytes).unwrap()["jobId"]
            .as_str()
            .unwrap()
            .to_owned();
        let (st, stale_err) = send(
            &app,
            Method::POST,
            &format!("/api/challenges/{}/attempts", sp.challenge_id),
            &owner.secret,
            Some(json!({
                "commandKey": format!("{run_id}-att-after-s2"),
                "moves": ["c7c5"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT);
        assert_eq!(
            serde_json::from_slice::<Value>(&stale_err).unwrap()["error"]["code"],
            "STALE_SUBMISSION"
        );
        finish_audit(
            &pool,
            &format!("{run_id}-s2"),
            &job2,
            &format!("{run_id}-a2"),
            json!([]),
        )
        .await;
    }
    drop(app);
    drop(repo);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn wrong_reply_then_equivalent_repair_resolves_and_feeds_receipt_and_upgrade() {
    let (pool, db_name) = isolated_db("challenges_verify").await;
    let manifest = seed_world(&pool, "ver-pos").await;

    let after_a6 = "rnbqkbnr/1ppppppp/p7/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let after_d5 = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let after_a6_h3 = "rnbqkbnr/1ppppppp/p7/8/4P3/7P/PPPP1PP1/RNBQKBNR b KQkq - 0 2";

    let eval = StubEvaluator::with_scores(vec![
        (AFTER_E4, 200),    // baseline before move (side to move = Black, RootSide cp = +200)
        (after_a6, -100),   // wrong legal reply: drops 300 cp (> 140 margin)
        (after_a6_h3, 220), // bluff cooperation line if ply 1 weren't checked
        (after_d5, 110),    // equivalent sound move: loss 90 cp <= 140 margin
    ]);

    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    let owner: GuestCredentials = repo.create_guest(7).await.unwrap();
    let app = app_with(pool.clone(), repo.clone(), &manifest, Some(eval.clone()));

    // Scenario A: Attempt 1 flawed -> wrong try -> multi-ply bluff -> equivalent sound repair -> ASSISTED_CORRECTION + full receipt.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('ver-run',$1,'ver-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (_, s1_body) = send(
        &app,
        Method::POST,
        "/api/runs/ver-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "ver-s1",
            "idempotencyKey": "ver-sub-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": tree("ver-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    let job1 = serde_json::from_slice::<Value>(&s1_body).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    finish_audit(
        &pool,
        "ver-s1",
        &job1,
        "ver-a1",
        json!([{"faultId":"vf1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
    )
    .await;

    let (_, help_body) = send(
        &app,
        Method::POST,
        "/api/runs/ver-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "ver-help-1",
            "expectedSubmissionId": "ver-s1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    let LearnerReviewView::Pinpoint(pin) = serde_json::from_slice(&help_body).unwrap() else {
        panic!("expected Pinpoint");
    };
    let (_, ch_body) = send(
        &app,
        Method::POST,
        "/api/runs/ver-run/challenges",
        &owner.secret,
        Some(json!({
            "commandKey": "ver-ch-1",
            "helpEventId": pin.assistance_event_id,
            "faultIds": ["vf1"]
        })),
    )
    .await;
    let LearnerReviewView::Sparring(ch) = serde_json::from_slice(&ch_body).unwrap() else {
        panic!("expected Sparring");
    };

    // Wrong legal reply (a7a6): keeps challenge open, stores 1st verification.
    let (st, wrong_res) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-wrong", "moves": ["a7a6"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let wrong_val: Value = serde_json::from_slice(&wrong_res).unwrap();
    assert_eq!(wrong_val["repaired"], false);
    assert_eq!(wrong_val["remainingFaultIds"], json!(["vf1"]));

    // Replaying exact completion adds NO extra verification row and does NOT re-invoke engine.
    let calls_before = eval.call_count();
    let (st, replay_wrong) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-wrong", "moves": ["a7a6"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(replay_wrong, wrong_res);
    assert_eq!(eval.call_count(), calls_before);

    // Bluff multi-ply line (bad ply 1 a7a6 + h2h3): rejected by checkpoint after ply 1!
    let (st, bluff_res) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-bluff", "moves": ["a7a6", "h2h3"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        serde_json::from_slice::<Value>(&bluff_res).unwrap()["repaired"],
        false
    );

    // Engine temporarily unavailable -> attempt saved without verification -> replay finishes verification when back!
    eval.set_available(false);
    let (st, unavail_res) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-sound", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let unavail_val: Value = serde_json::from_slice(&unavail_res).unwrap();
    assert_eq!(unavail_val["verified"], false);
    assert_eq!(unavail_val["verificationStatus"], "UNAVAILABLE");
    assert_eq!(unavail_val["retryable"], true);

    eval.set_available(true);
    let (st, ok_res) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-sound", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let ok_val: Value = serde_json::from_slice(&ok_res).unwrap();
    assert_eq!(ok_val["verified"], true);
    assert_eq!(ok_val["repaired"], true);
    assert_eq!(ok_val["resolved"], true);
    assert_eq!(ok_val["runState"], "RESOLVED");

    // Further attempts on a repaired/resolved challenge return 409.
    let (st, _) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "ver-try-after", "moves": ["e7e5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Real GET /receipt route & receipt_evidence both return canonical repaired audit & all verifications!
    let (st, receipt_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/ver-run/receipt",
        &owner.secret,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let receipt: ReceiptView = serde_json::from_slice(&receipt_bytes).unwrap();
    receipt.validate().unwrap();
    assert_eq!(receipt.final_audit.as_ref().unwrap().audit_id, "ver-a1");
    assert_eq!(receipt.challenges.len(), 1);
    assert_eq!(receipt.challenges[0].attempts.len(), 3);
    assert_eq!(receipt.challenges[0].verifications.len(), 3);
    assert!(
        receipt.challenges[0]
            .verifications
            .iter()
            .any(|v| v.remaining_fault_ids.is_empty())
    );
    let evidence = repo
        .receipt_evidence(&owner.principal_id, "ver-run")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(evidence["finalAudit"]["audit_id"], "ver-a1");
    assert_eq!(
        evidence["challenges"][0]["verifications"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // Scenario B: Attempt 2 was the flawed snapshot repaired by challenges -> receipt names Attempt 2's audit!
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('att2-run',$1,'ver-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',true)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let (_, a2_s1) = send(
        &app,
        Method::POST,
        "/api/runs/att2-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "att2-s1",
            "idempotencyKey": "att2-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": tree("att2-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    let job_a2_1 = serde_json::from_slice::<Value>(&a2_s1).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    finish_audit(
        &pool,
        "att2-s1",
        &job_a2_1,
        "att2-a1",
        json!([{"faultId":"a2-f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
    )
    .await;
    let (_, a2_s2) = send(
        &app,
        Method::POST,
        "/api/runs/att2-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "att2-s2",
            "idempotencyKey": "att2-k2",
            "expectedPreviousSubmissionId": "att2-s1",
            "snapshot": tree("att2-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    let job_a2_2 = serde_json::from_slice::<Value>(&a2_s2).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    finish_audit(
        &pool,
        "att2-s2",
        &job_a2_2,
        "att2-a2",
        json!([{"faultId":"a2-f2","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
    )
    .await;
    let (_, a2_help) = send(
        &app,
        Method::POST,
        "/api/runs/att2-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "att2-help",
            "expectedSubmissionId": "att2-s2",
            "tier": "PINPOINT"
        })),
    )
    .await;
    let LearnerReviewView::Pinpoint(a2_pin) = serde_json::from_slice(&a2_help).unwrap() else {
        panic!("expected Pinpoint");
    };
    let (_, a2_ch_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/att2-run/challenges",
        &owner.secret,
        Some(json!({
            "commandKey": "att2-ch",
            "helpEventId": a2_pin.assistance_event_id,
            "faultIds": ["a2-f2"]
        })),
    )
    .await;
    let LearnerReviewView::Sparring(a2_ch) = serde_json::from_slice(&a2_ch_bytes).unwrap() else {
        panic!("expected Sparring");
    };
    let (st, a2_repair) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", a2_ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "att2-try-ok", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        serde_json::from_slice::<Value>(&a2_repair).unwrap()["resolved"],
        true
    );
    let (_, a2_receipt_bytes) = send(
        &app,
        Method::GET,
        "/api/runs/att2-run/receipt",
        &owner.secret,
        None,
    )
    .await;
    let a2_receipt: ReceiptView = serde_json::from_slice(&a2_receipt_bytes).unwrap();
    a2_receipt.validate().unwrap();
    assert_eq!(
        a2_receipt.initial_audit.as_ref().unwrap().audit_id,
        "att2-a1"
    );
    assert_eq!(a2_receipt.final_audit.as_ref().unwrap().audit_id, "att2-a2");

    // Scenario C: CHALLENGE_REPAIRED (409) when run still has 2 challenges and 1st is already repaired.
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('twofault-run',$1,'ver-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let (_, tf_s1) = send(
        &app,
        Method::POST,
        "/api/runs/twofault-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "tf-s1",
            "idempotencyKey": "tf-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": tree("twofault-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    let tf_job1 = serde_json::from_slice::<Value>(&tf_s1).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    finish_audit(
        &pool,
        "tf-s1",
        &tf_job1,
        "tf-a1",
        json!([
            {"faultId":"tf-f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"},
            {"faultId":"tf-f2","code":"AUTHORED_DECISION_NOT_MET","nodeId":"n1"}
        ]),
    )
    .await;
    let (_, tf_help) = send(
        &app,
        Method::POST,
        "/api/runs/twofault-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "tf-help",
            "expectedSubmissionId": "tf-s1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    let LearnerReviewView::Pinpoint(tf_pin) = serde_json::from_slice(&tf_help).unwrap() else {
        panic!("expected Pinpoint");
    };
    assert_eq!(
        tf_pin.fault_ids,
        vec!["tf-f1".to_owned(), "tf-f2".to_owned()]
    );
    let (_, tf_ch1_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/twofault-run/challenges",
        &owner.secret,
        Some(json!({
            "commandKey": "tf-ch-1",
            "helpEventId": tf_pin.assistance_event_id,
            "faultIds": ["tf-f1"]
        })),
    )
    .await;
    let LearnerReviewView::Sparring(tf_ch1) = serde_json::from_slice(&tf_ch1_bytes).unwrap() else {
        panic!("expected Sparring");
    };
    let (st, tf_repair1) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", tf_ch1.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "tf-att-1", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let tf_val: Value = serde_json::from_slice(&tf_repair1).unwrap();
    assert_eq!(tf_val["repaired"], true);
    assert_eq!(tf_val["resolved"], false);

    // Retry on the already-repaired single challenge while run still has tf-f2 open -> 409 CHALLENGE_REPAIRED!
    let (st, repaired_err) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", tf_ch1.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "tf-att-repaired", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_slice::<Value>(&repaired_err).unwrap()["error"]["code"],
        "CHALLENGE_REPAIRED"
    );

    // Creating a second challenge for tf-f2 and repairing it resolves the run via both challenges!
    let (_, tf_ch2_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/twofault-run/challenges",
        &owner.secret,
        Some(json!({
            "commandKey": "tf-ch-2",
            "helpEventId": tf_pin.assistance_event_id,
            "faultIds": ["tf-f2"]
        })),
    )
    .await;
    let LearnerReviewView::Sparring(tf_ch2) = serde_json::from_slice(&tf_ch2_bytes).unwrap() else {
        panic!("expected Sparring");
    };
    let (st, tf_repair2) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", tf_ch2.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "tf-att-2", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let tf_val2: Value = serde_json::from_slice(&tf_repair2).unwrap();
    assert_eq!(tf_val2["repaired"], true);
    assert_eq!(tf_val2["resolved"], true);
    assert_eq!(tf_val2["runState"], "RESOLVED");

    // Scenario D: Late verification arriving after a newer commit stays historical and resolves nothing!
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('late-run',$1,'ver-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let (_, lt_s1) = send(
        &app,
        Method::POST,
        "/api/runs/late-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "lt-s1",
            "idempotencyKey": "lt-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": tree("late-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    let lt_job1 = serde_json::from_slice::<Value>(&lt_s1).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();
    finish_audit(
        &pool,
        "lt-s1",
        &lt_job1,
        "lt-a1",
        json!([{"faultId":"lt-f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
    )
    .await;
    let (_, lt_help) = send(
        &app,
        Method::POST,
        "/api/runs/late-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "lt-help",
            "expectedSubmissionId": "lt-s1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    let LearnerReviewView::Pinpoint(lt_pin) = serde_json::from_slice(&lt_help).unwrap() else {
        panic!("expected Pinpoint");
    };
    let (_, lt_ch_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/late-run/challenges",
        &owner.secret,
        Some(json!({
            "commandKey": "lt-ch",
            "helpEventId": lt_pin.assistance_event_id,
            "faultIds": ["lt-f1"]
        })),
    )
    .await;
    let LearnerReviewView::Sparring(lt_ch) = serde_json::from_slice(&lt_ch_bytes).unwrap() else {
        panic!("expected Sparring");
    };
    eval.set_available(false);
    let (st, lt_att_bytes) = send(
        &app,
        Method::POST,
        &format!("/api/challenges/{}/attempts", lt_ch.challenge_id),
        &owner.secret,
        Some(json!({"commandKey": "lt-att", "moves": ["d7d5"]})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let lt_attempt_id = serde_json::from_slice::<Value>(&lt_att_bytes).unwrap()["attemptId"]
        .as_str()
        .unwrap()
        .to_owned();
    // Commit newer submission BEFORE verification finishes.
    let (st, _) = send(
        &app,
        Method::POST,
        "/api/runs/late-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "lt-s2",
            "idempotencyKey": "lt-k2",
            "expectedPreviousSubmissionId": "lt-s1",
            "snapshot": tree("late-run", "ver-pos", "STANDARD", &["e2e4"])
        })),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    eval.set_available(true);
    let verified = chess2gm_api::review::challenge::ensure_attempt_verified(
        &pool,
        Some(eval.as_ref()),
        &lt_ch.challenge_id,
        &lt_attempt_id,
    )
    .await
    .unwrap();
    let chess2gm_api::review::challenge::ChallengeVerificationResult::Verified {
        resolved,
        repaired,
        ..
    } = verified
    else {
        panic!("expected late verification result");
    };
    assert!(repaired);
    assert!(!resolved);
    drop(app);
    drop(repo);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn populated_upgrade_before_0029_keeps_verification_and_allows_multiple_attempts() {
    let url = std::env::var("DATABASE_URL").unwrap();
    let db_name = format!("c2gm_ch_upgrade_{}", std::process::id());
    let admin = PgPool::connect(&url).await.unwrap();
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
    let prior = Migrator::with_migrations(
        all.iter()
            .filter(|migration| migration.version <= 28)
            .cloned()
            .collect(),
    );
    prior.run(&pool).await.unwrap();

    let manifest = seed_world(&pool, "upg-pos").await;
    let repo = Repository::new(pool.clone(), 2, 8, 64).unwrap();
    let owner = repo.create_guest(7).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('upg-run',$1,'upg-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();
    let acc = repo
        .accept_submission(
            &owner.principal_id,
            "upg-s1",
            "upg-k1",
            &manifest,
            &tree("upg-run", "upg-pos", "STANDARD", &["e2e4"]),
        )
        .await
        .unwrap();
    finish_audit(
        &pool,
        &acc.submission_id,
        &acc.job_id,
        "upg-a1",
        json!([{"faultId":"upg-f1","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"}]),
    )
    .await;
    sqlx::query(
        "INSERT INTO c2gm.help_commands(event_id,run_id,submission_id,command_key,tier)
         VALUES('upg-h1','upg-run','upg-s1','upg-hk1','PINPOINT')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenges(challenge_id,run_id,source_audit_id,fault_ids,legal_ancestor_fen)
         VALUES('upg-ch1','upg-run','upg-a1','[\"upg-f1\"]',$1)",
    )
    .bind(AFTER_E4)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenge_attempts(attempt_id,challenge_id,moves)
         VALUES('upg-att1','upg-ch1','[\"a7a6\"]')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenge_verifications(verification_id,challenge_id,accepted_attempt_id,manifest_sha256,remaining_fault_ids,evidence)
         VALUES('upg-v1','upg-ch1','upg-att1',$1,'[\"upg-f1\"]','{}')",
    )
    .bind(&manifest)
    .execute(&pool)
    .await
    .unwrap();

    // Upgrade through 0029 and confirm existing verification stays and a 2nd attempt + verification succeeds!
    migrate(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenge_attempts(attempt_id,challenge_id,moves)
         VALUES('upg-att2','upg-ch1','[\"d7d5\"]')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.challenge_verifications(verification_id,challenge_id,accepted_attempt_id,manifest_sha256,remaining_fault_ids,evidence)
         VALUES('upg-v2','upg-ch1','upg-att2',$1,'[]','{}')",
    )
    .bind(&manifest)
    .execute(&pool)
    .await
    .unwrap();

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.challenge_verifications WHERE challenge_id='upg-ch1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 2);
    drop(repo);
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn pinpoint_fault_ids_filter_to_breakdown_node_while_breakdown_fault_ids_keep_all() {
    let (pool, db_name) = isolated_db("pinpoint_multinode_faults").await;
    let manifest = seed_world(&pool, "mn-pos").await;
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let owner = repo.create_guest(1).await.unwrap();
    let app = app_with(
        pool.clone(),
        repo.clone(),
        &manifest,
        Some(StubEvaluator::with_scores(vec![])),
    );

    sqlx::query(
        "INSERT INTO c2gm.runs(
            run_id,principal_id,position_id,mode,drill,analysis_origin,
            purpose,review_policy,counts_toward_mastery
         ) VALUES('mn-run',$1,'mn-pos','STANDARD','MIXED','FIRST_EXPOSURE','PRACTICE','STAGED',false)",
    )
    .bind(&owner.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (st_sub, s1_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/mn-run/submissions",
        &owner.secret,
        Some(json!({
            "submissionId": "mn-s1",
            "idempotencyKey": "mn-k1",
            "expectedPreviousSubmissionId": null,
            "snapshot": tree("mn-run", "mn-pos", "STANDARD", &["e2e4", "e7e5"])
        })),
    )
    .await;
    assert_eq!(
        st_sub,
        StatusCode::ACCEPTED,
        "submission failed: {}",
        String::from_utf8_lossy(&s1_bytes)
    );
    let job_id = serde_json::from_slice::<Value>(&s1_bytes).unwrap()["jobId"]
        .as_str()
        .unwrap()
        .to_owned();

    let evidence = json!({
        "primaryFault": "mn-f2",
        "coverage": { "required": ["plan"], "assessed": ["plan"] },
        "grade": {
            "basePoints": 0,
            "maxBasePoints": 100,
            "bonusPoints": 0,
            "breakdown": []
        },
        "alternative": null,
        "humanPolicy": null
    });
    let faults = json!([
        {"faultId":"mn-f0","code":"AUTHORED_DECISION_NOT_MET","nodeId":"root"},
        {"faultId":"mn-f1","code":"OMITTED_FORCING_REPLY","nodeId":"n1"},
        {"faultId":"mn-f2","code":"MISSED_OPPONENT_DEFENSIVE_RESOURCE","nodeId":"n1"},
        {"faultId":"mn-f3","code":"AUTHORED_DECISION_NOT_MET","nodeId":"n2"}
    ]);
    finish_audit_with_evidence(&pool, "mn-s1", &job_id, "mn-a1", faults, evidence).await;

    let (st, help_bytes) = send(
        &app,
        Method::POST,
        "/api/runs/mn-run/help",
        &owner.secret,
        Some(json!({
            "commandKey": "mn-help",
            "expectedSubmissionId": "mn-s1",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let LearnerReviewView::Pinpoint(pin) = serde_json::from_slice(&help_bytes).unwrap() else {
        panic!("expected Pinpoint");
    };
    assert_eq!(pin.breakdown_node_id, "n1");
    assert_eq!(pin.breakdown_fault_id.as_deref(), Some("mn-f2"));
    assert_eq!(
        pin.fault_ids,
        vec!["mn-f2".to_owned(), "mn-f1".to_owned()],
        "faultIds keeps only faults on breakdownNodeId with primaryFault first"
    );
    assert_eq!(
        pin.breakdown_fault_ids,
        vec![
            "mn-f2".to_owned(),
            "mn-f0".to_owned(),
            "mn-f1".to_owned(),
            "mn-f3".to_owned(),
        ]
    );

    drop(repo);
    drop_db(pool, &db_name).await;
}
