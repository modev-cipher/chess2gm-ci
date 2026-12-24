//! PostgreSQL & HTTP integration tests for curated practice, run resume, plan-slot starts, the
//! kept list, the lessons catalogue and game-analysis job progress.
use std::{collections::BTreeSet, fs, path::Path, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    billing::entitlements::recompute_account_entitlement,
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, VerificationVerdict,
            record_verification_and_run,
        },
    },
    router,
    storage::{Repository, lessons::import_lesson_path, migrate},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

#[path = "support/scope.rs"]
mod scope;

const MANIFEST: &str = "b363dd9c92d345da9be85f7b1df27bf984d28692a14ac93a4e084bcdcf87d108";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

async fn isolated(name: &str) -> (Router, PgPool, Repository) {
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
    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(name))
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":1}')",
    )
    .bind(MANIFEST)
    .execute(&pool)
    .await
    .unwrap();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        audit_engine_verified: true,
        ..AppState::default()
    });
    (app, pool, repo)
}

async fn drop_isolated(pool: PgPool, name: &str) {
    pool.close().await;
    let admin = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let drop: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

/// Admits a checked-in curated item through the real import -> verification -> `admit` path,
/// with a recorded transcript in place of a live engine.
async fn admit_curated_item(
    pool: &PgPool,
    item: &ItemDefinitionFile,
    suffix: &str,
) -> (String, String) {
    let ImportOutcome::InsertedDraft {
        exercise_version_id,
        ..
    } = import_item_file(pool, item).await.unwrap()
    else {
        panic!("expected a new draft");
    };
    let key = item.truth["move"].as_str().unwrap().to_owned();
    let transcript = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 20,
            lines: vec![
                EngineLine {
                    uci: key,
                    centipawns: None,
                    mate_in: Some(1),
                },
                EngineLine {
                    uci: "h2h3".into(),
                    centipawns: Some(0),
                    mate_in: None,
                },
            ],
        }),
    };
    let outcome = record_verification_and_run(
        pool,
        &transcript,
        item,
        &exercise_version_id,
        MANIFEST,
        20,
        100,
    )
    .await
    .unwrap();
    assert_eq!(outcome.result, VerificationVerdict::Pass);
    let mut tx = pool.begin().await.unwrap();
    let admitted = admit(
        &mut tx,
        AdmissionCandidate {
            item,
            target_version_id: &format!("{}-{suffix}", item.item_id),
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(admitted.status, "VALIDATED");
    (item.item_id.clone(), admitted.exercise_version_id)
}

async fn admit_curated(pool: &PgPool, relative: &str) -> (String, String) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/items")
        .join(relative);
    let item = ItemDefinitionFile::parse_json_str(&fs::read_to_string(path).unwrap()).unwrap();
    admit_curated_item(pool, &item, "v2").await
}

async fn req_full(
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
    let payload = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (status, _, body) = req_full(app, method, uri, bearer, body).await;
    (status, body)
}

