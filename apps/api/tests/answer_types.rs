use std::{
    collections::{BTreeMap, BTreeSet},
    str::FromStr,
    sync::atomic::{AtomicUsize, Ordering},
};

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig,
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, RecordedTranscriptSet, SearchKey,
            TranscriptAnalysis, VerificationEngine, VerificationVerdict,
            record_verification_and_run,
        },
        win_chance,
    },
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, StorageError, migrate},
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::{legal_uci_moves, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, Row, postgres::PgConnectOptions};
use tower::ServiceExt;

const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const STD_FEN: &str = "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1";
const ACCEPT_FEN: &str = "rnbqkb1r/ppp1pppp/5n2/3p4/3P4/5N2/PPP1PPPP/RNBQKB1R w KQkq - 2 3";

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
    .bind(MANIFEST_1)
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

fn sound_item(item_id: &str, position_id: &str, pool: &str) -> ItemDefinitionFile {
    let raw = json!({
        "itemId": item_id,
        "pool": pool,
        "skill": "POSITIONAL",
        "theme": "opening-development",
        "depth": "FLUENCY",
        "truthSourceType": "SOUND_MOVES",
        "defaultReviewPolicy": "IMMEDIATE",
        "interaction": "SINGLE",
        "answerKind": "ONE_PLY",
        "difficultyBand": 3,
        "reviewForm": "EXACT_POSITION",
        "mustKnow": false,
        "drill": "NEXT_MOVE",
        "position": {
            "positionId": position_id,
            "rootFen": START_FEN,
            "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" }
        },
        "prompt": {
            "question": null,
            "closedAnswer": null,
            "reasons": [],
            "freeTextReason": false
        },
        "truth": {
            "kind": "SOUND_MOVES",
            "members": [
                { "move": "e2e4", "level": "FULL" },
                { "move": "d2d4", "level": "FULL" },
                { "move": "g1f3", "level": "FULL" },
                { "move": "c2c4", "level": "FULL" },
                { "move": "b1c3", "level": "FULL" },
                { "move": "g2g3", "level": "FULL" },
                { "move": "a2a3", "level": "PARTIAL" }
            ],
            "verification": {
                "verificationId": "kv-sound-doc",
                "manifestSha256": MANIFEST_1,
                "depth": 18,
                "marginCp": null,
                "readings": []
            },
            "explanation": "Multiple quiet developing moves keep the balance."
        },
        "explanation": "Multiple quiet developing moves keep the balance.",
        "source": {
            "sourceId": "c2gm-own-test",
            "rightsTag": "OWN",
            "locator": "answer_types test"
        }
    });
    ItemDefinitionFile::parse_json_str(&raw.to_string()).unwrap()
}

fn sound_transcript() -> RecordedTranscriptSet {
    let full = [
        ("e2e4", 40),
        ("d2d4", 35),
        ("g1f3", 30),
        ("c2c4", 25),
        ("b1c3", 20),
        ("g2g3", 15),
    ];
    let partial = [("a2a3", -60)];
    let listed: BTreeSet<&str> = full
        .iter()
        .chain(partial.iter())
        .map(|(mv, _)| *mv)
        .collect();
    let mut lines: Vec<EngineLine> = full
        .iter()
        .chain(partial.iter())
        .map(|(mv, cp)| EngineLine {
            uci: (*mv).to_owned(),
            centipawns: Some(*cp),
            mate_in: None,
        })
        .collect();
    for mv in legal_uci_moves(START_FEN).unwrap() {
        if !listed.contains(mv.as_str()) {
            lines.push(EngineLine {
                uci: mv,
                centipawns: Some(-200),
                mate_in: None,
            });
        }
    }
    let mut searches = BTreeMap::new();
    searches.insert(
        String::new(),
        TranscriptAnalysis {
            completed_depth: win_chance::SOUND_MIN_DEPTH,
            lines,
        },
    );
    searches.insert(
        "threat".to_owned(),
        TranscriptAnalysis {
            completed_depth: win_chance::SOUND_THREAT_DEPTH,
            lines: vec![EngineLine {
                uci: "e7e5".into(),
                centipawns: Some(30),
                mate_in: None,
            }],
        },
    );
    RecordedTranscriptSet { searches }
}

