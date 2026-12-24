use std::{collections::BTreeSet, str::FromStr};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    review::abandon::close_abandoned,
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, migrate},
};
use chess2gm_contracts::{ReplayRequest, Terminal};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const VERIFY_SHA: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const LINE_B_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/3RR1K1 w - - 0 1";
const STD_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
const LINE_A_EXPLANATION: &str = "Play e4, develop with Nf3, then Bb5.";
const LINE_B_EXPLANATION: &str = "Attack the seventh rank with Rd7 and follow with Re7.";

const LINE_A_STEPS: &[(&[&str], &[&str], Option<&str>)] = &[
    (&["e2e4"], &["d2d4"], Some("e7e5")),
    (&["g1f3"], &["b1c3"], Some("b8c6")),
    (&["f1b5"], &["f1c4"], None),
];

const LINE_B_STEPS: &[(&[&str], &[&str], Option<&str>)] =
    &[(&["d1d7"], &[], Some("g8f8")), (&["d7e7"], &[], None)];

async fn isolated(name: &str) -> (Router, PgPool, Repository, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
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

    let pool = PgPool::connect_with(PgConnectOptions::from_str(&url).unwrap().database(&db_name))
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{\"v\":1}')",
    )
    .bind(VERIFY_SHA)
    .execute(&pool)
    .await
    .unwrap();
    let repo = Repository::new(pool.clone(), 4, 8, 64).unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        guest: GuestConfig::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });
    (app, pool, repo, db_name)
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
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

fn empty_prompt() -> Value {
    json!({
        "question": null,
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    })
}

fn steps_json(steps: &[(&[&str], &[&str], Option<&str>)]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|(accepted, tempting, reply)| {
                json!({
                    "accepted": accepted,
                    "tempting": tempting,
                    "reply": reply,
                })
            })
            .collect(),
    )
}

fn expected_solution_json(steps: &[(&[&str], &[&str], Option<&str>)]) -> Value {
    Value::Array(
        steps
            .iter()
            .map(|(accepted, _, reply)| {
                json!({
                    "accepted": accepted,
                    "reply": reply,
                })
            })
            .collect(),
    )
}

fn replay_ok(root_fen: &str, moves: &[&str]) -> chess2gm_contracts::ReplayResult {
    let result = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: moves.iter().map(|mv| (*mv).to_owned()).collect(),
    })
    .unwrap();
    assert_eq!(result.first_illegal_ply, None, "{root_fen}: {moves:?}");
    result
}

fn assert_lines_legal() {
    let a_main = replay_ok(START_FEN, &["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"]);
    assert_ne!(a_main.terminal, Terminal::Checkmate);
    for moves in [
        &["d2d4"][..],
        &["a2a3"][..],
        &["e2e4", "e7e5", "b1c3"][..],
        &["e2e4", "e7e5", "a2a3"][..],
        &["e2e4", "e7e5", "g1f3", "b8c6", "f1c4"][..],
    ] {
        assert_ne!(replay_ok(START_FEN, moves).terminal, Terminal::Checkmate);
    }
    assert!(
        replay(&ReplayRequest {
            root_fen: START_FEN.to_owned(),
            moves: vec!["e2e5".to_owned()],
        })
        .unwrap()
        .first_illegal_ply
        .is_some()
    );
    assert_eq!(
        replay(&ReplayRequest {
            root_fen: START_FEN.to_owned(),
            moves: vec!["e2e4".to_owned(), "e7e5".to_owned(), "g1g3".to_owned()],
        })
        .unwrap()
        .first_illegal_ply,
        Some(3)
    );

    assert_ne!(
        replay_ok(LINE_B_FEN, &["d1d7", "g8f8", "d7e7"]).terminal,
        Terminal::Checkmate
    );
    assert_eq!(
        replay_ok(LINE_B_FEN, &["d1d8"]).terminal,
        Terminal::Checkmate
    );

    assert_eq!(replay_ok(STD_FEN, &["d1d8"]).terminal, Terminal::Checkmate);
    assert_ne!(replay_ok(STD_FEN, &["d1d7"]).terminal, Terminal::Checkmate);
    assert_ne!(replay_ok(STD_FEN, &["d1d2"]).terminal, Terminal::Checkmate);
    assert!(
        replay(&ReplayRequest {
            root_fen: STD_FEN.to_owned(),
            moves: vec!["e2e5".to_owned()],
        })
        .unwrap()
        .first_illegal_ply
        .is_some()
    );
}

struct ExerciseSeed<'a> {
    ex_id: &'a str,
    item_id: &'a str,
    pos_id: &'a str,
    root_fen: &'a str,
    skill: &'a str,
    theme: &'a str,
    truth_type: &'a str,
    answer_kind: &'a str,
    truth: Value,
}

async fn seed_validated_exercise(pool: &PgPool, ex: &ExerciseSeed<'_>) {
    let key = position_key(ex.root_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, position_key)
         VALUES($1, $2, $3, '{}', 'SYNTHETIC', $4) ON CONFLICT DO NOTHING",
    )
    .bind(ex.pos_id)
    .bind(ex.root_fen)
    .bind(json!({"startFen": ex.root_fen, "moves": [], "completeness": "COMPLETE"}))
    .bind(key)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
         VALUES($1, 'TRAINING', NULL, '{}', 'SYNTHETIC') ON CONFLICT DO NOTHING",
    )
    .bind(ex.item_id)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
             exercise_version_id, position_id, rubric, status, verification_sha256,
             item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
             interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES(
             $1, $2, $3, 'VALIDATED', $4,
             $5, 1, $6, $7, 'DECISION', $8, 'IMMEDIATE',
             'SINGLE', $9, 3, 'EXACT_POSITION', false, 'NEXT_MOVE', $10
         ) ON CONFLICT DO NOTHING",
    )
    .bind(ex.ex_id)
    .bind(ex.pos_id)
    .bind(&ex.truth)
    .bind(VERIFY_SHA)
    .bind(ex.item_id)
    .bind(ex.skill)
    .bind(ex.theme)
    .bind(ex.truth_type)
    .bind(ex.answer_kind)
    .bind(empty_prompt())
    .execute(pool)
    .await
    .unwrap();
}

