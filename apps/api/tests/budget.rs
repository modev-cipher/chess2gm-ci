//! PostgreSQL integration tests for `T-023-10`: global daily engine unit budget across features.
use std::{
    fs,
    future::Future,
    num::NonZeroU32,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    pin::Pin,
    str::FromStr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chess2gm_api::{
    AppState, BillingConfig, GuestConfig, TrustedProxies,
    audit::{
        evaluator::UnavailableAuditAdapter,
        planner::WorkKind,
        supervisor::{WorkerTiming, supervise},
    },
    billing::webhook_verify::{hmac_sha256, unix_now_secs},
    budget::{BudgetFeature, try_spend_pool, try_spend_pool_on_day},
    engine::{manifest::VerifiedEngine, objective::ObjectiveEvaluator, uci::UciPool},
    games::analysis::{
        AnalysisStepOutcome, GamePositionEvaluator, PositionEvalResult, enqueue_game_analysis,
        process_one_game_analysis_step,
    },
    grading::{
        admit::{AdmissionCandidate, admit},
        item_file::{ImportOutcome, ItemDefinitionFile, import_item_file},
        verify::{
            EngineLine, RecordedTranscriptEngine, TranscriptAnalysis, record_verification_and_run,
            reverify_validated_versions,
        },
    },
    identity::CompositeIdentityPort,
    playout::{
        PlayOutConfig,
        opponent::{OpponentTurnOutcome, PlayOutBand, PlayOutOpponent, SelectedReply, TargetBand},
    },
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, StorageError, accounts::HandoffCipher, migrate},
};
use chess2gm_contracts::{ReplayRequest, worker::work_input_sha256};
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::sync::{Barrier, watch};
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const EX1_ROOT: &str = "q3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const FOOLS_MATE_PRE_MATE: &str = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ALT_MANIFEST: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const WEBHOOK_RAW_KEY: &[u8] = b"polar_test_secret_key_32_bytes!!";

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
    sqlx::query("CHECKPOINT").execute(&admin).await.unwrap();
    admin.close().await;
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(bytes);
    format!("{:x}", digest.finalize())
}

fn build_fake_uci_engine() -> (TempDirGuard, VerifiedEngine) {
    let unique = format!(
        "c2gm_budget_uci_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = TempDirGuard(std::env::temp_dir().join(unique));
    fs::create_dir_all(&dir.0).unwrap();

    let script = concat!(
        "#!/bin/sh\n",
        "while IFS= read -r line; do\n",
        "  case \"$line\" in\n",
        "    uci) echo \"id name FakeUCI\"; echo \"uciok\" ;;\n",
        "    isready) echo \"readyok\" ;;\n",
        "    setoption*|ucinewgame|position*) ;;\n",
        "    go*)\n",
        "      echo \"info depth 10 nodes 10000 time 10 score cp 45 pv e2e4\"\n",
        "      echo \"bestmove e2e4\" ;;\n",
        "    quit) exit 0 ;;\n",
        "  esac\n",
        "done\n",
    );
    let nnue_bytes = b"fake-nnue-fixture";
    let binary_path = dir.0.join("fake-uci");
    let nnue_path = dir.0.join("fake.nnue");
    fs::write(&binary_path, script).unwrap();
    fs::write(&nnue_path, nnue_bytes).unwrap();
    let mut perms = fs::metadata(&binary_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&binary_path, perms).unwrap();

    let lock = json!({
        "engine": "FakeUCI",
        "version": "1",
        "target": "test",
        "binary": { "sha256": sha256_hex(script.as_bytes()), "bytes": script.len() },
        "network": { "name": "fake.nnue", "sha256": sha256_hex(nnue_bytes), "bytes": nnue_bytes.len() },
        "uci": { "UCI_Chess960": false, "UCI_ShowWDL": false },
        "budget": { "timeMs": 500, "nodes": 10000, "threads": 1, "hashMiB": 16, "multiPv": 1 }
    })
    .to_string();

    let verified = VerifiedEngine::open_locked_for_test(&binary_path, &lock).unwrap();
    (dir, verified)
}

async fn set_engine_budget(pool: &PgPool, ceiling: u64, with_game_analysis: bool) {
    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.limits.engine_units_per_day = ceiling;
    if with_game_analysis {
        spec.game_analysis = Some(json!({
            "depth": 8,
            "pliesPerPlayerPerDay": 100,
            "pliesGlobalPerDay": 1000,
            "exactMaxLossCp": 15,
            "inaccuracyMaxLossCp": 50,
            "mistakeMaxLossCp": 150,
            "winningThresholdCp": 200,
            "lowClockSeconds": 30.0
        }));
    }
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "budget test ceiling")
        .await
        .unwrap();
}

async fn current_units_used(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(
           (SELECT units_used FROM c2gm.engine_budget
            WHERE day = (clock_timestamp() AT TIME ZONE 'UTC')::date),
           0
         )",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

fn webhook_secret() -> String {
    format!("whsec_{}", STANDARD.encode(WEBHOOK_RAW_KEY))
}

fn build_app(pool: PgPool, repo: Repository) -> Router {
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::from_key_bytes([9u8; 32]).unwrap(),
        identity: Some(Arc::new(CompositeIdentityPort::new(true))),
        billing: BillingConfig {
            webhook_secret: Some(webhook_secret()),
            default_success_url: Some("https://practice.example/billing/complete".into()),
            port: None,
            product_monthly: Some("prod_monthly_123".into()),
            product_annual: Some("prod_annual_456".into()),
        },
        audit_engine_verified: true,
    })
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers_kv {
        builder = builder.header(*k, *v);
    }
    let body = if let Some(v) = body {
        builder = builder.header("content-type", "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let (parts, bytes_body) = res.into_parts();
    let raw = bytes_body.collect().await.unwrap().to_bytes();
    let parsed = if raw.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&raw).unwrap_or(Value::Null)
    };
    (parts.status, parts.headers, parsed)
}