fn prepared_line_item(item_id: &str, position_id: &str) -> ItemDefinitionFile {
    let raw = json!({
        "itemId": item_id,
        "pool": "TRAINING",
        "skill": "OPENING",
        "theme": "central-opening",
        "depth": "DECISION",
        "truthSourceType": "PREPARED_LINE",
        "defaultReviewPolicy": "IMMEDIATE",
        "interaction": "SINGLE",
        "answerKind": "MOVE_SEQUENCE",
        "difficultyBand": 3,
        "reviewForm": "EXACT_POSITION",
        "mustKnow": false,
        "drill": "NEXT_MOVE",
        "position": {
            "positionId": position_id,
            "rootFen": START_FEN,
            "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" }
        },
        "prompt": {
            "question": null,
            "closedAnswer": null,
            "reasons": [],
            "freeTextReason": false
        },
        "truth": {
            "kind": "PREPARED_LINE",
            "steps": [
                { "accepted": ["e2e4"], "tempting": [], "reply": "e7e5" },
                { "accepted": ["g1f3"], "tempting": [], "reply": null }
            ],
            "verification": {
                "verificationId": "kv-line-doc",
                "manifestSha256": MANIFEST_1,
                "depth": 18,
                "marginCp": null,
                "readings": []
            },
            "explanation": "Play e4 and follow with Nf3."
        },
        "explanation": "Play e4 and follow with Nf3.",
        "source": {
            "sourceId": "c2gm-own-test",
            "rightsTag": "OWN",
            "locator": "answer_types test"
        }
    });
    ItemDefinitionFile::parse_json_str(&raw.to_string()).unwrap()
}

fn prepared_line_transcript() -> RecordedTranscriptSet {
    let mut searches = BTreeMap::new();
    let step0_moves = legal_uci_moves(START_FEN).unwrap();
    let mut step0_lines = vec![EngineLine {
        uci: "e2e4".into(),
        centipawns: Some(40),
        mate_in: None,
    }];
    for mv in step0_moves
        .into_iter()
        .filter(|m| m != "e2e4")
        .take(win_chance::LINE_MAX_MULTI_PV - 1)
    {
        step0_lines.push(EngineLine {
            uci: mv,
            centipawns: Some(-250),
            mate_in: None,
        });
    }
    searches.insert(
        String::new(),
        TranscriptAnalysis {
            completed_depth: 18,
            lines: step0_lines,
        },
    );
    searches.insert(
        "e2e4".to_owned(),
        TranscriptAnalysis {
            completed_depth: 18,
            lines: vec![
                EngineLine {
                    uci: "e7e5".into(),
                    centipawns: Some(-40),
                    mate_in: None,
                },
                EngineLine {
                    uci: "c7c5".into(),
                    centipawns: Some(-50),
                    mate_in: None,
                },
            ],
        },
    );
    let step1_fen = replay(&ReplayRequest {
        root_fen: START_FEN.to_owned(),
        moves: vec!["e2e4".into(), "e7e5".into()],
    })
    .unwrap()
    .last_legal_fen;
    let mut step1_lines = vec![EngineLine {
        uci: "g1f3".into(),
        centipawns: Some(40),
        mate_in: None,
    }];
    for mv in legal_uci_moves(&step1_fen)
        .unwrap()
        .into_iter()
        .filter(|m| m != "g1f3")
        .take(win_chance::LINE_MAX_MULTI_PV - 1)
    {
        step1_lines.push(EngineLine {
            uci: mv,
            centipawns: Some(-250),
            mate_in: None,
        });
    }
    searches.insert(
        "e2e4 e7e5".to_owned(),
        TranscriptAnalysis {
            completed_depth: 18,
            lines: step1_lines,
        },
    );
    RecordedTranscriptSet { searches }
}