async fn seed_line_a(pool: &PgPool) {
    seed_validated_exercise(
        pool,
        &ExerciseSeed {
            ex_id: "ex-line-a",
            item_id: "item-line-a",
            pos_id: "pos-line-a",
            root_fen: START_FEN,
            skill: "OPENING",
            theme: "ruy-lopez",
            truth_type: "PREPARED_LINE",
            answer_kind: "MOVE_SEQUENCE",
            truth: json!({
                "kind": "PREPARED_LINE",
                "steps": steps_json(LINE_A_STEPS),
                "verification": {
                    "verificationId": "kv-line-a",
                    "manifestSha256": VERIFY_SHA,
                    "depth": 18,
                    "marginCp": null,
                    "readings": []
                },
                "explanation": LINE_A_EXPLANATION
            }),
        },
    )
    .await;
}

async fn seed_line_b(pool: &PgPool) {
    seed_validated_exercise(
        pool,
        &ExerciseSeed {
            ex_id: "ex-line-b",
            item_id: "item-line-b",
            pos_id: "pos-line-b",
            root_fen: LINE_B_FEN,
            skill: "TACTICS",
            theme: "seventh-rank",
            truth_type: "PREPARED_LINE",
            answer_kind: "MOVE_SEQUENCE",
            truth: json!({
                "kind": "PREPARED_LINE",
                "steps": steps_json(LINE_B_STEPS),
                "verification": {
                    "verificationId": "kv-line-b",
                    "manifestSha256": VERIFY_SHA,
                    "depth": 18,
                    "marginCp": null,
                    "readings": []
                },
                "explanation": LINE_B_EXPLANATION
            }),
        },
    )
    .await;
}

async fn seed_one_ply(pool: &PgPool) {
    seed_validated_exercise(
        pool,
        &ExerciseSeed {
            ex_id: "ex-one-ply",
            item_id: "item-one-ply",
            pos_id: "pos-one-ply",
            root_fen: STD_FEN,
            skill: "TACTICS",
            theme: "back-rank-mate",
            truth_type: "PREPARED_SOLUTION",
            answer_kind: "ONE_PLY",
            truth: json!({
                "kind": "PREPARED_SOLUTION",
                "move": "d1d8",
                "keyReply": null,
                "verification": {
                    "verificationId": "kv-one-ply",
                    "manifestSha256": VERIFY_SHA,
                    "depth": 18,
                    "marginCp": 100,
                    "readings": []
                },
                "explanation": "Back-rank mate."
            }),
        },
    )
    .await;
}

async fn seed_accept_one_ply(pool: &PgPool) {
    seed_validated_exercise(
        pool,
        &ExerciseSeed {
            ex_id: "ex-accept-one-ply",
            item_id: "item-accept-one-ply",
            pos_id: "pos-one-ply",
            root_fen: STD_FEN,
            skill: "TACTICS",
            theme: "back-rank-mate",
            truth_type: "ACCEPT_SET",
            answer_kind: "ONE_PLY",
            truth: json!({
                "kind": "ACCEPT_SET",
                "members": [
                    { "move": "d1d8", "level": "FULL", "reasonId": null },
                    { "move": "d1d7", "level": "PARTIAL", "reasonId": null }
                ],
                "verification": {
                    "verificationId": "kv-accept-one-ply",
                    "manifestSha256": VERIFY_SHA,
                    "depth": 18,
                    "marginCp": 100,
                    "readings": []
                },
                "explanation": "Mate on d8 or pressure on d7."
            }),
        },
    )
    .await;
}

async fn start_run(
    app: &Router,
    secret: &str,
    command_key: &str,
    pos_id: &str,
    ex_id: &str,
    mode: &str,
) -> Value {
    let (status, body) = req(
        app,
        Method::POST,
        "/api/runs",
        secret,
        Some(json!({
            "commandKey": command_key,
            "positionId": pos_id,
            "exerciseVersionId": ex_id,
            "mode": mode,
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

async fn play_move(
    app: &Router,
    secret: &str,
    run_id: &str,
    command_key: &str,
    sequence: u8,
    uci: &str,
    elapsed_ms: u64,
) -> (StatusCode, Value) {
    req(
        app,
        Method::POST,
        &format!("/api/runs/{run_id}/moves"),
        secret,
        Some(json!({
            "commandKey": command_key,
            "sequence": sequence,
            "uci": uci,
            "elapsedMs": elapsed_ms
        })),
    )
    .await
}

async fn get_moves(app: &Router, secret: &str, run_id: &str) -> (StatusCode, Value) {
    req(
        app,
        Method::GET,
        &format!("/api/runs/{run_id}/moves"),
        secret,
        None,
    )
    .await
}

fn one_ply_snapshot(run_id: &str, pos_id: &str, root_fen: &str, mv: &str) -> String {
    let next_fen = replay_ok(root_fen, &[mv]).last_legal_fen;
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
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
        "history": { "startFen": root_fen, "moves": [], "completeness": "COMPLETE" },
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

fn move_sequence_snapshot(run_id: &str, pos_id: &str, root_fen: &str) -> String {
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tr-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": root_fen,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": root_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 0, "input": "ROOT"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "COMPLETE" },
        "elapsedMs": 1000,
        "candidateIds": [],
        "committedNodeId": null,
        "question": null,
        "response": { "kind": "MOVE_SEQUENCE", "marks": [] },
        "reasonChoiceId": null,
        "freeTextReason": null
    })
    .to_string()
}

fn key_set(value: &Value) -> BTreeSet<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

fn key_tree(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), key_tree(v))).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(key_tree).collect()),
        _ => json!("leaf"),
    }
}

