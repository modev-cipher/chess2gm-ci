//! Unit and PostgreSQL integration tests for `T-023-05`: structured, redacted logs and metrics.
use std::{
    fs,
    net::SocketAddr,
    num::NonZeroU32,
    str::FromStr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, BillingConfig, GuestConfig, LogRedactor, MemoryLogSink, MetricsRegistry,
    ObserveHandle, TrustedProxies,
    audit::{
        evaluator::{EvaluationContext, EvaluationFailure, Evaluator, UnitResult, WorkAssignment},
        planner::WorkKind,
        supervisor::{WorkerTiming, supervise_with_observe},
    },
    budget::{BudgetFeature, try_spend_pool},
    engine::{manifest::VerifiedEngine, uci::UciPool},
    format_panic_log_line, metrics_router,
    observe::MAX_LOG_LINE_BYTES,
    router_with_observe,
    settings::{self, SettingsSpec},
    storage::{Repository, accounts::HandoffCipher, migrate},
};

const LEGALITY_RULES_VERSION: &str = "cozy-chess/0.3.4+c2gm-legality/1";
use chess2gm_contracts::{
    ReplayRequest,
    evidence::{EvidenceVersion, ObjectiveScoreV2, SafeInt, ScoreBound, ScorePerspective},
    worker::{AchievedSearch, WorkerResultV2, WorkerStatus},
};
use chess2gm_domain::replay;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::sync::watch;
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const CUSTOM_FEN: &str = "q3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const MARKER_FREE_TEXT: &str = "SECRET_FREE_TEXT_MARKER_9911";
const MARKER_HANDLE: &str = "secret_lichess_handle_8822";
const MARKER_CLIENT_IP: &str = "203.0.113.77";
const MARKER_BEARER: &str = "SECRET_BEARER_TOKEN_7733";