fn std_item(item_id: &str, position_id: &str) -> ItemDefinitionFile {
    let raw = json!({
        "itemId": item_id,
        "pool": "TRAINING",
        "skill": "TACTICS",
        "theme": "back-rank-mate",
        "depth": "FLUENCY",
        "truthSourceType": "PREPARED_SOLUTION",
        "defaultReviewPolicy": "IMMEDIATE",
        "interaction": "SINGLE",
        "answerKind": "ONE_PLY",
        "difficultyBand": 3,
        "reviewForm": "EXACT_POSITION",
        "mustKnow": false,
        "drill": "NEXT_MOVE",
        "position": {
            "positionId": position_id,
            "rootFen": STD_FEN,
            "history": { "startFen": STD_FEN, "moves": [], "completeness": "COMPLETE" }
        },
        "prompt": {
            "question": null,
            "closedAnswer": null,
            "reasons": [],
            "freeTextReason": false
        },
        "truth": {
            "kind": "PREPARED_SOLUTION",
            "move": "d1d8",
            "keyReply": null,
            "verification": {
                "verificationId": "kv-std-doc",
                "manifestSha256": MANIFEST_1,
                "depth": 18,
                "marginCp": 100,
                "readings": []
            },
            "explanation": "Back-rank mate."
        },
        "explanation": "Back-rank mate.",
        "source": {
            "sourceId": "c2gm-own-test",
            "rightsTag": "OWN",
            "locator": "answer_types test"
        }
    });
    ItemDefinitionFile::parse_json_str(&raw.to_string()).unwrap()
}

fn json_shape(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), json_shape(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(json_shape).collect()),
        Value::Null => json!("null"),
        Value::Bool(_) => json!("bool"),
        Value::Number(_) => json!("number"),
        Value::String(_) => json!("string"),
    }
}

struct CountingEngine {
    inner: RecordedTranscriptSet,
    calls: AtomicUsize,
}