fn assert_progress_has_no_solution_leak(body: &Value, future_moves: &[&str]) {
    let expected_top: BTreeSet<String> = ["stage", "runId", "nextSequence", "currentFen", "moves"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(key_set(body), expected_top, "{body}");

    let expected_move_keys: BTreeSet<String> = ["sequence", "uci", "verdict", "reply"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    for entry in body["moves"].as_array().unwrap() {
        assert_eq!(key_set(entry), expected_move_keys, "{entry}");
    }

    let raw = body.to_string();
    for forbidden in [
        "solution",
        "stepCount",
        "totalSteps",
        "remainingSteps",
        "acceptedMoves",
    ] {
        assert!(!raw.contains(forbidden), "unexpected {forbidden} in {raw}");
    }
    for mv in future_moves {
        assert!(!raw.contains(mv), "future move {mv} leaked in {raw}");
    }
}

async fn count_rows(pool: &PgPool, query: &str, run_id: &str) -> i64 {
    sqlx::query_scalar(AssertSqlSafe(query))
        .bind(run_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn assert_run_counts(
    pool: &PgPool,
    run_id: &str,
    submissions: i64,
    outcomes: i64,
    resolutions: i64,
    line_moves: i64,
) {
    assert_eq!(
        count_rows(
            pool,
            "SELECT count(*) FROM c2gm.submissions WHERE run_id = $1",
            run_id,
        )
        .await,
        submissions,
        "submissions"
    );
    assert_eq!(
        count_rows(
            pool,
            "SELECT count(*) FROM c2gm.outcome_records WHERE run_id = $1",
            run_id,
        )
        .await,
        outcomes,
        "outcome_records"
    );
    assert_eq!(
        count_rows(
            pool,
            "SELECT count(*) FROM c2gm.resolutions WHERE run_id = $1",
            run_id,
        )
        .await,
        resolutions,
        "resolutions"
    );
    assert_eq!(
        count_rows(
            pool,
            "SELECT count(*) FROM c2gm.line_moves WHERE run_id = $1",
            run_id,
        )
        .await,
        line_moves,
        "line_moves"
    );
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_solved_full_checks_review_and_no_leak() {
    assert_lines_legal();
    let (app, pool, repo, db_name) = isolated("lp_solved").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-solved-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-s-1", 1, "e2e4", 1500).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "CONTINUE");
    assert_eq!(b1["nextSequence"], 2);
    assert_eq!(
        b1["currentFen"],
        replay_ok(START_FEN, &["e2e4", "e7e5"]).last_legal_fen
    );
    assert_eq!(
        b1["moves"],
        json!([{"sequence": 1, "uci": "e2e4", "verdict": "RIGHT", "reply": "e7e5"}])
    );
    assert_progress_has_no_solution_leak(&b1, &["g1f3", "b1c3", "b8c6", "f1b5", "f1c4"]);

    let (st_get1, get1) = get_moves(&app, &guest.secret, run_id).await;
    assert_eq!(st_get1, StatusCode::OK, "{get1}");
    assert_eq!(get1, b1);

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-s-2", 2, "g1f3", 1200).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "CONTINUE");
    assert_eq!(b2["nextSequence"], 3);
    assert_eq!(
        b2["currentFen"],
        replay_ok(START_FEN, &["e2e4", "e7e5", "g1f3", "b8c6"]).last_legal_fen
    );
    assert_eq!(b2["moves"][1]["reply"], "b8c6");
    assert_progress_has_no_solution_leak(&b2, &["f1b5", "f1c4"]);

    let (st3, b3) = play_move(&app, &guest.secret, run_id, "lp-s-3", 3, "f1b5", 1000).await;
    assert_eq!(st3, StatusCode::OK, "{b3}");
    assert_eq!(b3["stage"], "DONE");
    let done_review = &b3["review"];
    assert_eq!(done_review["runId"], run_id);
    assert_eq!(done_review["mode"], "STANDARD");
    assert_eq!(done_review["decision"], "FULL");
    assert!(done_review["justification"].is_null());
    assert_eq!(done_review["acceptedMoves"], json!(["e2e4"]));
    assert!(done_review["correctAnswer"].is_null());
    assert_eq!(done_review["keyReply"], "e7e5");
    assert_eq!(done_review["explanation"], LINE_A_EXPLANATION);
    assert_eq!(done_review["resolutionOutcome"], "INITIAL_SUCCESS");
    assert_eq!(
        done_review["line"]["solution"],
        expected_solution_json(LINE_A_STEPS)
    );
    assert_eq!(
        done_review["line"]["played"],
        json!([
            {"sequence": 1, "step": 1, "uci": "e2e4", "verdict": "RIGHT", "reply": "e7e5"},
            {"sequence": 2, "step": 2, "uci": "g1f3", "verdict": "RIGHT", "reply": "b8c6"},
            {"sequence": 3, "step": 3, "uci": "f1b5", "verdict": "RIGHT", "reply": null}
        ])
    );

    assert_run_counts(&pool, run_id, 1, 1, 1, 3).await;

    let usable: Option<bool> = sqlx::query_scalar(
        "SELECT response_time_usable FROM c2gm.outcome_records WHERE run_id = $1",
    )
    .bind(run_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(usable, Some(false));

    let (st_after, b_after) =
        play_move(&app, &guest.secret, run_id, "lp-s-4", 4, "a2a3", 500).await;
    assert_eq!(st_after, StatusCode::CONFLICT, "{b_after}");
    assert_eq!(b_after["error"]["code"], "RUN_ALREADY_RESOLVED");
    assert_run_counts(&pool, run_id, 1, 1, 1, 3).await;

    let (st_rev, mut rev) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}/review"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK, "{rev}");
    assert_eq!(rev["stage"], "IMMEDIATE_REVIEW");
    rev.as_object_mut().unwrap().remove("stage");
    assert_eq!(key_set(&rev), key_set(done_review));
    assert_eq!(rev["runId"], done_review["runId"]);
    assert_eq!(rev["mode"], done_review["mode"]);
    assert_eq!(rev["decision"], done_review["decision"]);
    assert_eq!(rev["justification"], done_review["justification"]);
    assert_eq!(rev["acceptedMoves"], done_review["acceptedMoves"]);
    assert_eq!(rev["correctAnswer"], done_review["correctAnswer"]);
    assert_eq!(rev["keyReply"], done_review["keyReply"]);
    assert_eq!(rev["explanation"], done_review["explanation"]);
    assert_eq!(rev["resolutionOutcome"], done_review["resolutionOutcome"]);
    assert_eq!(rev["line"], done_review["line"]);
    assert_eq!(rev, *done_review);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_tempting_then_right_ends_partial() {
    let (app, pool, repo, db_name) = isolated("lp_tempt_ok").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-to-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-to-1", 1, "d2d4", 800).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "TRY_AGAIN");
    assert_eq!(b1["nextSequence"], 2);
    assert_eq!(b1["currentFen"], START_FEN);
    assert_eq!(
        b1["moves"],
        json!([{"sequence": 1, "uci": "d2d4", "verdict": "TEMPTING", "reply": null}])
    );
    assert_progress_has_no_solution_leak(&b1, &["e2e4", "g1f3", "b1c3", "f1b5", "f1c4"]);

    let (st_get, get_b) = get_moves(&app, &guest.secret, run_id).await;
    assert_eq!(st_get, StatusCode::OK, "{get_b}");
    assert_eq!(get_b, b1);

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-to-2", 2, "e2e4", 900).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "CONTINUE");
    assert_eq!(b2["moves"][1]["reply"], "e7e5");

    let (st3, b3) = play_move(&app, &guest.secret, run_id, "lp-to-3", 3, "g1f3", 900).await;
    assert_eq!(st3, StatusCode::OK, "{b3}");
    assert_eq!(b3["stage"], "CONTINUE");
    assert_eq!(b3["moves"][2]["reply"], "b8c6");

    let (st4, b4) = play_move(&app, &guest.secret, run_id, "lp-to-4", 4, "f1b5", 900).await;
    assert_eq!(st4, StatusCode::OK, "{b4}");
    assert_eq!(b4["stage"], "DONE");
    assert_eq!(b4["review"]["decision"], "PARTIAL");
    assert_eq!(
        b4["review"]["resolutionOutcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_run_counts(&pool, run_id, 1, 1, 1, 4).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_tempting_then_wrong_ends_not_yet() {
    let (app, pool, repo, db_name) = isolated("lp_tempt_bad").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-tb-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-tb-1", 1, "d2d4", 700).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "TRY_AGAIN");

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-tb-2", 2, "a2a3", 700).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "DONE");
    assert_eq!(b2["review"]["decision"], "NOT_YET");
    assert_eq!(
        b2["review"]["resolutionOutcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_run_counts(&pool, run_id, 1, 1, 1, 2).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_two_different_tempting_moves_ends_partial() {
    let (app, pool, repo, db_name) = isolated("lp_two_tempt").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-tt-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-tt-1", 1, "d2d4", 600).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "TRY_AGAIN");

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-tt-2", 2, "e2e4", 600).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "CONTINUE");

    let (st3, b3) = play_move(&app, &guest.secret, run_id, "lp-tt-3", 3, "b1c3", 600).await;
    assert_eq!(st3, StatusCode::OK, "{b3}");
    assert_eq!(b3["stage"], "DONE");
    assert_eq!(b3["review"]["decision"], "PARTIAL");
    assert_eq!(
        b3["review"]["resolutionOutcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_run_counts(&pool, run_id, 1, 1, 1, 3).await;

    let (st4, b4) = play_move(&app, &guest.secret, run_id, "lp-tt-4", 4, "f1b5", 600).await;
    assert_eq!(st4, StatusCode::CONFLICT, "{b4}");
    assert_eq!(b4["error"]["code"], "RUN_ALREADY_RESOLVED");

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_same_tempting_twice_returns_move_already_tried() {
    let (app, pool, repo, db_name) = isolated("lp_repeat").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-rep-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-rep-1", 1, "d2d4", 600).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "TRY_AGAIN");

    let (st_dup, b_dup) = play_move(&app, &guest.secret, run_id, "lp-rep-2", 2, "d2d4", 700).await;
    assert_eq!(st_dup, StatusCode::CONFLICT, "{b_dup}");
    assert_eq!(b_dup["error"]["code"], "MOVE_ALREADY_TRIED");
    assert_run_counts(&pool, run_id, 0, 0, 0, 1).await;

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-rep-3", 2, "e2e4", 800).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "CONTINUE");
    let (st3, b3) = play_move(&app, &guest.secret, run_id, "lp-rep-4", 3, "g1f3", 800).await;
    assert_eq!(st3, StatusCode::OK, "{b3}");
    assert_eq!(b3["stage"], "CONTINUE");
    let (st4, b4) = play_move(&app, &guest.secret, run_id, "lp-rep-5", 4, "f1b5", 800).await;
    assert_eq!(st4, StatusCode::OK, "{b4}");
    assert_eq!(b4["stage"], "DONE");
    assert_eq!(b4["review"]["decision"], "PARTIAL");
    assert_run_counts(&pool, run_id, 1, 1, 1, 4).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_a_idempotency_concurrency_and_stale_sequence() {
    let (app, pool, repo, db_name) = isolated("lp_idem").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run1 = start_run(
        &app,
        &guest.secret,
        "lp-idem-start-1",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run1_id = run1["runId"].as_str().unwrap();

    let (st_stale, b_stale) = play_move(
        &app,
        &guest.secret,
        run1_id,
        "lp-idem-stale",
        2,
        "e2e4",
        500,
    )
    .await;
    assert_eq!(st_stale, StatusCode::CONFLICT, "{b_stale}");
    assert_eq!(b_stale["error"]["code"], "STALE_MOVE");
    assert_run_counts(&pool, run1_id, 0, 0, 0, 0).await;

    let (st1, b1) = play_move(&app, &guest.secret, run1_id, "lp-idem-k1", 1, "e2e4", 500).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    let (st1_rep, b1_rep) =
        play_move(&app, &guest.secret, run1_id, "lp-idem-k1", 1, "e2e4", 9999).await;
    assert_eq!(st1_rep, StatusCode::OK, "{b1_rep}");
    assert_eq!(b1_rep, b1);
    assert_run_counts(&pool, run1_id, 0, 0, 0, 1).await;

    let (st1_conf, b1_conf) =
        play_move(&app, &guest.secret, run1_id, "lp-idem-k1", 1, "d2d4", 500).await;
    assert_eq!(st1_conf, StatusCode::CONFLICT, "{b1_conf}");
    assert_eq!(b1_conf["error"]["code"], "IDEMPOTENCY_CONFLICT");
    assert_run_counts(&pool, run1_id, 0, 0, 0, 1).await;

    let run2 = start_run(
        &app,
        &guest.secret,
        "lp-idem-start-2",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run2_id = run2["runId"].as_str().unwrap();
    let ((sa, ba), (sb, bb)) = tokio::join!(
        play_move(&app, &guest.secret, run2_id, "lp-race-1", 1, "e2e4", 500),
        play_move(&app, &guest.secret, run2_id, "lp-race-2", 1, "e2e4", 600),
    );
    let results = [(sa, ba), (sb, bb)];
    let ok_count = results.iter().filter(|(s, _)| *s == StatusCode::OK).count();
    let stale_count = results
        .iter()
        .filter(|(s, b)| *s == StatusCode::CONFLICT && b["error"]["code"] == "STALE_MOVE")
        .count();
    assert_eq!(ok_count, 1, "{results:?}");
    assert_eq!(stale_count, 1, "{results:?}");
    assert_run_counts(&pool, run2_id, 0, 0, 0, 1).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn illegal_move_standard_matches_one_ply_and_strict_otb_ends_not_yet() {
    assert_lines_legal();
    let (app, pool, repo, db_name) = isolated("lp_illegal").await;
    seed_line_a(&pool).await;
    seed_one_ply(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();

    let line_std = start_run(
        &app,
        &guest.secret,
        "lp-ill-line-std",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let line_std_id = line_std["runId"].as_str().unwrap();
    let one_std = start_run(
        &app,
        &guest.secret,
        "lp-ill-one-std",
        "pos-one-ply",
        "ex-one-ply",
        "STANDARD",
    )
    .await;
    let one_std_id = one_std["runId"].as_str().unwrap();

    let (st_line, b_line) =
        play_move(&app, &guest.secret, line_std_id, "lp-ill-1", 1, "e2e5", 500).await;
    let (st_one, b_one) =
        play_move(&app, &guest.secret, one_std_id, "lp-ill-2", 1, "e2e5", 500).await;
    assert_eq!(st_line, StatusCode::UNPROCESSABLE_ENTITY, "{b_line}");
    assert_eq!(b_line["error"]["code"], "ILLEGAL_MOVE");
    assert_eq!(st_line, st_one);
    assert_eq!(b_line, b_one);
    assert_run_counts(&pool, line_std_id, 0, 0, 0, 0).await;
    assert_run_counts(&pool, one_std_id, 0, 0, 0, 0).await;

    let strict_1 = start_run(
        &app,
        &guest.secret,
        "lp-ill-strict-1",
        "pos-line-a",
        "ex-line-a",
        "STRICT_OTB",
    )
    .await;
    let strict_1_id = strict_1["runId"].as_str().unwrap();
    let (st_s1, b_s1) = play_move(
        &app,
        &guest.secret,
        strict_1_id,
        "lp-ill-s1",
        1,
        "e2e5",
        500,
    )
    .await;
    assert_eq!(st_s1, StatusCode::OK, "{b_s1}");
    assert_eq!(b_s1["stage"], "DONE");
    assert_eq!(b_s1["review"]["decision"], "NOT_YET");
    assert_eq!(
        b_s1["review"]["resolutionOutcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_run_counts(&pool, strict_1_id, 1, 1, 1, 1).await;

    let strict_2 = start_run(
        &app,
        &guest.secret,
        "lp-ill-strict-2",
        "pos-line-a",
        "ex-line-a",
        "STRICT_OTB",
    )
    .await;
    let strict_2_id = strict_2["runId"].as_str().unwrap();
    let (st_s2a, b_s2a) = play_move(
        &app,
        &guest.secret,
        strict_2_id,
        "lp-ill-s2a",
        1,
        "e2e4",
        500,
    )
    .await;
    assert_eq!(st_s2a, StatusCode::OK, "{b_s2a}");
    assert_eq!(b_s2a["stage"], "CONTINUE");
    let (st_s2b, b_s2b) = play_move(
        &app,
        &guest.secret,
        strict_2_id,
        "lp-ill-s2b",
        2,
        "g1g3",
        500,
    )
    .await;
    assert_eq!(st_s2b, StatusCode::OK, "{b_s2b}");
    assert_eq!(b_s2b["stage"], "DONE");
    assert_eq!(b_s2b["review"]["decision"], "NOT_YET");
    assert_eq!(
        b_s2b["review"]["resolutionOutcome"],
        "CLOSED_WITHOUT_CORRECTION"
    );
    assert_run_counts(&pool, strict_2_id, 1, 1, 1, 2).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_b_early_checkmate_solves_full() {
    assert_lines_legal();
    let (app, pool, repo, db_name) = isolated("lp_mate").await;
    seed_line_b(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-mate-start",
        "pos-line-b",
        "ex-line-b",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st, body) = play_move(&app, &guest.secret, run_id, "lp-mate-1", 1, "d1d8", 500).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["stage"], "DONE");
    assert_eq!(body["review"]["decision"], "FULL");
    assert_eq!(body["review"]["resolutionOutcome"], "INITIAL_SUCCESS");
    assert_eq!(
        body["review"]["line"]["played"],
        json!([{"sequence": 1, "step": 1, "uci": "d1d8", "verdict": "RIGHT", "reply": null}])
    );
    assert_run_counts(&pool, run_id, 1, 1, 1, 1).await;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn give_up_after_right_after_tempting_and_before_any_move() {
    let (app, pool, repo, db_name) = isolated("lp_giveup").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();

    let r_right = start_run(
        &app,
        &guest.secret,
        "lp-gu-r-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let r_right_id = r_right["runId"].as_str().unwrap();
    let (st_m1, _) = play_move(&app, &guest.secret, r_right_id, "lp-gu-r-1", 1, "e2e4", 500).await;
    assert_eq!(st_m1, StatusCode::OK);
    let (st_gu1, b_gu1) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{r_right_id}/give-up"),
        &guest.secret,
        Some(json!({"commandKey": "lp-gu-r-cmd"})),
    )
    .await;
    assert_eq!(st_gu1, StatusCode::OK, "{b_gu1}");
    assert_eq!(b_gu1["outcome"], "GIVEN_UP");
    assert_run_counts(&pool, r_right_id, 1, 1, 1, 1).await;
    let (dec1, out1): (String, String) = sqlx::query_as(
        "SELECT o.decision, res.outcome
         FROM c2gm.outcome_records o
         JOIN c2gm.resolutions res ON res.run_id = o.run_id
         WHERE o.run_id = $1",
    )
    .bind(r_right_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((dec1.as_str(), out1.as_str()), ("NOT_YET", "GIVEN_UP"));
    let (st_rev1, rev1) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{r_right_id}/review"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_rev1, StatusCode::OK, "{rev1}");
    assert_eq!(rev1["stage"], "IMMEDIATE_REVIEW");
    assert_eq!(rev1["decision"], "NOT_YET");
    assert_eq!(rev1["resolutionOutcome"], "GIVEN_UP");
    assert_eq!(
        rev1["line"]["solution"],
        expected_solution_json(LINE_A_STEPS)
    );
    assert_eq!(
        rev1["line"]["played"],
        json!([{"sequence": 1, "step": 1, "uci": "e2e4", "verdict": "RIGHT", "reply": "e7e5"}])
    );

    let r_tempt = start_run(
        &app,
        &guest.secret,
        "lp-gu-t-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let r_tempt_id = r_tempt["runId"].as_str().unwrap();
    let (st_mt, _) = play_move(&app, &guest.secret, r_tempt_id, "lp-gu-t-1", 1, "d2d4", 500).await;
    assert_eq!(st_mt, StatusCode::OK);
    let (st_gu2, b_gu2) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{r_tempt_id}/give-up"),
        &guest.secret,
        Some(json!({"commandKey": "lp-gu-t-cmd"})),
    )
    .await;
    assert_eq!(st_gu2, StatusCode::OK, "{b_gu2}");
    assert_eq!(b_gu2["outcome"], "GIVEN_UP");
    assert_run_counts(&pool, r_tempt_id, 1, 1, 1, 1).await;
    let (dec2, out2): (String, String) = sqlx::query_as(
        "SELECT o.decision, res.outcome
         FROM c2gm.outcome_records o
         JOIN c2gm.resolutions res ON res.run_id = o.run_id
         WHERE o.run_id = $1",
    )
    .bind(r_tempt_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((dec2.as_str(), out2.as_str()), ("NOT_YET", "GIVEN_UP"));
    let (st_rev2, rev2) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{r_tempt_id}/review"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_rev2, StatusCode::OK, "{rev2}");
    assert_eq!(rev2["stage"], "IMMEDIATE_REVIEW");
    assert_eq!(rev2["decision"], "NOT_YET");
    assert_eq!(rev2["resolutionOutcome"], "GIVEN_UP");
    assert_eq!(
        rev2["line"]["solution"],
        expected_solution_json(LINE_A_STEPS)
    );
    assert_eq!(
        rev2["line"]["played"],
        json!([{"sequence": 1, "step": 1, "uci": "d2d4", "verdict": "TEMPTING", "reply": null}])
    );

    let r_empty = start_run(
        &app,
        &guest.secret,
        "lp-gu-e-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let r_empty_id = r_empty["runId"].as_str().unwrap();
    let (st_gu3, b_gu3) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{r_empty_id}/give-up"),
        &guest.secret,
        Some(json!({"commandKey": "lp-gu-e-cmd"})),
    )
    .await;
    assert_eq!(st_gu3, StatusCode::OK, "{b_gu3}");
    assert_eq!(b_gu3["outcome"], "GIVEN_UP");
    assert_run_counts(&pool, r_empty_id, 0, 0, 1, 0).await;
    let out3: String = sqlx::query_scalar("SELECT outcome FROM c2gm.resolutions WHERE run_id = $1")
        .bind(r_empty_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(out3, "GIVEN_UP");

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn sweeper_closes_only_idle_started_lines() {
    let (app, pool, repo, db_name) = isolated("lp_sweep").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();

    let idle_run = start_run(
        &app,
        &guest.secret,
        "lp-sw-idle",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let idle_id = idle_run["runId"].as_str().unwrap();
    let (st_i, _) = play_move(
        &app,
        &guest.secret,
        idle_id,
        "lp-sw-idle-m1",
        1,
        "e2e4",
        500,
    )
    .await;
    assert_eq!(st_i, StatusCode::OK);
    sqlx::query("ALTER TABLE c2gm.line_moves DISABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE c2gm.line_moves
         SET recorded_at = clock_timestamp() - interval '15 days'
         WHERE run_id = $1",
    )
    .bind(idle_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("ALTER TABLE c2gm.line_moves ENABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();

    let recent_run = start_run(
        &app,
        &guest.secret,
        "lp-sw-recent",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let recent_id = recent_run["runId"].as_str().unwrap();
    let (st_r, _) = play_move(
        &app,
        &guest.secret,
        recent_id,
        "lp-sw-rec-m1",
        1,
        "e2e4",
        500,
    )
    .await;
    assert_eq!(st_r, StatusCode::OK);
    sqlx::query(
        "UPDATE c2gm.runs
         SET created_at = clock_timestamp() - interval '15 days'
         WHERE run_id = $1",
    )
    .bind(recent_id)
    .execute(&pool)
    .await
    .unwrap();

    let empty_run = start_run(
        &app,
        &guest.secret,
        "lp-sw-empty",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let empty_id = empty_run["runId"].as_str().unwrap();
    sqlx::query(
        "UPDATE c2gm.runs
         SET created_at = clock_timestamp() - interval '15 days'
         WHERE run_id = $1",
    )
    .bind(empty_id)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(close_abandoned(&pool, None, 100).await.unwrap(), 1);

    let (idle_state, idle_out): (String, String) = sqlx::query_as(
        "SELECT r.state, res.outcome
         FROM c2gm.runs r
         JOIN c2gm.resolutions res ON res.run_id = r.run_id
         WHERE r.run_id = $1",
    )
    .bind(idle_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(idle_state, "RESOLVED");
    assert_eq!(idle_out, "ABANDONED");
    assert_run_counts(&pool, idle_id, 0, 0, 1, 1).await;
    let (abandoned, skipped): (i64, i64) = sqlx::query_as(
        "SELECT sum(abandoned)::bigint, sum(skipped)::bigint FROM c2gm.resolution_metrics",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((abandoned, skipped), (1, 0));
    let (st_receipt, receipt) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{idle_id}/receipt"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_receipt, StatusCode::OK, "{receipt}");
    assert_eq!(receipt["playerLines"], json!([["e2e4", "e7e5"]]));
    assert_eq!(
        receipt["bestLine"],
        json!(["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"])
    );

    for open_id in [recent_id, empty_id] {
        let state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id = $1")
            .bind(open_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_ne!(state, "RESOLVED", "{open_id} must stay open");
        assert_eq!(
            count_rows(
                &pool,
                "SELECT count(*) FROM c2gm.resolutions WHERE run_id = $1",
                open_id,
            )
            .await,
            0
        );
    }

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn daily_limit_counts_line_once_and_blocks_reused_submission_key() {
    let (app, pool, repo, db_name) = isolated("lp_quota").await;
    seed_line_a(&pool).await;
    seed_one_ply(&pool).await;

    let mut spec = SettingsSpec::default();
    spec.entitlements.free_daily_immediate = 2;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Set daily immediate limit to 2")
        .await
        .unwrap();
    drop(conn);

    let guest = repo.create_guest(30).await.unwrap();
    let shared_key = "shared-daily-idem-key";

    let one_run = start_run(
        &app,
        &guest.secret,
        "lp-q-one",
        "pos-one-ply",
        "ex-one-ply",
        "STANDARD",
    )
    .await;
    let one_id = one_run["runId"].as_str().unwrap();
    let (st_sub, b_sub) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{one_id}/submissions"),
        &guest.secret,
        Some(json!({
            "submissionId": "sub-q-one",
            "idempotencyKey": shared_key,
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(one_id, "pos-one-ply", STD_FEN, "d1d8")
        })),
    )
    .await;
    assert_eq!(st_sub, StatusCode::OK, "{b_sub}");

    let (st_ent1, ent1) = req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_ent1, StatusCode::OK, "{ent1}");
    assert_eq!(ent1["tier"], "FREE");
    assert_eq!(ent1["features"]["dailyImmediateLimit"], 2);
    assert_eq!(ent1["features"]["dailyAuditsUsed"], 1);

    let line1 = start_run(
        &app,
        &guest.secret,
        "lp-q-line-1",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let line1_id = line1["runId"].as_str().unwrap();
    let (st_m1, b_m1) =
        play_move(&app, &guest.secret, line1_id, "lp-q-l1-m1", 1, "e2e4", 500).await;
    assert_eq!(st_m1, StatusCode::OK, "{b_m1}");
    assert_eq!(b_m1["stage"], "CONTINUE");

    let line2 = start_run(
        &app,
        &guest.secret,
        "lp-q-line-2",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let line2_id = line2["runId"].as_str().unwrap();
    let (st_blk1, b_blk1) =
        play_move(&app, &guest.secret, line2_id, "lp-q-l2-m1", 1, "e2e4", 500).await;
    assert_eq!(st_blk1, StatusCode::PAYMENT_REQUIRED, "{b_blk1}");
    assert_eq!(b_blk1["error"]["code"], "PAYMENT_REQUIRED");
    assert_run_counts(&pool, line2_id, 0, 0, 0, 0).await;

    let (st_blk2, b_blk2) =
        play_move(&app, &guest.secret, line2_id, shared_key, 1, "e2e4", 500).await;
    assert_eq!(st_blk2, StatusCode::PAYMENT_REQUIRED, "{b_blk2}");
    assert_eq!(b_blk2["error"]["code"], "PAYMENT_REQUIRED");
    assert_run_counts(&pool, line2_id, 0, 0, 0, 0).await;

    let (st_m2, b_m2) =
        play_move(&app, &guest.secret, line1_id, "lp-q-l1-m2", 2, "g1f3", 500).await;
    assert_eq!(st_m2, StatusCode::OK, "{b_m2}");
    assert_eq!(b_m2["stage"], "CONTINUE");
    let (st_m3, b_m3) =
        play_move(&app, &guest.secret, line1_id, "lp-q-l1-m3", 3, "f1b5", 500).await;
    assert_eq!(st_m3, StatusCode::OK, "{b_m3}");
    assert_eq!(b_m3["stage"], "DONE");
    assert_eq!(b_m3["review"]["decision"], "FULL");

    let (st_ent2, ent2) = req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_ent2, StatusCode::OK, "{ent2}");
    assert_eq!(ent2["features"]["dailyAuditsUsed"], 2);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn unverified_version_ends_not_assessed_without_solution() {
    let (app, pool, repo, db_name) = isolated("lp_withdraw").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-wd-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st1, b1) = play_move(&app, &guest.secret, run_id, "lp-wd-1", 1, "e2e4", 500).await;
    assert_eq!(st1, StatusCode::OK, "{b1}");
    assert_eq!(b1["stage"], "CONTINUE");

    sqlx::query("ALTER TABLE c2gm.exercise_versions DISABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE c2gm.exercise_versions SET status = 'DRAFT' WHERE exercise_version_id = 'ex-line-a'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE c2gm.exercise_versions ENABLE TRIGGER immutable_evidence")
        .execute(&pool)
        .await
        .unwrap();

    let (st2, b2) = play_move(&app, &guest.secret, run_id, "lp-wd-2", 2, "g1f3", 500).await;
    assert_eq!(st2, StatusCode::OK, "{b2}");
    assert_eq!(b2["stage"], "DONE");
    assert_eq!(b2["review"]["decision"], "NOT_ASSESSED");
    assert_eq!(b2["review"]["resolutionOutcome"], "CLOSED_NOT_ASSESSED");
    assert_eq!(b2["review"]["acceptedMoves"], json!([]));
    assert!(b2["review"]["keyReply"].is_null());
    assert_eq!(b2["review"]["line"]["solution"], json!([]));
    assert_run_counts(&pool, run_id, 1, 1, 1, 2).await;

    let (st_rev, mut rev) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{run_id}/review"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK, "{rev}");
    assert_eq!(rev["stage"], "IMMEDIATE_REVIEW");
    rev.as_object_mut().unwrap().remove("stage");
    assert_eq!(rev, b2["review"]);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn line_and_one_ply_share_response_key_sets_and_answer_kind() {
    let (app, pool, repo, db_name) = isolated("lp_shape").await;
    seed_line_a(&pool).await;
    seed_one_ply(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();

    let line_start = start_run(
        &app,
        &guest.secret,
        "lp-sh-line",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let one_start = start_run(
        &app,
        &guest.secret,
        "lp-sh-one",
        "pos-one-ply",
        "ex-one-ply",
        "STANDARD",
    )
    .await;
    assert_eq!(line_start["exercise"]["answerKind"], "ONE_PLY");
    assert_eq!(one_start["exercise"]["answerKind"], "ONE_PLY");
    assert_eq!(key_tree(&line_start), key_tree(&one_start));

    let line_id = line_start["runId"].as_str().unwrap();
    let one_id = one_start["runId"].as_str().unwrap();

    let (st_lr, line_get) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{line_id}"),
        &guest.secret,
        None,
    )
    .await;
    let (st_or, one_get) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{one_id}"),
        &guest.secret,
        None,
    )
    .await;
    assert_eq!(st_lr, StatusCode::OK, "{line_get}");
    assert_eq!(st_or, StatusCode::OK, "{one_get}");
    assert_eq!(key_tree(&line_get), key_tree(&one_get));

    let (st_lm, line_moves) = get_moves(&app, &guest.secret, line_id).await;
    let (st_om, one_moves) = get_moves(&app, &guest.secret, one_id).await;
    assert_eq!(st_lm, StatusCode::OK, "{line_moves}");
    assert_eq!(st_om, StatusCode::OK, "{one_moves}");
    assert_eq!(line_moves["nextSequence"], 1);
    assert_eq!(line_moves["moves"], json!([]));
    assert_eq!(one_moves["nextSequence"], 1);
    assert_eq!(one_moves["moves"], json!([]));
    assert_eq!(key_tree(&line_moves), key_tree(&one_moves));

    let (st_ls, line_stale) =
        play_move(&app, &guest.secret, line_id, "lp-sh-ls", 2, "e2e4", 500).await;
    let (st_os, one_stale) =
        play_move(&app, &guest.secret, one_id, "lp-sh-os", 2, "d1d8", 500).await;
    assert_eq!(st_ls, StatusCode::CONFLICT, "{line_stale}");
    assert_eq!(st_os, StatusCode::CONFLICT, "{one_stale}");
    assert_eq!(line_stale["error"]["code"], "STALE_MOVE");
    assert_eq!(one_stale["error"]["code"], "STALE_MOVE");
    assert_eq!(key_tree(&line_stale), key_tree(&one_stale));

    for (run_id, pos_id, root_fen) in [
        (line_id, "pos-line-a", START_FEN),
        (one_id, "pos-one-ply", STD_FEN),
    ] {
        for (kind, expected) in [
            ("MOVE_SEQUENCE", StatusCode::UNPROCESSABLE_ENTITY),
            ("TREE", StatusCode::OK),
        ] {
            let mut draft: Value =
                serde_json::from_str(&move_sequence_snapshot(run_id, pos_id, root_fen)).unwrap();
            draft["lifecycle"] = json!("DRAFT");
            if kind == "TREE" {
                draft["response"] = json!({"kind": "TREE"});
            }
            let (status, body) = req(
                &app,
                Method::PUT,
                &format!("/api/runs/{run_id}/draft"),
                &guest.secret,
                Some(json!({
                    "commandKey": format!("lp-sh-draft-{kind}-{run_id}"),
                    "draftId": null,
                    "expectedRevision": 0,
                    "snapshot": draft.to_string()
                })),
            )
            .await;
            assert_eq!(status, expected, "{run_id} {kind} {body}");
        }
    }

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn one_ply_on_move_route_matches_submission_route_without_line_moves() {
    assert_lines_legal();
    let (app, pool, repo, db_name) = isolated("lp_one_ply").await;
    seed_one_ply(&pool).await;
    seed_accept_one_ply(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();

    for (label, ex_id, mv, expected_decision) in [
        ("std-right", "ex-one-ply", "d1d8", "FULL"),
        ("std-wrong", "ex-one-ply", "d1d2", "NOT_YET"),
        ("acc-partial", "ex-accept-one-ply", "d1d7", "PARTIAL"),
    ] {
        let move_run = start_run(
            &app,
            &guest.secret,
            &format!("lp-op-m-{label}"),
            "pos-one-ply",
            ex_id,
            "STANDARD",
        )
        .await;
        let move_id = move_run["runId"].as_str().unwrap();
        let (st_m, b_m) = play_move(
            &app,
            &guest.secret,
            move_id,
            &format!("lp-op-mk-{label}"),
            1,
            mv,
            1200,
        )
        .await;
        assert_eq!(st_m, StatusCode::OK, "{label}: {b_m}");
        assert_eq!(b_m["stage"], "DONE");
        let mut move_review = b_m["review"].clone();
        assert_eq!(move_review["decision"], expected_decision, "{label}");

        let sub_run = start_run(
            &app,
            &guest.secret,
            &format!("lp-op-s-{label}"),
            "pos-one-ply",
            ex_id,
            "STANDARD",
        )
        .await;
        let sub_id = sub_run["runId"].as_str().unwrap();
        let (st_s, mut sub_review) = req(
            &app,
            Method::POST,
            &format!("/api/runs/{sub_id}/submissions"),
            &guest.secret,
            Some(json!({
                "submissionId": format!("sub-op-{label}"),
                "idempotencyKey": format!("ik-op-{label}"),
                "expectedPreviousSubmissionId": null,
                "snapshot": one_ply_snapshot(sub_id, "pos-one-ply", STD_FEN, mv)
            })),
        )
        .await;
        assert_eq!(st_s, StatusCode::OK, "{label}: {sub_review}");
        assert_eq!(sub_review["stage"], "IMMEDIATE_REVIEW");

        sub_review.as_object_mut().unwrap().remove("stage");
        sub_review.as_object_mut().unwrap().remove("runId");
        move_review.as_object_mut().unwrap().remove("runId");
        assert_eq!(move_review, sub_review, "{label}");

        assert_eq!(
            count_rows(
                &pool,
                "SELECT count(*) FROM c2gm.line_moves WHERE run_id = $1",
                move_id,
            )
            .await,
            0,
            "{label}"
        );
        assert_eq!(
            count_rows(
                &pool,
                "SELECT count(*) FROM c2gm.line_moves WHERE run_id = $1",
                sub_id,
            )
            .await,
            0,
            "{label}"
        );
    }

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn post_submissions_on_line_returns_move_route_required() {
    let (app, pool, repo, db_name) = isolated("lp_sub_refuse").await;
    seed_line_a(&pool).await;
    let guest = repo.create_guest(30).await.unwrap();
    let run = start_run(
        &app,
        &guest.secret,
        "lp-sr-start",
        "pos-line-a",
        "ex-line-a",
        "STANDARD",
    )
    .await;
    let run_id = run["runId"].as_str().unwrap();

    let (st, body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/submissions"),
        &guest.secret,
        Some(json!({
            "submissionId": "sub-line-refused",
            "idempotencyKey": "ik-line-refused",
            "expectedPreviousSubmissionId": null,
            "snapshot": move_sequence_snapshot(run_id, "pos-line-a", START_FEN)
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["error"]["code"], "MOVE_ROUTE_REQUIRED");
    assert_run_counts(&pool, run_id, 0, 0, 0, 0).await;

    drop_db(pool, &db_name).await;
}
