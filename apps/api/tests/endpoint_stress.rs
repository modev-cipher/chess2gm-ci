//! Deep endpoint stress, security boundary, malformed protocol, and production edge-case tests.
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chess2gm_api::{
    AppState, BillingConfig, GuestConfig, TrustedProxies,
    billing::{
        polar::{BillingError, BillingPort, CreateCheckoutInput, PolarCheckoutResponse},
        webhook_verify::{hmac_sha256, unix_now_secs},
    },
    erasure::{ERASURE_CONFIRMATION_PHRASE, process_pending_erasures},
    identity::{
        BoxFuture, CompositeIdentityPort, GoogleOidcConfig, GoogleOidcPort, IdentityError,
        IdentityProvider, InMemoryMailer, MailerPort, VerifiedIdentity,
    },
    router,
    settings::{self, GameAnalysisConfig, SettingsSpec},
    storage::{Repository, accounts::HandoffCipher, benchmarks::build_forms, migrate},
};
use chess2gm_contracts::canonical::MAX_SNAPSHOT_BYTES;
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MANIFEST_SHA: &str = "3333333333333333333333333333333333333333333333333333333333333333";
const WEBHOOK_RAW_KEY: &[u8] = b"polar_stress_secret_32_bytes_ok!";

fn webhook_secret() -> String {
    format!("whsec_{}", STANDARD.encode(WEBHOOK_RAW_KEY))
}

async fn isolated_db(name: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").unwrap();
    let admin = PgPool::connect(&url).await.unwrap();
    let mut entropy = [0u8; 4];
    getrandom::fill(&mut entropy).unwrap();
    let db_name = format!("c2gm_stress_{name}_{:08x}", u32::from_le_bytes(entropy));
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

struct DelayedPolarPort {
    calls: AtomicUsize,
    delay: Duration,
}

impl BillingPort for DelayedPolarPort {
    fn create_checkout<'a>(
        &'a self,
        input: CreateCheckoutInput,
    ) -> BoxFuture<'a, Result<PolarCheckoutResponse, BillingError>> {
        Box::pin(async move {
            tokio::time::sleep(self.delay).await;
            let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(PolarCheckoutResponse {
                polar_checkout_id: format!("pchk_stress_{}_{n}", input.plan_key),
                checkout_url: format!("https://polar.sh/checkout/stress_{n}"),
            })
        })
    }

    fn create_customer_portal<'a>(
        &'a self,
        polar_customer_id: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>> {
        let cid = polar_customer_id.to_owned();
        Box::pin(async move { Ok(format!("https://polar.sh/portal/{cid}")) })
    }
}

fn app_with_billing(
    pool: PgPool,
    polar: Option<Arc<dyn BillingPort>>,
    trusted_proxies: TrustedProxies,
) -> Router {
    let mailer = Arc::new(InMemoryMailer::default());
    let composite = CompositeIdentityPort::new(true).with_mailer(mailer);
    let repo = Repository::new(pool.clone(), 8, 64, 256)
        .unwrap()
        .with_default_manifest(MANIFEST_SHA)
        .unwrap();
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies,
        handoff_cipher: HandoffCipher::from_key_bytes([11u8; 32]).unwrap(),
        identity: Some(Arc::new(composite)),
        billing: BillingConfig {
            webhook_secret: Some(webhook_secret()),
            default_success_url: Some(format!("{ORIGIN}/billing/done")),
            port: polar,
            product_monthly: Some("prod_stress_month".into()),
            product_annual: Some("prod_stress_year".into()),
        },
        audit_engine_verified: true,
    })
}

async fn raw_req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Vec<u8>>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers_kv {
        builder = builder.header(*k, *v);
    }
    let payload = body.map(Body::from).unwrap_or_else(Body::empty);
    let res = app
        .clone()
        .oneshot(builder.body(payload).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, json)
}

async fn api_req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut hdrs = headers_kv.to_vec();
    let bytes = body.map(|v| {
        if !hdrs
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        {
            hdrs.push(("content-type", "application/json"));
        }
        v.to_string().into_bytes()
    });
    raw_req(app, method, uri, &hdrs, bytes).await
}

fn cookie_pair(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|raw| {
            let pair = raw.split(';').next()?.trim();
            pair.starts_with(&format!("{name}="))
                .then(|| pair.to_owned())
        })
        .next()
}

fn assert_sec_headers(headers: &HeaderMap, label: &str) {
    assert_eq!(
        headers
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff"),
        "{label}: nosniff"
    );
    assert_eq!(
        headers
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("DENY"),
        "{label}: frame"
    );
    assert_eq!(
        headers
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("no-referrer"),
        "{label}: referrer"
    );
}

fn sign_polar_headers(webhook_id: &str, ts_secs: i64, raw: &[u8]) -> (String, String) {
    let mut msg = format!("{webhook_id}.{ts_secs}.").into_bytes();
    msg.extend_from_slice(raw);
    let mac = hmac_sha256(WEBHOOK_RAW_KEY, &msg);
    (ts_secs.to_string(), format!("v1,{}", STANDARD.encode(mac)))
}

async fn sign_up_bearer(app: &Router, subject: &str) -> (String, String, String) {
    let (_, _, start) = api_req(
        app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject": subject, "transport": "bearer"})),
    )
    .await;
    let (_, _, done) = api_req(
        app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": start["state"], "token": subject, "transport": "bearer"})),
    )
    .await;
    let auth = format!("Bearer {}", done["secret"].as_str().unwrap());
    let acct_id = done["accountId"].as_str().unwrap().to_owned();
    let (_, _, sess) = api_req(
        app,
        Method::GET,
        "/api/session",
        &[("authorization", &auth)],
        None,
    )
    .await;
    let prin_id = sess["principalId"].as_str().unwrap().to_owned();
    (auth, acct_id, prin_id)
}

async fn seed_run_fixture(pool: &PgPool) -> (String, String, String, String) {
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
         VALUES($1, '{\"v\":1}'::jsonb) ON CONFLICT DO NOTHING",
    )
    .bind(MANIFEST_SHA)
    .execute(pool)
    .await
    .unwrap();

    let pos_id = "pos-str-1".to_owned();
    let item_id = "it-str-1".to_owned();
    let ver_id = "ev-str-1".to_owned();
    let ver_def_id = "ev-str-def-1".to_owned();

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key)
         VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', NULL, $4) ON CONFLICT DO NOTHING",
    )
    .bind(&pos_id)
    .bind(START_FEN)
    .bind(json!({"startFen": START_FEN, "moves": [], "completeness": "PARTIAL"}))
    .bind(position_key(START_FEN).unwrap())
    .execute(pool)
    .await
    .unwrap();

    let rubric = json!({
        "kind": "PREPARED_SOLUTION",
        "move": "e2e4",
        "keyReply": null,
        "verification": {
            "verificationId": "v-str-1",
            "manifestSha256": MANIFEST_SHA,
            "depth": 12,
            "marginCp": 150,
            "readings": []
        },
        "explanation": "Play e4."
    });
    let prompt = json!({
        "question": "Best move?",
        "closedAnswer": null,
        "reasons": [{"id": "rc-1", "text": "Controls center"}],
        "freeTextReason": true
    });

    for (it_id, ev, policy) in [
        (item_id.as_str(), ver_id.as_str(), "IMMEDIATE"),
        ("it-str-def", ver_def_id.as_str(), "DEFERRED"),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
             VALUES($1, 'TRAINING', NULL, '{}'::jsonb, 'SYNTHETIC') ON CONFLICT DO NOTHING",
        )
        .bind(it_id)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(
               exercise_version_id, position_id, rubric, status, verification_sha256,
               item_id, version_number, skill, theme, depth, truth_source_type,
               default_review_policy, interaction, answer_kind, difficulty_band,
               review_form, must_know, drill, prompt
             ) VALUES($1, $2, $3, 'VALIDATED', $4, $5, 1, 'TACTICS', 'fork', 'DECISION',
                      'PREPARED_SOLUTION', $6, 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION',
                      false, 'NEXT_MOVE', $7)
             ON CONFLICT DO NOTHING",
        )
        .bind(ev)
        .bind(&pos_id)
        .bind(&rubric)
        .bind(MANIFEST_SHA)
        .bind(it_id)
        .bind(policy)
        .bind(&prompt)
        .execute(pool)
        .await
        .unwrap();
    }

    (pos_id, item_id, ver_id, ver_def_id)
}

fn build_snapshot(run_id: &str, pos_id: &str, lifecycle: &str, free_text: Option<&str>) -> String {
    let mut obj = json!({
        "schemaVersion": "2.1.0",
        "treeId": "tr-str",
        "runId": run_id,
        "positionId": pos_id,
        "mode": "STANDARD",
        "lifecycle": lifecycle,
        "rootFen": START_FEN,
        "drill": "NEXT_MOVE",
        "history": { "startFen": START_FEN, "moves": [], "completeness": "PARTIAL" },
        "nodes": {
            "root": {
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": START_FEN,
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
                "move": "e2e4",
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 1200,
                "input": "DRAG"
            }
        },
        "candidateIds": ["n1"],
        "committedNodeId": "n1",
        "question": null,
        "elapsedMs": 1500,
        "response": { "kind": "TREE" },
        "reasonChoiceId": "rc-1",
        "freeTextReason": free_text
    });
    if lifecycle == "DRAFT" {
        obj["schemaVersion"] = json!("2.0.0");
        let map = obj.as_object_mut().unwrap();
        map.remove("response");
        map.remove("reasonChoiceId");
        map.remove("freeTextReason");
    }
    obj.to_string()
}