impl VerificationEngine for CountingEngine {
    fn analyze(
        &self,
        root_fen: &str,
        target_depth: u32,
        multi_pv: usize,
    ) -> Result<TranscriptAnalysis, StorageError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.analyze(root_fen, target_depth, multi_pv)
    }

    fn analyze_search(
        &self,
        item_root_fen: &str,
        key: &SearchKey,
        target_depth: u32,
        multi_pv: usize,
    ) -> Result<TranscriptAnalysis, StorageError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner
            .analyze_search(item_root_fen, key, target_depth, multi_pv)
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn sound_moves_import_verify_admit_mix_grade_review_replay_and_start_shape() {
    let (app, pool, repo, db_name) = isolated("ans_sound_flow").await;

    let sound = sound_item("item-sound-1", "pos-sound-1", "TRAINING");
    let imported = import_item_file(&pool, &sound).await.unwrap();
    let draft_id = match imported {
        chess2gm_api::grading::item_file::ImportOutcome::InsertedDraft {
            exercise_version_id,
            ..
        } => exercise_version_id,
        other => panic!("expected draft insert, got {other:?}"),
    };

    let kv = record_verification_and_run(
        &pool,
        &sound_transcript(),
        &sound,
        &draft_id,
        MANIFEST_1,
        18,
        100,
    )
    .await
    .unwrap();
    assert_eq!(kv.result, VerificationVerdict::Pass, "{}", kv.details);
    let stored_policy: String =
        sqlx::query_scalar("SELECT policy FROM c2gm.key_verifications WHERE verification_id = $1")
            .bind(&kv.verification_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_policy, win_chance::POLICY);

    let mut tx = pool.begin().await.unwrap();
    let adm = admit(
        &mut tx,
        AdmissionCandidate {
            item: &sound,
            target_version_id: "item-sound-1-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm.status, "VALIDATED");
    assert_eq!(adm.admission_route, Some("ENGINE_TOLERANCE"));

    let (pos_kind, fits_mix): (String, bool) = sqlx::query_as(
        "SELECT i.position_kind, m.fits_mix
         FROM c2gm.items i
         JOIN c2gm.mix_items m ON m.item_id = i.item_id
         WHERE i.item_id = $1",
    )
    .bind("item-sound-1")
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(pos_kind, "NO_TACTIC");
    assert!(fits_mix);

    let std_def = std_item("item-std-1", "pos-std-1");
    let std_imp = import_item_file(&pool, &std_def).await.unwrap();
    let std_draft = match std_imp {
        chess2gm_api::grading::item_file::ImportOutcome::InsertedDraft {
            exercise_version_id,
            ..
        } => exercise_version_id,
        other => panic!("expected draft insert, got {other:?}"),
    };
    let std_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 18,
            lines: vec![
                EngineLine {
                    uci: "d1d8".into(),
                    centipawns: None,
                    mate_in: Some(1),
                },
                EngineLine {
                    uci: "d1d2".into(),
                    centipawns: Some(0),
                    mate_in: None,
                },
            ],
        }),
    };
    let std_kv = record_verification_and_run(
        &pool,
        &std_engine,
        &std_def,
        &std_draft,
        MANIFEST_1,
        18,
        100,
    )
    .await
    .unwrap();
    assert_eq!(
        std_kv.result,
        VerificationVerdict::Pass,
        "{}",
        std_kv.details
    );
    let mut tx = pool.begin().await.unwrap();
    let std_adm = admit(
        &mut tx,
        AdmissionCandidate {
            item: &std_def,
            target_version_id: "item-std-1-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(std_adm.status, "VALIDATED");

    let mut conn = pool.acquire().await.unwrap();
    let spec = SettingsSpec {
        practice_mix: Some(json!({ "own": 0, "easier": 0, "harder": 0, "sound": 20 })),
        ..SettingsSpec::default()
    };
    settings::apply(&mut conn, &spec, "Force SOUND bag for answer_types test")
        .await
        .unwrap();
    drop(conn);

    let mix_guest = repo.create_guest(30).await.unwrap();
    let (st_mix, mix_run) = req(
        &app,
        Method::POST,
        "/api/practice/next",
        &mix_guest.secret,
        Some(json!({"commandKey": "mix-sound-1", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_mix, StatusCode::CREATED, "{mix_run}");
    assert_eq!(mix_run["position"]["positionId"], "pos-sound-1");

    let serving = sqlx::query(
        "SELECT requested_role, served_role, fallback
         FROM c2gm.practice_servings WHERE run_id = $1",
    )
    .bind(mix_run["runId"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(serving.get::<String, _>("requested_role"), "SOUND");
    assert_eq!(serving.get::<String, _>("served_role"), "SOUND");
    assert_eq!(serving.get::<Option<String>, _>("fallback"), None);

    let (st_std, std_run) = req(
        &app,
        Method::POST,
        "/api/runs",
        &mix_guest.secret,
        Some(json!({
            "commandKey": "start-std-shape",
            "positionId": "pos-std-1",
            "exerciseVersionId": std_adm.exercise_version_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st_std, StatusCode::CREATED, "{std_run}");
    assert_eq!(json_shape(&mix_run), json_shape(&std_run));

    for (idx, (mv, expected_decision)) in [
        ("e2e4", "FULL"),
        ("g2g3", "FULL"),
        ("a2a3", "PARTIAL"),
        ("h2h4", "NOT_YET"),
    ]
    .into_iter()
    .enumerate()
    {
        let expected_accepted = if mv == "g2g3" {
            json!(["e2e4", "d2d4", "g1f3", "c2c4", "g2g3"])
        } else {
            json!(["e2e4", "d2d4", "g1f3", "c2c4", "b1c3"])
        };
        let player = repo.create_guest(30).await.unwrap();
        let (st_run, run) = req(
            &app,
            Method::POST,
            "/api/runs",
            &player.secret,
            Some(json!({
                "commandKey": format!("sound-run-{idx}"),
                "positionId": "pos-sound-1",
                "exerciseVersionId": adm.exercise_version_id,
                "mode": "STANDARD",
                "drill": "NEXT_MOVE",
                "linkedRunId": null
            })),
        )
        .await;
        assert_eq!(st_run, StatusCode::CREATED, "{run}");
        let run_id = run["runId"].as_str().unwrap();
        let sub_payload = json!({
            "submissionId": format!("sub-sound-{idx}"),
            "idempotencyKey": format!("idem-sound-{idx}"),
            "expectedPreviousSubmissionId": null,
            "snapshot": one_ply_snapshot(run_id, "pos-sound-1", START_FEN, mv)
        });
        let (st_sub, sub_view) = req(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            &player.secret,
            Some(sub_payload.clone()),
        )
        .await;
        assert_eq!(st_sub, StatusCode::OK, "{sub_view}");
        assert_eq!(sub_view["decision"], expected_decision);
        assert!(sub_view["justification"].is_null());
        assert_eq!(sub_view["acceptedMoves"], expected_accepted);

        let (st_replay, replay_view) = req(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            &player.secret,
            Some(sub_payload),
        )
        .await;
        assert_eq!(st_replay, StatusCode::OK, "{replay_view}");
        assert_eq!(replay_view, sub_view);

        let (st_rev, rev_view) = req(
            &app,
            Method::GET,
            &format!("/api/runs/{run_id}/review"),
            &player.secret,
            None,
        )
        .await;
        assert_eq!(st_rev, StatusCode::OK, "{rev_view}");
        assert_eq!(rev_view["acceptedMoves"], expected_accepted);
        assert_eq!(rev_view["decision"], expected_decision);

        let (st_rec, rec_view) = req(
            &app,
            Method::GET,
            &format!("/api/runs/{run_id}/receipt"),
            &player.secret,
            None,
        )
        .await;
        assert_eq!(st_rec, StatusCode::OK, "{rec_view}");
        let alts = rec_view["alternatives"].as_array().unwrap();
        assert!(alts.len() <= 5, "{rec_view}");
        let moves: Vec<&str> = alts
            .iter()
            .map(|a| a["moves"][0].as_str().unwrap())
            .collect();
        assert_eq!(moves, vec!["e2e4", "d2d4", "g1f3", "c2c4", "b1c3"]);
        assert_eq!(rec_view["bestLine"], json!(["e2e4"]));
    }

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn prepared_line_import_verify_refuse_admit_and_start_and_kind_guards() {
    let (app, pool, repo, db_name) = isolated("ans_line_guards").await;

    let bench_sound_raw = json!({
        "itemId": "item-bench-sound",
        "pool": "BENCHMARK",
        "skill": "POSITIONAL",
        "theme": "opening-development",
        "depth": "FLUENCY",
        "truthSourceType": "SOUND_MOVES",
        "defaultReviewPolicy": "IMMEDIATE",
        "interaction": "SINGLE",
        "answerKind": "ONE_PLY",
        "difficultyBand": 3,
        "reviewForm": "EXACT_POSITION",
        "mustKnow": false,
        "drill": "NEXT_MOVE",
        "position": {
            "positionId": "pos-bench-sound",
            "rootFen": START_FEN,
            "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" }
        },
        "prompt": { "question": null, "closedAnswer": null, "reasons": [], "freeTextReason": false },
        "truth": sound_item("x", "p", "TRAINING").truth,
        "explanation": "Quiet choices.",
        "source": { "sourceId": "c2gm-own-test", "rightsTag": "OWN", "locator": "test" }
    });
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&bench_sound_raw.to_string()).unwrap_err(),
        "TRAINING_POOL_ONLY"
    );

    let mut bench_line = serde_json::to_value(prepared_line_item("item-bench-line", "p")).unwrap();
    bench_line["pool"] = json!("BENCHMARK");
    assert_eq!(
        ItemDefinitionFile::parse_json_str(&bench_line.to_string()).unwrap_err(),
        "TRAINING_POOL_ONLY"
    );

    let line = prepared_line_item("item-line-1", "pos-line-1");
    let imported = import_item_file(&pool, &line).await.unwrap();
    let draft_id = match imported {
        chess2gm_api::grading::item_file::ImportOutcome::InsertedDraft {
            exercise_version_id,
            ..
        } => exercise_version_id,
        other => panic!("expected draft insert, got {other:?}"),
    };

    let kv = record_verification_and_run(
        &pool,
        &prepared_line_transcript(),
        &line,
        &draft_id,
        MANIFEST_1,
        18,
        100,
    )
    .await
    .unwrap();
    assert_eq!(kv.result, VerificationVerdict::Pass, "{}", kv.details);

    let mut tx = pool.begin().await.unwrap();
    let adm = admit(
        &mut tx,
        AdmissionCandidate {
            item: &line,
            target_version_id: "item-line-1-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm.status, "VALIDATED");
    assert_eq!(adm.admission_route, Some("ENGINE_ONLY"));

    let ver_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.exercise_versions WHERE item_id = $1")
            .bind("item-line-1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ver_count, 2);

    let fits_mix: bool =
        sqlx::query_scalar("SELECT fits_mix FROM c2gm.mix_items WHERE item_id = $1")
            .bind("item-line-1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(fits_mix);

    let guest = repo.create_guest(30).await.unwrap();
    let (start_status, start_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &guest.secret,
        Some(json!({
            "commandKey": "cmd-line-start",
            "positionId": "pos-line-1",
            "exerciseVersionId": adm.exercise_version_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(start_status, StatusCode::CREATED, "{start_body}");
    assert_eq!(start_body["exercise"]["answerKind"], "ONE_PLY");
    let run_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.runs WHERE exercise_version_id = $1")
            .bind(&adm.exercise_version_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(run_count, 1);

    let sound = sound_item("item-kind-1", "pos-kind-1", "TRAINING");
    import_item_file(&pool, &sound).await.unwrap();
    let mut changed = std_item("item-kind-1", "pos-kind-1");
    changed.position.root_fen = START_FEN.to_owned();
    changed.position.history.start_fen = START_FEN.to_owned();
    changed.truth["move"] = json!("e2e4");
    let kind_err = import_item_file(&pool, &changed).await.unwrap_err();
    assert!(matches!(
        kind_err,
        StorageError::Invalid("ITEM_KIND_IMMUTABLE")
    ));

    let std_def = std_item("item-std-kind", "pos-std-kind");
    import_item_file(&pool, &std_def).await.unwrap();
    let trigger_err = sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, item_id, version_number,
           skill, theme, depth, truth_source_type, default_review_policy, interaction,
           answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES (
           'bad-sound-on-std', 'pos-std-kind', $1, 'DRAFT', 'item-std-kind', 2,
           'TACTICS', 'back-rank-mate', 'FLUENCY', 'SOUND_MOVES', 'IMMEDIATE', 'SINGLE',
           'ONE_PLY', 3, 'EXACT_POSITION', false, 'NEXT_MOVE', $2
         )",
    )
    .bind(&sound.truth)
    .bind(json!({"question": null, "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        trigger_err.as_database_error().and_then(|d| d.constraint()),
        Some("sound_moves_requires_no_tactic"),
        "{trigger_err}"
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn policy_change_forces_new_check_and_accept_set_without_reading_stays_draft() {
    let (_app, pool, _repo, db_name) = isolated("ans_policy_accept").await;

    let sound = sound_item("item-pol-1", "pos-pol-1", "TRAINING");
    let imported = import_item_file(&pool, &sound).await.unwrap();
    let draft_id = match imported {
        chess2gm_api::grading::item_file::ImportOutcome::InsertedDraft {
            exercise_version_id,
            ..
        } => exercise_version_id,
        other => panic!("expected draft insert, got {other:?}"),
    };

    sqlx::query(
        "INSERT INTO c2gm.key_verifications(
           verification_id, exercise_version_id, manifest_sha256, depth, margin_cp,
           policy, readings, result, details
         ) VALUES ('kv-old-pol', $1, $2, 18, 100, 'win-chance-0', '[]'::jsonb, 'PASS', '{}'::jsonb)",
    )
    .bind(&draft_id)
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();

    let mut tx = pool.begin().await.unwrap();
    let adm_old = admit(
        &mut tx,
        AdmissionCandidate {
            item: &sound,
            target_version_id: "item-pol-1-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(adm_old.status, "DRAFT");
    assert_eq!(adm_old.reason, Some("MISSING_PASSING_VERIFICATION"));

    let counting = CountingEngine {
        inner: sound_transcript(),
        calls: AtomicUsize::new(0),
    };
    let kv = record_verification_and_run(&pool, &counting, &sound, &draft_id, MANIFEST_1, 18, 100)
        .await
        .unwrap();
    assert_eq!(kv.result, VerificationVerdict::Pass, "{}", kv.details);
    assert!(counting.calls.load(Ordering::SeqCst) >= 2);

    let policies: Vec<String> = sqlx::query_scalar(
        "SELECT policy FROM c2gm.key_verifications
         WHERE exercise_version_id = $1 ORDER BY policy ASC",
    )
    .bind(&draft_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(policies, vec!["win-chance-0", "win-chance-1"]);

    let mut tx = pool.begin().await.unwrap();
    let adm_new = admit(
        &mut tx,
        AdmissionCandidate {
            item: &sound,
            target_version_id: "item-pol-1-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(adm_new.status, "VALIDATED");
    assert_eq!(adm_new.admission_route, Some("ENGINE_TOLERANCE"));

    let accept_raw = json!({
        "itemId": "item-accept-noread",
        "pool": "TRAINING",
        "skill": "CALCULATION",
        "theme": "zwischenzug",
        "depth": "DECISION",
        "truthSourceType": "ACCEPT_SET",
        "defaultReviewPolicy": "IMMEDIATE",
        "interaction": "SINGLE",
        "answerKind": "ONE_PLY",
        "difficultyBand": 3,
        "reviewForm": "SAME_THEME",
        "mustKnow": false,
        "drill": "NEXT_MOVE",
        "position": {
            "positionId": "pos-accept-noread",
            "rootFen": ACCEPT_FEN,
            "history": { "startFen": ACCEPT_FEN, "moves": [], "completeness": "COMPLETE" }
        },
        "prompt": { "question": null, "closedAnswer": null, "reasons": [], "freeTextReason": false },
        "truth": {
            "kind": "ACCEPT_SET",
            "members": [
                { "move": "c2c4", "level": "FULL", "reasonId": null },
                { "move": "e2e3", "level": "FULL", "reasonId": null }
            ],
            "verification": {
                "verificationId": "kv-accept-doc",
                "manifestSha256": MANIFEST_1,
                "depth": 18,
                "marginCp": 100,
                "readings": []
            },
            "explanation": "Either developing move is good."
        },
        "explanation": "Either developing move is good.",
        "source": { "sourceId": "c2gm-own-test", "rightsTag": "OWN", "locator": "test" }
    });
    let accept_item = ItemDefinitionFile::parse_json_str(&accept_raw.to_string()).unwrap();
    let acc_imp = import_item_file(&pool, &accept_item).await.unwrap();
    let acc_draft = match acc_imp {
        chess2gm_api::grading::item_file::ImportOutcome::InsertedDraft {
            exercise_version_id,
            ..
        } => exercise_version_id,
        other => panic!("expected draft insert, got {other:?}"),
    };
    let acc_engine = RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 18,
            lines: vec![
                EngineLine {
                    uci: "c2c4".into(),
                    centipawns: Some(40),
                    mate_in: None,
                },
                EngineLine {
                    uci: "e2e3".into(),
                    centipawns: Some(30),
                    mate_in: None,
                },
                EngineLine {
                    uci: "h2h4".into(),
                    centipawns: Some(-200),
                    mate_in: None,
                },
            ],
        }),
    };
    let acc_kv = record_verification_and_run(
        &pool,
        &acc_engine,
        &accept_item,
        &acc_draft,
        MANIFEST_1,
        18,
        100,
    )
    .await
    .unwrap();
    assert_eq!(
        acc_kv.result,
        VerificationVerdict::Pass,
        "{}",
        acc_kv.details
    );

    let mut tx = pool.begin().await.unwrap();
    let acc_adm = admit(
        &mut tx,
        AdmissionCandidate {
            item: &accept_item,
            target_version_id: "item-accept-noread-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(acc_adm.status, "DRAFT");
    assert_eq!(acc_adm.reason, Some("MISSING_INDEPENDENT_READING"));

    drop_db(pool, &db_name).await;
}
