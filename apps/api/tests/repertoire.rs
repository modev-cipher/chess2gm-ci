use std::{future::Future, pin::Pin, str::FromStr, sync::Arc};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, TrustedProxies,
    billing::entitlements::recompute_account_entitlement,
    erasure::process_pending_erasures,
    games::analysis::{
        AnalysisStepOutcome, GamePositionEvaluator, PositionEvalResult,
        process_one_game_analysis_step,
    },
    playout::opponent::{PlayOutEvaluator, PlayOutPositionEval},
    router,
    settings::SettingsSpec,
    storage::{Repository, StorageError, exposures::is_unseen, migrate},
};
use chess2gm_contracts::{
    game::GameResult,
    views::{ImmediateReviewView, RecallSoundnessStatus, ReceiptView},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MANIFEST_1: &str = "1111111111111111111111111111111111111111111111111111111111111111";

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db = format!("{prefix}_{:08x}", u32::from_le_bytes(b));
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    let opts = PgConnectOptions::from_str(&url).unwrap().database(&db);
    let pool = PgPool::connect_with(opts).await.unwrap();
    migrate(&pool).await.unwrap();
    (pool, db)
}

async fn drop_db(pool: PgPool, db: &str) {
    pool.close().await;
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE {db} WITH (FORCE)")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

async fn grant_pro(pool: &PgPool, principal_id: &str, account_id: &str) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO c2gm.accounts(account_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.account_principals(principal_id, account_id, role) VALUES($1, $2, 'PRIMARY') ON CONFLICT DO NOTHING")
        .bind(principal_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at) VALUES($1, $2, 'PRO', 'test', clock_timestamp() + interval '30 days')")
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

async fn req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    let payload = if let Some(v) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let resp = app.clone().oneshot(b.body(payload).unwrap()).await.unwrap();
    let st = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

struct MockSoundnessEval;
impl PlayOutEvaluator for MockSoundnessEval {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        // After 1. d2d4 (`PPPP1PPP/RNBQKBNR`), equal +20cp; after 1. h2h4 (`PPPPPPP1/RNBQKBNR`), unsound -200cp.
        let cp = if fen.contains("3P4") {
            20
        } else if fen.contains("7P") {
            -200
        } else {
            25
        };
        Box::pin(async move {
            Ok(PlayOutPositionEval {
                centipawns_white: Some(cp),
                mate_white: None,
            })
        })
    }
}

struct MockGameEval;
impl GamePositionEvaluator for MockGameEval {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        _moves_prefix: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        Box::pin(async {
            Ok(PositionEvalResult {
                centipawns_white: Some(20),
                mate_white: None,
                best_uci: Some("e2e4".into()),
            })
        })
    }
}