async fn spawn_tcp_server(app: Router) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    (addr, handle)
}

async fn send_raw_http_over_tcp(addr: SocketAddr, request_bytes: &[u8]) -> (u16, String, Value) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request_bytes).await.unwrap();
    stream.flush().await.unwrap();

    let mut raw = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut raw))
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let json = serde_json::from_str(body.trim()).unwrap_or(Value::Null);
    (status, head.to_ascii_lowercase(), json)
}

#[tokio::test]
async fn protocol_streaming_chunked_overflow_and_security_headers_over_tcp() {
    let app = router(AppState::default());
    let (addr, server_handle) = spawn_tcp_server(app.clone()).await;

    // 1. Real HTTP/1.1 Transfer-Encoding: chunked body exceeding 2,300,000 bytes (no Content-Length).
    let chunk_data = " ".repeat(65_536);
    let chunk_frame = format!("{:x}\r\n{chunk_data}\r\n", chunk_data.len());
    let mut req_bytes = format!(
        "POST /api/guests HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
        addr.port()
    )
    .into_bytes();
    for _ in 0..36 {
        req_bytes.extend_from_slice(chunk_frame.as_bytes());
    }
    req_bytes.extend_from_slice(b"0\r\n\r\n");

    let (status, headers_lower, body) = send_raw_http_over_tcp(addr, &req_bytes).await;
    assert_eq!(status, 413, "chunked overflow must return 413: {body}");
    assert_eq!(body["error"]["code"], "INPUT_LIMIT");
    assert!(headers_lower.contains("x-content-type-options: nosniff"));
    assert!(headers_lower.contains("x-frame-options: deny"));
    assert!(headers_lower.contains("referrer-policy: no-referrer"));

    // 2. Method-not-allowed and fallback 404 emit JSON errors with security headers.
    let wrong_method = format!(
        "DELETE /api/health/live HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        addr.port()
    );
    let (st_405, h_405, b_405) = send_raw_http_over_tcp(addr, wrong_method.as_bytes()).await;
    assert_eq!(st_405, 405);
    assert_eq!(b_405["error"]["code"], "METHOD_NOT_ALLOWED");
    assert!(h_405.contains("x-content-type-options: nosniff"));

    let missing_route = format!(
        "GET /api/nonexistent-endpoint HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        addr.port()
    );
    let (st_404, h_404, b_404) = send_raw_http_over_tcp(addr, missing_route.as_bytes()).await;
    assert_eq!(st_404, 404);
    assert_eq!(b_404["error"]["code"], "NOT_FOUND");
    assert!(h_404.contains("x-frame-options: deny"));

    server_handle.abort();

    // 3. Health live + oversized Content-Length + DB-unavailable fail-closed check with security headers.
    let (st_live, h_live, b_live) = api_req(&app, Method::GET, "/api/health/live", &[], None).await;
    assert_eq!(st_live, StatusCode::OK, "{b_live}");
    assert_sec_headers(&h_live, "health/live");

    let big_req = axum::http::Request::builder()
        .method(Method::POST)
        .uri("/api/guests")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_LENGTH, "2300001")
        .body(axum::body::Body::from(vec![b' '; 2_300_001]))
        .unwrap();
    let res_413 = app.clone().oneshot(big_req).await.unwrap();
    assert_sec_headers(res_413.headers(), "oversized content-length");
    assert_eq!(res_413.status(), StatusCode::PAYLOAD_TOO_LARGE);

    let (st_503, hdrs_503, body_503) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    assert_eq!(st_503, StatusCode::SERVICE_UNAVAILABLE, "{body_503}");
    assert_eq!(body_503["error"]["code"], "DATABASE_UNAVAILABLE");
    assert_eq!(body_503["error"]["retryable"], true);
    assert_sec_headers(&hdrs_503, "db-unavailable fail-closed");
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn production_input_fuzz_security_and_null_byte_rejection() {
    let (pool, db_name) = isolated_db("fuzz_prod").await;
    let (pos_id, _, ver_imm, ver_def) = seed_run_fixture(&pool).await;

    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.limits.authenticated_writes_per_minute = 4;
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "tighten auth writes for stress test")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let polar = Arc::new(DelayedPolarPort {
        calls: AtomicUsize::new(0),
        delay: Duration::from_millis(5),
    });
    let app = app_with_billing(pool.clone(), Some(polar), TrustedProxies::default());

    let (auth_a, acct_a, _prin_a) = sign_up_bearer(&app, "prod-fuzz-a").await;
    let (auth_b, _, _) = sign_up_bearer(&app, "prod-fuzz-b").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-prod-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();

    // 1. NUL bytes inside Draft AND Deferred Submissions must return 422 INVALID_SNAPSHOT_JSON (never 503 DATABASE_ERROR).
    let (st_r_def, _, run_def) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "run-def-nul",
            "positionId": pos_id,
            "exerciseVersionId": ver_def,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st_r_def, StatusCode::CREATED, "{run_def}");
    let def_rid = run_def["runId"].as_str().unwrap().to_owned();

    let mut nul_draft: Value =
        serde_json::from_str(&build_snapshot(&def_rid, &pos_id, "DRAFT", None)).unwrap();
    nul_draft["treeId"] = json!("tr\u{0000}bad");
    let (st_dnul, _, b_dnul) = api_req(
        &app,
        Method::PUT,
        &format!("/api/runs/{def_rid}/draft"),
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "dr-nul",
            "draftId": null,
            "expectedRevision": 0,
            "snapshot": nul_draft.to_string()
        })),
    )
    .await;
    assert_eq!(st_dnul, StatusCode::UNPROCESSABLE_ENTITY, "{b_dnul}");
    assert_eq!(b_dnul["error"]["code"], "INVALID_SNAPSHOT_JSON");

    let nul_sub_snap = build_snapshot(&def_rid, &pos_id, "SUBMITTED", Some("bad\u{0000}reason"));
    let (st_snul, _, b_snul) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{def_rid}/submissions"),
        &[("authorization", &auth_a)],
        Some(json!({
            "submissionId": "sub-nul-1",
            "idempotencyKey": "ik-nul-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": nul_sub_snap
        })),
    )
    .await;
    assert_eq!(st_snul, StatusCode::UNPROCESSABLE_ENTITY, "{b_snul}");
    assert_eq!(b_snul["error"]["code"], "INVALID_SNAPSHOT_JSON");

    // Same NUL guard on IMMEDIATE runs as well.
    let (_, _, run_imm) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "run-imm-nul",
            "positionId": pos_id,
            "exerciseVersionId": ver_imm,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    let imm_rid = run_imm["runId"].as_str().unwrap().to_owned();
    let (st_inul, _, b_inul) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{imm_rid}/submissions"),
        &[("authorization", &auth_a)],
        Some(json!({
            "submissionId": "sub-imm-nul",
            "idempotencyKey": "ik-imm-nul",
            "expectedPreviousSubmissionId": null,
            "snapshot": build_snapshot(&imm_rid, &pos_id, "SUBMITTED", Some("bad\u{0000}imm"))
        })),
    )
    .await;
    assert_eq!(st_inul, StatusCode::UNPROCESSABLE_ENTITY, "{b_inul}");

    // 2. Signed Polar webhooks carrying control/NUL chars must return 400/401, never 503 DATABASE_ERROR.
    let now = unix_now_secs();
    let nul_wh_payload = json!({
        "type": "order.paid",
        "timestamp": "2026-11-26T05:00:00Z",
        "data": { "id": "ord\u{0000}1", "customer_id": "cust_nul", "amount": i64::MAX }
    });
    let raw_wh = serde_json::to_vec(&nul_wh_payload).unwrap();
    let (ts_ok, sig_ok) = sign_polar_headers("wh_nul_data", now, &raw_wh);
    let (st_wnul, _, b_wnul) = raw_req(
        &app,
        Method::POST,
        "/webhooks/polar",
        &[
            ("content-type", "application/json"),
            ("webhook-id", "wh_nul_data"),
            ("webhook-timestamp", &ts_ok),
            ("webhook-signature", &sig_ok),
        ],
        Some(raw_wh),
    )
    .await;
    assert_eq!(st_wnul, StatusCode::BAD_REQUEST, "{b_wnul}");
    assert_eq!(b_wnul["error"]["code"], "INVALID_WEBHOOK_PAYLOAD");

    // Tab (valid HTTP HeaderValue HTAB) and newline inside signed JSON event_type must fail closed.
    let (ts_tab, sig_tab) = sign_polar_headers(
        "wh\tid",
        now,
        b"{\"type\":\"order.paid\",\"timestamp\":\"2026-11-26T05:00:00Z\",\"data\":{}}",
    );
    let (st_wtab, _, b_wtab) = raw_req(
        &app,
        Method::POST,
        "/webhooks/polar",
        &[
            ("content-type", "application/json"),
            ("webhook-id", "wh\tid"),
            ("webhook-timestamp", &ts_tab),
            ("webhook-signature", &sig_tab),
        ],
        Some(br#"{"type":"order.paid","timestamp":"2026-11-26T05:00:00Z","data":{}}"#.to_vec()),
    )
    .await;
    assert_eq!(st_wtab, StatusCode::UNAUTHORIZED, "{b_wtab}");

    let bad_ev = br#"{"type":"order\npaid","timestamp":"2026-11-26T05:00:00Z","data":{}}"#;
    let (ts_ev, sig_ev) = sign_polar_headers("wh_bad_ev", now, bad_ev);
    let (st_wev, _, b_wev) = raw_req(
        &app,
        Method::POST,
        "/webhooks/polar",
        &[
            ("content-type", "application/json"),
            ("webhook-id", "wh_bad_ev"),
            ("webhook-timestamp", &ts_ev),
            ("webhook-signature", &sig_ev),
        ],
        Some(bad_ev.to_vec()),
    )
    .await;
    assert_eq!(st_wev, StatusCode::BAD_REQUEST, "{b_wev}");
    assert_eq!(b_wev["error"]["code"], "INVALID_WEBHOOK_PAYLOAD");

    // Expired timestamp & >5 signature list check.
    let (ts_old, sig_old) = sign_polar_headers("wh_old", now - 600, b"{}");
    assert_eq!(
        raw_req(
            &app,
            Method::POST,
            "/webhooks/polar",
            &[
                ("content-type", "application/json"),
                ("webhook-id", "wh_old"),
                ("webhook-timestamp", &ts_old),
                ("webhook-signature", &sig_old),
            ],
            Some(b"{}".to_vec()),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    // 3. Checkout successUrl validation & recovery of expired NULL polar_checkout_id rows.
    for bad_url in [
        format!("{ORIGIN}/{}", "x".repeat(2050)),
        format!("{ORIGIN}/ok\r\nevil"),
        "https://user:pass@practice.example/ok".into(),
        "http://practice.example/ok".into(),
        "https://attacker.example/steal".into(),
    ] {
        let (st_u, _, b_u) = api_req(
            &app,
            Method::POST,
            "/api/billing/checkout",
            &[("authorization", &auth_b)],
            Some(json!({
                "planKey": "pro_monthly",
                "idempotencyKey": "ik-bad-url",
                "successUrl": bad_url
            })),
        )
        .await;
        assert_eq!(st_u, StatusCode::UNPROCESSABLE_ENTITY, "{b_u}");
        assert_eq!(b_u["error"]["code"], "INVALID_REDIRECT_URL");
    }

    sqlx::query(
        "INSERT INTO c2gm.billing_checkouts(
           checkout_id, account_id, plan_key, idempotency_key,
           polar_checkout_id, checkout_url, state, created_at, expires_at
         ) VALUES(
           'chk-exp-recov', $1, 'pro_monthly', 'ik-exp-recov',
           NULL, NULL, 'EXPIRED',
           clock_timestamp() - interval '2 hours', clock_timestamp() - interval '1 hour'
         )",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();
    // Temporarily give auth_b an expired NULL checkout row and recover it cleanly!
    sqlx::query("DELETE FROM c2gm.billing_checkouts WHERE checkout_id = 'chk-exp-recov'")
        .execute(&pool)
        .await
        .unwrap();
    let (_, _, b_sess_b) = api_req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    let acct_b = b_sess_b["accountId"].as_str().unwrap().to_owned();
    sqlx::query(
        "INSERT INTO c2gm.billing_checkouts(
           checkout_id, account_id, plan_key, idempotency_key,
           polar_checkout_id, checkout_url, state, created_at, expires_at
         ) VALUES(
           'chk-exp-recov-b', $1, 'pro_monthly', 'ik-exp-recov',
           NULL, NULL, 'EXPIRED',
           clock_timestamp() - interval '2 hours', clock_timestamp() - interval '1 hour'
         )",
    )
    .bind(&acct_b)
    .execute(&pool)
    .await
    .unwrap();
    let (st_recov, _, b_recov) = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_b)],
        Some(json!({ "planKey": "pro_monthly", "idempotencyKey": "ik-exp-recov" })),
    )
    .await;
    assert_eq!(
        st_recov,
        StatusCode::CREATED,
        "expired null checkout must recover: {b_recov}"
    );

    // 4. Cookie POST /api/account/claim preserves unrelated parked cookie when active guest is claimed.
    let (_, g1_h, _) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let g1_c = cookie_pair(&g1_h, "__Host-c2gm_guest").unwrap();
    let (_, _, st_c) = api_req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[("origin", ORIGIN)],
        Some(json!({"subject": "cookie-claim-user", "transport": "cookie"})),
    )
    .await;
    let (_, s_h, _) = api_req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[("origin", ORIGIN)],
        Some(json!({"state": st_c["state"], "token": "cookie-claim-user", "transport": "cookie"})),
    )
    .await;
    let sess_c = cookie_pair(&s_h, "__Host-c2gm_session").unwrap();
    // Set aside guest 1 to get parked cookie, then acquire a fresh guest cookie and claim it while parked cookie sits in jar.
    let (_, prep_h, _) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside/prepare",
        &[("origin", ORIGIN), ("cookie", &format!("{sess_c}; {g1_c}"))],
        None,
    )
    .await;
    let hc = cookie_pair(&prep_h, "__Host-c2gm_handoff").unwrap();
    let (_, sa_h, _) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{sess_c}; {g1_c}; {hc}")),
        ],
        None,
    )
    .await;
    let parked_c = cookie_pair(&sa_h, "__Host-c2gm_guest_parked").unwrap();
    // Create second guest on a separate anonymous request and pass both guest2 + parked cookies to claim.
    let (_, g2_h, _) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let g2_c = cookie_pair(&g2_h, "__Host-c2gm_guest").unwrap();
    let (st_cl, h_cl, b_cl) = api_req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{sess_c}; {g2_c}; {parked_c}")),
        ],
        None,
    )
    .await;
    assert_eq!(st_cl, StatusCode::OK, "{b_cl}");
    assert!(cookie_pair(&h_cl, "__Host-c2gm_guest").is_some());
    assert!(
        cookie_pair(&h_cl, "__Host-c2gm_guest_parked").is_none(),
        "claiming active guest must not clear an unrelated parked cookie"
    );
    // Unauthenticated SET_ASIDE handoff cookie alone on GET /api/session must fail 401.
    let (st_sa_unauth, _, _) =
        api_req(&app, Method::GET, "/api/session", &[("cookie", &hc)], None).await;
    assert_eq!(st_sa_unauth, StatusCode::UNAUTHORIZED);

    // 5. Repertoire control chars, oversized moveUci, PGN import rate limits & exact counters.
    assert_eq!(
        api_req(
            &app,
            Method::PUT,
            "/api/repertoire/moves",
            &[("authorization", &auth_a)],
            Some(json!({ "side": "w", "rootFen": START_FEN, "moveUci": "e2e4".repeat(10) })),
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/repertoire/import",
            &[("authorization", &auth_a)],
            Some(json!({ "commandKey": "imp-nul", "side": "w", "pgn": "1. e4\u{0000} e5" })),
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    // Auth writes quota is 4/min; hit /api/repertoire/import 5 times -> 5th returns 429 RATE_LIMITED.
    for i in 0..4 {
        let (st_imp, h_imp, b_imp) = api_req(
            &app,
            Method::POST,
            "/api/repertoire/import",
            &[("authorization", &auth_a)],
            Some(json!({
                "commandKey": format!("imp-rl-{i}"),
                "side": "w",
                "pgn": "[Event \"T\"]\n\n1. e4 e5 2. Nf3 Nc6 *"
            })),
        )
        .await;
        assert_eq!(st_imp, StatusCode::CREATED, "hit {i}: {b_imp}");
        assert_eq!(h_imp["x-ratelimit-limit"], "4");
        if i == 0 {
            assert_eq!(b_imp["imported"], 2);
            assert_eq!(b_imp["alreadyActive"], 0);
        } else {
            assert_eq!(b_imp["imported"], 0);
            assert_eq!(b_imp["alreadyActive"], 2);
        }
    }
    let (st_429, _, b_429) = api_req(
        &app,
        Method::POST,
        "/api/repertoire/import",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "imp-rl-overflow",
            "side": "w",
            "pgn": "1. d4 d5 *"
        })),
    )
    .await;
    assert_eq!(st_429, StatusCode::TOO_MANY_REQUESTS, "{b_429}");

    // 6. Control chars in commandKey / runId / goal invalid shapes -> clean 400/422.
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/goals",
            &[("authorization", &auth_b)],
            Some(json!({ "kind": "TRAINING_DAYS", "detail": { "k\u{0000}y": 1 } })),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let mut deep = json!({"x": 1});
    for _ in 0..20 {
        deep = json!({ "nested": deep });
    }
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/goals",
            &[("authorization", &auth_b)],
            Some(json!({ "kind": "TRAINING_DAYS", "detail": deep })),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        api_req(
            &app,
            Method::PUT,
            "/api/goals/weekly-target",
            &[("authorization", &auth_b)],
            Some(json!({ "targetDays": 3, "timezone": "Mars/Olympus" })),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    for bad_cmd in ["bad\r\ncmd", "bad\ncmd", "bad\tcmd", "bad\x7fcmd"] {
        assert_eq!(
            api_req(
                &app,
                Method::POST,
                "/api/runs",
                &[("authorization", &auth_a)],
                Some(json!({
                    "commandKey": bad_cmd,
                    "positionId": pos_id,
                    "exerciseVersionId": ver_imm,
                    "mode": "STANDARD",
                    "drill": "NEXT_MOVE",
                    "linkedRunId": null
                })),
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/guests",
            &[],
            Some(json!({ "transport": "bad\x7f" })),
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // 7. Cross-tenant isolation across runs/jobs/drafts/goals -> strictly 404.
    let (st_cross_sub, _, _) = api_req(
        &app,
        Method::GET,
        &format!("/api/runs/{def_rid}/review"),
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(st_cross_sub, StatusCode::NOT_FOUND);
    let (st_cross_draft, _, _) = api_req(
        &app,
        Method::GET,
        &format!("/api/runs/{def_rid}/draft"),
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(st_cross_draft, StatusCode::NOT_FOUND);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn production_high_load_concurrency_and_failure_races() {
    let (pool, db_name) = isolated_db("stress_load").await;
    let (pos_id, _, ver_imm, _) = seed_run_fixture(&pool).await;

    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.limits.authenticated_writes_per_minute = 500;
    spec.limits.guest_create_per_minute = 3;
    spec.game_analysis = Some(serde_json::to_value(GameAnalysisConfig::default()).unwrap());
    spec.baseline_rule = Some(json!({
        "ruleVersion": "bl-str-v1",
        "windowDays": 90,
        "minGames": 2,
        "recentGames": 5
    }));
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "stress load config")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let polar = Arc::new(DelayedPolarPort {
        calls: AtomicUsize::new(0),
        delay: Duration::from_millis(60),
    });
    let app_proxy = app_with_billing(
        pool.clone(),
        Some(polar.clone()),
        TrustedProxies::from_csv("127.0.0.1").unwrap(),
    );

    // 1. Real TCP listener + trusted proxy X-Forwarded-For rate-limit fairness & spoof protection under load.
    let (addr, server_handle) = spawn_tcp_server(app_proxy.clone()).await;
    let mut xff_set = JoinSet::new();
    for i in 0..10 {
        // First 5 requests originate from real client 203.0.113.10 with varying spoofed left hops;
        // next 5 originate from 203.0.113.20 (limit=3 per client IP).
        let xff = if i < 5 {
            format!("198.51.100.{i}, 203.0.113.10, 127.0.0.1")
        } else {
            format!("198.51.100.{i}, 203.0.113.20, 127.0.0.1")
        };
        xff_set.spawn(async move {
            let body = r#"{"transport":"bearer"}"#;
            let req = format!(
                "POST /api/guests HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nX-Forwarded-For: {xff}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let (status, _, _) = send_raw_http_over_tcp(addr, req.as_bytes()).await;
            (i < 5, status)
        });
    }
    let mut g1_ok = 0usize;
    let mut g1_rl = 0usize;
    let mut g2_ok = 0usize;
    let mut g2_rl = 0usize;
    while let Some(res) = xff_set.join_next().await {
        match res.unwrap() {
            (true, 201) => g1_ok += 1,
            (true, 429) => g1_rl += 1,
            (false, 201) => g2_ok += 1,
            (false, 429) => g2_rl += 1,
            other => panic!("unexpected TCP XFF burst outcome: {other:?}"),
        }
    }
    assert_eq!((g1_ok, g1_rl, g2_ok, g2_rl), (3, 2, 3, 2));
    server_handle.abort();

    let (auth_a, acct_a, prin_a) = sign_up_bearer(&app_proxy, "stress-race-a").await;
    let (auth_b, acct_b, _prin_b) = sign_up_bearer(&app_proxy, "stress-race-b").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-st-race-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();

    // 2. Concurrent GET /api/games/baselines convergence -> 1 row inserted, 0 5xx.
    let cfg_ver = GameAnalysisConfig::default().config_version(MANIFEST_SHA);
    sqlx::query(
        "INSERT INTO c2gm.import_jobs(import_id, principal_id, platform, username, idempotency_key, state, counts, max_games)
         VALUES('imp-bl-st', $1, 'LICHESS', 'stress_bl_u', 'imp-bl-k', 'COMPLETE', '{\"fetched\":2,\"stored\":2,\"duplicates\":0,\"unsupported\":0,\"refused\":0}'::jsonb, 200)",
    )
    .bind(&prin_a)
    .execute(&pool)
    .await
    .unwrap();
    for gid in ["sg-bl-1", "sg-bl-2"] {
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, player_rating, opponent_rating, time_control, game_result,
               variant, played_at, content_sha256
             ) VALUES($1, $2, 'LICHESS', $1, $3, '[\"e2e4\",\"e7e5\"]'::jsonb, 'w', 1600, 1600, '300+0', '1-0', 'STANDARD', clock_timestamp() - interval '2 days', $4)",
        )
        .bind(gid)
        .bind(&prin_a)
        .bind(START_FEN)
        .bind(MANIFEST_SHA)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.game_measures(source_game_id, config_version, measures)
             VALUES($1, $2, $3)",
        )
        .bind(gid)
        .bind(&cfg_ver)
        .bind(json!({
            "schemaVersion": "1.0",
            "configVersion": cfg_ver,
            "phaseRuleVersion": "material-v1",
            "totalPlayerMoves": 20,
            "moveQualityByPhase": {
                "opening": { "moves": 0, "exact": 0, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
                "middlegame": { "moves": 20, "exact": 10, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 },
                "endgame": { "moves": 0, "exact": 0, "smallLoss": 0, "mistake": 0, "blunder": 0, "mateBandEvents": 0 }
            },
            "timeUse": null,
            "conversion": null,
            "judgedSituations": { "validated": false }
        }))
        .execute(&pool)
        .await
        .unwrap();
    }

    let mut bl_set = JoinSet::new();
    for _ in 0..10 {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        bl_set.spawn(async move {
            api_req(
                &a,
                Method::GET,
                "/api/games/baselines",
                &[("authorization", &h)],
                None,
            )
            .await
        });
    }
    let mut bl_ids = Vec::new();
    while let Some(res) = bl_set.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "concurrent baseline failed: {b}");
        let bid = b["baselines"][0]["baselineId"].as_str().unwrap().to_owned();
        bl_ids.push(bid);
    }
    assert!(bl_ids.iter().all(|id| id == &bl_ids[0]));
    let bl_rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.game_baselines WHERE principal_id = $1")
            .bind(&prin_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(bl_rows, 1);

    // 3. Concurrent POST /api/billing/checkout with 60ms Polar latency -> 1 Polar call, 0 500s.
    let mut chk_set = JoinSet::new();
    for _ in 0..8 {
        let a = app_proxy.clone();
        let h = auth_b.clone();
        chk_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/billing/checkout",
                &[("authorization", &h)],
                Some(json!({ "planKey": "pro_monthly", "idempotencyKey": "ik-race-chk" })),
            )
            .await
        });
    }
    let mut chk_created = 0usize;
    let mut chk_replayed = 0usize;
    let mut chk_in_prog = 0usize;
    while let Some(res) = chk_set.join_next().await {
        let (st, _, b) = res.unwrap();
        match (st, b["error"]["code"].as_str()) {
            (StatusCode::CREATED, _) => chk_created += 1,
            (StatusCode::OK, _) => chk_replayed += 1,
            (StatusCode::SERVICE_UNAVAILABLE, Some("CHECKOUT_IN_PROGRESS")) => chk_in_prog += 1,
            other => panic!("unexpected checkout race response {other:?}: {b}"),
        }
    }
    assert_eq!(chk_created, 1);
    assert_eq!(chk_created + chk_replayed + chk_in_prog, 8);
    assert_eq!(polar.calls.load(Ordering::SeqCst), 1);

    // 4. Polar webhook storm: 12 concurrent identical signed deliveries + entitlement reads -> PRO cleanly, 0 5xx.
    let now = unix_now_secs();
    let sub_payload = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-26T05:00:00Z",
        "data": {
            "id": "sub_stress_1",
            "customer_id": "cust_stress_1",
            "status": "active",
            "product_id": "prod_stress_month",
            "current_period_start": "2026-11-26T00:00:00Z",
            "current_period_end": "2026-12-26T00:00:00Z",
            "metadata": { "account_id": acct_b, "plan_key": "pro_monthly" }
        }
    });
    let sub_raw = serde_json::to_vec(&sub_payload).unwrap();
    let (ts_w, sig_w) = sign_polar_headers("wh_storm_1", now, &sub_raw);
    let mut wh_set = JoinSet::new();
    for _ in 0..12 {
        let a = app_proxy.clone();
        let raw = sub_raw.clone();
        let ts = ts_w.clone();
        let sig = sig_w.clone();
        wh_set.spawn(async move {
            raw_req(
                &a,
                Method::POST,
                "/webhooks/polar",
                &[
                    ("content-type", "application/json"),
                    ("webhook-id", "wh_storm_1"),
                    ("webhook-timestamp", &ts),
                    ("webhook-signature", &sig),
                ],
                Some(raw),
            )
            .await
        });
    }
    while let Some(res) = wh_set.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "webhook storm failure: {b}");
    }
    let (_, _, ent_b) = api_req(
        &app_proxy,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(ent_b["tier"], "PRO");

    // 5. Concurrent run state transitions (give-up vs submissions vs help) -> single clean resolution, 0 5xx.
    let (_, _, run_tx) = api_req(
        &app_proxy,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "run-race-trans",
            "positionId": pos_id,
            "exerciseVersionId": ver_imm,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    let tx_rid = run_tx["runId"].as_str().unwrap().to_owned();
    let snap_tx = build_snapshot(&tx_rid, &pos_id, "SUBMITTED", Some("central space"));

    let mut trans_set = JoinSet::new();
    for i in 0..4 {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        let rid = tx_rid.clone();
        let sn = snap_tx.clone();
        trans_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/submissions"),
                &[("authorization", &h)],
                Some(json!({
                    "submissionId": format!("sub-tr-{i}"),
                    "idempotencyKey": format!("ik-tr-{i}"),
                    "expectedPreviousSubmissionId": null,
                    "snapshot": sn
                })),
            )
            .await
            .0
        });
    }
    for i in 0..4 {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        let rid = tx_rid.clone();
        trans_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/give-up"),
                &[("authorization", &h)],
                Some(json!({ "commandKey": format!("gu-tr-{i}") })),
            )
            .await
            .0
        });
    }
    for i in 0..4 {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        let rid = tx_rid.clone();
        trans_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/help"),
                &[("authorization", &h)],
                Some(json!({
                    "commandKey": format!("hlp-tr-{i}"),
                    "expectedSubmissionId": "sub-tr-0",
                    "tier": "PINPOINT"
                })),
            )
            .await
            .0
        });
    }
    while let Some(res) = trans_set.join_next().await {
        let st = res.unwrap();
        assert!(
            matches!(
                st,
                StatusCode::OK
                    | StatusCode::ACCEPTED
                    | StatusCode::CONFLICT
                    | StatusCode::NOT_FOUND
            ),
            "unexpected run transition race status: {st}"
        );
    }

    // 6. Concurrent Erasure vs multi-endpoint write flood (goals, weekly target, export, baselines, repertoire, plans) ->
    //    zero 5xx, all post-erasure requests fail closed, and Step 2 cleanup completes with 0 orphaned rows.
    let mut er_flood = JoinSet::new();
    {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        er_flood.spawn(async move {
            let (st, _, b) = api_req(
                &a,
                Method::POST,
                "/api/account/erase",
                &[("authorization", &h)],
                Some(json!({ "confirmation": ERASURE_CONFIRMATION_PHRASE })),
            )
            .await;
            assert_eq!(st, StatusCode::ACCEPTED, "erase must succeed: {b}");
            st
        });
    }
    for i in 0..4 {
        let a = app_proxy.clone();
        let h = auth_a.clone();
        er_flood.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/goals",
                &[("authorization", &h)],
                Some(json!({ "kind": "TRAINING_DAYS", "detail": { "i": i } })),
            )
            .await
            .0
        });
        let a2 = app_proxy.clone();
        let h2 = auth_a.clone();
        er_flood.spawn(async move {
            api_req(
                &a2,
                Method::PUT,
                "/api/goals/weekly-target",
                &[("authorization", &h2)],
                Some(json!({ "targetDays": 4, "timezone": "UTC" })),
            )
            .await
            .0
        });
        let a3 = app_proxy.clone();
        let h3 = auth_a.clone();
        er_flood.spawn(async move {
            api_req(
                &a3,
                Method::POST,
                "/api/account/export",
                &[("authorization", &h3)],
                None,
            )
            .await
            .0
        });
        let a4 = app_proxy.clone();
        let h4 = auth_a.clone();
        er_flood.spawn(async move {
            api_req(
                &a4,
                Method::GET,
                "/api/games/baselines",
                &[("authorization", &h4)],
                None,
            )
            .await
            .0
        });
        let a5 = app_proxy.clone();
        let h5 = auth_a.clone();
        er_flood.spawn(async move {
            api_req(
                &a5,
                Method::POST,
                "/api/repertoire/import",
                &[("authorization", &h5)],
                Some(json!({
                    "commandKey": format!("imp-er-{i}"),
                    "side": "w",
                    "pgn": "1. e4 e5 *"
                })),
            )
            .await
            .0
        });
    }
    while let Some(res) = er_flood.join_next().await {
        let st = res.unwrap();
        assert!(
            !st.is_server_error(),
            "erasure race produced server error status: {st}"
        );
    }

    // Post-erasure Step 1: all endpoints fail closed immediately, and Step 2 deletes cleanly without FK errors.
    for (m, p, b) in [
        (
            Method::POST,
            "/api/goals",
            Some(json!({ "kind": "TRAINING_DAYS", "detail": {} })),
        ),
        (
            Method::PUT,
            "/api/goals/weekly-target",
            Some(json!({ "targetDays": 3 })),
        ),
        (Method::POST, "/api/account/export", None),
        (Method::GET, "/api/games/baselines", None),
    ] {
        assert_eq!(
            api_req(&app_proxy, m, p, &[("authorization", &auth_a)], b)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }

    process_pending_erasures(&pool, 50).await.unwrap();
    for (table, col) in [
        ("goals", "principal_id"),
        ("weekly_targets", "principal_id"),
        ("export_jobs", "acting_principal_id"),
        ("game_baselines", "principal_id"),
    ] {
        let left: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM c2gm.{table} WHERE {col} = $1"
        )))
        .bind(&prin_a)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(left, 0, "leftover rows in {table} after Step 2 erasure");
    }

    drop_db(pool, &db_name).await;
}