#[test]
fn panic_formatter_emits_location_only_and_never_includes_payload() {
    let secret_payload = "SENSITIVE_DB_ROW_OR_SNAPSHOT_SECRET_12345";
    let line = format_panic_log_line(Some("apps/api/src/http/drafts.rs"), Some(88), Some(13));
    assert!(line.len() <= MAX_LOG_LINE_BYTES);
    assert!(!line.contains('\n'));
    assert!(!line.contains(secret_payload));

    let parsed: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(parsed["kind"], "panic");
    assert_eq!(parsed["file"], "apps/api/src/http/drafts.rs");
    assert_eq!(parsed["line"], 88);
    assert_eq!(parsed["column"], 13);
    assert!(parsed["ts"].as_str().is_some_and(|s| !s.is_empty()));
    let obj = parsed.as_object().unwrap();
    assert!(!obj.contains_key("payload"));
    assert!(!obj.contains_key("message"));

    let huge_file = format!("/very/long/workspace/{}/main.rs", "dir/".repeat(400));
    let bounded = format_panic_log_line(Some(&huge_file), Some(1), Some(1));
    assert!(bounded.len() <= MAX_LOG_LINE_BYTES);
    let parsed_bounded: Value = serde_json::from_str(&bounded).unwrap();
    assert!(
        parsed_bounded["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("main.rs"))
    );
}

#[tokio::test]
async fn public_router_rejects_metrics_and_metrics_router_serves_prometheus() {
    let sink = Arc::new(MemoryLogSink::new());
    let redactor = LogRedactor::from_key_bytes(&[0x11u8; 32]);
    let metrics = Arc::new(MetricsRegistry::new());
    let observe = Arc::new(ObserveHandle::with_registry(
        sink.clone(),
        redactor,
        metrics.clone(),
    ));

    let public_app = router_with_observe(AppState::default(), observe.clone());
    let metrics_probe = public_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_probe.status(), StatusCode::NOT_FOUND);

    let live_res = public_app
        .oneshot(
            Request::builder()
                .uri("/api/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(live_res.status(), StatusCode::OK);
    assert!(live_res.headers().get("x-request-id").is_some());

    let lines = sink.lines();
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert!(line.len() <= MAX_LOG_LINE_BYTES);
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["kind"], "http_request");
        assert!(v["requestId"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(v["durationMs"].is_u64());
    }

    observe.record_job_outcome("audit", "COMPLETE");
    metrics.record_engine_restart();
    metrics.record_budget_spent(3);
    metrics.record_rate_limit_rejection();

    let metrics_app = metrics_router(metrics, None);
    let res = metrics_app
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers()["content-type"],
        "text/plain; version=0.0.4; charset=utf-8"
    );
    let body =
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(body.contains("chess2gm_http_requests_total"));
    assert!(body.contains("chess2gm_http_request_duration_ms"));
    assert!(body.contains("chess2gm_job_outcomes_total"));
    assert!(body.contains("chess2gm_engine_restarts_total 1"));
    assert!(body.contains("chess2gm_engine_budget_units_spent_total 3"));
    assert!(body.contains("chess2gm_rate_limit_rejections_total 1"));
    assert!(body.contains("chess2gm_audit_queue_depth"));
}

#[cfg(unix)]
#[tokio::test]
async fn uci_pool_records_engine_restart_metric_when_process_exits() {
    use std::os::unix::fs::PermissionsExt;

    let unique = format!(
        "c2gm_obs_uci_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = std::env::temp_dir().join(unique);
    fs::create_dir_all(&dir).unwrap();

    // Exits on the first `go` command, forcing a process replacement on the next call.
    let marker = dir.join("fail-once");
    let script = format!(
        concat!(
            "#!/bin/sh\n",
            "while IFS= read -r line; do\n",
            "  case \"$line\" in\n",
            "    uci) echo \"id name FakeUCI\"; echo \"uciok\" ;;\n",
            "    isready) echo \"readyok\" ;;\n",
            "    setoption*|ucinewgame|position*) ;;\n",
            "    go*)\n",
            "      if [ ! -f \"{marker}\" ]; then\n",
            "        touch \"{marker}\"\n",
            "        exit 1\n",
            "      fi\n",
            "      echo \"info depth 8 score cp 20 pv e2e4\"\n",
            "      echo \"bestmove e2e4\" ;;\n",
            "    quit) exit 0 ;;\n",
            "  esac\n",
            "done\n",
        ),
        marker = marker.display()
    );
    let nnue_bytes = b"fake-nnue-obs";
    let binary_path = dir.join("fake-uci");
    let nnue_path = dir.join("fake.nnue");
    fs::write(&binary_path, &script).unwrap();
    fs::write(&nnue_path, nnue_bytes).unwrap();
    let mut perms = fs::metadata(&binary_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&binary_path, perms).unwrap();

    let mut sha_bin = Sha256::new();
    sha_bin.update(script.as_bytes());
    let bin_hex = format!("{:x}", sha_bin.finalize());
    let mut sha_nnue = Sha256::new();
    sha_nnue.update(nnue_bytes);
    let nnue_hex = format!("{:x}", sha_nnue.finalize());

    let lock = json!({
        "engine": "FakeUCI",
        "version": "1",
        "target": "test",
        "binary": { "sha256": bin_hex, "bytes": script.len() },
        "network": { "name": "fake.nnue", "sha256": nnue_hex, "bytes": nnue_bytes.len() },
        "uci": { "UCI_Chess960": false, "UCI_ShowWDL": false },
        "budget": { "timeMs": 500, "nodes": 10000, "threads": 1, "hashMiB": 16, "multiPv": 1 }
    })
    .to_string();

    let verified = VerifiedEngine::open_locked_for_test(&binary_path, &lock).unwrap();
    let metrics = Arc::new(MetricsRegistry::new());
    let pool = UciPool::new(verified, NonZeroU32::MIN)
        .unwrap()
        .with_metrics(metrics.clone());
    let (_tx, stop) = watch::channel(false);

    let first = pool
        .evaluate_depth(
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            &[],
            8,
            Duration::from_secs(2),
            stop.clone(),
        )
        .await;
    assert!(first.is_err());

    let second = pool
        .evaluate_depth(
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            &[],
            8,
            Duration::from_secs(2),
            stop,
        )
        .await;
    assert!(second.is_ok());

    let rendered = metrics.render_prometheus(Default::default());
    assert!(rendered.contains("chess2gm_engine_restarts_total 1"));

    pool.shutdown().await;
    let _ = fs::remove_dir_all(&dir);
}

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

struct FixtureAuditEvaluator {
    pool: PgPool,
}

impl Evaluator for FixtureAuditEvaluator {
    async fn evaluate(
        &self,
        unit: &WorkAssignment,
        _context: EvaluationContext<'_>,
        _stop: watch::Receiver<bool>,
    ) -> Result<UnitResult, EvaluationFailure> {
        if !matches!(unit.kind, WorkKind::EnteredNode | WorkKind::RequiredReply) {
            return Ok(UnitResult::Failed("CAPABILITY_UNAVAILABLE"));
        }
        let req = unit.objective_request()?;
        match try_spend_pool(&self.pool, BudgetFeature::AuditObjective, 1).await {
            Ok(true) => {}
            Ok(false) => return Ok(UnitResult::WaitingForBudget),
            Err(_) => return Ok(UnitResult::Failed("BUDGET_UNAVAILABLE")),
        }
        Ok(UnitResult::Objective(WorkerResultV2 {
            schema_version: EvidenceVersion::V2,
            job_id: req.job_id,
            work_unit_id: req.work_unit_id,
            submission_id: req.submission_id,
            input_sha256: req.input_sha256,
            work_input_sha256: req.work_input_sha256,
            evaluator_manifest_sha256: req.evaluator_manifest_sha256,
            lease_token: req.lease_token,
            coverage_key: req.coverage_key,
            status: WorkerStatus::Complete,
            terminal: None,
            score: Some(ObjectiveScoreV2::Cp {
                cp: 42,
                perspective: ScorePerspective::RootSide,
                bound: ScoreBound::Exact,
            }),
            error: None,
            achieved: AchievedSearch {
                nodes: SafeInt::try_from(1_000).unwrap(),
                depth: SafeInt::try_from(10).unwrap(),
                elapsed_ms: SafeInt::try_from(12).unwrap(),
            },
        }))
    }
}

async fn send_req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, Value) {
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
    let mut request = builder.body(body).unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 45000))));
    let res = app.clone().oneshot(request).await.unwrap();
    let (parts, bytes_body) = res.into_parts();
    let raw = bytes_body.collect().await.unwrap().to_bytes();
    let parsed = if raw.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&raw).unwrap_or(Value::Null)
    };
    (parts.status, parts.headers, parsed)
}