fn keys(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1)")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.account_principals(principal_id, account_id, role) VALUES($1,$2,'PRIMARY')",
    )
    .bind(principal_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1,$2,'PRO','test',clock_timestamp() + interval '30 days')",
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

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn curated_practice_serves_each_unseen_position_once_without_revealing_it_first() {
    let (app, pool, repo) = isolated("practice_curated").await;
    admit_curated(&pool, "tactics/back-rank-mate/c2gm-own-0001.json").await;
    admit_curated(&pool, "tactics/knight-fork/c2gm-own-0006.json").await;
    let guest = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();

    let (status, queue) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(queue, json!({"available": 2, "reportedLimit": 50}));

    let next = |key: &str, mode: &str| json!({"commandKey": key, "mode": mode});
    let (status, first) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(next("next-1", "GUIDED")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    assert_eq!(first["mode"], "GUIDED");
    let (_, replay) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(next("next-1", "GUIDED")),
    )
    .await;
    assert_eq!(replay["runId"], first["runId"]);
    let (status, reused) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(next("next-1", "STANDARD")),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{reused}");

    let (status, second) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(next("next-2", "STRICT_OTB")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    assert_ne!(
        first["position"]["positionId"],
        second["position"]["positionId"]
    );

    let (_, drained) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(drained["available"], 0);
    let (status, empty) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest.secret,
        Some(next("next-3", "STANDARD")),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(empty["error"]["code"], "NO_CURATED_CONTENT");

    let (_, others) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &other.secret,
        None,
    )
    .await;
    assert_eq!(others["available"], 2, "exposure is per player");

    for bad in [
        json!({"commandKey": "bad-1", "mode": "BLITZ"}),
        json!({"commandKey": "bad-2", "mode": "GUIDED", "positionId": "x"}),
        json!({"mode": "GUIDED"}),
    ] {
        let (status, _) = req(
            &app,
            Method::POST,
            "/api/practice/next",
            &guest.secret,
            Some(bad),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    let run_id = first["runId"].as_str().unwrap();
    let (status, read) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read, first, "resume returns the same start view");
    let (status, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        &other.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, open) = req(&app, Method::GET, "/api/runs", &guest.secret, None).await;
    assert_eq!(status, StatusCode::OK);
    let runs = open["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    for run in runs {
        assert_eq!(
            keys(run),
            BTreeSet::from(["drill", "mode", "runId", "startedAt", "state"])
        );
    }
    let (_, none) = req(&app, Method::GET, "/api/runs", &other.secret, None).await;
    assert_eq!(none, json!({"runs": []}));

    drop_isolated(pool, "practice_curated").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn run_resume_and_list_open_follow_guest_claim_and_erasure_boundaries() {
    let (app, pool, repo) = isolated("practice_claim_scope").await;
    admit_curated(&pool, "tactics/back-rank-mate/c2gm-own-0001.json").await;
    admit_curated(&pool, "tactics/knight-fork/c2gm-own-0006.json").await;
    let guest_a = repo.create_guest(1).await.unwrap();
    let account_b = repo.create_guest(30).await.unwrap();
    let unrelated_c = repo.create_guest(1).await.unwrap();

    let (status, started) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &guest_a.secret,
        Some(json!({"commandKey": "claim-next", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let run_id = started["runId"].as_str().unwrap();

    scope::link_principals_for_test(&pool, &account_b.principal_id, &guest_a.principal_id)
        .await
        .unwrap();

    let (status, resumed) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        &account_b.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(resumed["runId"], run_id);

    let (status, open) = req(&app, Method::GET, "/api/runs", &account_b.secret, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open["runs"].as_array().unwrap().len(), 1);
    assert_eq!(open["runs"][0]["runId"], run_id);

    let (status, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        &unrelated_c.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Erasing the original guest hides its claimed runs from the active linked account.
    sqlx::query("UPDATE c2gm.principals SET erased_at = clock_timestamp() WHERE principal_id = $1")
        .bind(&guest_a.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}"),
        &account_b.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, open_after_owner_erasure) =
        req(&app, Method::GET, "/api/runs", &account_b.secret, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open_after_owner_erasure, json!({"runs": []}));

    // Start a run owned directly by account_b, then erase account_b and verify both HTTP and DB guards.
    let (status, own_started) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &account_b.secret,
        Some(json!({"commandKey": "account-b-next", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let own_run_id = own_started["runId"].as_str().unwrap();

    sqlx::query("UPDATE c2gm.principals SET erased_at = clock_timestamp() WHERE principal_id = $1")
        .bind(&account_b.principal_id)
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{own_run_id}"),
        &account_b.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = req(&app, Method::GET, "/api/runs", &account_b.secret, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    drop_isolated(pool, "practice_claim_scope").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn practice_queue_excludes_assisted_eval_bar_in_strict_otb_and_validates_query() {
    let (app, pool, repo) = isolated("practice_queue_strict").await;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/items/tactics/back-rank-mate/c2gm-own-0001.json");
    let mut eval_bar_item =
        ItemDefinitionFile::parse_json_str(&fs::read_to_string(path).unwrap()).unwrap();
    eval_bar_item.item_id = "c2gm-own-eval-bar".into();
    eval_bar_item.drill = chess2gm_contracts::exercise::ExerciseDrill::AssistedEvalBar;
    eval_bar_item.position.position_id = "c2gm-own-eval-bar-pos".into();
    admit_curated_item(&pool, &eval_bar_item, "v2").await;

    let guest = repo.create_guest(1).await.unwrap();

    for uri in [
        "/api/practice/queue",
        "/api/practice/queue?mode=GUIDED",
        "/api/practice/queue?mode=STANDARD",
        "/api/practice/queue?mode=STRICT_OTB",
    ] {
        let (status, body) = req(&app, Method::GET, uri, &guest.secret, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(body["available"], 0, "{uri}");
    }

    admit_curated(&pool, "tactics/back-rank-mate/c2gm-own-0001.json").await;
    for uri in [
        "/api/practice/queue",
        "/api/practice/queue?mode=GUIDED",
        "/api/practice/queue?mode=STANDARD",
        "/api/practice/queue?mode=STRICT_OTB",
    ] {
        let (status, body) = req(&app, Method::GET, uri, &guest.secret, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(body["available"], 1, "{uri}");
    }

    for bad_uri in [
        "/api/practice/queue?mode=BOGUS",
        "/api/practice/queue?extra=1",
    ] {
        let (status, body) = req(&app, Method::GET, bad_uri, &guest.secret, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad_uri}");
        assert_eq!(body["error"]["code"], "INVALID_REQUEST", "{bad_uri}");
    }

    drop_isolated(pool, "practice_queue_strict").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn plan_slots_start_server_side_and_kept_positions_carry_their_start_fields() {
    let (app, pool, repo) = isolated("practice_plan_slots").await;
    let (kept_item, kept_version) =
        admit_curated(&pool, "tactics/back-rank-mate/c2gm-own-0001.json").await;
    admit_curated(&pool, "tactics/knight-fork/c2gm-own-0006.json").await;
    admit_curated(&pool, "tactics/skewer/c2gm-own-0010.json").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-slot-pro").await;
    let free = repo.create_guest(30).await.unwrap();

    let (status, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "plan-1", "minutes": 9})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{plan}");
    let plan_id = plan["planId"].as_str().unwrap();
    let ordinal = plan["slots"][0]["ordinal"].as_u64().unwrap();
    assert!(plan["slots"][0].get("positionId").is_none());

    let slot_uri = format!("/api/plans/{plan_id}/slots/{ordinal}/runs");
    let body = json!({"commandKey": "slot-1", "mode": "STANDARD"});
    let (status, run) = req(
        &app,
        Method::POST,
        &slot_uri,
        &pro.secret,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{run}");
    assert_eq!(run["mode"], "STANDARD");
    let (_, replay) = req(
        &app,
        Method::POST,
        &slot_uri,
        &pro.secret,
        Some(body.clone()),
    )
    .await;
    assert_eq!(replay["runId"], run["runId"]);
    let (status, _) = req(&app, Method::POST, &slot_uri, &free.secret, Some(body)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "another player's plan");
    let (status, _) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/99/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot-99", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{ordinal}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot-x", "mode": "STANDARD", "positionId": "p"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    sqlx::query("INSERT INTO c2gm.kept_positions(principal_id, item_id) VALUES($1,$2)")
        .bind(&free.principal_id)
        .bind(&kept_item)
        .execute(&pool)
        .await
        .unwrap();
    let (status, kept) = req(&app, Method::GET, "/api/kept", &free.secret, None).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    let entry = &kept["keptPositions"][0];
    assert_eq!(entry["exerciseVersionId"], kept_version.as_str());
    assert_eq!(entry["available"], true);
    let (status, again) = req(
        &app,
        Method::POST,
        "/api/runs",
        &free.secret,
        Some(json!({
            "commandKey": "kept-1",
            "positionId": entry["positionId"],
            "exerciseVersionId": entry["exerciseVersionId"],
            "mode": "GUIDED",
            "drill": entry["drill"],
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{again}");

    drop_isolated(pool, "practice_plan_slots").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn plan_slot_runs_reject_withdrawn_superseded_and_erased_account() {
    let (app, pool, repo) = isolated("practice_plan_slot_guards").await;
    let (_, _) = admit_curated(&pool, "tactics/back-rank-mate/c2gm-own-0001.json").await;
    let (item_2, _) = admit_curated(&pool, "tactics/knight-fork/c2gm-own-0006.json").await;
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-slot-guard").await;

    let (status, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &pro.secret,
        Some(json!({"commandKey": "plan-guard", "minutes": 6})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let plan_id = plan["planId"].as_str().unwrap();
    let slots = plan["slots"].as_array().unwrap();
    assert_eq!(slots.len(), 2);

    // Withdraw slot 1's served item via a newer DRAFT version; restarting the slot must return 409 ITEM_VERSION_NOT_CURRENT.
    let slot1_ord = slots[0]["ordinal"].as_u64().unwrap();
    let (status, slot1_run) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot1_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot1-initial", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{slot1_run}");
    let slot1_run_id = slot1_run["runId"].as_str().unwrap();
    let slot1_ev: String =
        sqlx::query_scalar("SELECT exercise_version_id::text FROM c2gm.runs WHERE run_id = $1")
            .bind(slot1_run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let slot1_item: String = sqlx::query_scalar(
        "SELECT item_id::text FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
    )
    .bind(&slot1_ev)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, item_id, version_number,
           skill, theme, depth, truth_source_type, default_review_policy, interaction,
           answer_kind, difficulty_band, review_form, must_know, drill, prompt, withdrawn_from
         )
         SELECT $1, position_id, rubric, 'DRAFT', item_id, version_number + 1,
                skill, theme, depth, truth_source_type, default_review_policy, interaction,
                answer_kind, difficulty_band, review_form, must_know, drill, prompt, $2
         FROM c2gm.exercise_versions WHERE exercise_version_id = $2",
    )
    .bind(format!("{slot1_item}-draft-v3"))
    .bind(&slot1_ev)
    .execute(&pool)
    .await
    .unwrap();
    let (status, err) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot1_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot-withdrawn", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");
    assert_eq!(err["error"]["code"], "ITEM_VERSION_NOT_CURRENT");

    // Supersede slot 2's served item with a newer VALIDATED version; restarting the slot must also return 409 ITEM_VERSION_NOT_CURRENT.
    let slot2_ord = slots[1]["ordinal"].as_u64().unwrap();
    let (status, slot2_run) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot2_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot2-initial", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{slot2_run}");
    let slot2_run_id = slot2_run["runId"].as_str().unwrap();
    let slot2_ev: String =
        sqlx::query_scalar("SELECT exercise_version_id::text FROM c2gm.runs WHERE run_id = $1")
            .bind(slot2_run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let slot2_item: String = sqlx::query_scalar(
        "SELECT item_id::text FROM c2gm.exercise_versions WHERE exercise_version_id = $1",
    )
    .bind(&slot2_ev)
    .fetch_one(&pool)
    .await
    .unwrap();
    let next_ver: i64 = sqlx::query_scalar(
        "SELECT max(version_number) + 1 FROM c2gm.exercise_versions WHERE item_id = $1",
    )
    .bind(&slot2_item)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           content_sha256, admission_route, item_id, version_number,
           skill, theme, depth, truth_source_type, default_review_policy, interaction,
           answer_kind, difficulty_band, review_form, must_know, drill, prompt
         )
         SELECT $1, position_id, rubric, 'VALIDATED', verification_sha256,
                content_sha256, admission_route, item_id, $3,
                skill, theme, depth, truth_source_type, default_review_policy, interaction,
                answer_kind, difficulty_band, review_form, must_know, drill, prompt
         FROM c2gm.exercise_versions WHERE exercise_version_id = $2",
    )
    .bind(format!("{slot2_item}-validated-v{next_ver}"))
    .bind(&slot2_ev)
    .bind(next_ver)
    .execute(&pool)
    .await
    .unwrap();
    let (status, err) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot2_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot-superseded", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");
    assert_eq!(err["error"]["code"], "ITEM_VERSION_NOT_CURRENT");

    // Erased account is rejected before slot lookup via with_entitled_receipt.
    let _ = item_2;
    sqlx::query("UPDATE c2gm.accounts SET erased_at = clock_timestamp() WHERE account_id = 'acct-slot-guard'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot1_ord}/runs"),
        &pro.secret,
        Some(json!({"commandKey": "slot-erased", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    drop_isolated(pool, "practice_plan_slot_guards").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn lessons_catalogue_and_game_job_progress_are_served_to_their_owner() {
    let (app, pool, repo) = isolated("practice_catalogue_jobs").await;
    import_lesson_path(
        &pool,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/lessons"),
    )
    .await
    .unwrap();
    let guest = repo.create_guest(1).await.unwrap();
    let other = repo.create_guest(1).await.unwrap();

    let (status, catalogue) = req(&app, Method::GET, "/api/lessons", &guest.secret, None).await;
    assert_eq!(status, StatusCode::OK, "{catalogue}");
    let lesson = &catalogue["lessons"][0];
    assert_eq!(lesson["theme"], "fork");
    assert_eq!(lesson["skill"], "TACTICS");
    assert!(lesson["lessonVersionId"].is_string());

    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, player_rating, opponent_rating, time_control, game_result,
           variant, played_at, content_sha256)
         VALUES('sg-job', $1, 'LICHESS', 'up-job', $2, '[\"e2e4\",\"e7e5\"]'::jsonb,
           'w', 1500, 1500, '600+0', '1-0', 'STANDARD', clock_timestamp(), $3)",
    )
    .bind(&guest.principal_id)
    .bind(START_FEN)
    .bind("c".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.game_analysis_jobs(job_id, principal_id, source_game_id,
           config_version, manifest_sha256, state, plies_done)
         VALUES('gj-1', $1, 'sg-job', $2, $3, 'QUEUED', 1)",
    )
    .bind(&guest.principal_id)
    .bind("d".repeat(64))
    .bind(MANIFEST)
    .execute(&pool)
    .await
    .unwrap();

    for active_state in ["QUEUED", "WAITING_FOR_BUDGET", "RUNNING"] {
        sqlx::query(
            "UPDATE c2gm.game_analysis_jobs
             SET state = $1,
                 lease_owner = CASE WHEN $1 = 'RUNNING' THEN 'worker-test' ELSE NULL END,
                 lease_until = CASE WHEN $1 = 'RUNNING' THEN clock_timestamp() + interval '1 minute' ELSE NULL END
             WHERE job_id = 'gj-1'",
        )
            .bind(active_state)
            .execute(&pool)
            .await
            .unwrap();
        let (status, headers, job) =
            req_full(&app, Method::GET, "/api/jobs/gj-1", &guest.secret, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(headers[header::RETRY_AFTER], "2");
        assert_eq!(
            job,
            json!({
                "kind": "GAME_ANALYSIS",
                "state": active_state,
                "pliesDone": 1,
                "totalPlies": 3,
                "retryAfterMs": 2000
            })
        );
    }

    for terminal_state in ["COMPLETE", "CANCELLED", "FAILED"] {
        sqlx::query(
            "UPDATE c2gm.game_analysis_jobs
             SET state = $1, plies_done = 3, lease_owner = NULL, lease_until = NULL
             WHERE job_id = 'gj-1'",
        )
        .bind(terminal_state)
        .execute(&pool)
        .await
        .unwrap();
        let (status, headers, job) =
            req_full(&app, Method::GET, "/api/jobs/gj-1", &guest.secret, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert!(!headers.contains_key(header::RETRY_AFTER));
        assert_eq!(
            job,
            json!({
                "kind": "GAME_ANALYSIS",
                "state": terminal_state,
                "pliesDone": 3,
                "totalPlies": 3
            })
        );
    }

    let (status, _) = req(&app, Method::GET, "/api/jobs/gj-1", &other.secret, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    drop_isolated(pool, "practice_catalogue_jobs").await;
}