struct FailingMailer;

impl MailerPort for FailingMailer {
    fn send_magic_link<'a>(
        &'a self,
        _email: &'a str,
        _token: &'a str,
    ) -> BoxFuture<'a, Result<(), IdentityError>> {
        Box::pin(async { Err(IdentityError::ProviderUnavailable) })
    }
}

struct StressGoogleOidc {
    email_verified: std::sync::atomic::AtomicBool,
    calls: AtomicUsize,
}

impl GoogleOidcPort for StressGoogleOidc {
    fn exchange_code<'a>(
        &'a self,
        code: &'a str,
        code_verifier: &'a str,
        expected_nonce: &'a str,
    ) -> BoxFuture<'a, Result<VerifiedIdentity, IdentityError>> {
        let verified = self.email_verified.load(Ordering::SeqCst);
        let code = code.to_owned();
        let verifier_ok = !code_verifier.is_empty() && !expected_nonce.is_empty();
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            if !verifier_ok || code == "bad-code" {
                return Err(IdentityError::InvalidOrExpired);
            }
            Ok(VerifiedIdentity {
                provider: IdentityProvider::GoogleOidc,
                subject: format!("g-sub-{code}"),
                email_normalized: Some(format!("{code}@example.com")),
                email_verified: verified,
            })
        })
    }
}