async fn create_pro_user(app: &Router, subject: &str) -> (String, String) {
    let (_, _, st) = req(
        app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject": subject, "transport": "bearer"})),
    )
    .await;
    let (_, _, done) = req(
        app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st["state"], "token": subject, "transport": "bearer"})),
    )
    .await;
    let secret = done["secret"].as_str().unwrap().to_owned();
    let acct_id = done["accountId"].as_str().unwrap().to_owned();
    let auth = format!("Bearer {secret}");
    let (_, _, sess) = req(
        app,
        Method::GET,
        "/api/session",
        &[("authorization", &auth)],
        None,
    )
    .await;
    let principal_id = sess["principalId"].as_str().unwrap().to_owned();

    let payload = json!({
        "type": "subscription.active",
        "timestamp": "2026-12-10T10:00:00Z",
        "data": {
            "id": format!("sub_{subject}"),
            "customer_id": format!("cust_{subject}"),
            "external_customer_id": acct_id,
            "product_id": "prod_annual_456",
            "status": "active",
            "current_period_end": "2099-12-25T15:00:00Z"
        }
    });
    let ts = unix_now_secs();
    let raw = serde_json::to_vec(&payload).unwrap();
    let wh_id = format!("wh_{subject}");
    let mut signed = format!("{wh_id}.{ts}.").into_bytes();
    signed.extend_from_slice(&raw);
    let sig = format!(
        "v1,{}",
        STANDARD.encode(hmac_sha256(WEBHOOK_RAW_KEY, &signed))
    );
    let ts_str = ts.to_string();
    let wh_req = Request::builder()
        .method(Method::POST)
        .uri("/webhooks/polar")
        .header("content-type", "application/json")
        .header("webhook-id", &wh_id)
        .header("webhook-timestamp", &ts_str)
        .header("webhook-signature", &sig)
        .body(Body::from(raw))
        .unwrap();
    let res = app.clone().oneshot(wh_req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    (auth, principal_id)
}

struct StaticGameEval;

impl GamePositionEvaluator for StaticGameEval {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        _moves: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(PositionEvalResult {
                centipawns_white: Some(25),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

struct MockPlayOutOpponent;

impl PlayOutOpponent for MockPlayOutOpponent {
    fn evaluate_and_reply<'a>(
        &'a self,
        _attempt_id: &'a str,
        _ply: i32,
        fen_after_player: &'a str,
        _player_is_white: bool,
        _target_band: TargetBand,
        _stop_on_changed: bool,
        _cfg: &'a PlayOutConfig,
    ) -> Pin<Box<dyn Future<Output = OpponentTurnOutcome> + Send + 'a>> {
        let next = replay(&ReplayRequest {
            root_fen: fen_after_player.to_owned(),
            moves: vec!["e7e5".to_owned()],
        })
        .map(|r| r.last_legal_fen)
        .unwrap_or_else(|_| fen_after_player.to_owned());
        Box::pin(async move {
            OpponentTurnOutcome::Evaluated {
                player_band_after_move: PlayOutBand::Win,
                reply: Some(SelectedReply {
                    uci: "e7e5".to_owned(),
                    resulting_fen: next,
                    player_band_after: PlayOutBand::Win,
                    engine_banded: true,
                    in_tablebase: false,
                }),
                engine_banded: true,
            }
        })
    }
}

fn capture_snapshot(run_id: &str, position_id: &str) -> Value {
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let mut snapshot: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();
    snapshot["runId"] = json!(run_id);
    snapshot["positionId"] = json!(position_id);
    snapshot
}

fn sample_knight_fork_item() -> ItemDefinitionFile {
    let items_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/items");
    ItemDefinitionFile::parse_json_str(
        &fs::read_to_string(items_dir.join("tactics/knight-fork/sample-knight-fork.json")).unwrap(),
    )
    .unwrap()
}

fn pass_knight_fork_engine() -> RecordedTranscriptEngine {
    RecordedTranscriptEngine {
        analysis: Some(TranscriptAnalysis {
            completed_depth: 12,
            lines: vec![
                EngineLine {
                    uci: "d5c7".into(),
                    centipawns: Some(950),
                    mate_in: None,
                },
                EngineLine {
                    uci: "g1f1".into(),
                    centipawns: Some(-50),
                    mate_in: None,
                },
            ],
        }),
    }
}

fn build_immediate_snapshot(run_id: &str, position_id: &str, mv: &str) -> String {
    let after = replay(&ReplayRequest {
        root_fen: EX1_ROOT.into(),
        moves: vec![mv.into()],
    })
    .unwrap()
    .last_legal_fen;
    json!({
        "schemaVersion": "2.1.0",
        "treeId": "tree-imm",
        "runId": run_id,
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": "SUBMITTED",
        "rootFen": EX1_ROOT,
        "drill": "NEXT_MOVE",
        "history": {"startFen": EX1_ROOT, "moves": [], "completeness": "PARTIAL"},
        "nodes": {
            "root": {
                "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null,
                "declaredEval": null, "strictlyLegal": true, "strictFen": EX1_ROOT,
                "firstCorruptionPly": null, "corruption": null, "children": ["n1"],
                "enteredAtMs": 0, "input": "ROOT"
            },
            "n1": {
                "nodeId": "n1", "parentId": "root", "ply": 1, "mode": "STANDARD", "move": mv,
                "declaredEval": null, "strictlyLegal": true, "strictFen": after,
                "firstCorruptionPly": null, "corruption": null, "children": [],
                "enteredAtMs": 500, "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 500,
        "response": {"kind": "TREE"}
    })
    .to_string()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn engine_budget_ceiling_stops_all_four_call_sites_and_reports_expected_states() {
    let (pool, db_name) = isolated_db("budget_sites").await;
    let (_guard, verified) = build_fake_uci_engine();
    let uci_pool = Arc::new(UciPool::new(verified, NonZeroU32::MIN).unwrap());

    let repo = Repository::new(pool.clone(), 2, 8, 64)
        .unwrap()
        .with_playout_opponent(Arc::new(MockPlayOutOpponent));
    let manifest_sha = uci_pool.manifest_sha256().to_owned();
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2)")
        .bind(&manifest_sha)
        .bind(uci_pool.descriptor())
        .execute(&pool)
        .await
        .unwrap();

    let app = build_app(pool.clone(), repo.clone());
    let (auth, principal_id) = create_pro_user(&app, "budget-pro-1").await;

    // 1. Audit objective evaluator: ceiling 0 stops before engine search, unit stays PENDING,
    //    GET /api/jobs/{jobId} returns "WAITING_FOR_BUDGET".
    set_engine_budget(&pool, 0, true).await;
    let snapshot = capture_snapshot("run-audit-b1", "pos-audit-b1");
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status)
         VALUES('pos-audit-b1',$1,$2,'{}'::jsonb,'SYNTHETIC')",
    )
    .bind(snapshot["rootFen"].as_str().unwrap())
    .bind(&snapshot["history"])
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(run_id,principal_id,position_id,mode,drill,analysis_origin)
         VALUES('run-audit-b1',$1,'pos-audit-b1',$2,$3,'FIRST_EXPOSURE')",
    )
    .bind(&principal_id)
    .bind(snapshot["mode"].as_str().unwrap())
    .bind(snapshot["drill"].as_str().unwrap())
    .execute(&pool)
    .await
    .unwrap();

