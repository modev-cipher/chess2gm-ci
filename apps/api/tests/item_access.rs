//! PostgreSQL & HTTP integration tests for PRO exercise access enforcement,
//! import validation, lesson restrictions, curated practice filtering, kept list
//! availability, due-review transfer filtering, and post-downgrade continuity.
use std::{fs, path::Path, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState,
    billing::entitlements::recompute_account_entitlement,
    export::{create_export_job, get_export_one_time},
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, VerificationVerdict,
            record_verification_and_run,
        },
    },
    router,
    storage::{
        Repository, StorageError,
        exercises::{ExerciseItem, ItemAccess, exercise_version, insert_item},
        lessons::import_lesson_path,
        migrate,
    },
};
use chess2gm_contracts::{
    ReplayRequest,
    exercise::{ExercisePool, ExerciseRights, ExerciseSource},
};
use chess2gm_domain::replay;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST: &str = "b363dd9c92d345da9be85f7b1df27bf984d28692a14ac93a4e084bcdcf87d108";
const FREE_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
const PRO_FEN_1: &str = "6k1/5ppp/8/8/8/8/4PPPP/3R2K1 w - - 0 1";
const PRO_FEN_2: &str = "6k1/5ppp/8/8/8/8/P4PPP/3R2K1 w - - 0 1";

async fn isolated(name: &str) -> (Router, PgPool, Repository) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let drop_ddl: String =
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
            .bind(name)
            .fetch_one(&admin)
            .await
            .unwrap();
    sqlx::query(AssertSqlSafe(drop_ddl))
        .execute(&admin)
        .await
        .unwrap();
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
        sqlx::query_scalar("SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)',$1::text)")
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

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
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
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn load_base_item_json() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/items/tactics/back-rank-mate/c2gm-own-0001.json");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn build_mate_item(
    item_id: &str,
    position_id: &str,
    root_fen: &str,
    source_id: &str,
    access: ItemAccess,
) -> ItemDefinitionFile {
    let mut doc = load_base_item_json();
    doc["itemId"] = json!(item_id);
    doc["position"]["positionId"] = json!(position_id);
    doc["position"]["rootFen"] = json!(root_fen);
    doc["position"]["history"]["startFen"] = json!(root_fen);
    doc["source"]["sourceId"] = json!(source_id);
    doc["truth"]["verification"]["verificationId"] = json!(format!("kv-{item_id}"));
    match access {
        ItemAccess::Free => {
            doc.as_object_mut().unwrap().remove("access");
        }
        ItemAccess::Pro => {
            doc["access"] = json!("PRO");
        }
    }
    ItemDefinitionFile::parse_json_str(&doc.to_string()).unwrap()
}

async fn admit_mate_item(pool: &PgPool, item: &ItemDefinitionFile) -> (String, String, String) {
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
            target_version_id: &format!("{}-v2", item.item_id),
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(admitted.status, "VALIDATED");
    (
        item.item_id.clone(),
        item.position.position_id.clone(),
        admitted.exercise_version_id,
    )
}