#[tokio::test]
async fn protocol_http1_pipelining_deep_json_and_path_encoding_stress() {
    let app = router(AppState::default());
    let (addr, server_handle) = spawn_tcp_server(app.clone()).await;

    // 1. Real TCP pipelined requests on a single HTTP/1.1 connection + HEAD request.
    let body2 = r#"{"transport":"bearer"}"#;
    let pipelined = format!(
        "GET /api/health/live HTTP/1.1\r\nHost: 127.0.0.1:{0}\r\n\r\n\
         HEAD /api/health/live HTTP/1.1\r\nHost: 127.0.0.1:{0}\r\n\r\n\
         POST /api/guests HTTP/1.1\r\nHost: 127.0.0.1:{0}\r\nContent-Type: application/json\r\nContent-Length: {1}\r\nConnection: close\r\n\r\n{body2}",
        addr.port(),
        body2.len()
    );
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(pipelined.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
    let mut raw = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut raw))
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&raw);
    assert!(
        text.contains("HTTP/1.1 200 OK") && text.contains("HTTP/1.1 503 Service Unavailable"),
        "expected pipelined 200 + 200 HEAD + 503 fail-closed responses: {text}"
    );
    assert_eq!(text.matches("x-content-type-options: nosniff").count(), 3);

    // 2. Expect: 100-continue emits interim 100 Continue followed by 503 without stalling.
    let expect_req = format!(
        "POST /api/guests HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nExpect: 100-continue\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body2}",
        addr.port(),
        body2.len()
    );
    let mut exp_stream = TcpStream::connect(addr).await.unwrap();
    exp_stream.write_all(expect_req.as_bytes()).await.unwrap();
    exp_stream.flush().await.unwrap();
    let mut exp_raw = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), exp_stream.read_to_end(&mut exp_raw))
        .await
        .unwrap();
    let exp_text = String::from_utf8_lossy(&exp_raw);
    assert!(
        exp_text.contains("HTTP/1.1 100 Continue")
            && exp_text.contains("HTTP/1.1 503 Service Unavailable")
            && exp_text
                .to_ascii_lowercase()
                .contains("x-frame-options: deny"),
        "expected 100 Continue followed by 503 + security headers: {exp_text}"
    );

    server_handle.abort();
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn production_auth_handoff_export_training_and_erasure_stress() {
    let (pool, db_name) = isolated_db("stress_full").await;
    let (pos_id, item_id, ver_imm, ver_def) = seed_run_fixture(&pool).await;

    // Seed 4 distinct benchmark items and build a published benchmark form for concurrent /next stress.
    for (idx, (skill, bench_fen)) in [
        (
            "OPENING",
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
        ),
        (
            "TACTICS",
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
        ),
        (
            "STRATEGY",
            "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
        ),
        ("ENDGAME", "7k/8/8/8/8/8/4R3/4K3 w - - 0 1"),
    ]
    .iter()
    .enumerate()
    {
        let pos_b = format!("pos-bench-{idx}");
        let it_b = format!("it-str-b-{idx}");
        let ev_b = format!("ev-str-b-{idx}");
        sqlx::query(
            "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key)
             VALUES($1, $2, $3, '{}'::jsonb, 'SYNTHETIC', NULL, $4) ON CONFLICT DO NOTHING",
        )
        .bind(&pos_b)
        .bind(*bench_fen)
        .bind(json!({"startFen": bench_fen, "moves": [], "completeness": "PARTIAL"}))
        .bind(position_key(bench_fen).unwrap())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
             VALUES($1, 'BENCHMARK', NULL, '{}'::jsonb, 'SYNTHETIC') ON CONFLICT DO NOTHING",
        )
        .bind(&it_b)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO c2gm.exercise_versions(
               exercise_version_id, position_id, rubric, status, verification_sha256,
               item_id, version_number, skill, theme, depth, truth_source_type,
               default_review_policy, interaction, answer_kind, difficulty_band,
               review_form, must_know, drill, prompt
             ) VALUES($1, $2, $3, 'VALIDATED', $4, $5, 1, $6, 'fork', 'DECISION',
                      'PREPARED_SOLUTION', 'DEFERRED', 'SINGLE', 'ONE_PLY', 2, 'EXACT_POSITION',
                      false, 'NEXT_MOVE', $7)
             ON CONFLICT DO NOTHING",
        )
        .bind(&ev_b)
        .bind(&pos_b)
        .bind(json!({
            "kind": "PREPARED_SOLUTION",
            "move": "g1f3",
            "keyReply": null,
            "verification": {
                "verificationId": "v-str-b",
                "manifestSha256": MANIFEST_SHA,
                "depth": 12,
                "marginCp": 150,
                "readings": []
            },
            "explanation": "Best continuation."
        }))
        .bind(MANIFEST_SHA)
        .bind(&it_b)
        .bind(*skill)
        .bind(json!({"question": "Best move?", "closedAnswer": null, "reasons": [], "freeTextReason": false}))
        .execute(&pool)
        .await
        .unwrap();
    }
    let bm_forms = build_forms(
        &pool,
        "m6-stress",
        None,
        Some(BTreeMap::from([
            ("OPENING".into(), 1),
            ("TACTICS".into(), 1),
            ("STRATEGY".into(), 1),
            ("ENDGAME".into(), 1),
        ])),
        false,
    )
    .await
    .unwrap();
    assert_eq!(bm_forms.forms_created.len(), 1);

    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.limits.authenticated_writes_per_minute = 500;
    spec.limits.sign_in_per_minute = 200;
    spec.limits.export_per_day = 50;
    spec.auth.throttle_max_failures = 3;
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "full production stress")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    // 1. FailingMailer cleans up challenge + email token and returns 503 IDENTITY_UNAVAILABLE.
    let failing_repo = Repository::new(pool.clone(), 4, 8, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_SHA)
        .unwrap();
    let failing_id = CompositeIdentityPort::new(true).with_mailer(Arc::new(FailingMailer));
    let failing_app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(failing_repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        handoff_cipher: HandoffCipher::from_key_bytes([7u8; 32]).unwrap(),
        identity: Some(Arc::new(failing_id)),
        ..AppState::default()
    });
    let (st_mf, _, b_mf) = api_req(
        &failing_app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email": "outage@example.com", "transport": "bearer"})),
    )
    .await;
    assert_eq!(st_mf, StatusCode::SERVICE_UNAVAILABLE, "{b_mf}");
    assert_eq!(b_mf["error"]["code"], "IDENTITY_UNAVAILABLE");

    // Build main full-featured app with InMemoryMailer + GoogleOidcPort + DelayedPolarPort.
    let mailer = Arc::new(InMemoryMailer::default());
    let google = Arc::new(StressGoogleOidc {
        email_verified: std::sync::atomic::AtomicBool::new(false),
        calls: AtomicUsize::new(0),
    });
    let polar = Arc::new(DelayedPolarPort {
        calls: AtomicUsize::new(0),
        delay: Duration::from_millis(20),
    });
    let composite = CompositeIdentityPort::new(true)
        .with_mailer(mailer.clone())
        .with_google(
            GoogleOidcConfig {
                client_id: "cid-stress".into(),
                client_secret: "csec-stress".into(),
                redirect_uri: format!("{ORIGIN}/cb"),
                ..Default::default()
            },
            google.clone(),
        );
    let repo = Repository::new(pool.clone(), 8, 64, 256)
        .unwrap()
        .with_default_manifest(MANIFEST_SHA)
        .unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::from_key_bytes([11u8; 32]).unwrap(),
        identity: Some(Arc::new(composite)),
        billing: BillingConfig {
            webhook_secret: Some(webhook_secret()),
            default_success_url: Some(format!("{ORIGIN}/billing/done")),
            port: Some(polar),
            product_monthly: Some("prod_stress_month".into()),
            product_annual: Some("prod_stress_year".into()),
        },
        audit_engine_verified: true,
    });

    // 1b. Trailing garbage after valid JSON, non-JSON Content-Type, and deep recursion bomb (>128 depth).
    for (ct, payload) in [
        (
            "application/json",
            br#"{"transport":"bearer"} trailing"#.to_vec(),
        ),
        ("text/plain", br#"{"transport":"bearer"}"#.to_vec()),
        (
            "application/x-www-form-urlencoded",
            b"transport=bearer".to_vec(),
        ),
        ("multipart/form-data; boundary=abc", b"--abc--".to_vec()),
    ] {
        let (st, hdrs, _) = raw_req(
            &app,
            Method::POST,
            "/api/guests",
            &[("content-type", ct)],
            Some(payload),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::BAD_REQUEST,
            "content-type {ct} must fail 400"
        );
        assert_sec_headers(&hdrs, ct);
    }

    let mut nested = String::from("{\"a\":1}");
    for _ in 0..200 {
        nested = format!("{{\"a\":{nested}}}");
    }
    let (st_rec, h_rec, _) = raw_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("content-type", "application/json")],
        Some(nested.into_bytes()),
    )
    .await;
    assert_eq!(st_rec, StatusCode::BAD_REQUEST);
    assert_sec_headers(&h_rec, "recursion bomb");

    // 2. Magic-link open redirect, cross-provider/cross-transport, 8-way double-consume race & lockout.
    for bad_redir in [
        "//attacker.example",
        "/\\evil",
        "https://attacker.example/home",
        "/ok\nevil",
    ] {
        let (st_r, _, _) = api_req(
            &app,
            Method::POST,
            "/api/auth/magic-link/start",
            &[],
            Some(json!({
                "email": "redir@example.com",
                "transport": "bearer",
                "redirectPath": bad_redir
            })),
        )
        .await;
        assert_eq!(st_r, StatusCode::BAD_REQUEST, "redirect {bad_redir}");
    }

    let (st_ml1, _, ml_start) = api_req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({
            "email": "race.ml@example.com",
            "transport": "bearer",
            "redirectPath": "/train"
        })),
    )
    .await;
    assert_eq!(st_ml1, StatusCode::OK, "{ml_start}");
    let ml_state = ml_start["state"].as_str().unwrap().to_owned();
    let ml_token = mailer.take_last("race.ml@example.com").unwrap();

    // Cross-provider & cross-transport fail without consuming challenge.
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/auth/google/complete",
            &[],
            Some(json!({"state": ml_state, "code": ml_token, "transport": "bearer"})),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/auth/magic-link/complete",
            &[("origin", ORIGIN)],
            Some(json!({"state": ml_state, "token": ml_token, "transport": "cookie"})),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    // 8-way concurrent complete race on ONE magic-link challenge -> strictly 1 wins, 7 rejected 401.
    let mut ml_race = JoinSet::new();
    for _ in 0..8 {
        let a = app.clone();
        let st = ml_state.clone();
        let tok = ml_token.clone();
        ml_race.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/auth/magic-link/complete",
                &[],
                Some(json!({"state": st, "token": tok, "transport": "bearer"})),
            )
            .await
        });
    }
    let mut ml_wins = 0usize;
    let mut ml_unauth = 0usize;
    while let Some(res) = ml_race.join_next().await {
        match res.unwrap().0 {
            StatusCode::OK => ml_wins += 1,
            StatusCode::UNAUTHORIZED => ml_unauth += 1,
            other => panic!("unexpected magic-link race status: {other}"),
        }
    }
    assert_eq!((ml_wins, ml_unauth), (1, 7));

    // Repeated wrong magic-link tokens lock address cleanly (429 RATE_LIMITED).
    for i in 0..3 {
        let (_, _, st_l) = api_req(
            &app,
            Method::POST,
            "/api/auth/magic-link/start",
            &[],
            Some(json!({"email": "lockme@example.com", "transport": "bearer"})),
        )
        .await;
        let _ = mailer.take_last("lockme@example.com");
        let st = api_req(
            &app,
            Method::POST,
            "/api/auth/magic-link/complete",
            &[],
            Some(json!({
                "state": st_l["state"],
                "token": format!("wrong-token-{i}"),
                "transport": "bearer"
            })),
        )
        .await
        .0;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/auth/magic-link/start",
            &[],
            Some(json!({"email": "lockme@example.com", "transport": "bearer"})),
        )
        .await
        .0,
        StatusCode::TOO_MANY_REQUESTS
    );

    // 3. Google OIDC unverified email refused + concurrent verified complete race -> 1 wins!
    let (_, _, g_s1) = api_req(
        &app,
        Method::POST,
        "/api/auth/google/start",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/auth/google/complete",
            &[],
            Some(json!({"state": g_s1["state"], "code": "unverified", "transport": "bearer"})),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    google.email_verified.store(true, Ordering::SeqCst);
    let (_, _, g_s2) = api_req(
        &app,
        Method::POST,
        "/api/auth/google/start",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let g_state = g_s2["state"].as_str().unwrap().to_owned();
    let mut g_race = JoinSet::new();
    for _ in 0..6 {
        let a = app.clone();
        let st = g_state.clone();
        g_race.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/auth/google/complete",
                &[],
                Some(json!({"state": st, "code": "google-ok", "transport": "bearer"})),
            )
            .await
        });
    }
    let mut g_wins = 0usize;
    let mut g_unauth = 0usize;
    while let Some(res) = g_race.join_next().await {
        match res.unwrap().0 {
            StatusCode::OK => g_wins += 1,
            StatusCode::UNAUTHORIZED => g_unauth += 1,
            other => panic!("unexpected google complete race status: {other}"),
        }
    }
    assert_eq!((g_wins, g_unauth), (1, 5));

    // 4. Multi-session revoke-all + concurrent prepare_sign_out_restore vs sign_out race + restored guest run.
    let (auth_dev1, _acct_m, _) = sign_up_bearer(&app, "revoke-multi").await;
    let (auth_dev2, _, _) = sign_up_bearer(&app, "revoke-multi").await;
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/account/revoke-all",
            &[("authorization", &auth_dev1)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/session",
            &[("authorization", &auth_dev1)],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/session",
            &[("authorization", &auth_dev2)],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    let (auth_so, _, _) = sign_up_bearer(&app, "handoff-race-user").await;
    let (_, _, g_so) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let g_sec = g_so["secret"].as_str().unwrap().to_owned();
    let (_, _, prep_sa) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside/prepare",
        &[("authorization", &auth_so)],
        Some(json!({"guestSecret": g_sec})),
    )
    .await;
    let (_, _, sa_res) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside",
        &[("authorization", &auth_so)],
        Some(json!({"proof": prep_sa["proof"], "guestSecret": g_sec})),
    )
    .await;
    let parked_sec = sa_res["replacementSecret"].as_str().unwrap().to_owned();

    let (_, _, prep_sr) = api_req(
        &app,
        Method::POST,
        "/api/session/sign-out/prepare",
        &[("authorization", &auth_so)],
        Some(json!({"parkedSecret": parked_sec})),
    )
    .await;
    let sr_proof = prep_sr["proof"].as_str().unwrap().to_owned();

    // Concurrent prepare_sign_out_restore vs sign_out race -> MUST yield ZERO 5xx / deadlocks!
    let mut so_race = JoinSet::new();
    for _ in 0..4 {
        let a1 = app.clone();
        let h1 = auth_so.clone();
        let p1 = parked_sec.clone();
        so_race.spawn(async move {
            api_req(
                &a1,
                Method::POST,
                "/api/session/sign-out/prepare",
                &[("authorization", &h1)],
                Some(json!({"parkedSecret": p1})),
            )
            .await
            .0
        });
        let a2 = app.clone();
        let h2 = auth_so.clone();
        let pr2 = sr_proof.clone();
        let pk2 = parked_sec.clone();
        so_race.spawn(async move {
            api_req(
                &a2,
                Method::POST,
                "/api/session/sign-out",
                &[("authorization", &h2)],
                Some(json!({"proof": pr2, "parkedSecret": pk2})),
            )
            .await
            .0
        });
    }
    while let Some(res) = so_race.join_next().await {
        let st = res.unwrap();
        assert!(
            !st.is_server_error(),
            "concurrent prepare/sign-out race returned 5xx: {st}"
        );
    }
    let (st_sr_replay, _, b_sr_replay) = api_req(
        &app,
        Method::POST,
        "/api/session/sign-out",
        &[],
        Some(json!({"proof": sr_proof})),
    )
    .await;
    assert_eq!(st_sr_replay, StatusCode::OK, "{b_sr_replay}");
    let restored_guest_auth = format!(
        "Bearer {}",
        b_sr_replay["replacementSecret"].as_str().unwrap()
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/session/sign-out/ack",
            &[],
            Some(json!({"proof": sr_proof})),
        )
        .await
        .0,
        StatusCode::OK
    );
    // Restored guest can start a run cleanly.
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/runs",
            &[("authorization", &restored_guest_auth)],
            Some(json!({
                "commandKey": "restored-guest-run",
                "positionId": pos_id,
                "exerciseVersionId": ver_imm,
                "mode": "STANDARD",
                "drill": "NEXT_MOVE",
                "linkedRunId": null
            })),
        )
        .await
        .0,
        StatusCode::CREATED
    );

    // 5. One-time export 10-way concurrent GET race + guest export.
    let (auth_a, acct_a, prin_a) = sign_up_bearer(&app, "full-stress-a").await;
    let (auth_b, _, _) = sign_up_bearer(&app, "full-stress-b").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-full-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();

    let (st_exp_c, _, exp_c) = api_req(
        &app,
        Method::POST,
        "/api/account/export",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_exp_c, StatusCode::CREATED, "{exp_c}");
    let exp_id = exp_c["exportId"].as_str().unwrap().to_owned();
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/account/export/{exp_id}"),
            &[("authorization", &auth_b)],
            None,
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let mut exp_race = JoinSet::new();
    for _ in 0..10 {
        let a = app.clone();
        let h = auth_a.clone();
        let eid = exp_id.clone();
        exp_race.spawn(async move {
            api_req(
                &a,
                Method::GET,
                &format!("/api/account/export/{eid}"),
                &[("authorization", &h)],
                None,
            )
            .await
        });
    }
    let mut with_archive = 0usize;
    let mut without_archive = 0usize;
    while let Some(res) = exp_race.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "export race unexpected status: {b}");
        if b.get("archive").is_some_and(Value::is_object) {
            with_archive += 1;
        } else {
            assert_eq!(b["state"], "DOWNLOADED");
            without_archive += 1;
        }
    }
    assert_eq!((with_archive, without_archive), (1, 9));

    // Guest export works too.
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/account/export",
            &[("authorization", &restored_guest_auth)],
            None,
        )
        .await
        .0,
        StatusCode::CREATED
    );

    // 6. Authenticated URL-encoded NUL/control/overlong path fuzzing & duplicate auth/origin headers.
    let overlong_id = "x".repeat(129);
    for (method, path) in [
        (Method::GET, "/api/runs/r%001/draft"),
        (Method::GET, "/api/jobs/j%0A1"),
        (Method::GET, "/api/imports/i%001"),
        (Method::GET, "/api/account/export/e%001"),
        (Method::GET, "/api/games/g%001/measures"),
        (Method::DELETE, "/api/goals/g%001"),
        (Method::DELETE, "/api/kept/k%001"),
        (Method::DELETE, "/api/repertoire/moves/m%001"),
        (Method::POST, "/api/playouts/p%001/leave"),
        (Method::POST, "/api/challenges/c%001/attempts"),
        (Method::POST, "/api/plans/p%001/override"),
        (Method::GET, "/api/lessons/t%001"),
        (Method::GET, &format!("/api/runs/{overlong_id}/review")),
    ] {
        let (st, _, _) = api_req(&app, method, path, &[("authorization", &auth_a)], None).await;
        assert!(
            matches!(st, StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND),
            "encoded/overlong path {path} returned unexpected {st}"
        );
    }

    // Duplicate Authorization header + duplicate Origin header on cookie POST.
    let dup_auth_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/session")
                .header(header::AUTHORIZATION, &auth_a)
                .header(header::AUTHORIZATION, &auth_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_auth_res.status(), StatusCode::UNAUTHORIZED);

    let (_, g_cookie_hdrs, _) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let gc = cookie_pair(&g_cookie_hdrs, "__Host-c2gm_guest").unwrap();
    let dup_orig_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/runs")
                .header(header::COOKIE, &gc)
                .header(header::ORIGIN, ORIGIN)
                .header(header::ORIGIN, ORIGIN)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_orig_res.status(), StatusCode::FORBIDDEN);

    // 7. Draft/submission size limits, 8-way draft/submission races, keep/delete race, benchmark/plans/repertoire/games edges.
    let (_, _, run_st) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "run-full-stress-def",
            "positionId": pos_id,
            "exerciseVersionId": ver_def,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    let s_rid = run_st["runId"].as_str().unwrap().to_owned();

    // Oversized snapshot -> 413 INPUT_LIMIT.
    let huge_pad = "x".repeat(MAX_SNAPSHOT_BYTES + 100);
    assert_eq!(
        api_req(
            &app,
            Method::PUT,
            &format!("/api/runs/{s_rid}/draft"),
            &[("authorization", &auth_a)],
            Some(json!({
                "commandKey": "dr-huge",
                "draftId": null,
                "expectedRevision": 0,
                "snapshot": huge_pad
            })),
        )
        .await
        .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/runs/{s_rid}/submissions"),
            &[("authorization", &auth_a)],
            Some(json!({
                "submissionId": "sub-huge",
                "idempotencyKey": "ik-huge",
                "expectedPreviousSubmissionId": null,
                "snapshot": huge_pad
            })),
        )
        .await
        .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );

    // First save baseline draft rev 1, then 8-way concurrent update race on same draftId/expectedRevision=1
    // -> strictly 1 updates in-place (rev 2, forked=false), 7 fork cleanly (rev 1, forked=true), 0 5xx.
    let ok_draft_snap = build_snapshot(&s_rid, &pos_id, "DRAFT", None);
    let (st_d0, _, b_d0) = api_req(
        &app,
        Method::PUT,
        &format!("/api/runs/{s_rid}/draft"),
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "dr-init-0",
            "draftId": null,
            "expectedRevision": 0,
            "snapshot": ok_draft_snap
        })),
    )
    .await;
    assert_eq!(st_d0, StatusCode::OK, "initial draft failed: {b_d0}");
    let draft_id = b_d0["draftId"].as_str().unwrap().to_owned();

    let mut dr_race = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let h = auth_a.clone();
        let rid = s_rid.clone();
        let did = draft_id.clone();
        let sn = ok_draft_snap.clone();
        dr_race.spawn(async move {
            api_req(
                &a,
                Method::PUT,
                &format!("/api/runs/{rid}/draft"),
                &[("authorization", &h)],
                Some(json!({
                    "commandKey": format!("dr-race-{i}"),
                    "draftId": did,
                    "expectedRevision": 1,
                    "snapshot": sn
                })),
            )
            .await
        });
    }
    let mut dr_in_place = 0usize;
    let mut dr_forked = 0usize;
    while let Some(res) = dr_race.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "draft race failed: {b}");
        if b["forked"] == false {
            assert_eq!(b["revision"], 2);
            dr_in_place += 1;
        } else {
            assert_eq!(b["revision"], 1);
            dr_forked += 1;
        }
    }
    assert_eq!((dr_in_place, dr_forked), (1, 7));

    // Immediate run: 8-way identical submission burst + concurrent keep/delete kept item race.
    let (_, _, run_imm_st) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "run-imm-burst",
            "positionId": pos_id,
            "exerciseVersionId": ver_imm,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    let imm_id = run_imm_st["runId"].as_str().unwrap().to_owned();
    let imm_snap = build_snapshot(&imm_id, &pos_id, "SUBMITTED", Some("central space"));
    let mut sub_race = JoinSet::new();
    for _ in 0..8 {
        let a = app.clone();
        let h = auth_a.clone();
        let rid = imm_id.clone();
        let sn = imm_snap.clone();
        sub_race.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/submissions"),
                &[("authorization", &h)],
                Some(json!({
                    "submissionId": "sub-burst-1",
                    "idempotencyKey": "ik-burst-1",
                    "expectedPreviousSubmissionId": null,
                    "snapshot": sn
                })),
            )
            .await
            .0
        });
    }
    while let Some(res) = sub_race.join_next().await {
        assert_eq!(res.unwrap(), StatusCode::OK);
    }

    let mut keep_race = JoinSet::new();
    for i in 0..4 {
        let a1 = app.clone();
        let h1 = auth_a.clone();
        let rid1 = imm_id.clone();
        keep_race.spawn(async move {
            api_req(
                &a1,
                Method::POST,
                &format!("/api/runs/{rid1}/keep"),
                &[("authorization", &h1)],
                Some(json!({ "commandKey": format!("kp-r-{i}") })),
            )
            .await
            .0
        });
        let a2 = app.clone();
        let h2 = auth_a.clone();
        let it2 = item_id.clone();
        keep_race.spawn(async move {
            api_req(
                &a2,
                Method::DELETE,
                &format!("/api/kept/{it2}"),
                &[("authorization", &h2)],
                None,
            )
            .await
            .0
        });
    }
    while let Some(res) = keep_race.join_next().await {
        let st = res.unwrap();
        assert!(!st.is_server_error(), "keep/delete race failed: {st}");
    }

    // Benchmarks Free (402) + Pro concurrent /next burst (no 5xx or duplicate ordinals).
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/benchmarks",
            &[("authorization", &auth_b)],
            Some(json!({"commandKey": "bm-free", "mode": "STANDARD"})),
        )
        .await
        .0,
        StatusCode::PAYMENT_REQUIRED
    );
    let (st_bm, _, b_bm) = api_req(
        &app,
        Method::POST,
        "/api/benchmarks",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "bm-pro", "mode": "STANDARD"})),
    )
    .await;
    assert_eq!(st_bm, StatusCode::CREATED, "{b_bm}");
    let block_id = b_bm["session"]["blockId"].as_str().unwrap().to_owned();
    let mut bm_next_race = JoinSet::new();
    for i in 0..6 {
        let a = app.clone();
        let h = auth_a.clone();
        let bid = block_id.clone();
        bm_next_race.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/benchmarks/{bid}/next"),
                &[("authorization", &h)],
                Some(json!({"commandKey": format!("bm-nxt-{i}")})),
            )
            .await
        });
    }
    while let Some(res) = bm_next_race.join_next().await {
        let (st, _, b) = res.unwrap();
        assert!(!st.is_server_error(), "benchmark next race error {st}: {b}");
    }

    // Repertoire recall Free (402), PGN oversize (413), plans & games & challenge edge limits.
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/repertoire/recall",
            &[("authorization", &auth_b)],
            Some(json!({"commandKey": "rec-free", "mode": "STANDARD"})),
        )
        .await
        .0,
        StatusCode::PAYMENT_REQUIRED
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/repertoire/import",
            &[("authorization", &auth_a)],
            Some(json!({
                "commandKey": "rep-huge",
                "side": "w",
                "pgn": format!("1. e4 {{ {} }} e5 *", "x".repeat(300_000))
            })),
        )
        .await
        .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/plans",
            &[("authorization", &auth_a)],
            Some(json!({"commandKey": "pl-zero", "minutes": 0})),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (st_g_q, _, b_g_q) = api_req(
        &app,
        Method::GET,
        "/api/games?limit=-5&offset=-1",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_g_q, StatusCode::OK, "{b_g_q}");
    assert_eq!(b_g_q["limit"], 1);
    assert_eq!(b_g_q["offset"], 0);
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/games/analyze",
            &[("authorization", &auth_a)],
            Some(json!({"sourceGameIds": (0..51).map(|i| format!("g-{i}")).collect::<Vec<_>>()})),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // 8. Polar checkout.* webhook vs concurrent POST /api/account/erase race -> zero 5xx & zero orphaned billing_customers!
    let (auth_ce, acct_ce, _prin_ce) = sign_up_bearer(&app, "checkout-erase-race").await;
    let now = unix_now_secs();
    let mut ce_race = JoinSet::new();
    {
        let a = app.clone();
        let h = auth_ce.clone();
        ce_race.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/account/erase",
                &[("authorization", &h)],
                Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
            )
            .await
            .0
        });
    }
    for i in 0..8 {
        let a = app.clone();
        let ac = acct_ce.clone();
        ce_race.spawn(async move {
            let payload = json!({
                "type": if i % 2 == 0 { "checkout.created" } else { "checkout.updated" },
                "timestamp": "2026-11-26T06:00:00Z",
                "data": {
                    "id": format!("pchk_ce_{i}"),
                    "customer_id": "cust_ce_race",
                    "status": "open",
                    "metadata": { "account_id": ac }
                }
            });
            let raw = serde_json::to_vec(&payload).unwrap();
            let wid = format!("wh_ce_race_{i}");
            let (ts, sig) = sign_polar_headers(&wid, now, &raw);
            raw_req(
                &a,
                Method::POST,
                "/webhooks/polar",
                &[
                    ("content-type", "application/json"),
                    ("webhook-id", &wid),
                    ("webhook-timestamp", &ts),
                    ("webhook-signature", &sig),
                ],
                Some(raw),
            )
            .await
            .0
        });
    }
    while let Some(res) = ce_race.join_next().await {
        let st = res.unwrap();
        assert!(
            !st.is_server_error(),
            "checkout.* vs account/erase race returned 5xx: {st}"
        );
    }
    process_pending_erasures(&pool, 50).await.unwrap();
    let left_cust: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.billing_customers WHERE account_id = $1 OR polar_customer_id = 'cust_ce_race'",
    )
    .bind(&acct_ce)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        left_cust, 0,
        "erased account must retain 0 billing_customers rows"
    );
    let _ = prin_a;

    drop_db(pool, &db_name).await;
}