    let accepted = repo
        .accept_submission(
            &principal_id,
            "sub-audit-b1",
            "ik-audit-b1",
            &manifest_sha,
            &snapshot.to_string(),
        )
        .await
        .unwrap();

    let (stop_tx, stop_rx) = watch::channel(false);
    let objective = ObjectiveEvaluator::new(pool.clone(), uci_pool.clone());
    let worker = tokio::spawn(supervise(
        pool.clone(),
        1,
        WorkerTiming::new(3, Duration::from_millis(20)).unwrap(),
        objective,
        UnavailableAuditAdapter,
        stop_rx,
    ));

    let waiting_body = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let (status, _, body) = req(
                &app,
                Method::GET,
                &format!("/api/jobs/{}", accepted.job_id),
                &[("authorization", &auth)],
                None,
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            if body["state"] == "WAITING_FOR_BUDGET" {
                break body;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("audit job did not enter WAITING_FOR_BUDGET");
    assert_eq!(waiting_body["state"], "WAITING_FOR_BUDGET");

    let (job_state, job_attempts, job_last_error): (String, i32, Option<String>) =
        sqlx::query_as("SELECT state, attempts, last_error FROM c2gm.audit_jobs WHERE job_id = $1")
            .bind(&accepted.job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(job_state, "QUEUED");
    assert_eq!(job_attempts, 0);
    assert_eq!(job_last_error.as_deref(), Some("WAITING_FOR_BUDGET"));

    let pending_units: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.work_units
         WHERE job_id = $1 AND kind = 'ENTERED_NODE' AND state = 'PENDING' AND result IS NULL",
    )
    .bind(&accepted.job_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(pending_units >= 1);
    assert_eq!(current_units_used(&pool).await, 0);

    // Raise ceiling to 2 (snapshots-v2[0] has 2 legal nodes: root + n1) and make job immediately claimable -> audit work completes!
    set_engine_budget(&pool, 2, true).await;
    sqlx::query("UPDATE c2gm.audit_jobs SET available_at = clock_timestamp() WHERE job_id = $1")
        .bind(&accepted.job_id)
        .execute(&pool)
        .await
        .unwrap();

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let done_units: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM c2gm.work_units
                 WHERE job_id = $1 AND kind = 'ENTERED_NODE' AND state = 'COMPLETE'",
            )
            .bind(&accepted.job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
            let jstate: String =
                sqlx::query_scalar("SELECT state FROM c2gm.audit_jobs WHERE job_id = $1")
                    .bind(&accepted.job_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            if done_units >= 2 && jstate != "QUEUED" && jstate != "RUNNING" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("audit job did not finish once budget increased");

    stop_tx.send_replace(true);
    worker.await.unwrap();
    assert_eq!(current_units_used(&pool).await, 2);

    // 2. Game analysis: raise ceiling from 2 -> 3, enqueue a 4-ply game, evaluate ply 0 then hit WAITING_FOR_BUDGET.
    set_engine_budget(&pool, 3, true).await;
    let moves = json!(["e2e4", "e7e5", "g1f3", "b8c6"]);
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, game_result, variant, content_sha256
         ) VALUES ('sg-b1', $1, 'LICHESS', 'up-b1', $2, $3, 'w', '1-0', 'STANDARD', $4)",
    )
    .bind(&principal_id)
    .bind(START_FEN)
    .bind(&moves)
    .bind("c".repeat(64))
    .execute(&pool)
    .await
    .unwrap();

    let jobs = enqueue_game_analysis(&pool, &principal_id, &["sg-b1".into()], &manifest_sha, 10)
        .await
        .unwrap();
    let step = process_one_game_analysis_step(&pool, &StaticGameEval, "ga-worker-1", 30)
        .await
        .unwrap();
    assert!(matches!(step, AnalysisStepOutcome::OverBudgetWaiting));
    assert_eq!(current_units_used(&pool).await, 3);

    let (ga_state, ga_plies_done): (String, i32) =
        sqlx::query_as("SELECT state, plies_done FROM c2gm.game_analysis_jobs WHERE job_id = $1")
            .bind(&jobs[0].job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ga_state, "WAITING_FOR_BUDGET");
    assert_eq!(ga_plies_done, 1);

    // 3. Playout move route: ceiling is exhausted (2 == 2), so non-terminal playout move returns 429 + Retry-After,
    //    without corrupting attempt state, while terminal move succeeds with 0 units spent.
    let key = position_key(START_FEN).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('pos-po-1',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "PARTIAL"}))
    .bind(key)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('item-po-1','TRAINING',NULL,'{}'::jsonb,'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
           'ex-po-1','pos-po-1',$1,'VALIDATED',$2,
           'item-po-1',1,'TACTICS','PIN','FLUENCY','PREPARED_SOLUTION','IMMEDIATE',
           'PLAY_OUT','MOVE_SEQUENCE',2,'SAME_THEME',false,'NEXT_MOVE',$3
         )",
    )
    .bind(json!({"moves": ["e2e4"]}))
    .bind(VERIFY_SHA)
    .bind(json!({"question": "Play out from start", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
           purpose,review_policy,counts_toward_mastery
         ) VALUES('run-po-1',$1,'pos-po-1','ex-po-1','STANDARD','NEXT_MOVE','FIRST_EXPOSURE','PRACTICE','IMMEDIATE',true)",
    )
    .bind(&principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (start_status, _, start_body) = req(
        &app,
        Method::POST,
        "/api/runs/run-po-1/playout",
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-start-1"})),
    )
    .await;
    assert_eq!(start_status, StatusCode::CREATED, "{start_body}");
    let attempt_id = start_body["attemptId"].as_str().unwrap().to_owned();

    let (move_status, move_headers, move_body) = req(
        &app,
        Method::POST,
        &format!("/api/playouts/{attempt_id}/moves"),
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-mv-1", "move": "e2e4"})),
    )
    .await;
    assert_eq!(move_status, StatusCode::TOO_MANY_REQUESTS, "{move_body}");
    assert_eq!(move_body["error"]["code"], "ENGINE_BUDGET_EXHAUSTED");
    assert_eq!(move_body["error"]["retryable"], true);
    let retry_after: u64 = move_headers
        .get("retry-after")
        .expect("Retry-After header required")
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(retry_after >= 1);

    let (att_state, att_ply, att_turn): (String, i32, bool) = sqlx::query_as(
        "SELECT state, current_ply, player_turn FROM c2gm.playout_attempts WHERE attempt_id = $1",
    )
    .bind(&attempt_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(att_state, "ACTIVE");
    assert_eq!(att_ply, 0);
    assert!(att_turn);
    let po_move_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.playout_moves WHERE attempt_id = $1")
            .bind(&attempt_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(po_move_count, 0);

    // Terminal move in PLAY_OUT bypasses engine and budget completely.
    let mate_key = position_key(FOOLS_MATE_PRE_MATE).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('pos-po-mate',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(FOOLS_MATE_PRE_MATE)
    .bind(json!({"startFen": FOOLS_MATE_PRE_MATE, "moves": [], "completeness": "PARTIAL"}))
    .bind(mate_key)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('item-po-mate','TRAINING',NULL,'{}'::jsonb,'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
           'ex-po-mate','pos-po-mate',$1,'VALIDATED',$2,
           'item-po-mate',1,'TACTICS','MATE','FLUENCY','PREPARED_SOLUTION','IMMEDIATE',
           'PLAY_OUT','MOVE_SEQUENCE',2,'SAME_THEME',false,'PLAY_OUT',$3
         )",
    )
    .bind(json!({"moves": ["d8h4"]}))
    .bind(VERIFY_SHA)
    .bind(json!({"question": "Find checkmate", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
           purpose,review_policy,counts_toward_mastery
         ) VALUES('run-po-mate',$1,'pos-po-mate','ex-po-mate','STANDARD','PLAY_OUT','FIRST_EXPOSURE','PRACTICE','IMMEDIATE',true)",
    )
    .bind(&principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (term_start_status, _, term_start_body) = req(
        &app,
        Method::POST,
        "/api/runs/run-po-mate/playout",
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-start-mate"})),
    )
    .await;
    assert_eq!(term_start_status, StatusCode::CREATED, "{term_start_body}");
    let mate_attempt_id = term_start_body["attemptId"].as_str().unwrap();

    let (term_mv_status, _, term_mv_body) = req(
        &app,
        Method::POST,
        &format!("/api/playouts/{mate_attempt_id}/moves"),
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-mv-mate", "move": "d8h4"})),
    )
    .await;
    assert_eq!(term_mv_status, StatusCode::OK, "{term_mv_body}");
    assert_eq!(current_units_used(&pool).await, 3);

    // 4. `items verify` (`record_verification_and_run` and `reverify_validated_versions`): stops when budget is exhausted.
    let item = sample_knight_fork_item();
    let ImportOutcome::InsertedDraft {
        exercise_version_id,
        ..
    } = import_item_file(&pool, &item).await.unwrap()
    else {
        panic!("expected imported item draft");
    };
    let verify_engine = pass_knight_fork_engine();
    let err = record_verification_and_run(
        &pool,
        &verify_engine,
        &item,
        &exercise_version_id,
        &manifest_sha,
        12,
        100,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, StorageError::EngineBudgetExhausted { .. }));

    let ver_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.key_verifications WHERE exercise_version_id = $1",
    )
    .bind(&exercise_version_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ver_rows, 0);
    assert_eq!(current_units_used(&pool).await, 3);

    uci_pool.shutdown().await;
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn interactive_reads_and_keyed_inline_commits_continue_when_budget_zero() {
    let (pool, db_name) = isolated_db("budget_zero_interactive").await;
    set_engine_budget(&pool, 0, true).await;

    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    let app = build_app(pool.clone(), repo.clone());
    let guest = repo.create_guest(7).await.unwrap();
    let auth = format!("Bearer {}", guest.secret);

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}'::jsonb)",
    )
    .bind(VERIFY_SHA)
    .execute(&pool)
    .await
    .unwrap();

    let key = position_key(EX1_ROOT).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('pos-zero-imm',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(EX1_ROOT)
    .bind(json!({"startFen": EX1_ROOT, "moves": [], "completeness": "PARTIAL"}))
    .bind(key)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('item-zero-imm','TRAINING',NULL,'{}'::jsonb,'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
           'ex-zero-imm','pos-zero-imm',$1,'VALIDATED',$2,
           'item-zero-imm',1,'TACTICS','FORK','FLUENCY','PREPARED_SOLUTION','IMMEDIATE',
           'SINGLE','ONE_PLY',2,'SAME_THEME',false,'NEXT_MOVE',$3
         )",
    )
    .bind(json!({
        "kind": "PREPARED_SOLUTION",
        "move": "d5c7",
        "keyReply": null,
        "verification": {
            "verificationId": "kv-zero-imm",
            "manifestSha256": VERIFY_SHA,
            "depth": 12,
            "marginCp": 100,
            "readings": []
        },
        "explanation": "Knight fork."
    }))
    .bind(VERIFY_SHA)
    .bind(json!({"question": "Find the fork", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
           purpose,review_policy,counts_toward_mastery
         ) VALUES('run-zero-imm',$1,'pos-zero-imm','ex-zero-imm','STANDARD','NEXT_MOVE','FIRST_EXPOSURE','PRACTICE','IMMEDIATE',true)",
    )
    .bind(&guest.principal_id)
    .execute(&pool)
    .await
    .unwrap();

    // Interactive reads remain 200 OK even when engineUnitsPerDay == 0.
    let (games_status, _, _) = req(
        &app,
        Method::GET,
        "/api/games",
        &[("authorization", &auth)],
        None,
    )
    .await;
    assert_eq!(games_status, StatusCode::OK);

    let (review_status, _, _) = req(
        &app,
        Method::GET,
        "/api/runs/run-zero-imm/review",
        &[("authorization", &auth)],
        None,
    )
    .await;
    assert_eq!(review_status, StatusCode::OK);

    // Keyed inline commit succeeds with 0 engine units spent.
    let snapshot = build_immediate_snapshot("run-zero-imm", "pos-zero-imm", "d5c7");
    let (sub_status, _, sub_body) = req(
        &app,
        Method::POST,
        "/api/runs/run-zero-imm/submissions",
        &[("authorization", &auth)],
        Some(json!({
            "submissionId": "sub-zero-imm",
            "idempotencyKey": "ik-zero-imm",
            "expectedPreviousSubmissionId": null,
            "snapshot": snapshot
        })),
    )
    .await;
    assert_eq!(sub_status, StatusCode::OK, "{sub_body}");
    assert_eq!(sub_body["stage"], "IMMEDIATE_REVIEW");
    assert_eq!(sub_body["resolutionOutcome"], "INITIAL_SUCCESS");
    assert_eq!(current_units_used(&pool).await, 0);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_spending_across_parallel_tasks_never_overspends() {
    let (pool, db_name) = isolated_db("budget_concurrent").await;
    set_engine_budget(&pool, 7, false).await;

    let task_count = 20usize;
    let barrier = Arc::new(Barrier::new(task_count));
    let mut handles = Vec::with_capacity(task_count);

    for _ in 0..task_count {
        let p = pool.clone();
        let b = barrier.clone();
        handles.push(tokio::spawn(async move {
            b.wait().await;
            try_spend_pool(&p, BudgetFeature::AuditObjective, 1)
                .await
                .unwrap()
        }));
    }

    let mut successes = 0usize;
    let mut refusals = 0usize;
    for handle in handles {
        if handle.await.unwrap() {
            successes += 1;
        } else {
            refusals += 1;
        }
    }

    assert_eq!(successes, 7);
    assert_eq!(refusals, 13);
    assert_eq!(current_units_used(&pool).await, 7);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn utc_day_rollover_resets_spent_units_to_zero() {
    let (pool, db_name) = isolated_db("budget_rollover").await;
    set_engine_budget(&pool, 3, false).await;

    for _ in 0..3 {
        assert!(
            try_spend_pool_on_day(&pool, BudgetFeature::AuditObjective, 1, "2026-12-10")
                .await
                .unwrap()
        );
    }
    assert!(
        !try_spend_pool_on_day(&pool, BudgetFeature::AuditObjective, 1, "2026-12-10")
            .await
            .unwrap()
    );

    // Next UTC day starts fresh at 0.
    for _ in 0..3 {
        assert!(
            try_spend_pool_on_day(&pool, BudgetFeature::PlayOut, 1, "2026-12-11")
                .await
                .unwrap()
        );
    }
    assert!(
        !try_spend_pool_on_day(&pool, BudgetFeature::PlayOut, 1, "2026-12-11")
            .await
            .unwrap()
    );

    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT day::text, units_used FROM c2gm.engine_budget ORDER BY day ASC")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![("2026-12-10".to_owned(), 3), ("2026-12-11".to_owned(), 3)]
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn objective_evaluator_cache_hit_and_terminal_positions_cost_zero_units() {
    use chess2gm_api::audit::evaluator::{
        EvaluationContext, Evaluator, UnitResult, WorkAssignment,
    };

    let (pool, db_name) = isolated_db("budget_cache_hit").await;
    set_engine_budget(&pool, 1, false).await;

    let (_guard, verified) = build_fake_uci_engine();
    let repo = Repository::new(pool.clone(), 2, 4, 64).unwrap();
    assert!(repo.register_engine_manifest(&verified).await.unwrap());
    let uci_pool = Arc::new(UciPool::new(verified, NonZeroU32::MIN).unwrap());
    let evaluator = ObjectiveEvaluator::new(pool.clone(), uci_pool.clone());

    let fen_after_e4 = replay(&ReplayRequest {
        root_fen: START_FEN.into(),
        moves: vec!["e2e4".into()],
    })
    .unwrap()
    .last_legal_fen;

    let make_unit = |root_fen: &str, moves: Vec<&str>, fen: &str, unit_id: &str| {
        let descriptor = json!({
            "kind": "ENTERED_NODE",
            "evaluatorManifestSha256": uci_pool.manifest_sha256(),
            "nodeId": "n1",
            "history": {"startFen": START_FEN, "moves": ["e2e4"], "completeness": "COMPLETE"},
            "rootFen": root_fen,
            "movesFromRoot": moves,
            "fen": fen,
            "rulesVersion": "cozy-chess/0.3.4+c2gm-legality/1",
            "budget": uci_pool.descriptor()["budget"],
        });
        let identity = json!({
            "schemaVersion": "2.0.0",
            "jobId": "job-cache",
            "workUnitId": unit_id,
            "submissionId": "sub-cache",
            "coverageKey": unit_id,
            "inputSha256": "a".repeat(64),
            "workInputSha256": work_input_sha256(&descriptor.to_string()).unwrap(),
            "evaluatorManifestSha256": uci_pool.manifest_sha256(),
            "leaseToken": 1,
        });
        WorkAssignment::new(WorkKind::EnteredNode, descriptor, identity)
    };

    let (_stop_tx, stop_rx) = watch::channel(false);
    let unit1 = make_unit(&fen_after_e4, vec![], &fen_after_e4, "u1");
    let res1 = evaluator
        .evaluate(
            &unit1,
            EvaluationContext {
                snapshot: &json!({}),
                exercise: None,
                prior: &[],
            },
            stop_rx.clone(),
        )
        .await
        .unwrap();
    let res1_label = match &res1 {
        UnitResult::Objective(_) => "Objective".to_owned(),
        UnitResult::ObjectiveWithDraw { .. } => "ObjectiveWithDraw".to_owned(),
        UnitResult::Assessment(_) => "Assessment".to_owned(),
        UnitResult::Failed(code) => format!("Failed({code})"),
        UnitResult::WaitingForBudget => "WaitingForBudget".to_owned(),
    };
    assert!(
        matches!(res1, UnitResult::ObjectiveWithDraw { .. }),
        "expected ObjectiveWithDraw on res1, got {res1_label}"
    );
    assert_eq!(current_units_used(&pool).await, 1);

    // Budget ceiling `1` is now exhausted, yet cached evaluation STILL succeeds with 0 units spent.
    let unit2 = make_unit(&fen_after_e4, vec![], &fen_after_e4, "u2");
    let res2 = evaluator
        .evaluate(
            &unit2,
            EvaluationContext {
                snapshot: &json!({}),
                exercise: None,
                prior: &[],
            },
            stop_rx.clone(),
        )
        .await
        .unwrap();
    assert!(matches!(res2, UnitResult::ObjectiveWithDraw { .. }));
    assert_eq!(current_units_used(&pool).await, 1);

    // Terminal position also costs 0 units even when budget ceiling is exhausted.
    let mate_fen = replay(&ReplayRequest {
        root_fen: FOOLS_MATE_PRE_MATE.into(),
        moves: vec!["d8h4".into()],
    })
    .unwrap()
    .last_legal_fen;
    let term_desc = json!({
        "kind": "ENTERED_NODE",
        "evaluatorManifestSha256": uci_pool.manifest_sha256(),
        "nodeId": "term",
        "history": {"startFen": FOOLS_MATE_PRE_MATE, "moves": ["d8h4"], "completeness": "COMPLETE"},
        "rootFen": mate_fen,
        "movesFromRoot": [],
        "fen": mate_fen,
        "rulesVersion": "cozy-chess/0.3.4+c2gm-legality/1",
        "budget": uci_pool.descriptor()["budget"],
    });
    let term_id = json!({
        "schemaVersion": "2.0.0",
        "jobId": "job-term",
        "workUnitId": "u-term",
        "submissionId": "sub-term",
        "coverageKey": "u-term",
        "inputSha256": "a".repeat(64),
        "workInputSha256": work_input_sha256(&term_desc.to_string()).unwrap(),
        "evaluatorManifestSha256": uci_pool.manifest_sha256(),
        "leaseToken": 1,
    });
    let term_unit = WorkAssignment::new(WorkKind::EnteredNode, term_desc, term_id);
    let term_res = evaluator
        .evaluate(
            &term_unit,
            EvaluationContext {
                snapshot: &json!({}),
                exercise: None,
                prior: &[],
            },
            stop_rx,
        )
        .await
        .unwrap();
    assert!(matches!(term_res, UnitResult::ObjectiveWithDraw { .. }));
    assert_eq!(current_units_used(&pool).await, 1);

    uci_pool.shutdown().await;
    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn combined_multi_feature_spend_never_exceeds_engine_units_per_day() {
    use chess2gm_api::audit::evaluator::{
        EvaluationContext, Evaluator, UnitResult, WorkAssignment,
    };

    let (pool, db_name) = isolated_db("budget_combined").await;
    set_engine_budget(&pool, 5, true).await;

    let (_guard, verified) = build_fake_uci_engine();
    let manifest_sha = verified.manifest_sha256().to_owned();
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_playout_opponent(Arc::new(MockPlayOutOpponent));
    assert!(repo.register_engine_manifest(&verified).await.unwrap());
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{\"v\":2}'::jsonb)")
        .bind(ALT_MANIFEST)
        .execute(&pool)
        .await
        .unwrap();

    let uci_pool = Arc::new(UciPool::new(verified, NonZeroU32::MIN).unwrap());
    let objective = ObjectiveEvaluator::new(pool.clone(), uci_pool.clone());
    let app = build_app(pool.clone(), repo.clone());
    let (auth, principal_id) = create_pro_user(&app, "budget-combo").await;

    // 1. Spend 1 unit via AuditObjective.
    let fen_after_e4 = replay(&ReplayRequest {
        root_fen: START_FEN.into(),
        moves: vec!["e2e4".into()],
    })
    .unwrap()
    .last_legal_fen;
    let desc = json!({
        "kind": "ENTERED_NODE",
        "evaluatorManifestSha256": manifest_sha,
        "nodeId": "n1",
        "history": {"startFen": START_FEN, "moves": ["e2e4"], "completeness": "COMPLETE"},
        "rootFen": fen_after_e4,
        "movesFromRoot": [],
        "fen": fen_after_e4,
        "rulesVersion": "cozy-chess/0.3.4+c2gm-legality/1",
        "budget": uci_pool.descriptor()["budget"],
    });
    let id_json = json!({
        "schemaVersion": "2.0.0",
        "jobId": "job-combo",
        "workUnitId": "u-combo-1",
        "submissionId": "sub-combo",
        "coverageKey": "u-combo-1",
        "inputSha256": "a".repeat(64),
        "workInputSha256": work_input_sha256(&desc.to_string()).unwrap(),
        "evaluatorManifestSha256": manifest_sha,
        "leaseToken": 1,
    });
    let (_stop_tx, stop_rx) = watch::channel(false);
    let obj_res = objective
        .evaluate(
            &WorkAssignment::new(WorkKind::EnteredNode, desc, id_json),
            EvaluationContext {
                snapshot: &json!({}),
                exercise: None,
                prior: &[],
            },
            stop_rx.clone(),
        )
        .await
        .unwrap();
    assert!(matches!(obj_res, UnitResult::ObjectiveWithDraw { .. }));
    assert_eq!(current_units_used(&pool).await, 1);

    // 2. Spend 2 units via GameAnalysis (1-move game evaluates ply 0 + ply 1).
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, game_result, variant, content_sha256
         ) VALUES ('sg-combo', $1, 'LICHESS', 'up-combo', $2, '[\"e2e4\"]'::jsonb, 'w', '*', 'STANDARD', $3)",
    )
    .bind(&principal_id)
    .bind(START_FEN)
    .bind("d".repeat(64))
    .execute(&pool)
    .await
    .unwrap();
    enqueue_game_analysis(
        &pool,
        &principal_id,
        &["sg-combo".into()],
        &manifest_sha,
        10,
    )
    .await
    .unwrap();
    let step = process_one_game_analysis_step(&pool, &StaticGameEval, "ga-combo", 30)
        .await
        .unwrap();
    assert!(matches!(
        step,
        AnalysisStepOutcome::Progressed {
            completed: true,
            ..
        }
    ));
    assert_eq!(current_units_used(&pool).await, 3);

    // 3. Spend 1 unit via PlayOut move route.
    let key = position_key(START_FEN).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('pos-po-c',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "PARTIAL"}))
    .bind(key)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('item-po-c','TRAINING',NULL,'{}'::jsonb,'SYNTHETIC')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES(
           'ex-po-c','pos-po-c',$1,'VALIDATED',$2,
           'item-po-c',1,'TACTICS','PIN','FLUENCY','PREPARED_SOLUTION','IMMEDIATE',
           'PLAY_OUT','MOVE_SEQUENCE',2,'SAME_THEME',false,'NEXT_MOVE',$3
         )",
    )
    .bind(json!({"moves": ["e2e4"]}))
    .bind(VERIFY_SHA)
    .bind(json!({"question": "Play out combo", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.runs(
           run_id,principal_id,position_id,exercise_version_id,mode,drill,analysis_origin,
           purpose,review_policy,counts_toward_mastery
         ) VALUES('run-po-c',$1,'pos-po-c','ex-po-c','STANDARD','NEXT_MOVE','FIRST_EXPOSURE','PRACTICE','IMMEDIATE',true)",
    )
    .bind(&principal_id)
    .execute(&pool)
    .await
    .unwrap();

    let (st_po_start, _, po_start_body) = req(
        &app,
        Method::POST,
        "/api/runs/run-po-c/playout",
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-c-start"})),
    )
    .await;
    assert_eq!(st_po_start, StatusCode::CREATED);
    let po_attempt_id = po_start_body["attemptId"].as_str().unwrap();

    let (st_po_mv, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/playouts/{po_attempt_id}/moves"),
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-c-mv-1", "move": "e2e4"})),
    )
    .await;
    assert_eq!(st_po_mv, StatusCode::OK);
    assert_eq!(current_units_used(&pool).await, 4);

    // 4. Spend 1 unit via `items verify` (hits exact global ceiling 5/5).
    let item = sample_knight_fork_item();
    let ImportOutcome::InsertedDraft {
        exercise_version_id,
        ..
    } = import_item_file(&pool, &item).await.unwrap()
    else {
        panic!("expected imported item draft");
    };
    let verify_engine = pass_knight_fork_engine();
    record_verification_and_run(
        &pool,
        &verify_engine,
        &item,
        &exercise_version_id,
        &manifest_sha,
        12,
        100,
    )
    .await
    .unwrap();
    assert_eq!(current_units_used(&pool).await, 5);

    // 5. Ceiling reached: any subsequent attempt across AuditObjective, PlayOut, or reverify is refused.
    let fen_after_d4 = replay(&ReplayRequest {
        root_fen: START_FEN.into(),
        moves: vec!["d2d4".into()],
    })
    .unwrap()
    .last_legal_fen;
    let desc2 = json!({
        "kind": "ENTERED_NODE",
        "evaluatorManifestSha256": manifest_sha,
        "nodeId": "n2",
        "history": {"startFen": START_FEN, "moves": ["d2d4"], "completeness": "COMPLETE"},
        "rootFen": fen_after_d4,
        "movesFromRoot": [],
        "fen": fen_after_d4,
        "rulesVersion": "cozy-chess/0.3.4+c2gm-legality/1",
        "budget": uci_pool.descriptor()["budget"],
    });
    let id2 = json!({
        "schemaVersion": "2.0.0",
        "jobId": "job-combo",
        "workUnitId": "u-combo-2",
        "submissionId": "sub-combo",
        "coverageKey": "u-combo-2",
        "inputSha256": "a".repeat(64),
        "workInputSha256": work_input_sha256(&desc2.to_string()).unwrap(),
        "evaluatorManifestSha256": manifest_sha,
        "leaseToken": 1,
    });
    let refused_obj = objective
        .evaluate(
            &WorkAssignment::new(WorkKind::EnteredNode, desc2, id2),
            EvaluationContext {
                snapshot: &json!({}),
                exercise: None,
                prior: &[],
            },
            stop_rx,
        )
        .await
        .unwrap();
    assert!(matches!(refused_obj, UnitResult::WaitingForBudget));

    let (refused_po_status, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/playouts/{po_attempt_id}/moves"),
        &[("authorization", &auth)],
        Some(json!({"commandKey": "po-c-mv-2", "move": "g1f3"})),
    )
    .await;
    assert_eq!(refused_po_status, StatusCode::TOO_MANY_REQUESTS);

    let refused_verify = record_verification_and_run(
        &pool,
        &verify_engine,
        &item,
        &exercise_version_id,
        ALT_MANIFEST,
        12,
        100,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        refused_verify,
        StorageError::EngineBudgetExhausted { .. }
    ));

    let mut tx = pool.begin().await.unwrap();
    let adm = admit(
        &mut tx,
        AdmissionCandidate {
            item: &item,
            target_version_id: "budget-combo-validated-v2",
            caller_principal_id: None,
            repertoire_digest: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(adm.status, "VALIDATED");
    tx.commit().await.unwrap();

    let err_reverify = reverify_validated_versions(&pool, &verify_engine, ALT_MANIFEST, 12, 100)
        .await
        .unwrap_err();
    assert!(matches!(
        err_reverify,
        StorageError::EngineBudgetExhausted { .. }
    ));

    let total_sum: i64 =
        sqlx::query_scalar("SELECT COALESCE(sum(units_used), 0)::bigint FROM c2gm.engine_budget")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(total_sum, 5);

    uci_pool.shutdown().await;
    drop_db(pool, &db_name).await;
}