fn recall_snapshot(run_id: &str, pos_id: &str, mode: &str, uci: &str) -> String {
    let rep = chess2gm_domain::replay(&chess2gm_contracts::ReplayRequest {
        root_fen: START_FEN.to_owned(),
        moves: vec![uci.to_owned()],
    })
    .unwrap();
    let child_fen = rep.legal_fens[1].clone();
    json!({
        "schemaVersion": "2.1.0",
        "treeId": format!("tree-{run_id}"),
        "runId": run_id,
        "positionId": pos_id,
        "mode": mode,
        "lifecycle": "SUBMITTED",
        "rootFen": START_FEN,
        "drill": "NEXT_MOVE",
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": mode, "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": START_FEN,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": mode, "move": uci,
                "declaredEval": null, "strictlyLegal": true, "strictFen": child_fen,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "history": { "startFen": START_FEN, "moves": [], "completeness": "PARTIAL" },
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
async fn repertoire_crud_pgn_proposals_recall_soundness_departure_and_erasure() {
    let (pool, db_name) = isolated_db("repertoire_t030").await;
    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.game_analysis = Some(json!({
        "depth": 8,
        "pliesPerPlayerPerDay": 200,
        "pliesGlobalPerDay": 1000,
        "exactMaxLossCp": 15,
        "inaccuracyMaxLossCp": 50,
        "mistakeMaxLossCp": 150,
        "winningThresholdCp": 200,
        "lowClockSeconds": 30.0
    }));
    {
        let mut conn = pool.acquire().await.unwrap();
        chess2gm_api::settings::apply(&mut conn, &spec, "t030 setup")
            .await
            .unwrap();
    }

    let repo = Repository::new(pool.clone(), 4, 16, 128)
        .unwrap()
        .with_default_manifest(MANIFEST_1)
        .unwrap()
        .with_soundness_evaluator(Arc::new(MockSoundnessEval), Some(MANIFEST_1.to_owned()));
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor) VALUES($1, '{\"v\":1}'::jsonb)")
        .bind(MANIFEST_1)
        .execute(&pool)
        .await
        .unwrap();
    let pro = repo.create_guest(30).await.unwrap();
    grant_pro(&pool, &pro.principal_id, "acct-rep-pro").await;
    let free = repo.create_guest(30).await.unwrap();

    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo.clone()),
        trusted_proxies: TrustedProxies::default(),
        audit_engine_verified: true,
        ..AppState::default()
    });

    // 1. PGN oversized rejection -> 413 PGN_INPUT_LIMIT; illegal move -> 422.
    let huge_pgn = format!("1. e4 {}", "e5 Nf3 ".repeat(30_000));
    let (st_huge, huge_err) = req(
        &app,
        Method::POST,
        "/api/repertoire/import",
        &pro.secret,
        Some(json!({"commandKey": "rep-huge", "side": "w", "pgn": huge_pgn})),
    )
    .await;
    assert_eq!(st_huge, StatusCode::PAYLOAD_TOO_LARGE, "{huge_err}");
    assert_eq!(huge_err["error"]["code"], "PGN_INPUT_LIMIT");

    let (st_illegal, _) = req(
        &app,
        Method::POST,
        "/api/repertoire/import",
        &pro.secret,
        Some(json!({"commandKey": "rep-bad", "side": "w", "pgn": "1. e5 *"})),
    )
    .await;
    assert_eq!(st_illegal, StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Import bounded PGN with variations (1. e4 e5 2. Nf3 (2. Bc4 Nf6) Nc6) for White.
    let pgn = "[Event \"Opening\"]\n1. e4 e5 2. Nf3 (2. Bc4 Nf6) Nc6 3. Bb5 *";
    let (st_imp, imp_body) = req(
        &app,
        Method::POST,
        "/api/repertoire/import",
        &pro.secret,
        Some(json!({"commandKey": "rep-imp-1", "side": "w", "pgn": pgn})),
    )
    .await;
    assert_eq!(st_imp, StatusCode::CREATED, "{imp_body}");
    assert_eq!(imp_body["imported"], 4); // e4, Nf3, Bc4, Bb5

    // Verify OwnLine exposures were recorded for imported repertoire positions.
    let after_e4_e5 = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    let mut tx_ex = pool.begin().await.unwrap();
    assert!(
        !is_unseen(
            &mut tx_ex,
            &pro.principal_id,
            Some(&position_key(after_e4_e5).unwrap())
        )
        .await
        .unwrap()
    );
    let src_kind: String = sqlx::query_scalar(
        "SELECT source FROM c2gm.exposures WHERE principal_id = $1 AND position_key = $2 LIMIT 1",
    )
    .bind(&pro.principal_id)
    .bind(position_key(after_e4_e5).unwrap())
    .fetch_one(&mut *tx_ex)
    .await
    .unwrap();
    assert_eq!(src_kind, "OWN_LINE");
    tx_ex.commit().await.unwrap();

    // GET /api/repertoire/proposals returns grouped active own moves & records OWN_LINE exposures.
    let (st_prop, prop_body) = req(
        &app,
        Method::GET,
        "/api/repertoire/proposals?side=w",
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_prop, StatusCode::OK, "{prop_body}");
    assert!(prop_body["proposals"].as_array().unwrap().len() >= 3);

    // Manual add & delete round-trip.
    let (st_put, put_mv) = req(
        &app,
        Method::PUT,
        "/api/repertoire/moves",
        &pro.secret,
        Some(json!({"side": "w", "rootFen": after_e4_e5, "moveUci": "f2f4"})),
    )
    .await;
    assert_eq!(st_put, StatusCode::CREATED, "{put_mv}");
    let mv_id = put_mv["moveId"].as_str().unwrap();
    let (st_del, _) = req(
        &app,
        Method::DELETE,
        &format!("/api/repertoire/moves/{mv_id}"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_del, StatusCode::NO_CONTENT);

    // 3. Free user denied recall -> 402 PAYMENT_REQUIRED.
    let (st_free_put, _) = req(
        &app,
        Method::PUT,
        "/api/repertoire/moves",
        &free.secret,
        Some(json!({"side": "w", "rootFen": START_FEN, "moveUci": "e2e4"})),
    )
    .await;
    assert_eq!(st_free_put, StatusCode::CREATED);
    let (st_free_rec, _) = req(
        &app,
        Method::POST,
        "/api/repertoire/recall",
        &free.secret,
        Some(json!({"commandKey": "rec-free", "side": "w", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_free_rec, StatusCode::PAYMENT_REQUIRED);

    // 4. PRO user starts recall on startpos (repertoire move = `e2e4`):
    // (a) Plays repertoire move `e2e4` -> FULL, no recallSoundness needed.
    let (st_r1, r1_body) = req(
        &app,
        Method::POST,
        "/api/repertoire/recall",
        &pro.secret,
        Some(json!({
            "commandKey": "rec-1",
            "side": "w",
            "positionKey": START_FEN,
            "mode": "STANDARD"
        })),
    )
    .await;
    assert_eq!(st_r1, StatusCode::CREATED, "{r1_body}");
    let rid1 = r1_body["runId"].as_str().unwrap();
    let pos1 = r1_body["position"]["positionId"].as_str().unwrap();
    let (st_s1, s1_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{rid1}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-rep-ok",
            "idempotencyKey": "k-rep-ok",
            "expectedPreviousSubmissionId": null,
            "snapshot": recall_snapshot(rid1, pos1, "STANDARD", "e2e4"),
        })),
    )
    .await;
    assert_eq!(st_s1, StatusCode::OK, "{s1_body}");
    let iv1: ImmediateReviewView = serde_json::from_value({
        let mut obj = s1_body;
        obj.as_object_mut().unwrap().remove("stage");
        obj
    })
    .unwrap();
    assert_eq!(format!("{:?}", iv1.decision), "Full");
    assert!(iv1.recall_soundness.is_none());

    // (b) Off-repertoire SOUND move `d2d4` -> NOT_YET, explanation = "Not your repertoire move.", recallSoundness = SOUND (cpLoss = 5)!
    let (st_r2, r2_body) = req(
        &app,
        Method::POST,
        "/api/repertoire/recall",
        &pro.secret,
        Some(json!({
            "commandKey": "rec-2",
            "side": "w",
            "positionKey": START_FEN,
            "mode": "STANDARD"
        })),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CREATED, "{r2_body}");
    let rid2 = r2_body["runId"].as_str().unwrap();
    let pos2 = r2_body["position"]["positionId"].as_str().unwrap();
    let (st_s2, s2_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{rid2}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-rep-sound",
            "idempotencyKey": "k-rep-sound",
            "expectedPreviousSubmissionId": null,
            "snapshot": recall_snapshot(rid2, pos2, "STANDARD", "d2d4"),
        })),
    )
    .await;
    assert_eq!(st_s2, StatusCode::OK, "{s2_body}");
    assert_eq!(s2_body["decision"], "NOT_YET");
    assert_eq!(s2_body["explanation"], "Not your repertoire move.");
    assert_eq!(s2_body["recallSoundness"]["evaluatedMoveUci"], "d2d4");
    assert_eq!(s2_body["recallSoundness"]["assessment"], "SOUND");
    assert_eq!(s2_body["recallSoundness"]["cpLoss"], 5);

    // Receipt also carries `recallSoundness`.
    let (st_rc2, rc2_body) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{rid2}/receipt"),
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_rc2, StatusCode::OK, "{rc2_body}");
    let rc2: ReceiptView = serde_json::from_value({
        let mut obj = rc2_body;
        obj.as_object_mut().unwrap().remove("stage");
        obj
    })
    .unwrap();
    let rs = rc2.recall_soundness.expect("receipt has recallSoundness");
    assert_eq!(rs.assessment, RecallSoundnessStatus::Sound);
    assert_eq!(rs.evaluated_move_uci, "d2d4");

    // (c) Off-repertoire UNSOUND move `h2h4` -> NOT_YET, "Not your repertoire move.", recallSoundness = UNSOUND (cpLoss = 225)!
    let (st_r3, r3_body) = req(
        &app,
        Method::POST,
        "/api/repertoire/recall",
        &pro.secret,
        Some(json!({
            "commandKey": "rec-3",
            "side": "w",
            "positionKey": START_FEN,
            "mode": "STANDARD"
        })),
    )
    .await;
    assert_eq!(st_r3, StatusCode::CREATED, "{r3_body}");
    let rid3 = r3_body["runId"].as_str().unwrap();
    let pos3 = r3_body["position"]["positionId"].as_str().unwrap();
    let (st_s3, s3_body) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{rid3}/submissions"),
        &pro.secret,
        Some(json!({
            "submissionId": "sub-rep-unsound",
            "idempotencyKey": "k-rep-unsound",
            "expectedPreviousSubmissionId": null,
            "snapshot": recall_snapshot(rid3, pos3, "STANDARD", "h2h4"),
        })),
    )
    .await;
    assert_eq!(st_s3, StatusCode::OK, "{s3_body}");
    assert_eq!(s3_body["decision"], "NOT_YET");
    assert_eq!(s3_body["explanation"], "Not your repertoire move.");
    assert_eq!(s3_body["recallSoundness"]["assessment"], "UNSOUND");
    assert_eq!(s3_body["recallSoundness"]["cpLoss"], 225);

    // 5. Depth before departure (`T-030-05`):
    // Game where White plays e4, e5, Nf3, Nc6, Bc4 (not Bb5 at ply 4! -> 2 White moves match [e4, Nf3], departs on 3rd move? Wait: 3. Bc4 is NOT at after_e4_e5, check ply 4 FEN! Only e4 (move 1) & Nf3 (move 2) match White's repertoire, then White plays d2d4 on move 3 -> departs at depth 2!).
    // Meanwhile `free` only has `e2e4` on startpos, so free departs after 1 move -> confirms NO global opening book!
    // e4 (rep), e5, Nf3 (rep), Nc6, d2d4 (departure on White's 3rd move!) -> depthBeforeDeparture = 2.
    let g_moves = json!(["e2e4", "e7e5", "g1f3", "b8c6", "d2d4"]);
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, player_rating, opponent_rating, time_control, game_result,
           variant, played_at, content_sha256
         ) VALUES(
           'sg-rep-1', $1, 'LICHESS', 'lg-rep-1', $2, $3,
           'w', 1600, 1600, '180+0', '1/2-1/2',
           'STANDARD', clock_timestamp(), $4
         )",
    )
    .bind(&pro.principal_id)
    .bind(START_FEN)
    .bind(&g_moves)
    .bind(MANIFEST_1)
    .execute(&pool)
    .await
    .unwrap();
    let (st_an, an_body) = req(
        &app,
        Method::POST,
        "/api/games/analyze",
        &pro.secret,
        Some(json!({ "sourceGameIds": ["sg-rep-1"] })),
    )
    .await;
    assert_eq!(st_an, StatusCode::ACCEPTED, "{an_body}");

    let step = process_one_game_analysis_step(&pool, &MockGameEval, "gw-rep", 30)
        .await
        .unwrap();
    assert!(matches!(
        step,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));

    let (st_gm, gm_body) = req(
        &app,
        Method::GET,
        "/api/games/sg-rep-1/measures",
        &pro.secret,
        None,
    )
    .await;
    assert_eq!(st_gm, StatusCode::OK, "{gm_body}");
    assert_eq!(gm_body["measures"]["depthBeforeDeparture"], 2);

    // 6. Export + Erasure remove all `repertoire_moves` and `recall_soundness` rows cleanly!
    sqlx::query("INSERT INTO c2gm.erasure_jobs(erasure_id, owner_kind, owner_id, target_account_id, target_principals, state) VALUES('erase-rep','ACCOUNT','acct-rep-pro','acct-rep-pro',$1,'PENDING_DELETE')")
        .bind(json!([pro.principal_id]))
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(process_pending_erasures(&pool, 100).await.unwrap(), 1);
    let left_rm: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.repertoire_moves WHERE principal_id=$1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let left_rs: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.recall_soundness WHERE principal_id=$1")
            .bind(&pro.principal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((left_rm, left_rs), (0, 0));

    drop_db(pool, &db_name).await;
}

#[test]
fn depth_before_departure_uses_own_repertoire_never_opening_book() {
    use chess2gm_api::games::measures::compute_depth_before_departure;
    use std::collections::{BTreeMap, BTreeSet};

    let empty = BTreeMap::new();
    let moves = vec!["e2e4".into(), "e7e5".into(), "g1f3".into(), "b8c6".into()];
    assert_eq!(
        compute_depth_before_departure(START_FEN, &moves, true, &empty).unwrap(),
        None
    );

    let mut rep = BTreeMap::new();
    rep.insert(
        position_key(START_FEN).unwrap(),
        BTreeSet::from(["e2e4".to_owned()]),
    );
    assert_eq!(
        compute_depth_before_departure(START_FEN, &moves, true, &rep).unwrap(),
        Some(1)
    );
    assert_eq!(
        compute_depth_before_departure(START_FEN, &moves, false, &rep).unwrap(),
        Some(0)
    );
    let _ = GameResult::Draw;
}