fn build_snapshot(run_id: &str, position_id: &str, lifecycle: &str) -> String {
    let after = replay(&ReplayRequest {
        root_fen: CUSTOM_FEN.into(),
        moves: vec!["d5c7".into()],
    })
    .unwrap()
    .last_legal_fen;
    let committed = if lifecycle == "SUBMITTED" {
        json!("n1")
    } else {
        Value::Null
    };
    json!({
        "schemaVersion": "2.1.0",
        "treeId": "tree-obs-1",
        "runId": run_id,
        "positionId": position_id,
        "mode": "STANDARD",
        "lifecycle": lifecycle,
        "rootFen": CUSTOM_FEN,
        "drill": "NEXT_MOVE",
        "history": {"startFen": CUSTOM_FEN, "moves": [], "completeness": "PARTIAL"},
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": CUSTOM_FEN,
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
                "move": "d5c7",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": after,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 500,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": committed,
        "question": null,
        "elapsedMs": 500,
        "response": {"kind": "TREE"},
        "reasonChoiceId": null,
        "freeTextReason": MARKER_FREE_TEXT
    })
    .to_string()
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn full_flow_redacts_secrets_pii_snapshots_and_isolates_metrics() {
    let (pool, db_name) = isolated_db("observability").await;

    let mut spec =
        SettingsSpec::parse_json_str(include_str!("../../../content/settings/current.json"))
            .unwrap();
    spec.limits.guest_create_per_minute = 1;
    spec.limits.engine_units_per_day = 50;
    {
        let mut conn = pool.acquire().await.unwrap();
        settings::apply(&mut conn, &spec, "observability test limits")
            .await
            .unwrap();
    }

    let manifest_sha = "1".repeat(64);
    sqlx::query("INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2)")
        .bind(&manifest_sha)
        .bind(json!({
            "budget": {
                "timeMs": 500,
                "nodes": 10000,
                "threads": 1,
                "hashMiB": 16,
                "multiPv": 1
            }
        }))
        .execute(&pool)
        .await
        .unwrap();

    let custom_key = chess2gm_domain::position_key(CUSTOM_FEN).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('pos-obs-1',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(CUSTOM_FEN)
    .bind(json!({"startFen": CUSTOM_FEN, "moves": [], "completeness": "PARTIAL"}))
    .bind(custom_key)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES('item-obs-1','TRAINING',NULL,'{}'::jsonb,'SYNTHETIC')",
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
           'ex-obs-1','pos-obs-1',$1,'VALIDATED',$2,
           'item-obs-1',1,'TACTICS','FORK','FLUENCY','RUBRIC','STAGED',
           'SINGLE','TREE',2,'SAME_THEME',false,'NEXT_MOVE',$3
         )",
    )
    .bind(json!({"moves": ["d5c7"]}))
    .bind(&manifest_sha)
    .bind(json!({"question": "Find the best move", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
    .execute(&pool)
    .await
    .unwrap();

    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(&manifest_sha)
        .unwrap();

    let sink = Arc::new(MemoryLogSink::new());
    let redactor = LogRedactor::from_key_bytes(&[0x42u8; 32]);
    let observe = Arc::new(ObserveHandle::new(sink.clone(), redactor.clone()));

    let app = router_with_observe(
        AppState {
            database: Some(pool.clone()),
            repository: Some(repo),
            guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
            trusted_proxies: TrustedProxies::from_csv("127.0.0.1").unwrap(),
            handoff_cipher: HandoffCipher::from_key_bytes([9u8; 32]).unwrap(),
            identity: None,
            billing: BillingConfig::default(),
            audit_engine_verified: true,
        },
        observe.clone(),
    );

    // 1. Guest creation (cookie transport + X-Forwarded-For client IP marker).
    let (guest_status, guest_headers, guest_body) = send_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN), ("x-forwarded-for", MARKER_CLIENT_IP)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    assert_eq!(guest_status, StatusCode::CREATED, "{guest_body}");
    let principal_id = guest_body["principalId"].as_str().unwrap().to_owned();
    let expected_principal_hash = redactor.hash_principal(&principal_id);
    let set_cookie = guest_headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    let cookie_pair = set_cookie.split(';').next().unwrap().to_owned();
    let guest_cookie_token = cookie_pair
        .split_once('=')
        .map(|(_, val)| val.to_owned())
        .unwrap();

    // Probe unauthorized bearer token + trigger 429 rate-limit rejection + import handle marker.
    let bearer_hdr = format!("Bearer {MARKER_BEARER}");
    let (unauth_status, _, _) = send_req(
        &app,
        Method::GET,
        "/api/games",
        &[
            ("authorization", &bearer_hdr),
            ("x-forwarded-for", MARKER_CLIENT_IP),
        ],
        None,
    )
    .await;
    assert_eq!(unauth_status, StatusCode::UNAUTHORIZED);

    let (rl_status, _, _) = send_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN), ("x-forwarded-for", MARKER_CLIENT_IP)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    assert_eq!(rl_status, StatusCode::TOO_MANY_REQUESTS);

    let (imp_status, _, imp_body) = send_req(
        &app,
        Method::POST,
        "/api/imports",
        &[
            ("origin", ORIGIN),
            ("cookie", &cookie_pair),
            ("x-forwarded-for", MARKER_CLIENT_IP),
        ],
        Some(json!({
            "commandKey": "obs-imp-1",
            "platform": "LICHESS",
            "username": MARKER_HANDLE
        })),
    )
    .await;
    assert_eq!(imp_status, StatusCode::ACCEPTED, "{imp_body}");

    // 2. Start run.
    let (run_status, _, run_body) = send_req(
        &app,
        Method::POST,
        "/api/runs",
        &[
            ("origin", ORIGIN),
            ("cookie", &cookie_pair),
            ("x-forwarded-for", MARKER_CLIENT_IP),
        ],
        Some(json!({
            "commandKey": "obs-run-1",
            "positionId": "pos-obs-1",
            "exerciseVersionId": "ex-obs-1",
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(run_status, StatusCode::CREATED, "{run_body}");
    let run_id = run_body["runId"].as_str().unwrap().to_owned();

    // 3. Draft save containing freeTextReason marker and custom snapshot FEN.
    let draft_snapshot = build_snapshot(&run_id, "pos-obs-1", "DRAFT");
    let (draft_status, _, draft_body) = send_req(
        &app,
        Method::PUT,
        &format!("/api/runs/{run_id}/draft"),
        &[
            ("origin", ORIGIN),
            ("cookie", &cookie_pair),
            ("x-forwarded-for", MARKER_CLIENT_IP),
        ],
        Some(json!({
            "commandKey": "obs-draft-1",
            "draftId": null,
            "expectedRevision": 0,
            "snapshot": draft_snapshot
        })),
    )
    .await;
    assert_eq!(draft_status, StatusCode::OK, "{draft_body}");

    // 4. Commit submission.
    let submitted_snapshot = build_snapshot(&run_id, "pos-obs-1", "SUBMITTED");
    let (sub_status, _, sub_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/runs/{run_id}/submissions"),
        &[
            ("origin", ORIGIN),
            ("cookie", &cookie_pair),
            ("x-forwarded-for", MARKER_CLIENT_IP),
        ],
        Some(json!({
            "submissionId": "sub-obs-1",
            "idempotencyKey": "ik-obs-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": submitted_snapshot
        })),
    )
    .await;
    assert_eq!(sub_status, StatusCode::ACCEPTED, "{sub_body}");
    let job_id = sub_body["jobId"].as_str().unwrap().to_owned();

    // 5. Run one audit job with the fixture evaluator.
    let (stop_tx, stop_rx) = watch::channel(false);
    let worker = tokio::spawn(supervise_with_observe(
        pool.clone(),
        1,
        WorkerTiming::new(5, Duration::from_millis(20)).unwrap(),
        FixtureAuditEvaluator { pool: pool.clone() },
        chess2gm_api::audit::evaluator::UnavailableAuditAdapter,
        stop_rx,
        Some(observe.clone()),
    ));

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let state: String =
                sqlx::query_scalar("SELECT state FROM c2gm.audit_jobs WHERE job_id = $1")
                    .bind(&job_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            if state != "QUEUED" && state != "RUNNING" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("audit job did not finish");

    stop_tx.send_replace(true);
    worker.await.unwrap();

    // Public /metrics must be unreachable (404 Not Found).
    let (pub_metrics_status, _, _) = send_req(&app, Method::GET, "/metrics", &[], None).await;
    assert_eq!(pub_metrics_status, StatusCode::NOT_FOUND);

    // Separate non-public metrics listener exposes Prometheus text format.
    observe.metrics().record_engine_restart();
    let m_app = metrics_router(observe.metrics(), Some(pool.clone()));
    let m_res = m_app
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(m_res.status(), StatusCode::OK);
    assert_eq!(
        m_res.headers()["content-type"],
        "text/plain; version=0.0.4; charset=utf-8"
    );
    let metrics_text = String::from_utf8(
        m_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    for required_metric in [
        "chess2gm_http_requests_total",
        "chess2gm_http_request_duration_ms",
        "chess2gm_job_outcomes_total",
        "chess2gm_engine_restarts_total",
        "chess2gm_engine_budget_units_spent_total",
        "chess2gm_rate_limit_rejections_total",
        "chess2gm_audit_queue_depth",
        "chess2gm_engine_budget_daily_units_used 2",
    ] {
        assert!(
            metrics_text.contains(required_metric),
            "missing metric {required_metric} in:\n{metrics_text}"
        );
    }

    // Verify all captured log lines and redaction guarantees.
    let lines = sink.lines();
    assert!(lines.len() >= 8);

    let mut saw_authenticated_principal_hash = false;
    let mut saw_job_claimed = false;
    let mut saw_job_ended = false;
    let mut saw_draft_route_template = false;

    for line in &lines {
        assert!(
            line.len() <= MAX_LOG_LINE_BYTES,
            "oversized log line: {line}"
        );
        let parsed: Value = serde_json::from_str(line).unwrap();
        match parsed["kind"].as_str() {
            Some("http_request") => {
                assert!(parsed["requestId"].as_str().is_some_and(|s| !s.is_empty()));
                let route = parsed["routeTemplate"].as_str().unwrap();
                assert!(parsed["status"].is_u64());
                assert!(parsed["durationMs"].is_u64());
                if route == "/api/runs/{runId}/draft" {
                    saw_draft_route_template = true;
                    assert_eq!(
                        parsed["principalHash"].as_str(),
                        Some(expected_principal_hash.as_str())
                    );
                    saw_authenticated_principal_hash = true;
                }
            }
            Some("job_event") => {
                if parsed["jobId"].as_str() == Some(job_id.as_str()) {
                    let state = parsed["state"].as_str().unwrap();
                    if state == "CLAIMED" {
                        saw_job_claimed = true;
                    } else if matches!(state, "COMPLETE" | "PARTIAL" | "FAILED") {
                        saw_job_ended = true;
                    }
                }
            }
            other => panic!("unexpected log kind: {other:?} in {line}"),
        }
    }

    assert!(saw_draft_route_template);
    assert!(saw_authenticated_principal_hash);
    assert!(saw_job_claimed);
    assert!(saw_job_ended);

    let captured_all = sink.joined();
    let captured_lower = captured_all.to_ascii_lowercase();
    for forbidden in [
        principal_id.as_str(),
        guest_cookie_token.as_str(),
        MARKER_BEARER,
        MARKER_CLIENT_IP,
        MARKER_FREE_TEXT,
        MARKER_HANDLE,
        CUSTOM_FEN,
        "freeTextReason",
        "strictFen",
        "rootFen",
        "candidateIds",
        LEGALITY_RULES_VERSION,
    ] {
        assert!(
            !captured_all.contains(forbidden)
                && !captured_lower.contains(&forbidden.to_ascii_lowercase()),
            "captured logs leaked forbidden marker '{forbidden}':\n{captured_all}"
        );
    }

    drop_db(pool, &db_name).await;
}