async fn attach_account(pool: &PgPool, principal_id: &str, account_id: &str) {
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
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn grant_pro(pool: &PgPool, account_id: &str, grant_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES($1,$2,'PRO','test',clock_timestamp() + interval '30 days')",
    )
    .bind(grant_id)
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn revoke_pro(pool: &PgPool, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "UPDATE c2gm.access_grants
         SET revoked_at = clock_timestamp()
         WHERE account_id = $1 AND revoked_at IS NULL",
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    recompute_account_entitlement(&mut tx, account_id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

fn one_ply_snapshot(run_id: &str, position_id: &str, root_fen: &str, mv: &str) -> String {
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
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": "STANDARD", "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": next_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "PARTIAL" },
        "elapsedMs": 1200,
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "response": { "kind": "TREE" },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

async fn assert_no_start_side_effects(pool: &PgPool, principal_id: &str, command_key: &str) {
    let runs: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.runs WHERE principal_id = $1")
        .bind(principal_id)
        .fetch_one(pool)
        .await
        .unwrap();
    let exposures: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.exposures WHERE principal_id = $1")
            .bind(principal_id)
            .fetch_one(pool)
            .await
            .unwrap();
    let receipts: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.command_receipts WHERE principal_id = $1 AND command_key = $2",
    )
    .bind(principal_id)
    .bind(command_key)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(runs, 0, "refused start must not create a run");
    assert_eq!(exposures, 0, "refused start must not record an exposure");
    assert_eq!(receipts, 0, "refused start must not store a receipt");
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn free_player_refused_pro_item_and_same_command_key_works_after_upgrade() {
    let (app, pool, repo) = isolated("item_access_start_guards").await;
    let pro_item = build_mate_item(
        "book-pro-1",
        "book-pro-1-pos",
        PRO_FEN_1,
        "book-endgame-manual",
        ItemAccess::Pro,
    );
    let (_, pro_pos_id, pro_ev_id) = admit_mate_item(&pool, &pro_item).await;

    let player = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &player.principal_id, "acct-free-1").await;

    // Explicit exerciseVersionId refused with 402 and zero side effects.
    let (status, err) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-explicit-pro",
            "positionId": pro_pos_id,
            "exerciseVersionId": pro_ev_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{err}");
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");
    assert_no_start_side_effects(&pool, &player.principal_id, "cmd-explicit-pro").await;

    // Wrong drill on a PRO item still returns 402 rather than leaking its drill.
    let (status, err) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-wrong-drill-pro",
            "positionId": pro_pos_id,
            "exerciseVersionId": pro_ev_id,
            "mode": "STANDARD",
            "drill": "FIND_THE_WIN",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{err}");
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");
    assert_no_start_side_effects(&pool, &player.principal_id, "cmd-wrong-drill-pro").await;

    // Bare positionId belonging to a PRO item refused with 402 and zero side effects.
    let (status, err) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-bare-pro",
            "positionId": pro_pos_id,
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{err}");
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");
    assert_no_start_side_effects(&pool, &player.principal_id, "cmd-bare-pro").await;

    // Not-found check still runs before the PRO check.
    let (status, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-missing-pos",
            "positionId": "no-such-pos",
            "exerciseVersionId": pro_ev_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Upgrade to PRO: the exact same command key succeeds now.
    grant_pro(&pool, "acct-free-1", "grant-upgrade-1").await;
    let (status, created) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-explicit-pro",
            "positionId": pro_pos_id,
            "exerciseVersionId": pro_ev_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["position"]["positionId"], pro_pos_id);

    let (status, bare_created) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-bare-pro",
            "positionId": pro_pos_id,
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{bare_created}");
    assert_eq!(bare_created["position"]["positionId"], pro_pos_id);

    drop_isolated(pool, "item_access_start_guards").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn downgrade_refuses_linked_retry_and_plan_slot_while_started_run_finishes() {
    let (app, pool, repo) = isolated("item_access_downgrade").await;
    let pro_1 = build_mate_item(
        "book-pro-d1",
        "book-pro-d1-pos",
        PRO_FEN_1,
        "book-d1",
        ItemAccess::Pro,
    );
    let pro_2 = build_mate_item(
        "gm-pro-d2",
        "gm-pro-d2-pos",
        PRO_FEN_2,
        "gm-d2",
        ItemAccess::Pro,
    );
    let (pro_1_item_id, pro_1_pos_id, pro_1_ev_id) = admit_mate_item(&pool, &pro_1).await;
    let (_, _, pro_2_ev_id) = admit_mate_item(&pool, &pro_2).await;

    let player = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &player.principal_id, "acct-down-1").await;
    grant_pro(&pool, "acct-down-1", "grant-down-1").await;

    // Start run on pro_1 while PRO, so pro_2 remains unseen for the plan slot.
    let (status, started) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-start-pro-1",
            "positionId": pro_1_pos_id,
            "exerciseVersionId": pro_1_ev_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{started}");
    let run_id = started["runId"].as_str().unwrap().to_owned();

    // Create a plan while PRO; it selects the unseen pro_2 item.
    let (status, plan) = req(
        &app,
        Method::POST,
        "/api/plans",
        &player.secret,
        Some(json!({ "commandKey": "cmd-plan-pro", "minutes": 3 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{plan}");
    let plan_id = plan["planId"].as_str().unwrap().to_owned();
    let slots = plan["slots"].as_array().unwrap();
    assert_eq!(slots.len(), 1);
    let slot_ord = slots[0]["ordinal"].as_u64().unwrap();
    let stored_items: Value =
        sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
            .bind(&plan_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_items.as_array().unwrap().len(), 1);
    assert!(
        stored_items[0]["kind"] == "MIX" || stored_items[0]["exerciseVersionId"] == pro_2_ev_id,
        "{stored_items}"
    );

    // Downgrade player to FREE.
    revoke_pro(&pool, "acct-down-1").await;

    // Linked retry inheriting pro_1's exerciseVersionId is refused with 402 and zero new rows.
    let runs_before: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    let exp_before: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.exposures")
        .fetch_one(&pool)
        .await
        .unwrap();

    let (status, err) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-linked-retry-pro",
            "positionId": pro_1_pos_id,
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": run_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{err}");
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");

    // Plan slot pointing to pro_2 is refused with 402 and zero new rows.
    let (status, err) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot_ord}/runs"),
        &player.secret,
        Some(json!({ "commandKey": "cmd-plan-slot-pro", "mode": "STANDARD" })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED, "{err}");
    assert_eq!(err["error"]["code"], "PAYMENT_REQUIRED");

    let runs_after: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    let exp_after: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.exposures")
        .fetch_one(&pool)
        .await
        .unwrap();
    let receipts_refused: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.command_receipts
         WHERE principal_id = $1 AND command_key IN ('cmd-linked-retry-pro', 'cmd-plan-slot-pro')",
    )
    .bind(&player.principal_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(runs_after, runs_before);
    assert_eq!(exp_after, exp_before);
    assert_eq!(receipts_refused, 0);

    // Already-started run remains usable after downgrade: submit, resolve, and read receipt.
    let (status, submitted) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/submissions"),
        &player.secret,
        Some(json!({
            "submissionId": "sub-down-1",
            "idempotencyKey": "k-sub-down-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(&run_id, &pro_1_pos_id, PRO_FEN_1, "d1d8")
        })),
    )
    .await;
    assert!(
        status == StatusCode::OK || status == StatusCode::CREATED,
        "submit failed after downgrade: {status} {submitted}"
    );
    let (status, receipt) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}/receipt"),
        &player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{receipt}");

    // Keep the resolved PRO run and check kept list for FREE vs PRO.
    let (status, kept_res) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/keep"),
        &player.secret,
        Some(json!({ "commandKey": "cmd-keep-pro-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{kept_res}");

    let (status, kept_free) = req(&app, Method::GET, "/api/kept", &player.secret, None).await;
    assert_eq!(status, StatusCode::OK, "{kept_free}");
    let entries_free = kept_free["keptPositions"].as_array().unwrap();
    assert_eq!(entries_free.len(), 1);
    assert_eq!(entries_free[0]["itemId"], pro_1_item_id);
    assert_eq!(entries_free[0]["available"], false);
    assert!(entries_free[0]["exerciseVersionId"].is_null());
    assert!(entries_free[0]["positionId"].is_null());
    assert!(entries_free[0]["drill"].is_null());

    // Account export keeps the player's own run history after downgrade.
    let exported = create_export_job(&pool, "ACCOUNT", "acct-down-1", &player.principal_id)
        .await
        .unwrap();
    let downloaded = get_export_one_time(&pool, "ACCOUNT", "acct-down-1", &exported.export_id)
        .await
        .unwrap();
    let archive_runs = downloaded.archive.unwrap()["records"]["runs"]
        .as_array()
        .unwrap()
        .clone();
    assert!(archive_runs.iter().any(|r| r["runId"] == run_id));

    // Re-grant PRO: kept item becomes available and both refused command keys succeed.
    grant_pro(&pool, "acct-down-1", "grant-down-2").await;

    let (status, kept_pro) = req(&app, Method::GET, "/api/kept", &player.secret, None).await;
    assert_eq!(status, StatusCode::OK, "{kept_pro}");
    let entries_pro = kept_pro["keptPositions"].as_array().unwrap();
    assert_eq!(entries_pro[0]["available"], true);
    assert_eq!(entries_pro[0]["exerciseVersionId"], pro_1_ev_id);
    assert_eq!(entries_pro[0]["positionId"], pro_1_pos_id);
    assert_eq!(entries_pro[0]["drill"], "NEXT_MOVE");

    let (status, retry_ok) = req(
        &app,
        Method::POST,
        "/api/runs",
        &player.secret,
        Some(json!({
            "commandKey": "cmd-linked-retry-pro",
            "positionId": pro_1_pos_id,
            "exerciseVersionId": null,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": run_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{retry_ok}");

    let (status, slot_ok) = req(
        &app,
        Method::POST,
        &format!("/api/plans/{plan_id}/slots/{slot_ord}/runs"),
        &player.secret,
        Some(json!({ "commandKey": "cmd-plan-slot-pro", "mode": "STANDARD" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{slot_ok}");

    drop_isolated(pool, "item_access_downgrade").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn free_practice_queue_and_next_skip_pro_and_transfer_reviews_hide_unseen_pro() {
    let (app, pool, repo) = isolated("item_access_practice").await;
    let free_item = build_mate_item(
        "c2gm-free-1",
        "c2gm-free-1-pos",
        FREE_FEN,
        "c2gm-own-curated",
        ItemAccess::Free,
    );
    let pro_item = build_mate_item(
        "book-pro-p1",
        "book-pro-p1-pos",
        PRO_FEN_1,
        "book-tactics",
        ItemAccess::Pro,
    );
    let (free_item_id, free_pos_id, _) = admit_mate_item(&pool, &free_item).await;
    let (pro_item_id, pro_pos_id, _) = admit_mate_item(&pool, &pro_item).await;

    let free_player = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &free_player.principal_id, "acct-prac-free").await;

    // FREE queue reports only the FREE item.
    let (status, q_free) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &free_player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(q_free["available"], 1);

    // FREE next picks the FREE item (never 402).
    let (status, pick_free) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &free_player.secret,
        Some(json!({ "commandKey": "prac-free-1", "mode": "STANDARD" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{pick_free}");
    assert_eq!(pick_free["position"]["positionId"], free_pos_id);

    // Only PRO item remains: FREE queue is 0 and next returns NO_CURATED_CONTENT.
    let (status, q_empty) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &free_player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(q_empty["available"], 0);

    let (status, empty_err) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &free_player.secret,
        Some(json!({ "commandKey": "prac-free-2", "mode": "STANDARD" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{empty_err}");
    assert_eq!(empty_err["error"]["code"], "NO_CURATED_CONTENT");

    // TRANSFER due review in the same theme must not leak unseen PRO item id to FREE player.
    let sv_id: String =
        sqlx::query_scalar("SELECT settings_version_id::text FROM c2gm.settings_versions LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES ($1, $2, 'back-rank-mate', 'TRANSFER', clock_timestamp() - interval '1 hour', 0, $3, clock_timestamp() - interval '2 days')",
    )
    .bind(&free_player.principal_id)
    .bind(&free_item_id)
    .bind(&sv_id)
    .execute(&pool)
    .await
    .unwrap();

    // Also add a RETENTION row for pro_item to verify FREE sees PRO_REQUIRED without itemId.
    sqlx::query(
        "INSERT INTO c2gm.review_schedule(
           principal_id, item_id, theme, kind, due_at, interval_index, settings_version_id, last_outcome_at
         ) VALUES ($1, $2, 'back-rank-mate', 'RETENTION', clock_timestamp() - interval '1 hour', 0, $3, clock_timestamp() - interval '2 days')",
    )
    .bind(&free_player.principal_id)
    .bind(&pro_item_id)
    .bind(&sv_id)
    .execute(&pool)
    .await
    .unwrap();

    let (status, home_free) = req(&app, Method::GET, "/api/home", &free_player.secret, None).await;
    assert_eq!(status, StatusCode::OK, "{home_free}");
    assert_eq!(home_free["dueReviews"]["total"], 0, "{home_free}");
    assert_eq!(home_free["dueReviews"]["items"], json!([]));
    let (status, prog_free) = req(
        &app,
        Method::GET,
        "/api/progression",
        &free_player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{prog_free}");
    let tr_free = &prog_free["dueReviews"]["transfer"][0];
    assert_eq!(tr_free["available"], false);
    assert!(tr_free["itemId"].is_null());
    assert_eq!(tr_free["unavailableReason"], "NO_UNSEEN_TRANSFER_ITEM");
    let ret_free = &prog_free["dueReviews"]["retention"][0];
    assert_eq!(ret_free["available"], false);
    assert!(ret_free["itemId"].is_null());
    assert_eq!(ret_free["unavailableReason"], "PRO_REQUIRED");

    // Upgrade same player: the refused NO_CURATED_CONTENT commandKey now serves the PRO item,
    // and dueReviews exposes both the unseen TRANSFER item and RETENTION item.
    grant_pro(&pool, "acct-prac-free", "grant-prac-up").await;
    let (status, prog_up) = req(
        &app,
        Method::GET,
        "/api/progression",
        &free_player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{prog_up}");
    assert_eq!(prog_up["dueReviews"]["transfer"][0]["available"], true);
    assert_eq!(prog_up["dueReviews"]["transfer"][0]["itemId"], pro_item_id);
    assert_eq!(prog_up["dueReviews"]["retention"][0]["available"], true);
    assert_eq!(prog_up["dueReviews"]["retention"][0]["itemId"], pro_item_id);

    let (status, pick_up) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &free_player.secret,
        Some(json!({ "commandKey": "prac-free-2", "mode": "STANDARD" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{pick_up}");
    assert_eq!(pick_up["position"]["positionId"], pro_pos_id);

    // Fresh PRO player sees both FREE and PRO items in queue and receives both.
    let pro_player = repo.create_guest(30).await.unwrap();
    attach_account(&pool, &pro_player.principal_id, "acct-prac-pro").await;
    grant_pro(&pool, "acct-prac-pro", "grant-prac-pro").await;

    let (status, q_pro) = req(
        &app,
        Method::GET,
        "/api/practice/queue",
        &pro_player.secret,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(q_pro["available"], 2);

    let (_, p1) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &pro_player.secret,
        Some(json!({ "commandKey": "prac-pro-1", "mode": "STANDARD" })),
    )
    .await;
    let (_, p2) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &pro_player.secret,
        Some(json!({ "commandKey": "prac-pro-2", "mode": "STANDARD" })),
    )
    .await;
    let mut picked_positions = vec![
        p1["position"]["positionId"].as_str().unwrap().to_owned(),
        p2["position"]["positionId"].as_str().unwrap().to_owned(),
    ];
    picked_positions.sort();
    let mut expected = vec![free_pos_id, pro_pos_id];
    expected.sort();
    assert_eq!(picked_positions, expected);

    drop_isolated(pool, "item_access_practice").await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn import_validation_lesson_rejection_and_db_checks() {
    let (_, pool, _) = isolated("item_access_import_rules").await;
    sqlx::query("INSERT INTO c2gm.principals(principal_id, kind) VALUES('owner-1', 'ACCOUNT')")
        .execute(&pool)
        .await
        .unwrap();

    // Existing item JSON without "access" parses as FREE and re-import is unchanged.
    let base_raw = load_base_item_json().to_string();
    let free_file = ItemDefinitionFile::parse_json_str(&base_raw).unwrap();
    assert_eq!(free_file.access, ItemAccess::Free);
    let (_, _, free_ev_id) = admit_mate_item(&pool, &free_file).await;

    let mut free_as_pro = free_file.clone();
    free_as_pro.access = ItemAccess::Pro;
    assert!(matches!(
        import_item_file(&pool, &free_as_pro).await,
        Err(StorageError::Invalid("ITEM_ACCESS_IMMUTABLE"))
    ));

    // sourceId prefixes book- / gm- must be PRO and TRAINING.
    let mut book_free = load_base_item_json();
    book_free["source"]["sourceId"] = json!("book-some-title");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&book_free.to_string()).unwrap_err(),
        "SOURCE_REQUIRES_PRO_TRAINING"
    );

    let mut gm_free = load_base_item_json();
    gm_free["source"]["sourceId"] = json!("GM-some-game");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&gm_free.to_string()).unwrap_err(),
        "SOURCE_REQUIRES_PRO_TRAINING"
    );

    let mut book_bench_free = load_base_item_json();
    book_bench_free["source"]["sourceId"] = json!("book-bench");
    book_bench_free["pool"] = json!("BENCHMARK");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&book_bench_free.to_string()).unwrap_err(),
        "SOURCE_REQUIRES_PRO_TRAINING"
    );

    // PRO with BENCHMARK is rejected.
    let mut pro_bench = load_base_item_json();
    pro_bench["pool"] = json!("BENCHMARK");
    pro_bench["access"] = json!("PRO");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&pro_bench.to_string()).unwrap_err(),
        "PRO_BENCHMARK_FORBIDDEN"
    );

    // PRO with owner rejected by insert_item.
    let mut conn = pool.acquire().await.unwrap();
    let private_pro = ExerciseItem {
        item_id: "priv-pro".into(),
        pool: ExercisePool::Training,
        owner_principal_id: Some("owner-1".into()),
        source: ExerciseSource {
            source_id: "synthetic".into(),
            rights_tag: ExerciseRights::Synthetic,
            locator: "test".into(),
        },
        access: ItemAccess::Pro,
    };
    assert!(matches!(
        insert_item(&mut conn, &private_pro).await,
        Err(StorageError::Invalid("PRO_PRIVATE_ITEM_FORBIDDEN"))
    ));

    // Valid PRO item persists access_tier = PRO and rejects re-import as FREE.
    let pro_file = build_mate_item(
        "book-pro-r1",
        "book-pro-r1-pos",
        PRO_FEN_1,
        "book-manual",
        ItemAccess::Pro,
    );
    let (pro_item_id, _, pro_ev_id) = admit_mate_item(&pool, &pro_file).await;
    let stored = exercise_version(&pool, "owner-1", &pro_ev_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.item.unwrap().access, ItemAccess::Pro);

    let mut pro_as_free = pro_file.clone();
    pro_as_free.source.source_id = "c2gm-own-curated".into();
    pro_as_free.access = ItemAccess::Free;
    assert!(matches!(
        import_item_file(&pool, &pro_as_free).await,
        Err(StorageError::Invalid("ITEM_ACCESS_IMMUTABLE"))
    ));

    // Database CHECK constraints backstop invalid PRO rows and invalid tier values.
    let err_bench = sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag, access_tier)
         VALUES('raw-pro-bench', 'BENCHMARK', NULL, '{\"sourceId\":\"s\"}'::jsonb, 'SYNTHETIC', 'PRO')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        err_bench.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    assert_eq!(
        err_bench.as_database_error().unwrap().constraint(),
        Some("items_pro_shared_training_check")
    );

    let err_owned = sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag, access_tier)
         VALUES('raw-pro-owned', 'TRAINING', 'owner-1', '{\"sourceId\":\"s\"}'::jsonb, 'SYNTHETIC', 'PRO')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        err_owned.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    assert_eq!(
        err_owned.as_database_error().unwrap().constraint(),
        Some("items_pro_shared_training_check")
    );

    let err_bad_tier = sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag, access_tier)
         VALUES('raw-bad-tier', 'TRAINING', NULL, '{\"sourceId\":\"s\"}'::jsonb, 'SYNTHETIC', 'GOLD')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        err_bad_tier.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    assert_eq!(
        err_bad_tier.as_database_error().unwrap().constraint(),
        Some("items_access_tier_check")
    );

    let err_free_book = sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
         VALUES('raw-free-book', 'TRAINING', NULL, '{\"sourceId\":\"Book-x\"}'::jsonb, 'USABLE')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        err_free_book.as_database_error().unwrap().constraint(),
        Some("items_licensed_source_is_pro_check")
    );

    // Trigger keeps access_tier immutable.
    let err_update = sqlx::query("UPDATE c2gm.items SET access_tier = 'FREE' WHERE item_id = $1")
        .bind(&pro_item_id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        err_update
            .as_database_error()
            .unwrap()
            .message()
            .contains("Immutable evidence"),
        "{err_update}"
    );

    // Lesson import rejects PRO item through both itemId and exerciseVersionId paths, allows FREE.
    let tmp_dir = std::env::temp_dir().join(format!("c2gm-item-access-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();

    let lesson_doc = |practice_item: Value| {
        json!({
            "lessonId": "les-access-1",
            "theme": "back-rank-mate",
            "skill": "TACTICS",
            "title": "Back Rank Mate",
            "rightsTag": "SYNTHETIC",
            "sections": [{ "heading": "Idea", "body": "Strike the eighth rank." }],
            "boards": [{
                "ordinal": 0,
                "rootFen": "4k3/4r3/8/8/8/8/4R3/4K3 w - - 0 1",
                "lines": [],
                "caption": "Example board."
            }],
            "practiceItems": [practice_item]
        })
        .to_string()
    };

    let by_item = tmp_dir.join("by-item.json");
    fs::write(
        &by_item,
        lesson_doc(json!({ "ordinal": 1, "itemId": pro_item_id })),
    )
    .unwrap();
    assert!(matches!(
        import_lesson_path(&pool, &by_item).await,
        Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))
    ));

    let by_ev = tmp_dir.join("by-ev.json");
    fs::write(
        &by_ev,
        lesson_doc(json!({ "ordinal": 1, "exerciseVersionId": pro_ev_id })),
    )
    .unwrap();
    assert!(matches!(
        import_lesson_path(&pool, &by_ev).await,
        Err(StorageError::Invalid("INVALID_LESSON_PRACTICE_ITEM"))
    ));

    let free_lesson = tmp_dir.join("free.json");
    fs::write(
        &free_lesson,
        lesson_doc(json!({ "ordinal": 1, "exerciseVersionId": free_ev_id })),
    )
    .unwrap();
    let reports = import_lesson_path(&pool, &free_lesson).await.unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].created);

    // The database refuses a PRO exercise in a lesson even when the importer is bypassed.
    let err_lesson = sqlx::query(
        "INSERT INTO c2gm.lesson_positions
         SELECT (jsonb_populate_record(lp, jsonb_build_object(
           'ordinal', 99, 'position_key', p.position_key, 'exercise_version_id', $1::text
         ))).*
         FROM c2gm.lesson_positions lp
         CROSS JOIN c2gm.exercise_versions ev
         JOIN c2gm.positions p ON p.position_id = ev.position_id
         WHERE lp.exercise_version_id = $2 AND ev.exercise_version_id = $1",
    )
    .bind(&pro_ev_id)
    .bind(&free_ev_id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        err_lesson.as_database_error().unwrap().constraint(),
        Some("lesson_item_free_access")
    );

    drop(conn);
    let _ = fs::remove_dir_all(&tmp_dir);
    drop_isolated(pool, "item_access_import_rules").await;
}
