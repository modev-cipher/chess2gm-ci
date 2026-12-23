//! Exhaustive endpoint variation, edge-case, concurrency, and security regression tests
//! covering every route in `chess2gm_api::router`.
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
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
    erasure::{ERASURE_CONFIRMATION_PHRASE, initiate_account_erasure, process_pending_erasures},
    games::analysis::{GamePositionEvaluator, PositionEvalResult, process_one_game_analysis_step},
    identity::{CompositeIdentityPort, InMemoryMailer},
    playout::{
        engine_opponent::EngineBandedOpponent,
        opponent::{PlayOutEvaluator, PlayOutPositionEval},
    },
    progression::consistency,
    repertoire::{RepertoireConfig, soundness::assess_off_repertoire_move},
    router,
    settings::{self, SettingsSpec},
    storage::{
        Repository, StorageError, accounts::HandoffCipher, benchmarks::build_forms,
        lessons::import_lesson_path, migrate,
    },
};
use chess2gm_contracts::ReplayRequest;
use chess2gm_domain::{position_key, replay};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tokio::task::JoinSet;
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const MANIFEST_SHA: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const WEBHOOK_RAW_KEY: &[u8] = b"polar_test_secret_key_32_bytes!!";
const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const ENDGAME_FEN: &str = "4k3/8/8/8/8/8/P7/4K3 w - - 0 1";

fn webhook_secret() -> String {
    format!("whsec_{}", STANDARD.encode(WEBHOOK_RAW_KEY))
}

async fn isolated_db(prefix: &str) -> (PgPool, String) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let admin = PgPool::connect(&url).await.unwrap();
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).unwrap();
    let db_name = format!("c2gm_{prefix}_{:08x}", u32::from_le_bytes(b));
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
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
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

struct ScriptedPolarPort {
    checkout_calls: AtomicUsize,
    portal_calls: AtomicUsize,
    delay_ms: u64,
    fail_mode: AtomicUsize, // 0=ok, 1=unavailable, 2=rejected
    pool_to_erase: Option<(PgPool, String)>,
}

impl Default for ScriptedPolarPort {
    fn default() -> Self {
        Self {
            checkout_calls: AtomicUsize::new(0),
            portal_calls: AtomicUsize::new(0),
            delay_ms: 0,
            fail_mode: AtomicUsize::new(0),
            pool_to_erase: None,
        }
    }
}

impl BillingPort for ScriptedPolarPort {
    fn create_checkout<'a>(
        &'a self,
        input: CreateCheckoutInput,
    ) -> Pin<Box<dyn Future<Output = Result<PolarCheckoutResponse, BillingError>> + Send + 'a>>
    {
        Box::pin(async move {
            let n = self.checkout_calls.fetch_add(1, Ordering::SeqCst) + 1;
            if self.delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
            }
            if let Some((ref pool, ref acct_id)) = self.pool_to_erase {
                let _ = initiate_account_erasure(pool, acct_id).await;
            }
            match self.fail_mode.load(Ordering::SeqCst) {
                1 => Err(BillingError::Unavailable),
                2 => Err(BillingError::Rejected),
                _ => Ok(PolarCheckoutResponse {
                    polar_checkout_id: format!("pchk_{}_{n}", input.plan_key),
                    checkout_url: format!("https://polar.sh/checkout/pchk_{}_{n}", input.plan_key),
                }),
            }
        })
    }

    fn create_customer_portal<'a>(
        &'a self,
        polar_customer_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, BillingError>> + Send + 'a>> {
        let cid = polar_customer_id.to_owned();
        Box::pin(async move {
            self.portal_calls.fetch_add(1, Ordering::SeqCst);
            Ok(format!("https://polar.sh/portal/{cid}"))
        })
    }
}

struct StubPlayOutEval {
    cp: i32,
}

impl PlayOutEvaluator for StubPlayOutEval {
    fn evaluate_position<'a>(
        &'a self,
        _fen: &'a str,
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        let cp = self.cp;
        Box::pin(async move {
            Ok(PlayOutPositionEval {
                centipawns_white: Some(cp),
                mate_white: None,
            })
        })
    }
}

struct ExtremeSoundnessEval;

impl PlayOutEvaluator for ExtremeSoundnessEval {
    fn evaluate_position<'a>(
        &'a self,
        fen: &'a str,
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PlayOutPositionEval, StorageError>> + Send + 'a>> {
        let is_root = fen == START_FEN;
        Box::pin(async move {
            Ok(PlayOutPositionEval {
                centipawns_white: Some(if is_root {
                    -2_000_000_000
                } else {
                    2_000_000_000
                }),
                mate_white: None,
            })
        })
    }
}

#[allow(dead_code)]
struct FixedGameEval;

impl GamePositionEvaluator for FixedGameEval {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        _moves: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(PositionEvalResult {
                centipawns_white: Some(15),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

struct DelayedGameEval {
    pool: PgPool,
    job_id: String,
    action_done: Arc<AtomicUsize>,
    erase_account_id: Option<String>,
}

impl GamePositionEvaluator for DelayedGameEval {
    fn evaluate_position<'a>(
        &'a self,
        _root_fen: &'a str,
        _moves: &'a [String],
        _depth: u32,
    ) -> Pin<Box<dyn Future<Output = Result<PositionEvalResult, StorageError>> + Send + 'a>> {
        let pool = self.pool.clone();
        let job_id = self.job_id.clone();
        let done = self.action_done.clone();
        let erase_acct = self.erase_account_id.clone();
        Box::pin(async move {
            if done.swap(1, Ordering::SeqCst) == 0 {
                if let Some(acct_id) = erase_acct {
                    let _ = initiate_account_erasure(&pool, &acct_id).await;
                } else {
                    sqlx::query("UPDATE c2gm.game_analysis_jobs SET lease_token = lease_token + 10 WHERE job_id = $1")
                        .bind(&job_id)
                        .execute(&pool)
                        .await
                        .unwrap();
                }
            }
            Ok(PositionEvalResult {
                centipawns_white: Some(20),
                mate_white: None,
                best_uci: Some("e2e4".to_owned()),
            })
        })
    }
}

fn app_with_proxies(
    pool: PgPool,
    mailer: Option<Arc<InMemoryMailer>>,
    polar: Option<Arc<dyn BillingPort>>,
    secret: Option<String>,
    playout_eval: Option<Arc<dyn PlayOutEvaluator>>,
    trusted_proxies: TrustedProxies,
) -> Router {
    let mut repo = Repository::new(pool.clone(), 4, 8, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_SHA)
        .unwrap();
    if let Some(eval) = playout_eval {
        repo = repo.with_playout_opponent(Arc::new(EngineBandedOpponent::new(eval)));
    }
    let mut id = CompositeIdentityPort::new(true);
    if let Some(m) = mailer {
        id = id.with_mailer(m);
    }
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies,
        handoff_cipher: HandoffCipher::from_key_bytes([5u8; 32]).unwrap(),
        identity: Some(Arc::new(id)),
        billing: BillingConfig {
            webhook_secret: secret,
            default_success_url: Some("https://practice.example/done".into()),
            port: polar,
            product_monthly: Some("prod_monthly_1".into()),
            product_annual: Some("prod_annual_1".into()),
        },
        audit_engine_verified: true,
    })
}

fn app_with(
    pool: PgPool,
    mailer: Option<Arc<InMemoryMailer>>,
    polar: Option<Arc<dyn BillingPort>>,
    secret: Option<String>,
    playout_eval: Option<Arc<dyn PlayOutEvaluator>>,
) -> Router {
    app_with_proxies(
        pool,
        mailer,
        polar,
        secret,
        playout_eval,
        TrustedProxies::default(),
    )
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
    let res = app
        .clone()
        .oneshot(
            builder
                .body(body.map(Body::from).unwrap_or_else(Body::empty))
                .unwrap(),
        )
        .await
        .unwrap();
    let (parts, b) = res.into_parts();
    let bytes = b.collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (parts.status, parts.headers, json)
}

async fn api_req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut h = headers_kv.to_vec();
    let bytes = body.map(|v| {
        h.push(("content-type", "application/json"));
        v.to_string().into_bytes()
    });
    raw_req(app, method, uri, &h, bytes).await
}

fn cookie_pair(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all(header::SET_COOKIE) {
        if let Ok(s) = val.to_str()
            && let Some(first) = s.split(';').next()
            && let Some((k, _)) = first.split_once('=')
            && k.trim() == name
        {
            return Some(first.to_owned());
        }
    }
    None
}

async fn sign_up_bearer(app: &Router, subject: &str) -> (String, String, String) {
    let (st_s, _, st) = api_req(
        app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({ "subject": subject, "transport": "bearer" })),
    )
    .await;
    assert_eq!(st_s, StatusCode::OK, "{st}");
    let (st_c, _, done) = api_req(
        app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({ "state": st["state"], "token": subject, "transport": "bearer" })),
    )
    .await;
    assert_eq!(st_c, StatusCode::OK, "{done}");
    let secret = done["secret"].as_str().unwrap().to_owned();
    let acct_id = done["accountId"].as_str().unwrap().to_owned();
    let auth = format!("Bearer {secret}");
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

async fn send_webhook(
    app: &Router,
    webhook_id: &str,
    ts_secs: i64,
    payload: &Value,
) -> (StatusCode, Value) {
    let raw = serde_json::to_vec(payload).unwrap();
    let mut signed = format!("{webhook_id}.{ts_secs}.").into_bytes();
    signed.extend_from_slice(&raw);
    let mac = hmac_sha256(WEBHOOK_RAW_KEY, &signed);
    let sig = format!("v1,{}", STANDARD.encode(mac));
    let ts_str = ts_secs.to_string();
    let (st, _, body) = raw_req(
        app,
        Method::POST,
        "/webhooks/polar",
        &[
            ("content-type", "application/json"),
            ("webhook-id", webhook_id),
            ("webhook-timestamp", &ts_str),
            ("webhook-signature", &sig),
        ],
        Some(raw),
    )
    .await;
    (st, body)
}

async fn seed_manifests(pool: &PgPool) {
    for sha in [MANIFEST_SHA, VERIFY_SHA] {
        sqlx::query(
            "INSERT INTO c2gm.evaluator_manifests(manifest_sha256, descriptor)
             VALUES($1, '{\"v\":1}'::jsonb) ON CONFLICT DO NOTHING",
        )
        .bind(sha)
        .execute(pool)
        .await
        .unwrap();
    }
}

struct SeedItemSpec<'a> {
    prefix: &'a str,
    fen: &'a str,
    owner: Option<&'a str>,
    pool_kind: &'a str,
    drill: &'a str,
    interaction: &'a str,
    answer_kind: &'a str,
    truth: Value,
    prompt: Value,
}

async fn seed_training_item(pool: &PgPool, spec: SeedItemSpec<'_>) -> (String, String, String) {
    seed_training_item_with_policy(pool, spec, None).await
}

async fn seed_training_item_with_policy(
    pool: &PgPool,
    spec: SeedItemSpec<'_>,
    policy_override: Option<&str>,
) -> (String, String, String) {
    let pos_id = format!("{}-pos", spec.prefix);
    let item_id = format!("{}-item", spec.prefix);
    let ver_id = format!("{}-ver", spec.prefix);
    let pkey = position_key(spec.fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id, root_fen, history, provenance, rights_status, owner_principal_id, position_key)
         VALUES($1, $2, $3, '{\"source\":\"test\"}'::jsonb, 'SYNTHETIC', $4, $5)",
    )
    .bind(&pos_id)
    .bind(spec.fen)
    .bind(json!({"startFen": spec.fen, "moves": [], "completeness": "COMPLETE"}))
    .bind(spec.owner)
    .bind(&pkey)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id, pool, owner_principal_id, source, rights_tag)
         VALUES($1, $2, $3, '{\"sourceId\":\"t\",\"rightsTag\":\"OWN\",\"locator\":\"1\"}'::jsonb, 'SYNTHETIC')",
    )
    .bind(&item_id)
    .bind(spec.pool_kind)
    .bind(spec.owner)
    .execute(pool)
    .await
    .unwrap();

    let (truth_src, default_pol, review_form) = if spec.drill == "PLAY_OUT" {
        ("RUBRIC", "DEFERRED", "EXACT_POSITION")
    } else {
        let kind = spec
            .truth
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("KEYED_ANSWER");
        (kind, policy_override.unwrap_or("STAGED"), "SAME_THEME")
    };
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id, position_id, rubric, status, verification_sha256,
           item_id, version_number, skill, theme, depth, truth_source_type, default_review_policy,
           interaction, answer_kind, difficulty_band, review_form, must_know, drill, prompt
         ) VALUES(
           $1, $2, $3, 'VALIDATED', $4, $5, 1, 'TACTICS', 'fork', 'DECISION',
           $6, $7, $8, $9, 2, $10, false, $11, $12
         )",
    )
    .bind(&ver_id)
    .bind(&pos_id)
    .bind(&spec.truth)
    .bind(VERIFY_SHA)
    .bind(&item_id)
    .bind(truth_src)
    .bind(default_pol)
    .bind(spec.interaction)
    .bind(spec.answer_kind)
    .bind(review_form)
    .bind(spec.drill)
    .bind(spec.prompt)
    .execute(pool)
    .await
    .unwrap();
    (pos_id, item_id, ver_id)
}

#[tokio::test]
async fn repertoire_soundness_saturates_extreme_cp_values() {
    let cfg = RepertoireConfig::default();
    let res = assess_off_repertoire_move(
        Some(&ExtremeSoundnessEval),
        START_FEN,
        "e2e4",
        &cfg,
        Some(MANIFEST_SHA),
    )
    .await;
    assert_eq!(res.cp_loss, Some(0));
}

#[tokio::test]
async fn router_handles_missing_backend_and_protocol_boundaries() {
    let app = router(AppState::default());

    let (st_live, h_live, b_live) = api_req(&app, Method::GET, "/api/health/live", &[], None).await;
    assert_eq!(st_live, StatusCode::OK);
    assert_eq!(b_live["status"], "ok");
    assert_eq!(h_live["x-content-type-options"], "nosniff");
    assert_eq!(h_live["x-frame-options"], "DENY");
    assert_eq!(h_live["referrer-policy"], "no-referrer");

    let (st_ready, _, b_ready) = api_req(&app, Method::GET, "/api/health/ready", &[], None).await;
    assert_eq!(st_ready, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(b_ready["status"], "unavailable");

    let (st_404, _, _) = api_req(&app, Method::GET, "/api/no-such-route", &[], None).await;
    assert_eq!(st_404, StatusCode::NOT_FOUND);

    let (st_405, _, b_405) = api_req(&app, Method::DELETE, "/api/guests", &[], None).await;
    assert_eq!(st_405, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(b_405["error"]["code"], "METHOD_NOT_ALLOWED");

    let huge = vec![b' '; 2_300_001];
    let (st_big, _, _) = raw_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("content-type", "application/json")],
        Some(huge),
    )
    .await;
    assert_eq!(st_big, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn router_all_protected_endpoints_auth_csrf_and_pending_decision_matrix() {
    let (pool, db_name) = isolated_db("ev_matrix").await;
    let mailer = Arc::new(InMemoryMailer::default());
    let app = app_with(
        pool.clone(),
        Some(mailer),
        None,
        Some(webhook_secret()),
        None,
    );

    let protected: &[(Method, &str, Option<&str>)] = &[
        (Method::GET, "/api/billing/entitlement", None),
        (
            Method::POST,
            "/api/billing/checkout",
            Some(r#"{"planKey":"pro_monthly","idempotencyKey":"k"}"#),
        ),
        (Method::POST, "/api/billing/portal", None),
        (Method::POST, "/api/account/revoke-all", None),
        (Method::POST, "/api/account/claim", None),
        (Method::GET, "/api/account/guest/set-aside", None),
        (Method::POST, "/api/account/guest/set-aside", None),
        (Method::POST, "/api/account/guest/set-aside/prepare", None),
        (Method::POST, "/api/account/guest/set-aside/ack", None),
        (Method::POST, "/api/session/sign-out/prepare", None),
        (Method::POST, "/api/account/export", None),
        (Method::GET, "/api/account/export/exp-1", None),
        (
            Method::POST,
            "/api/account/erase",
            Some(r#"{"confirmation":"ERASE"}"#),
        ),
        (
            Method::POST,
            "/api/account/guest/erase",
            Some(r#"{"confirmation":"ERASE"}"#),
        ),
        (Method::GET, "/api/games", None),
        (
            Method::POST,
            "/api/games/analyze",
            Some(r#"{"sourceGameIds":["g1"]}"#),
        ),
        (Method::GET, "/api/games/baselines", None),
        (Method::GET, "/api/games/g1/measures", None),
        (Method::GET, "/api/progression", None),
        (Method::GET, "/api/progress/summary", None),
        (
            Method::POST,
            "/api/plans",
            Some(r#"{"commandKey":"ck","minutes":15}"#),
        ),
        (
            Method::POST,
            "/api/plans/p1/override",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (Method::GET, "/api/lessons/fork", None),
        (
            Method::POST,
            "/api/lessons/lv1/items/1/run",
            Some(r#"{"commandKey":"ck","mode":"STANDARD"}"#),
        ),
        (Method::GET, "/api/repertoire", None),
        (
            Method::PUT,
            "/api/repertoire/moves",
            Some(
                r#"{"side":"w","rootFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moveUci":"e2e4"}"#,
            ),
        ),
        (Method::DELETE, "/api/repertoire/moves/m1", None),
        (
            Method::POST,
            "/api/repertoire/import",
            Some(r#"{"commandKey":"ck","side":"w","pgn":"1. e4 e5"}"#),
        ),
        (Method::GET, "/api/repertoire/proposals", None),
        (
            Method::POST,
            "/api/repertoire/recall",
            Some(r#"{"commandKey":"ck","mode":"STANDARD"}"#),
        ),
        (Method::GET, "/api/personal", None),
        (
            Method::POST,
            "/api/runs/r1/playout",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/runs/r1/playout/retry",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/playouts/a1/moves",
            Some(r#"{"commandKey":"ck","move":"e2e4"}"#),
        ),
        (
            Method::POST,
            "/api/playouts/a1/leave",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/benchmarks",
            Some(r#"{"commandKey":"ck","mode":"STANDARD"}"#),
        ),
        (Method::GET, "/api/benchmarks/status", None),
        (Method::GET, "/api/benchmarks/results", None),
        (
            Method::POST,
            "/api/benchmarks/b1/next",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/benchmarks/b1/close",
            Some(r#"{"commandKey":"ck","abandoned":false}"#),
        ),
        (Method::GET, "/api/goals", None),
        (
            Method::POST,
            "/api/goals",
            Some(r#"{"kind":"TRAINING_DAYS","detail":{}}"#),
        ),
        (
            Method::PUT,
            "/api/goals/weekly-target",
            Some(r#"{"targetDays":3}"#),
        ),
        (Method::DELETE, "/api/goals/g1", None),
        (Method::GET, "/api/kept", None),
        (Method::DELETE, "/api/kept/i1", None),
        (
            Method::POST,
            "/api/runs/r1/keep",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/imports",
            Some(r#"{"commandKey":"ck","platform":"LICHESS","username":"bob"}"#),
        ),
        (Method::GET, "/api/imports/i1", None),
        (Method::POST, "/api/imports/i1/cancel", None),
        (Method::GET, "/api/jobs/j1", None),
        (Method::POST, "/api/jobs/j1/cancel", None),
        (
            Method::POST,
            "/api/submissions/s1/recover",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/runs",
            Some(
                r#"{"commandKey":"ck","positionId":"p","exerciseVersionId":null,"mode":"STANDARD","drill":"MIXED","linkedRunId":null}"#,
            ),
        ),
        (
            Method::POST,
            "/api/runs/r1/submissions",
            Some(
                r#"{"submissionId":"s1","idempotencyKey":"k","expectedPreviousSubmissionId":null,"snapshot":"{}"}"#,
            ),
        ),
        (Method::GET, "/api/runs/r1/review", None),
        (Method::GET, "/api/runs/r1/receipt", None),
        (
            Method::POST,
            "/api/runs/r1/give-up",
            Some(r#"{"commandKey":"ck"}"#),
        ),
        (
            Method::POST,
            "/api/runs/r1/help",
            Some(r#"{"commandKey":"ck","expectedSubmissionId":"s1","tier":"PINPOINT"}"#),
        ),
        (Method::POST, "/api/help/e1/ack", None),
        (
            Method::POST,
            "/api/runs/r1/challenges",
            Some(r#"{"commandKey":"ck","helpEventId":"e1","faultIds":[]}"#),
        ),
        (
            Method::POST,
            "/api/challenges/c1/attempts",
            Some(r#"{"commandKey":"ck","moves":[]}"#),
        ),
        (
            Method::POST,
            "/api/runs/r1/blind-check",
            Some(r#"{"commandKey":"ck","action":"CONFIRM"}"#),
        ),
        (Method::GET, "/api/runs/r1/draft", None),
        (
            Method::PUT,
            "/api/runs/r1/draft",
            Some(r#"{"commandKey":"ck","draftId":null,"expectedRevision":0,"snapshot":"{}"}"#),
        ),
    ];

    // 1. Every protected route rejects missing credentials AND garbage handoff cookies with 401 + WWW-Authenticate!
    for (method, path, body) in protected {
        let headers_unauth: &[(&str, &str)] = if body.is_some() {
            &[("content-type", "application/json")]
        } else {
            &[]
        };
        let (st, hdrs, _) = raw_req(
            &app,
            method.clone(),
            path,
            headers_unauth,
            body.map(|s| s.as_bytes().to_vec()),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "unauth {method} {path}");
        assert_eq!(hdrs[header::WWW_AUTHENTICATE], "Bearer");

        // Garbage c2gm_handoff cookie MUST NEVER pass auth extraction (`auth.rs` Defect #5)!
        let mut h_hoff = vec![
            ("cookie", "__Host-c2gm_handoff=forged-garbage-proof"),
            ("origin", ORIGIN),
        ];
        if body.is_some() {
            h_hoff.push(("content-type", "application/json"));
        }
        let (st_hoff, _, b_hoff) = raw_req(
            &app,
            method.clone(),
            path,
            &h_hoff,
            body.map(|s| s.as_bytes().to_vec()),
        )
        .await;
        assert_eq!(
            st_hoff,
            StatusCode::UNAUTHORIZED,
            "garbage handoff {method} {path}: {b_hoff}"
        );

        // Invalid guest cookie + garbage handoff cookie MUST also return 401!
        let mut h_mix = vec![
            (
                "cookie",
                "__Host-c2gm_guest=invalid; __Host-c2gm_handoff=forged",
            ),
            ("origin", ORIGIN),
        ];
        if body.is_some() {
            h_mix.push(("content-type", "application/json"));
        }
        let (st_badg, _, _) = raw_req(
            &app,
            method.clone(),
            path,
            &h_mix,
            body.map(|s| s.as_bytes().to_vec()),
        )
        .await;
        assert_eq!(
            st_badg,
            StatusCode::UNAUTHORIZED,
            "bad guest+handoff {method} {path}"
        );
    }

    // 2. Cookie transport CSRF guard + pending guest decision gate across Principal routes!
    let (_, g_hdrs, _) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let g_cookie = cookie_pair(&g_hdrs, "__Host-c2gm_guest").unwrap();
    let g_secret = g_cookie.split_once('=').unwrap().1.to_owned();

    // Mixed Bearer + Cookie rejected; duplicate Authorization rejected; missing/foreign Origin rejected on POST/PUT/DELETE!
    let (st_mix, _, _) = api_req(
        &app,
        Method::GET,
        "/api/progression",
        &[
            ("authorization", &format!("Bearer {g_secret}")),
            ("cookie", &g_cookie),
        ],
        None,
    )
    .await;
    assert_eq!(st_mix, StatusCode::UNAUTHORIZED);

    let (st_csrf_none, _, _) = api_req(
        &app,
        Method::POST,
        "/api/plans",
        &[("cookie", &g_cookie)],
        Some(json!({"commandKey":"c1","minutes":15})),
    )
    .await;
    assert_eq!(st_csrf_none, StatusCode::FORBIDDEN);
    let (st_csrf_evil, _, _) = api_req(
        &app,
        Method::POST,
        "/api/plans",
        &[("cookie", &g_cookie), ("origin", "https://evil.example")],
        Some(json!({"commandKey":"c1","minutes":15})),
    )
    .await;
    assert_eq!(st_csrf_evil, StatusCode::FORBIDDEN);

    // Sign in on cookie while keeping guest cookie -> pending decision!
    let (_, _, st_t) = api_req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[("origin", ORIGIN)],
        Some(json!({"subject":"pending-mat","transport":"cookie"})),
    )
    .await;
    let (_, s_hdrs, _) = api_req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[("origin", ORIGIN), ("cookie", &g_cookie)],
        Some(json!({"state": st_t["state"], "token":"pending-mat", "transport":"cookie"})),
    )
    .await;
    let s_cookie = cookie_pair(&s_hdrs, "__Host-c2gm_session").unwrap();
    let pending = format!("{g_cookie}; {s_cookie}");

    for (method, path, body) in [
        (Method::GET, "/api/games", None),
        (Method::GET, "/api/progression", None),
        (Method::GET, "/api/progress/summary", None),
        (
            Method::POST,
            "/api/plans",
            Some(json!({"commandKey":"p-blk","minutes":15})),
        ),
        (Method::GET, "/api/lessons/fork", None),
        (Method::GET, "/api/repertoire", None),
        (Method::GET, "/api/personal", None),
        (Method::GET, "/api/goals", None),
        (Method::GET, "/api/kept", None),
        (Method::GET, "/api/benchmarks/status", None),
        (
            Method::POST,
            "/api/billing/checkout",
            Some(json!({"planKey":"pro_monthly","idempotencyKey":"chk-pend"})),
        ),
        (Method::POST, "/api/billing/portal", None),
        (Method::POST, "/api/account/export", None),
        (
            Method::POST,
            "/api/account/erase",
            Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
        ),
    ] {
        let (st, _, b) = api_req(
            &app,
            method.clone(),
            path,
            &[("cookie", &pending), ("origin", ORIGIN)],
            body,
        )
        .await;
        assert_eq!(
            st,
            StatusCode::CONFLICT,
            "pending block {method} {path}: {b}"
        );
        assert_eq!(
            b["error"]["code"], "GUEST_DECISION_PENDING",
            "{method} {path}"
        );
    }

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn auth_mailer_unconfigured_and_account_endpoint_variations() {
    let (pool, db_name) = isolated_db("ev_auth").await;
    // Mailer intentionally None (`main.rs` behavior when no mail delivery port is configured).
    let app_no_mail = app_with(pool.clone(), None, None, Some(webhook_secret()), None);

    // Bug #4: magic-link/start MUST NOT return accepted=true when mailer is unconfigured!
    let (st_ml, _, b_ml) = api_req(
        &app_no_mail,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email":"player@example.com","transport":"bearer"})),
    )
    .await;
    assert_eq!(
        st_ml,
        StatusCode::SERVICE_UNAVAILABLE,
        "unconfigured mailer must fail 503, got {b_ml}"
    );
    assert_eq!(b_ml["error"]["code"], "IDENTITY_UNAVAILABLE");

    // Configure mailer and test remaining auth/export/erasure variations.
    let mailer = Arc::new(InMemoryMailer::default());
    let app = app_with(
        pool.clone(),
        Some(mailer.clone()),
        None,
        Some(webhook_secret()),
        None,
    );

    let (st_unk_p, _, _) = api_req(
        &app,
        Method::POST,
        "/api/auth/github/start",
        &[],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    assert_eq!(st_unk_p, StatusCode::BAD_REQUEST);

    let (st_bad_e, _, _) = api_req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email":"not-an-email","transport":"bearer"})),
    )
    .await;
    assert_eq!(st_bad_e, StatusCode::BAD_REQUEST);

    let (st_g_no_cfg, _, _) = api_req(
        &app,
        Method::POST,
        "/api/auth/google/start",
        &[],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    assert_eq!(st_g_no_cfg, StatusCode::SERVICE_UNAVAILABLE);

    // Public plans endpoint accessible unauthenticated; health ready 200 when pool present & audit_engine_verified=true.
    let (st_ready, _, _) = api_req(&app, Method::GET, "/api/health/ready", &[], None).await;
    assert_eq!(st_ready, StatusCode::OK);
    let (st_plans, _, b_plans) = api_req(&app, Method::GET, "/api/billing/plans", &[], None).await;
    assert_eq!(st_plans, StatusCode::OK);
    assert_eq!(b_plans["plans"].as_array().unwrap().len(), 2);

    // Sign in A & B, test export isolation & daily quota & guest erasure.
    let (auth_a, _, _) = sign_up_bearer(&app, "ev-auth-a").await;
    let (auth_b, _, _) = sign_up_bearer(&app, "ev-auth-b").await;
    let (st_ex_a, _, ex_a) = api_req(
        &app,
        Method::POST,
        "/api/account/export",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_ex_a, StatusCode::CREATED);
    let exp_id = ex_a["exportId"].as_str().unwrap();
    let (st_ex_cross, _, _) = api_req(
        &app,
        Method::GET,
        &format!("/api/account/export/{exp_id}"),
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(st_ex_cross, StatusCode::NOT_FOUND);

    // Guest erase via /api/account/guest/erase
    let (_, _, g_body) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    let g_sec = g_body["secret"].as_str().unwrap();
    let (st_ge_bad, _, _) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/erase",
        &[("authorization", &format!("Bearer {g_sec}"))],
        Some(json!({"confirmation":"nope"})),
    )
    .await;
    assert_eq!(st_ge_bad, StatusCode::UNPROCESSABLE_ENTITY);
    let (st_ge_ok, _, _) = api_req(
        &app,
        Method::POST,
        "/api/account/guest/erase",
        &[("authorization", &format!("Bearer {g_sec}"))],
        Some(json!({"confirmation":ERASURE_CONFIRMATION_PHRASE})),
    )
    .await;
    assert_eq!(st_ge_ok, StatusCode::ACCEPTED);
    let (st_ge_after, _, _) = api_req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &format!("Bearer {g_sec}"))],
        None,
    )
    .await;
    assert_eq!(st_ge_after, StatusCode::UNAUTHORIZED);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn billing_checkout_races_deactivated_plan_and_webhook_edge_cases() {
    let (pool, db_name) = isolated_db("ev_bill").await;
    let polar_slow = Arc::new(ScriptedPolarPort {
        delay_ms: 80,
        ..Default::default()
    });
    let app = app_with(
        pool.clone(),
        None,
        Some(polar_slow.clone()),
        Some(webhook_secret()),
        None,
    );

    let (auth_a, acct_a, _) = sign_up_bearer(&app, "ev-bill-a").await;
    let (auth_b, acct_b, _) = sign_up_bearer(&app, "ev-bill-b").await;
    let (auth_c, acct_c, _) = sign_up_bearer(&app, "ev-bill-c").await;

    // 1. Deactivating `pro_annual` in `c2gm.billing_plans` MUST prevent checkout instead of falling back to env product (Bug #1a).
    sqlx::query("UPDATE c2gm.billing_plans SET active = false WHERE plan_key = 'pro_annual'")
        .execute(&pool)
        .await
        .unwrap();
    let (st_deact, _, b_deact) = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({"planKey": "pro_annual", "idempotencyKey": "k-deact"})),
    )
    .await;
    assert_ne!(
        st_deact,
        StatusCode::CREATED,
        "deactivated plan must not succeed: {b_deact}"
    );
    assert_eq!(polar_slow.checkout_calls.load(Ordering::SeqCst), 0);

    // 2. Concurrent checkouts for SAME account (same idempotencyKey AND different idempotencyKey) MUST call Polar AT MOST ONCE (Bug #1b).
    let hdrs_a = [("authorization", auth_a.as_str())];
    let req1 = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &hdrs_a,
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "race-same"})),
    );
    let req2 = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &hdrs_a,
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "race-same"})),
    );
    let req3 = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &hdrs_a,
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "race-diff"})),
    );
    let ((s1, _, b1), (s2, _, b2), (s3, _, b3)) = tokio::join!(req1, req2, req3);
    assert_eq!(
        polar_slow.checkout_calls.load(Ordering::SeqCst),
        1,
        "concurrent checkouts created duplicate Polar sessions: {b1} {b2} {b3}"
    );
    let created_id = [&b1, &b2, &b3]
        .into_iter()
        .find(|b| b.get("checkoutId").is_some())
        .and_then(|b| b["checkoutId"].as_str())
        .expect("at least one succeeded")
        .to_owned();
    let saved_id: String = sqlx::query_scalar("SELECT checkout_id::text FROM c2gm.billing_checkouts WHERE account_id = $1 AND state = 'OPEN'")
        .bind(&acct_a)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(created_id, saved_id);
    for (s, b) in [(s1, &b1), (s2, &b2), (s3, &b3)] {
        if s == StatusCode::CREATED || s == StatusCode::OK {
            assert_eq!(
                b["checkoutId"].as_str(),
                Some(saved_id.as_str()),
                "mismatched checkoutId: {b}"
            );
        } else {
            assert!(
                matches!(s, StatusCode::CONFLICT | StatusCode::SERVICE_UNAVAILABLE),
                "unexpected concurrent status {s}: {b}"
            );
        }
    }

    // Subsequent replay returns the saved checkoutId cleanly.
    let (st_rep, _, b_rep) = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "race-same"})),
    )
    .await;
    assert_eq!(st_rep, StatusCode::OK);
    assert_eq!(b_rep["checkoutId"], saved_id);

    // 3. Polar failure cleans placeholder row (`state = 'FAILED'`) so retry works cleanly; mid-flight erasure blocks persisting!
    polar_slow.fail_mode.store(1, Ordering::SeqCst);
    let (st_unav, _, _) = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_b)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "fail-then-retry"})),
    )
    .await;
    assert_eq!(st_unav, StatusCode::SERVICE_UNAVAILABLE);
    polar_slow.fail_mode.store(0, Ordering::SeqCst);
    let (st_recov, _, b_recov) = api_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_b)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "fail-then-retry"})),
    )
    .await;
    assert_eq!(st_recov, StatusCode::CREATED, "{b_recov}");

    // Mid-flight account erasure during create_checkout must NOT store an active checkout!
    let polar_erase = Arc::new(ScriptedPolarPort {
        pool_to_erase: Some((pool.clone(), acct_c.clone())),
        ..Default::default()
    });
    let app_erase = app_with(
        pool.clone(),
        None,
        Some(polar_erase),
        Some(webhook_secret()),
        None,
    );
    let (st_mid_er, _, _) = api_req(
        &app_erase,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_c)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "mid-erase"})),
    )
    .await;
    assert!(matches!(
        st_mid_er,
        StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND | StatusCode::CONFLICT
    ));
    let chk_cnt_c: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.billing_checkouts WHERE account_id = $1 AND state = 'OPEN' AND polar_checkout_id IS NOT NULL")
        .bind(&acct_c)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(chk_cnt_c, 0);

    // 4. Webhooks edge cases (`timestamp` invalid -> 400; $0 order + $0 refund; out-of-order sub/order/refund; concurrent duplicates)!
    let now = unix_now_secs();
    let (st_bad_ts, b_bad_ts) = send_webhook(
        &app,
        "wh_bad_ts_1",
        now,
        &json!({
            "type": "order.paid",
            "timestamp": "",
            "data": { "id": "ord_badts", "customer_id": "cust_x", "external_customer_id": acct_a, "amount": 100 }
        }),
    )
    .await;
    assert_eq!(
        st_bad_ts,
        StatusCode::BAD_REQUEST,
        "empty timestamp must 400, got {b_bad_ts}"
    );
    assert_eq!(b_bad_ts["error"]["code"], "INVALID_WEBHOOK_PAYLOAD");

    // Concurrent identical webhook delivery for a brand-new webhook_id -> BOTH 200 OK (one duplicate:false, one duplicate:true), zero 503!
    let sub_ev = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T10:00:00Z",
        "data": {
            "id": "sub_conc_b",
            "customer_id": "cust_conc_b",
            "external_customer_id": acct_b,
            "product_id": "prod_monthly_1",
            "status": "active",
            "current_period_end": "2099-12-25T10:00:00Z"
        }
    });
    let ((w1s, w1b), (w2s, w2b)) = tokio::join!(
        send_webhook(&app, "wh_conc_sub_b", now, &sub_ev),
        send_webhook(&app, "wh_conc_sub_b", now, &sub_ev),
    );
    assert_eq!(w1s, StatusCode::OK, "{w1b}");
    assert_eq!(w2s, StatusCode::OK, "{w2b}");
    assert_ne!(w1b["duplicate"], w2b["duplicate"], "{w1b} vs {w2b}");

    // Zero-dollar trial/comp order + $0 refund with revoke_benefits=false MUST NOT revoke active subscription!
    let (sz1, _) = send_webhook(
        &app,
        "wh_zero_ord",
        now,
        &json!({
            "type": "order.paid",
            "timestamp": "2026-11-25T10:01:00Z",
            "data": {
                "id": "ord_zero_1",
                "customer_id": "cust_conc_b",
                "subscription_id": "sub_conc_b",
                "amount": 0,
                "currency": "usd",
                "status": "paid"
            }
        }),
    )
    .await;
    assert_eq!(sz1, StatusCode::OK);
    let (sz2, _) = send_webhook(
        &app,
        "wh_zero_ref",
        now,
        &json!({
            "type": "refund.updated",
            "timestamp": "2026-11-25T10:02:00Z",
            "data": {
                "id": "ref_zero_1",
                "order_id": "ord_zero_1",
                "status": "succeeded",
                "amount": 0,
                "revoke_benefits": false
            }
        }),
    )
    .await;
    assert_eq!(sz2, StatusCode::OK);
    let (_, _, ent_b) = api_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(
        ent_b["tier"], "PRO",
        "$0 refund with revoke_benefits=false wrongly downgraded B!"
    );

    // Out-of-order: refund arrives BEFORE order, AND order arrives BEFORE subscription (`acct_a`)!
    let ooo_ref = json!({
        "type": "refund.updated",
        "timestamp": "2026-11-25T10:07:00Z",
        "data": {
            "id": "ref_ooo_a",
            "order_id": "ord_ooo_a",
            "status": "succeeded",
            "amount": 1200,
            "revoke_benefits": true
        }
    });
    let ooo_ord = json!({
        "type": "order.paid",
        "timestamp": "2026-11-25T10:06:00Z",
        "data": {
            "id": "ord_ooo_a",
            "customer_id": "cust_ooo_a",
            "external_customer_id": acct_a,
            "subscription_id": "sub_ooo_a",
            "product_id": "prod_monthly_1",
            "amount": 1200,
            "currency": "usd",
            "status": "paid"
        }
    });
    let ooo_sub = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T10:05:00Z",
        "data": {
            "id": "sub_ooo_a",
            "customer_id": "cust_ooo_a",
            "external_customer_id": acct_a,
            "product_id": "prod_monthly_1",
            "status": "active",
            "current_period_end": "2099-12-25T10:05:00Z"
        }
    });
    let (st_r_early, _) = send_webhook(&app, "wh_ooo_ref", now, &ooo_ref).await;
    assert_eq!(
        st_r_early,
        StatusCode::SERVICE_UNAVAILABLE,
        "out-of-order refund before order must request retry (503)"
    );
    let (st_o_early, _) = send_webhook(&app, "wh_ooo_ord", now, &ooo_ord).await;
    assert_eq!(
        st_o_early,
        StatusCode::SERVICE_UNAVAILABLE,
        "out-of-order order before subscription must request retry (503)"
    );

    // Now subscription arrives -> order retries -> refund retries -> subscription linked & revoked cleanly!
    let (st_s_ok, _) = send_webhook(&app, "wh_ooo_sub", now, &ooo_sub).await;
    assert_eq!(st_s_ok, StatusCode::OK);
    let (st_o_retry, _) = send_webhook(&app, "wh_ooo_ord", now, &ooo_ord).await;
    assert_eq!(st_o_retry, StatusCode::OK);
    let (st_r_retry, _) = send_webhook(&app, "wh_ooo_ref", now, &ooo_ref).await;
    assert_eq!(st_r_retry, StatusCode::OK);
    let (_, _, ent_a_final) = api_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(
        ent_a_final["tier"], "FREE",
        "out-of-order refund retry must revoke sub_ooo_a!"
    );

    // Concurrent GET /api/billing/entitlement + webhook upgrade must leave account_entitlements as PRO!
    let (auth_d, acct_d, _) = sign_up_bearer(&app, "ev-bill-d").await;
    let hdrs_d = [("authorization", auth_d.as_str())];
    let ent_future = api_req(&app, Method::GET, "/api/billing/entitlement", &hdrs_d, None);
    let sub_d = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T11:00:00Z",
        "data": {
            "id": "sub_conc_d",
            "customer_id": "cust_conc_d",
            "external_customer_id": acct_d,
            "product_id": "prod_monthly_1",
            "status": "active",
            "current_period_end": "2099-12-25T11:00:00Z"
        }
    });
    let wh_future = send_webhook(&app, "wh_conc_d", now, &sub_d);
    let ((_, _, _), (wds, _)) = tokio::join!(ent_future, wh_future);
    assert_eq!(wds, StatusCode::OK);
    let db_tier: String =
        sqlx::query_scalar("SELECT tier FROM c2gm.account_entitlements WHERE account_id = $1")
            .bind(&acct_d)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        db_tier, "PRO",
        "entitlement materialization must never overwrite concurrent PRO webhook with FREE!"
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn training_playout_kept_jobs_and_cross_tenant_variations() {
    let (pool, db_name) = isolated_db("ev_train").await;
    seed_manifests(&pool).await;

    let playout_eval = Arc::new(StubPlayOutEval { cp: 0 });
    let app = app_with(
        pool.clone(),
        None,
        None,
        Some(webhook_secret()),
        Some(playout_eval),
    );

    // Seed playout config with negative cp threshold when pushing pawn a2a4? Use StubPlayOutEval (all 0 -> equal band; playout_end check uses EngineBandedOpponent, let's configure playout settings).
    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.playout = Some(json!({
        "moveLimit": 6,
        "retryLimit": 2,
        "replyRule": "KEEP_IN_BAND",
        "timeoutMs": 500,
        "budget": { "perPlayerPerDay": 20, "globalPerDay": 100 },
        "engine": { "depth": 4, "winCp": 200, "betterCp": 75, "equalBandCp": 60 }
    }));
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "ev playout config")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let (auth_pro, acct_pro, prin_pro) = sign_up_bearer(&app, "ev-tr-pro").await;
    let (auth_other, _, _) = sign_up_bearer(&app, "ev-tr-other").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-tr-pro', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_pro)
    .execute(&pool)
    .await
    .unwrap();

    // Seed a training QUESTION item + a PLAY_OUT item.
    let (_q_pos, q_item, q_ver) = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "ev-q1",
            fen: START_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "QUESTION",
            interaction: "SINGLE",
            answer_kind: "CLOSED_ANSWER",
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "BAND", "band": "EQUAL" },
                "verification": { "verificationId": "v-q1", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Equal."
            }),
            prompt: json!({ "question": "Eval?", "closedAnswer": { "type": "BAND", "options": [] }, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;
    let (_po_pos, _po_item, po_ver) = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "ev-po1",
            fen: ENDGAME_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "PLAY_OUT",
            interaction: "PLAY_OUT",
            answer_kind: "MOVE_SEQUENCE",
            truth: json!({ "kind": "RUBRIC", "band": "EQUAL" }),
            prompt: json!({ "question": "Hold.", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;

    // 1. Practice run: draft + keep before resolution (409) + immediate close + keep (200) + kept list & delete + cross-tenant 404.
    let (st_run, _, run_b) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_pro)],
        Some(json!({
            "commandKey": "ev-r1",
            "positionId": "ev-q1-pos",
            "exerciseVersionId": q_ver,
            "mode": "STANDARD",
            "drill": "QUESTION",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st_run, StatusCode::CREATED, "{run_b}");
    let r1 = run_b["runId"].as_str().unwrap().to_owned();

    // Cross-principal cannot access r1 review/receipt/draft/keep!
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/runs/{r1}/review"),
            &[("authorization", &auth_other)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/runs/{r1}/draft"),
            &[("authorization", &auth_other)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // Save & load draft + conflict check.
    let draft_snap = json!({
        "schemaVersion": "2.0.0", "treeId": "t1", "runId": r1, "positionId": "ev-q1-pos",
        "mode": "STANDARD", "lifecycle": "DRAFT", "rootFen": START_FEN, "drill": "QUESTION",
        "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" },
        "elapsedMs": 100, "candidateIds": [], "committedNodeId": null, "question": null,
        "nodes": { "root": { "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null, "declaredEval": null, "strictlyLegal": true, "strictFen": START_FEN, "firstCorruptionPly": null, "corruption": null, "children": [], "enteredAtMs": 0, "input": "ROOT" } }
    }).to_string();
    let (st_dp, _, dp) = api_req(
        &app,
        Method::PUT,
        &format!("/api/runs/{r1}/draft"),
        &[("authorization", &auth_pro)],
        Some(json!({ "commandKey": "d1", "draftId": null, "expectedRevision": 0, "snapshot": draft_snap })),
    )
    .await;
    assert_eq!(st_dp, StatusCode::OK, "{dp}");
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/runs/{r1}/draft"),
            &[("authorization", &auth_pro)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // Keep BEFORE resolution -> 409; Give up -> Keep -> List -> Delete -> Delete again 404!
    let (st_keep_early, _, _) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r1}/keep"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"k-early"})),
    )
    .await;
    assert_eq!(st_keep_early, StatusCode::CONFLICT);
    let (st_gu, _, _) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r1}/give-up"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"gu-r1"})),
    )
    .await;
    assert_eq!(st_gu, StatusCode::OK);
    let (st_keep_ok, _, _) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r1}/keep"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"k-ok"})),
    )
    .await;
    assert_eq!(st_keep_ok, StatusCode::OK);
    let (st_kl, _, kl) = api_req(
        &app,
        Method::GET,
        "/api/kept",
        &[("authorization", &auth_pro)],
        None,
    )
    .await;
    assert_eq!(st_kl, StatusCode::OK);
    assert_eq!(kl["keptPositions"].as_array().unwrap().len(), 1);
    assert_eq!(
        api_req(
            &app,
            Method::DELETE,
            &format!("/api/kept/{q_item}"),
            &[("authorization", &auth_other)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::DELETE,
            &format!("/api/kept/{q_item}"),
            &[("authorization", &auth_pro)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        api_req(
            &app,
            Method::DELETE,
            &format!("/api/kept/{q_item}"),
            &[("authorization", &auth_pro)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // 2. Playout stale leave bug (Bug #6): simulate attempt_1 stopped as CHANGED_IN_PRACTICE, retry creates attempt_2 ACTIVE,
    // calling POST /api/playouts/{attempt_1}/leave MUST reject cleanly instead of resolving the run while attempt_2 stays ACTIVE!
    let (_, _, rpo_b) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_pro)],
        Some(json!({
            "commandKey": "ev-rpo",
            "positionId": "ev-po1-pos",
            "exerciseVersionId": po_ver,
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    let r_po = rpo_b["runId"].as_str().unwrap().to_owned();
    let (st_po_s, _, po_s) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r_po}/playout"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"po-s"})),
    )
    .await;
    assert_eq!(st_po_s, StatusCode::CREATED, "{po_s}");
    let att1 = po_s["attemptId"].as_str().unwrap().to_owned();

    // Mark att1 completed with CHANGED_IN_PRACTICE in DB and retry cleanly -> att2 ACTIVE!
    sqlx::query("UPDATE c2gm.playout_attempts SET state = 'COMPLETED', stop_reason = 'CHANGED_IN_PRACTICE', player_turn = false, ended_at = clock_timestamp() WHERE attempt_id = $1")
        .bind(&att1)
        .execute(&pool)
        .await
        .unwrap();
    let (st_ret, _, ret_b) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r_po}/playout/retry"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"po-ret"})),
    )
    .await;
    assert_eq!(st_ret, StatusCode::CREATED, "{ret_b}");
    let att2 = ret_b["attemptId"].as_str().unwrap().to_owned();

    let (st_stale_lv, _, b_stale_lv) = api_req(
        &app,
        Method::POST,
        &format!("/api/playouts/{att1}/leave"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey": "po-stale-lv"})),
    )
    .await;
    assert_eq!(
        st_stale_lv,
        StatusCode::CONFLICT,
        "stale playout leave must fail 409, got {b_stale_lv}"
    );
    let run_po_state: String = sqlx::query_scalar("SELECT state FROM c2gm.runs WHERE run_id = $1")
        .bind(&r_po)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(
        run_po_state, "RESOLVED",
        "stale leave resolved run while att2 was ACTIVE!"
    );

    // Leaving current active att2 works cleanly!
    let (st_cur_lv, _, _) = api_req(
        &app,
        Method::POST,
        &format!("/api/playouts/{att2}/leave"),
        &[("authorization", &auth_pro)],
        Some(json!({"commandKey":"po-cur-lv"})),
    )
    .await;
    assert_eq!(st_cur_lv, StatusCode::OK);
    let _ = prin_pro;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn imports_games_progression_plans_lessons_benchmarks_goals_repertoire_personal_variations() {
    let (pool, db_name) = isolated_db("ev_rest").await;
    seed_manifests(&pool).await;
    let _ = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "ev-pl1",
            fen: START_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "NEXT_MOVE",
            interaction: "SINGLE",
            answer_kind: "MOVE_SEQUENCE",
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "MOVE_SEQUENCE", "uci": ["e2e4"] },
                "verification": { "verificationId": "v-pl1", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Play e4."
            }),
            prompt: json!({ "question": "Best move?", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;
    let seed_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/lessons");
    let imported_lessons = import_lesson_path(&pool, &seed_dir).await.unwrap();
    let fork_lesson_ver = &imported_lessons[0].lesson_version_id;

    let app = app_with(pool.clone(), None, None, Some(webhook_secret()), None);
    let (auth_a, acct_a, prin_a) = sign_up_bearer(&app, "ev-rest-a").await;
    let (auth_b, _, _) = sign_up_bearer(&app, "ev-rest-b").await;

    // 1. Imports Bug #7a & #7b: changed maxGames conflict AND erased/expired principal must NOT return IMPORT_ALREADY_ACTIVE!
    let (st_i1, _, b_i1) = api_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "imp-k1", "platform": "LICHESS", "username": "Alice", "maxGames": 3})),
    )
    .await;
    assert_eq!(st_i1, StatusCode::ACCEPTED, "{b_i1}");
    let imp_id = b_i1["importId"].as_str().unwrap().to_owned();

    // Replay same maxGames=3 succeeds, changed maxGames=4 MUST return 409!
    assert_eq!(
        api_req(&app, Method::POST, "/api/imports", &[("authorization", &auth_a)], Some(json!({"commandKey": "imp-k1", "platform": "LICHESS", "username": "Alice", "maxGames": 3}))).await.0,
        StatusCode::ACCEPTED
    );
    let (st_i_max_conf, _, b_max_conf) = api_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey": "imp-k1", "platform": "LICHESS", "username": "Alice", "maxGames": 4})),
    )
    .await;
    assert_eq!(
        st_i_max_conf,
        StatusCode::CONFLICT,
        "changed maxGames on replay must 409: {b_max_conf}"
    );

    // Cross-principal import progress/cancel -> 404, owner cancel -> 200 CANCELLED.
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/imports/{imp_id}"),
            &[("authorization", &auth_b)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/imports/{imp_id}/cancel"),
            &[("authorization", &auth_b)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/imports/{imp_id}/cancel"),
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // Tombstoned principal calling POST /api/imports must fail 404 NotFound, never 409 IMPORT_ALREADY_ACTIVE!
    let (auth_er, _, prin_er) = sign_up_bearer(&app, "ev-imp-erased").await;
    sqlx::query("INSERT INTO c2gm.erasure_tombstones(principal_id, generation) VALUES($1, 1)")
        .bind(&prin_er)
        .execute(&pool)
        .await
        .unwrap();
    let (er_imp_st, _, b_er_imp) = api_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth_er)],
        Some(json!({"commandKey": "imp-er-1", "platform": "LICHESS", "username": "test_user", "maxGames": 10})),
    )
    .await;
    assert_eq!(
        er_imp_st,
        StatusCode::NOT_FOUND,
        "tombstoned principal must get 404, not 409 IMPORT_ALREADY_ACTIVE: {b_er_imp}"
    );
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            &format!("/api/imports/{imp_id}"),
            &[("authorization", &auth_er)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // 2. Games + duplicate sourceGameIds (Bug #8a) + stale/erased analysis job (Bug #8b)!
    sqlx::query(
        "INSERT INTO c2gm.source_games(
           source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
           player_color, player_rating, opponent_rating, time_control, game_result,
           variant, played_at, content_sha256
         ) VALUES (
           'ev-sg-1', $1, 'LICHESS', 'u1', $2, '[\"e2e4\",\"e7e5\"]'::jsonb,
           'w', 1500, 1500, '600+0', '1-0', 'STANDARD', clock_timestamp(), $3
         )",
    )
    .bind(&prin_a)
    .bind(START_FEN)
    .bind(MANIFEST_SHA)
    .execute(&pool)
    .await
    .unwrap();

    let (st_ga_dup, _, b_ga_dup) = api_req(
        &app,
        Method::POST,
        "/api/games/analyze",
        &[("authorization", &auth_a)],
        Some(json!({"sourceGameIds": ["ev-sg-1", "ev-sg-1"]})),
    )
    .await;
    assert_eq!(
        st_ga_dup,
        StatusCode::ACCEPTED,
        "duplicate sourceGameIds must deduplicate, got {b_ga_dup}"
    );
    assert_eq!(b_ga_dup["jobs"].as_array().unwrap().len(), 1);
    let gaj_id = b_ga_dup["jobs"][0]["jobId"].as_str().unwrap().to_owned();

    // Simulate lease loss during delayed game eval: MUST NOT write c2gm.game_measures!
    let ev_lease = DelayedGameEval {
        pool: pool.clone(),
        job_id: gaj_id.clone(),
        action_done: Arc::new(AtomicUsize::new(0)),
        erase_account_id: None,
    };
    let _ = process_one_game_analysis_step(&pool, &ev_lease, "gw-stale", 30)
        .await
        .unwrap();
    let gm_cnt_stale: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.game_measures WHERE source_game_id = 'ev-sg-1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        gm_cnt_stale, 0,
        "stale lease worker must not insert game_measures!"
    );

    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/games",
            &[("authorization", &auth_a)],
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
            "/api/games/baselines",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // 3. Progression + Progress summary + Goals + Weekly Target retroactivity check!
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/progression",
            &[("authorization", &auth_a)],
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
            "/api/progress/summary",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (st_g_bad, _, _) = api_req(
        &app,
        Method::POST,
        "/api/goals",
        &[("authorization", &auth_a)],
        Some(json!({"kind": "BAD", "detail": {}})),
    )
    .await;
    assert_eq!(st_g_bad, StatusCode::UNPROCESSABLE_ENTITY);
    let (st_wt_bad, _, _) = api_req(
        &app,
        Method::PUT,
        "/api/goals/weekly-target",
        &[("authorization", &auth_a)],
        Some(json!({"targetDays": 8})),
    )
    .await;
    assert_eq!(st_wt_bad, StatusCode::UNPROCESSABLE_ENTITY);
    let (st_wt_tz, _, _) = api_req(
        &app,
        Method::PUT,
        "/api/goals/weekly-target",
        &[("authorization", &auth_a)],
        Some(json!({"targetDays": 3, "timezone": "Mars/Phobos"})),
    )
    .await;
    assert_eq!(st_wt_tz, StatusCode::UNPROCESSABLE_ENTITY);

    // Consistency historical check: raising weekly target THIS week to 5 must NOT retroactively change past weeks before target history to 5!
    consistency::set_weekly_target(&pool, &prin_a, 5, "UTC", true)
        .await
        .unwrap();
    let cons_now = consistency::consistency_summary(&pool, &prin_a)
        .await
        .unwrap();
    assert_eq!(
        cons_now.recent_weeks[1].target_days, 3,
        "previous week before first target change must keep default 3, not 5!"
    );

    // 4. Plans (402 when FREE, 201 when PRO), Lessons, Personal, Benchmarks, Repertoire endpoints
    let (st_pl_free, _, _) = api_req(
        &app,
        Method::POST,
        "/api/plans",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey":"pl-free","minutes":20})),
    )
    .await;
    assert_eq!(st_pl_free, StatusCode::PAYMENT_REQUIRED);
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-ev-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();
    let (st_pl, _, pl_b) = api_req(
        &app,
        Method::POST,
        "/api/plans",
        &[("authorization", &auth_a)],
        Some(json!({"commandKey":"pl-1","minutes":20})),
    )
    .await;
    assert_eq!(st_pl, StatusCode::CREATED, "{pl_b}");
    let plan_id = pl_b["planId"].as_str().unwrap();
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/plans/{plan_id}/override"),
            &[("authorization", &auth_b)],
            Some(json!({"commandKey":"ov-b","skills":["TACTICS"]}))
        )
        .await
        .0,
        StatusCode::PAYMENT_REQUIRED
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/plans/{plan_id}/override"),
            &[("authorization", &auth_a)],
            Some(json!({"commandKey":"ov-a","skills":["TACTICS"]}))
        )
        .await
        .0,
        StatusCode::CREATED
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/plans/no-such-plan/override",
            &[("authorization", &auth_a)],
            Some(json!({"commandKey":"ov-missing","skills":["TACTICS"]}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/lessons/fork",
            &[("authorization", &auth_a)],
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
            "/api/lessons/no-such-theme",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/lessons/pin",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let (st_lr, _, _) = api_req(
        &app,
        Method::POST,
        &format!("/api/lessons/{fork_lesson_ver}/items/99/run"),
        &[("authorization", &auth_a)],
        Some(json!({"commandKey":"lr-1","mode":"STANDARD"})),
    )
    .await;
    assert_eq!(st_lr, StatusCode::NOT_FOUND);

    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/personal",
            &[("authorization", &auth_a)],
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
            "/api/benchmarks/status",
            &[("authorization", &auth_a)],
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
            "/api/benchmarks/results",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );

    // Repertoire CRUD + PGN import + proposals + recall
    let (st_rep_add, _, rep_m) = api_req(
        &app,
        Method::PUT,
        "/api/repertoire/moves",
        &[("authorization", &auth_a)],
        Some(json!({"side": "w", "rootFen": START_FEN, "moveUci": "e2e4"})),
    )
    .await;
    assert_eq!(st_rep_add, StatusCode::CREATED, "{rep_m}");
    let mv_id = rep_m["moveId"].as_str().unwrap();
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/repertoire",
            &[("authorization", &auth_a)],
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
            "/api/repertoire/proposals",
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/repertoire/recall",
            &[("authorization", &auth_a)],
            Some(json!({"commandKey":"rec-1","mode":"STANDARD","side":"w"}))
        )
        .await
        .0,
        StatusCode::CREATED
    );
    assert_eq!(
        api_req(
            &app,
            Method::DELETE,
            &format!("/api/repertoire/moves/{mv_id}"),
            &[("authorization", &auth_b)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api_req(
            &app,
            Method::DELETE,
            &format!("/api/repertoire/moves/{mv_id}"),
            &[("authorization", &auth_a)],
            None
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );

    // Verify Step 1 account erasure cancels QUEUED game_analysis_jobs cleanly too!
    sqlx::query("UPDATE c2gm.game_analysis_jobs SET state = 'QUEUED', lease_owner = NULL, lease_until = NULL WHERE job_id = $1")
        .bind(&gaj_id)
        .execute(&pool)
        .await
        .unwrap();
    initiate_account_erasure(&pool, &acct_a).await.unwrap();
    assert_eq!(process_pending_erasures(&pool, 50).await.unwrap(), 1);
    let rem_gaj: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.game_analysis_jobs WHERE principal_id = $1")
            .bind(&prin_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(rem_gaj, 0);

    let _ = auth_b;
    drop_db(pool, &db_name).await;
}

fn build_next_move_snapshot(
    run_id: &str,
    pos_id: &str,
    root_fen: &str,
    mv: &str,
    elapsed_ms: u64,
) -> String {
    let post_fen = replay(&ReplayRequest {
        root_fen: root_fen.to_owned(),
        moves: vec![mv.to_owned()],
    })
    .unwrap()
    .last_legal_fen;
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
                "nodeId": "root",
                "parentId": null,
                "ply": 0,
                "mode": "STANDARD",
                "move": null,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": root_fen,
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
                "move": mv,
                "declaredEval": null,
                "strictlyLegal": true,
                "strictFen": post_fen,
                "firstCorruptionPly": null,
                "corruption": null,
                "children": [],
                "enteredAtMs": 500,
                "input": "DRAG"
            }
        },
        "history": { "startFen": root_fen, "moves": [], "completeness": "COMPLETE" },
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

fn assert_security_headers(headers: &HeaderMap, ctx: &str) {
    assert_eq!(headers["x-content-type-options"], "nosniff", "{ctx}");
    assert_eq!(headers["x-frame-options"], "DENY", "{ctx}");
    assert_eq!(headers["referrer-policy"], "no-referrer", "{ctx}");
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn endpoint_security_and_protocol_fuzz_matrix() {
    let (pool, db_name) = isolated_db("ev_fuzz").await;
    seed_manifests(&pool).await;
    let seed_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/lessons");
    let _ = import_lesson_path(&pool, &seed_dir).await.unwrap();
    let (pos_id, _, ver_id) = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "ev-fz",
            fen: START_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "NEXT_MOVE",
            interaction: "SINGLE",
            answer_kind: "ONE_PLY",
            truth: json!({
                "kind": "KEYED_ANSWER",
                "answer": { "type": "ONE_PLY", "uci": ["e2e4"] },
                "verification": { "verificationId": "v-fz", "manifestSha256": VERIFY_SHA, "depth": null, "marginCp": null, "readings": [] },
                "explanation": "Play e4."
            }),
            prompt: json!({ "question": "Best move?", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;

    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.limits.guest_create_per_minute = 1;
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "tighten guest rate limit")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let mailer = Arc::new(InMemoryMailer::default());
    let app_proxy = app_with_proxies(
        pool.clone(),
        Some(mailer.clone()),
        None,
        Some(webhook_secret()),
        None,
        TrustedProxies::from_csv("10.0.0.0/8, 127.0.0.1").unwrap(),
    );

    // 1. Multi-header X-Forwarded-For spoofing cannot split rate-limit buckets.
    let (st_xff1, _, b_xff1) = raw_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[
            ("content-type", "application/json"),
            ("x-forwarded-for", "198.51.100.1"),
            ("x-forwarded-for", "203.0.113.55, 10.0.1.9"),
        ],
        Some(br#"{"transport":"bearer"}"#.to_vec()),
    )
    .await;
    assert_eq!(st_xff1, StatusCode::CREATED, "{b_xff1}");
    let (st_xff2, hdrs_xff2, b_xff2) = raw_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[
            ("content-type", "application/json"),
            ("x-forwarded-for", "198.51.100.2"),
            ("x-forwarded-for", "203.0.113.55, 10.0.1.9"),
        ],
        Some(br#"{"transport":"bearer"}"#.to_vec()),
    )
    .await;
    assert_eq!(st_xff2, StatusCode::TOO_MANY_REQUESTS, "{b_xff2}");
    assert_security_headers(&hdrs_xff2, "429 rate limited");

    // Relax guest_create_per_minute for subsequent tests.
    spec.limits.guest_create_per_minute = 100;
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "restore guest rate limit")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    // 2. SESSION_ACTIVE cannot be bypassed by omitting Origin or mixing Bearer + Cookie on POST /api/guests.
    let (_, _, st_c) = api_req(
        &app_proxy,
        Method::POST,
        "/api/auth/test/start",
        &[("origin", ORIGIN)],
        Some(json!({ "subject": "fuzz-cookie-user", "transport": "cookie" })),
    )
    .await;
    let (_, sh_c, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/auth/test/complete",
        &[("origin", ORIGIN)],
        Some(json!({ "state": st_c["state"], "token": "fuzz-cookie-user", "transport": "cookie" })),
    )
    .await;
    let s_cookie = cookie_pair(&sh_c, "__Host-c2gm_session").unwrap();
    let s_secret = s_cookie.split_once('=').unwrap().1.to_owned();

    let (st_bypass, _, b_bypass) = api_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[("cookie", &s_cookie)],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    assert_eq!(
        st_bypass,
        StatusCode::CONFLICT,
        "missing Origin must not bypass SESSION_ACTIVE: {b_bypass}"
    );
    assert_eq!(b_bypass["error"]["code"], "SESSION_ACTIVE");

    let (st_mix_g, _, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[
            ("cookie", &s_cookie),
            ("authorization", &format!("Bearer {s_secret}")),
        ],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    assert_eq!(st_mix_g, StatusCode::UNAUTHORIZED);

    // 3. Oversized body, invalid query params, invalid UTF-8 paths, and optional-body endpoints emit JSON + security headers.
    let huge = vec![b' '; 2_300_001];
    let (st_huge, hdrs_huge, b_huge) = raw_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[("content-type", "application/json")],
        Some(huge),
    )
    .await;
    assert_eq!(st_huge, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(b_huge["error"]["code"], "INPUT_LIMIT");
    assert_security_headers(&hdrs_huge, "413 payload too large");

    let (auth_a, acct_a, _prin_a) = sign_up_bearer(&app_proxy, "fuzz-a").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-fuzz-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();

    for path in ["/api/games?limit=abc", "/api/games?offset=not-int"] {
        let (st_q, h_q, b_q) = api_req(
            &app_proxy,
            Method::GET,
            path,
            &[("authorization", &auth_a)],
            None,
        )
        .await;
        assert_eq!(st_q, StatusCode::BAD_REQUEST, "{path}: {b_q}");
        assert_eq!(b_q["error"]["code"], "INVALID_REQUEST");
        assert_security_headers(&h_q, path);
    }

    for bad_path in [
        (Method::GET, "/api/games/%FF/measures"),
        (Method::DELETE, "/api/goals/%FF"),
        (Method::DELETE, "/api/kept/%FF"),
        (Method::POST, "/api/playouts/%FF/leave"),
        (Method::GET, "/api/account/export/%FF"),
        (Method::POST, "/api/auth/%FF/start"),
    ] {
        let (st_p, h_p, b_p) = api_req(
            &app_proxy,
            bad_path.0.clone(),
            bad_path.1,
            &[("authorization", &auth_a)],
            if bad_path.0 == Method::POST {
                Some(json!({ "commandKey": "ck-badpath" }))
            } else {
                None
            },
        )
        .await;
        assert_eq!(st_p, StatusCode::BAD_REQUEST, "{}: {b_p}", bad_path.1);
        assert_eq!(b_p["error"]["code"], "INVALID_REQUEST");
        assert_security_headers(&h_p, bad_path.1);
    }

    let long_id = "x".repeat(200);
    let (st_exp_long, _, b_exp_long) = api_req(
        &app_proxy,
        Method::GET,
        &format!("/api/account/export/{long_id}"),
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_exp_long, StatusCode::NOT_FOUND, "{b_exp_long}");

    // Optional JSON endpoints must return JSON 400 INVALID_REQUEST on bad JSON / wrong Content-Type / non-object JSON.
    for ep in [
        "/api/account/guest/set-aside/prepare",
        "/api/account/guest/set-aside",
        "/api/account/guest/set-aside/ack",
        "/api/session/sign-out/prepare",
        "/api/session/sign-out/ack",
    ] {
        let (st_badj, _, b_badj) = raw_req(
            &app_proxy,
            Method::POST,
            ep,
            &[
                ("authorization", &auth_a),
                ("content-type", "application/json"),
            ],
            Some(br#"{broken"#.to_vec()),
        )
        .await;
        assert_eq!(st_badj, StatusCode::BAD_REQUEST, "{ep} bad json: {b_badj}");
        assert_eq!(b_badj["error"]["code"], "INVALID_REQUEST");

        let (st_ct, _, b_ct) = raw_req(
            &app_proxy,
            Method::POST,
            ep,
            &[("authorization", &auth_a), ("content-type", "text/plain")],
            Some(br#"hello"#.to_vec()),
        )
        .await;
        assert_eq!(st_ct, StatusCode::BAD_REQUEST, "{ep} text/plain: {b_ct}");
        assert_eq!(b_ct["error"]["code"], "INVALID_REQUEST");

        let (st_arr, _, b_arr) = raw_req(
            &app_proxy,
            Method::POST,
            ep,
            &[
                ("authorization", &auth_a),
                ("content-type", "application/json"),
            ],
            Some(br#"[]"#.to_vec()),
        )
        .await;
        assert_eq!(st_arr, StatusCode::BAD_REQUEST, "{ep} array json: {b_arr}");
        assert_eq!(b_arr["error"]["code"], "INVALID_REQUEST");
    }

    // 4. GET /api/account/guest/set-aside emits Cache-Control: no-store & guest erase only clears the erased cookie.
    let (_, g_h1, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let gc1 = cookie_pair(&g_h1, "__Host-c2gm_guest").unwrap();
    let (_, ph_sa, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/account/guest/set-aside/prepare",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{gc1}; {s_cookie}")),
        ],
        None,
    )
    .await;
    let hc1 = cookie_pair(&ph_sa, "__Host-c2gm_handoff").unwrap();
    let (st_sa_st, h_sa_st, _) = api_req(
        &app_proxy,
        Method::GET,
        "/api/account/guest/set-aside",
        &[("cookie", &format!("{gc1}; {s_cookie}; {hc1}"))],
        None,
    )
    .await;
    assert_eq!(st_sa_st, StatusCode::OK);
    assert_eq!(h_sa_st[header::CACHE_CONTROL], "no-store");

    let (_, commit_h, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/account/guest/set-aside",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{gc1}; {s_cookie}; {hc1}")),
        ],
        None,
    )
    .await;
    let parked_c = cookie_pair(&commit_h, "__Host-c2gm_guest_parked").unwrap();
    let (_, g_h2, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport": "cookie"})),
    )
    .await;
    let gc2 = cookie_pair(&g_h2, "__Host-c2gm_guest").unwrap();
    let (st_ge, h_ge, b_ge) = api_req(
        &app_proxy,
        Method::POST,
        "/api/account/guest/erase",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{gc2}; {parked_c}")),
        ],
        Some(json!({ "confirmation": ERASURE_CONFIRMATION_PHRASE })),
    )
    .await;
    assert_eq!(st_ge, StatusCode::ACCEPTED, "{b_ge}");
    assert!(cookie_pair(&h_ge, "__Host-c2gm_guest").is_some());
    assert!(
        cookie_pair(&h_ge, "__Host-c2gm_guest_parked").is_none(),
        "erasing active guest must not clear an un-erased parked guest cookie"
    );

    // 5. Control chars / NUL bytes / deeply nested / oversized JSON must return 400/422, NEVER 503 DATABASE_ERROR.
    for (label, ep, method, body) in [
        (
            "goal NUL value",
            "/api/goals",
            Method::POST,
            json!({ "kind": "TRAINING_DAYS", "detail": { "note": "x\u{0000}y" } }),
        ),
        (
            "goal oversized detail",
            "/api/goals",
            Method::POST,
            json!({ "kind": "TRAINING_DAYS", "detail": { "blob": "a".repeat(20_000) } }),
        ),
        (
            "weekly target NUL timezone",
            "/api/goals/weekly-target",
            Method::PUT,
            json!({ "targetDays": 3, "timezone": "UTC\u{0000}" }),
        ),
        (
            "repertoire recall NUL positionKey",
            "/api/repertoire/recall",
            Method::POST,
            json!({ "commandKey": "rk-nul", "mode": "STANDARD", "positionKey": "4k3\u{0000}" }),
        ),
        (
            "imports bad username",
            "/api/imports",
            Method::POST,
            json!({ "commandKey": "imp-nul", "platform": "LICHESS", "username": "x\u{0000}" }),
        ),
    ] {
        let (st, _, b) = api_req(
            &app_proxy,
            method,
            ep,
            &[("authorization", &auth_a)],
            Some(body),
        )
        .await;
        assert!(
            matches!(
                st,
                StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY
            ),
            "{label}: expected 400/422, got {st}: {b}"
        );
    }

    // Plan override array-bomb rejection.
    let (st_pl, _, pl) = api_req(
        &app_proxy,
        Method::POST,
        "/api/plans",
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "fz-pl", "minutes": 15 })),
    )
    .await;
    assert_eq!(st_pl, StatusCode::CREATED, "{pl}");
    let pid = pl["planId"].as_str().unwrap();
    let (st_ov_bomb, _, b_ov_bomb) = api_req(
        &app_proxy,
        Method::POST,
        &format!("/api/plans/{pid}/override"),
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "fz-ov", "skills": vec!["TACTICS"; 25] })),
    )
    .await;
    assert_eq!(st_ov_bomb, StatusCode::UNPROCESSABLE_ENTITY, "{b_ov_bomb}");

    // Challenge bounds & control chars (note run doesn't even need to exist for shape/size gates).
    let too_many_faults: Vec<String> = (0..65).map(|i| format!("f-{i}")).collect();
    let (st_ch_f, _, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/runs/r-nonexistent/challenges",
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "cf-1", "helpEventId": "h1", "faultIds": too_many_faults })),
    )
    .await;
    assert_eq!(st_ch_f, StatusCode::UNPROCESSABLE_ENTITY);

    let too_many_moves = vec!["e2e4"; 257];
    let (st_ch_m, _, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/challenges/c-nonexistent/attempts",
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "cm-1", "moves": too_many_moves })),
    )
    .await;
    assert_eq!(st_ch_m, StatusCode::UNPROCESSABLE_ENTITY);
    let (st_ch_ctl, _, _) = api_req(
        &app_proxy,
        Method::POST,
        "/api/challenges/c-nonexistent/attempts",
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "cm-2", "moves": ["e2e4\u{0000}"] })),
    )
    .await;
    assert_eq!(st_ch_ctl, StatusCode::BAD_REQUEST);

    // Auth provider control-char / open-redirect / overlong token checks.
    assert_eq!(
        api_req(
            &app_proxy,
            Method::POST,
            "/api/auth/test/start",
            &[],
            Some(json!({ "subject": "bad\u{0000}sub", "transport": "bearer" })),
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    for bad_redir in ["//evil.example", "/\\evil.example", "/ok\r\nevil"] {
        assert_eq!(
            api_req(
                &app_proxy,
                Method::POST,
                "/api/auth/magic-link/start",
                &[],
                Some(json!({ "email": "redir-test@example.com", "transport": "bearer", "redirectPath": bad_redir })),
            )
            .await
            .0,
            StatusCode::BAD_REQUEST,
            "{bad_redir}"
        );
    }
    assert_eq!(
        api_req(
            &app_proxy,
            Method::POST,
            "/api/auth/test/complete",
            &[],
            Some(json!({ "state": "s1", "token": "t".repeat(5000), "transport": "bearer" })),
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    // Lessons query edges + Draft negative expectedRevision + Repertoire FEN/move mismatches.
    let (st_r, _, run_v) = api_req(
        &app_proxy,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "fz-run",
            "positionId": pos_id,
            "exerciseVersionId": ver_id,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    assert_eq!(st_r, StatusCode::CREATED);
    let rid = run_v["runId"].as_str().unwrap();
    assert_eq!(
        api_req(
            &app_proxy,
            Method::PUT,
            &format!("/api/runs/{rid}/draft"),
            &[("authorization", &auth_a)],
            Some(json!({ "commandKey": "d-neg", "draftId": null, "expectedRevision": -1, "snapshot": "{}" })),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        api_req(
            &app_proxy,
            Method::GET,
            "/api/lessons/fork?durationMs=-1",
            &[("authorization", &auth_a)],
            None,
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        api_req(
            &app_proxy,
            Method::GET,
            "/api/lessons/fork?durationMs=999999999",
            &[("authorization", &auth_a)],
            None,
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        api_req(
            &app_proxy,
            Method::GET,
            "/api/lessons/fork?durationMs=abc",
            &[("authorization", &auth_a)],
            None,
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        api_req(
            &app_proxy,
            Method::PUT,
            "/api/repertoire/moves",
            &[("authorization", &auth_a)],
            Some(json!({ "side": "b", "rootFen": START_FEN, "moveUci": "e2e4" })),
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn endpoint_high_concurrency_stress_and_state_races() {
    let (pool, db_name) = isolated_db("ev_stress").await;
    seed_manifests(&pool).await;

    let bench_fen = "4k3/8/8/8/8/8/R7/4K3 w - - 0 1";
    let (q_pos, _, q_ver) = seed_training_item_with_policy(
        &pool,
        SeedItemSpec {
            prefix: "st-nm",
            fen: START_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "NEXT_MOVE",
            interaction: "SINGLE",
            answer_kind: "ONE_PLY",
            truth: json!({
                "kind": "PREPARED_SOLUTION",
                "move": "e2e4",
                "keyReply": null,
                "verification": { "verificationId": "v-st-nm", "manifestSha256": VERIFY_SHA, "depth": 12, "marginCp": 150, "readings": [] },
                "explanation": "Play e4."
            }),
            prompt: json!({ "question": "Best move?", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
        Some("IMMEDIATE"),
    )
    .await;
    let (po_pos, _, po_ver) = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "st-po",
            fen: ENDGAME_FEN,
            owner: None,
            pool_kind: "TRAINING",
            drill: "PLAY_OUT",
            interaction: "PLAY_OUT",
            answer_kind: "MOVE_SEQUENCE",
            truth: json!({ "kind": "RUBRIC", "band": "EQUAL" }),
            prompt: json!({ "question": "Hold.", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;
    let _ = seed_training_item(
        &pool,
        SeedItemSpec {
            prefix: "st-ben",
            fen: bench_fen,
            owner: None,
            pool_kind: "BENCHMARK",
            drill: "NEXT_MOVE",
            interaction: "SINGLE",
            answer_kind: "ONE_PLY",
            truth: json!({
                "kind": "PREPARED_SOLUTION",
                "move": "a2a8",
                "keyReply": null,
                "verification": { "verificationId": "v-st-ben", "manifestSha256": VERIFY_SHA, "depth": 12, "marginCp": 150, "readings": [] },
                "explanation": "Mate."
            }),
            prompt: json!({ "question": "Mate.", "closedAnswer": null, "reasons": [], "freeTextReason": false }),
        },
    )
    .await;
    let forms = build_forms(&pool, "stress_fam", Some(2), None, true)
        .await
        .unwrap();
    assert!(!forms.forms_created.is_empty());

    let mut conn = pool.acquire().await.unwrap();
    let cur = settings::current(&mut conn).await.unwrap();
    drop(conn);
    let mut spec: SettingsSpec = serde_json::from_value(cur.settings).unwrap();
    spec.limits.guest_create_per_minute = 5;
    spec.limits.export_per_day = 2;
    spec.playout = Some(json!({
        "moveLimit": 6,
        "retryLimit": 2,
        "replyRule": "KEEP_IN_BAND",
        "timeoutMs": 500,
        "budget": { "perPlayerPerDay": 50, "globalPerDay": 200 },
        "engine": { "depth": 4, "winCp": 200, "betterCp": 75, "equalBandCp": 60 }
    }));
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "stress test settings")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let playout_eval = Arc::new(StubPlayOutEval { cp: 0 });
    let app = app_with(
        pool.clone(),
        None,
        None,
        Some(webhook_secret()),
        Some(playout_eval),
    );

    // 1. Rate-limit concurrency burst: 16 concurrent POST /api/guests with limit=5 -> exactly 5 succeed, 11 hit 429, 0 5xx.
    let mut g_set = JoinSet::new();
    for _ in 0..16 {
        let a = app.clone();
        g_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/guests",
                &[],
                Some(json!({ "transport": "bearer" })),
            )
            .await
            .0
        });
    }
    let mut created_g = 0usize;
    let mut limited_g = 0usize;
    while let Some(res) = g_set.join_next().await {
        match res.unwrap() {
            StatusCode::CREATED => created_g += 1,
            StatusCode::TOO_MANY_REQUESTS => limited_g += 1,
            other => panic!("unexpected status during guest burst: {other}"),
        }
    }
    assert_eq!((created_g, limited_g), (5, 11));

    spec.limits.guest_create_per_minute = 200;
    let mut tx_s = pool.begin().await.unwrap();
    settings::apply(&mut tx_s, &spec, "raise guest rate limit")
        .await
        .unwrap();
    tx_s.commit().await.unwrap();

    let (auth_a, acct_a, _prin_a) = sign_up_bearer(&app, "stress-a").await;
    let (auth_b, _, _) = sign_up_bearer(&app, "stress-b").await;
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES('gr-stress-a', $1, 'PRO', 'test', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();

    // 2. Concurrent POST /api/runs: 10 identical commandKeys converge on 1 run, then conflicting payload 409s.
    let mut run_set = JoinSet::new();
    for _ in 0..10 {
        let a = app.clone();
        let auth = auth_a.clone();
        let pid = q_pos.clone();
        let ev = q_ver.clone();
        run_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/runs",
                &[("authorization", &auth)],
                Some(json!({
                    "commandKey": "race-run-ck",
                    "positionId": pid,
                    "exerciseVersionId": ev,
                    "mode": "STANDARD",
                    "drill": "NEXT_MOVE",
                    "linkedRunId": null
                })),
            )
            .await
        });
    }
    let mut run_ids = Vec::new();
    while let Some(res) = run_set.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(
            st,
            StatusCode::CREATED,
            "unexpected status during run race: {b}"
        );
        run_ids.push(b["runId"].as_str().unwrap().to_owned());
    }
    assert_eq!(run_ids.len(), 10);
    assert!(run_ids.iter().all(|id| id == &run_ids[0]));
    let raced_run = run_ids[0].clone();
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            "/api/runs",
            &[("authorization", &auth_a)],
            Some(json!({
                "commandKey": "race-run-ck",
                "positionId": q_pos,
                "exerciseVersionId": q_ver,
                "mode": "GUIDED",
                "drill": "NEXT_MOVE",
                "linkedRunId": null
            })),
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // 3. Concurrent draft CAS saves + concurrent first submissions (zero 5xx, exactly 1 Attempt-1).
    let draft_snap = json!({
        "schemaVersion": "2.0.0", "treeId": "tr-d", "runId": raced_run, "positionId": q_pos,
        "mode": "STANDARD", "lifecycle": "DRAFT", "rootFen": START_FEN, "drill": "NEXT_MOVE",
        "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" },
        "elapsedMs": 100, "candidateIds": [], "committedNodeId": null, "question": null,
        "nodes": { "root": { "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null, "declaredEval": null, "strictlyLegal": true, "strictFen": START_FEN, "firstCorruptionPly": null, "corruption": null, "children": [], "enteredAtMs": 0, "input": "ROOT" } }
    })
    .to_string();
    let (st_d0, _, b_d0) = api_req(
        &app,
        Method::PUT,
        &format!("/api/runs/{raced_run}/draft"),
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "dr-init", "draftId": null, "expectedRevision": 0, "snapshot": draft_snap })),
    )
    .await;
    assert_eq!(st_d0, StatusCode::OK, "{b_d0}");
    let base_draft_id = b_d0["draftId"].as_str().unwrap().to_owned();
    let mut draft_set = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        let rid = raced_run.clone();
        let did = base_draft_id.clone();
        let snap = draft_snap.clone();
        draft_set.spawn(async move {
            api_req(
                &a,
                Method::PUT,
                &format!("/api/runs/{rid}/draft"),
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("dr-{i}"), "draftId": did, "expectedRevision": 1, "snapshot": snap })),
            )
            .await
        });
    }
    let mut non_forked = 0usize;
    let mut forked = 0usize;
    while let Some(res) = draft_set.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "draft burst unexpected {b}");
        if b["forked"] == true {
            forked += 1;
        } else {
            non_forked += 1;
        }
    }
    assert_eq!((non_forked, forked), (1, 7));

    let sub_snap = build_next_move_snapshot(&raced_run, &q_pos, START_FEN, "e2e4", 6_000);
    let mut sub_set = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        let rid = raced_run.clone();
        let snap = sub_snap.clone();
        sub_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/submissions"),
                &[("authorization", &auth)],
                Some(json!({
                    "submissionId": format!("st-sub-{i}"),
                    "idempotencyKey": format!("st-ik-{i}"),
                    "expectedPreviousSubmissionId": null,
                    "snapshot": snap
                })),
            )
            .await
        });
    }
    let mut sub_ok = 0usize;
    while let Some(res) = sub_set.join_next().await {
        let (st, _, b) = res.unwrap();
        match st {
            StatusCode::OK | StatusCode::ACCEPTED => sub_ok += 1,
            StatusCode::CONFLICT => {}
            StatusCode::SERVICE_UNAVAILABLE
                if b["error"]["code"] == "ADMISSION_UNAVAILABLE"
                    && b["error"]["retryable"] == true => {}
            other => panic!("unexpected submission race status {other}: {b}"),
        }
    }
    assert_eq!(sub_ok, 1, "exactly one first submission must commit");
    let sub_cnt: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE run_id = $1")
            .bind(&raced_run)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(sub_cnt, 1);

    // 4. Concurrent kept + repertoire writes converge cleanly with 1 row and 0 5xx.
    let mut keep_set = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        let rid = raced_run.clone();
        keep_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/runs/{rid}/keep"),
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("keep-{i}") })),
            )
            .await
            .0
        });
    }
    while let Some(res) = keep_set.join_next().await {
        assert_eq!(res.unwrap(), StatusCode::OK);
    }

    let mut rep_set = JoinSet::new();
    for _ in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        rep_set.spawn(async move {
            api_req(
                &a,
                Method::PUT,
                "/api/repertoire/moves",
                &[("authorization", &auth)],
                Some(json!({ "side": "w", "rootFen": START_FEN, "moveUci": "e2e4" })),
            )
            .await
            .0
        });
    }
    while let Some(res) = rep_set.join_next().await {
        assert_eq!(res.unwrap(), StatusCode::CREATED);
    }

    // 5. Concurrent playout moves + leave race -> clean single resolution, 0 5xx.
    let (_, _, po_run_b) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &auth_a)],
        Some(json!({
            "commandKey": "st-po-run",
            "positionId": po_pos,
            "exerciseVersionId": po_ver,
            "mode": "STANDARD",
            "drill": "PLAY_OUT",
            "linkedRunId": null
        })),
    )
    .await;
    let po_rid = po_run_b["runId"].as_str().unwrap().to_owned();
    let (_, _, po_att_b) = api_req(
        &app,
        Method::POST,
        &format!("/api/runs/{po_rid}/playout"),
        &[("authorization", &auth_a)],
        Some(json!({ "commandKey": "st-po-start" })),
    )
    .await;
    let po_att = po_att_b["attemptId"].as_str().unwrap().to_owned();
    let mut pom_set = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        let aid = po_att.clone();
        pom_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/playouts/{aid}/moves"),
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("pom-{i}"), "move": "a2a3" })),
            )
            .await
            .0
        });
    }
    let mut pom_ok = 0usize;
    while let Some(res) = pom_set.join_next().await {
        match res.unwrap() {
            StatusCode::OK => pom_ok += 1,
            StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY => {}
            other => panic!("unexpected playout move burst status: {other}"),
        }
    }
    assert_eq!(pom_ok, 1);

    let mut pol_set = JoinSet::new();
    for i in 0..6 {
        let a = app.clone();
        let auth = auth_a.clone();
        let aid = po_att.clone();
        pol_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/playouts/{aid}/leave"),
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("pol-{i}") })),
            )
            .await
            .0
        });
    }
    while let Some(res) = pol_set.join_next().await {
        let st = res.unwrap();
        assert!(matches!(st, StatusCode::OK | StatusCode::CONFLICT), "{st}");
    }

    // 6. Concurrent benchmark start + next item -> 1 open session, 1 ordinal served.
    let mut ben_set = JoinSet::new();
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_a.clone();
        ben_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/benchmarks",
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("ben-{i}"), "mode": "STANDARD" })),
            )
            .await
        });
    }
    let mut ben_created = Vec::new();
    let mut ben_conf = 0usize;
    while let Some(res) = ben_set.join_next().await {
        let (st, _, b) = res.unwrap();
        match st {
            StatusCode::CREATED => {
                ben_created.push(b["session"]["blockId"].as_str().unwrap().to_owned())
            }
            StatusCode::CONFLICT => ben_conf += 1,
            other => panic!("unexpected benchmark burst status {other}: {b}"),
        }
    }
    assert_eq!((ben_created.len(), ben_conf), (1, 7));
    let block_id = ben_created[0].clone();
    let mut bnext_set = JoinSet::new();
    for i in 0..6 {
        let a = app.clone();
        let auth = auth_a.clone();
        let bid = block_id.clone();
        bnext_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                &format!("/api/benchmarks/{bid}/next"),
                &[("authorization", &auth)],
                Some(json!({ "commandKey": format!("bn-{i}") })),
            )
            .await
        });
    }
    while let Some(res) = bnext_set.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "{b}");
        assert_eq!(b["currentOrdinal"], 1);
    }

    // 7. Concurrent export quota + one-time archive retrieval + concurrent claim race + claimed read-only writes.
    let mut ex_set = JoinSet::new();
    for _ in 0..6 {
        let a = app.clone();
        let auth = auth_a.clone();
        ex_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/account/export",
                &[("authorization", &auth)],
                None,
            )
            .await
        });
    }
    let mut ex_ids = Vec::new();
    let mut ex_limited = 0usize;
    while let Some(res) = ex_set.join_next().await {
        let (st, _, b) = res.unwrap();
        match st {
            StatusCode::CREATED => ex_ids.push(b["exportId"].as_str().unwrap().to_owned()),
            StatusCode::TOO_MANY_REQUESTS => ex_limited += 1,
            other => panic!("unexpected export burst status {other}: {b}"),
        }
    }
    assert_eq!((ex_ids.len(), ex_limited), (2, 4));
    let target_exp = ex_ids[0].clone();
    let mut ex_get = JoinSet::new();
    for _ in 0..6 {
        let a = app.clone();
        let auth = auth_a.clone();
        let eid = target_exp.clone();
        ex_get.spawn(async move {
            api_req(
                &a,
                Method::GET,
                &format!("/api/account/export/{eid}"),
                &[("authorization", &auth)],
                None,
            )
            .await
        });
    }
    let mut archive_deliveries = 0usize;
    while let Some(res) = ex_get.join_next().await {
        let (st, _, b) = res.unwrap();
        assert_eq!(st, StatusCode::OK, "{b}");
        if b.get("archive").is_some_and(|v| !v.is_null()) {
            archive_deliveries += 1;
        }
    }
    assert_eq!(
        archive_deliveries, 1,
        "one-time export archive must be delivered exactly once"
    );

    // Guest race: two accounts racing to claim the same guest; also ensure claimed guest's runs remain read-only.
    let (_, _, g_race) = api_req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({ "transport": "bearer" })),
    )
    .await;
    let g_sec = g_race["secret"].as_str().unwrap().to_owned();
    let g_auth = format!("Bearer {g_sec}");
    let (_, _, g_run) = api_req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &g_auth)],
        Some(json!({
            "commandKey": "g-ro-run",
            "positionId": q_pos,
            "exerciseVersionId": q_ver,
            "mode": "STANDARD",
            "drill": "NEXT_MOVE",
            "linkedRunId": null
        })),
    )
    .await;
    let g_rid = g_run["runId"].as_str().unwrap().to_owned();

    let hdr_claim_a = [("authorization", auth_a.as_str())];
    let hdr_claim_b = [("authorization", auth_b.as_str())];
    let (c1, c2) = tokio::join!(
        api_req(
            &app,
            Method::POST,
            "/api/account/claim",
            &hdr_claim_a,
            Some(json!({ "guestSecret": g_sec })),
        ),
        api_req(
            &app,
            Method::POST,
            "/api/account/claim",
            &hdr_claim_b,
            Some(json!({ "guestSecret": g_sec })),
        )
    );
    let mut claim_oks = 0usize;
    let mut claim_confs = 0usize;
    let mut claim_winner = String::new();
    for (label, (st, _, b)) in [(&auth_a, c1), (&auth_b, c2)] {
        match st {
            StatusCode::OK => {
                claim_oks += 1;
                claim_winner = label.clone();
            }
            StatusCode::CONFLICT => claim_confs += 1,
            other => panic!("unexpected claim race status {other}: {b}"),
        }
    }
    assert_eq!((claim_oks, claim_confs), (1, 1));

    // Winner cannot mutate CLAIMED guest run via any write endpoint (T-037-08).
    let g_draft_snap = json!({
        "schemaVersion": "2.0.0", "treeId": "tr-g-ro", "runId": g_rid, "positionId": q_pos,
        "mode": "STANDARD", "lifecycle": "DRAFT", "rootFen": START_FEN, "drill": "NEXT_MOVE",
        "history": { "startFen": START_FEN, "moves": [], "completeness": "COMPLETE" },
        "elapsedMs": 100, "candidateIds": [], "committedNodeId": null, "question": null,
        "nodes": { "root": { "nodeId": "root", "parentId": null, "ply": 0, "mode": "STANDARD", "move": null, "declaredEval": null, "strictlyLegal": true, "strictFen": START_FEN, "firstCorruptionPly": null, "corruption": null, "children": [], "enteredAtMs": 0, "input": "ROOT" } }
    })
    .to_string();
    let g_sub_snap = build_next_move_snapshot(&g_rid, &q_pos, START_FEN, "e2e4", 6_000);
    for (method, path, body) in [
        (
            Method::PUT,
            format!("/api/runs/{g_rid}/draft"),
            json!({ "commandKey": "ro-d", "draftId": null, "expectedRevision": 0, "snapshot": g_draft_snap }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/submissions"),
            json!({ "submissionId": "ro-s", "idempotencyKey": "ro-ik", "expectedPreviousSubmissionId": null, "snapshot": g_sub_snap }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/give-up"),
            json!({ "commandKey": "ro-gu" }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/help"),
            json!({ "commandKey": "ro-hlp", "expectedSubmissionId": "s1", "tier": "PINPOINT" }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/blind-check"),
            json!({ "commandKey": "ro-bc", "action": "CONFIRM" }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/playout"),
            json!({ "commandKey": "ro-po" }),
        ),
        (
            Method::POST,
            format!("/api/runs/{g_rid}/challenges"),
            json!({ "commandKey": "ro-ch", "helpEventId": "h1", "faultIds": ["f1"] }),
        ),
    ] {
        let (st, _, b) = api_req(
            &app,
            method.clone(),
            &path,
            &[("authorization", &claim_winner)],
            Some(body),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::NOT_FOUND,
            "claimed guest run must be read-only for {method} {path}: {b}"
        );
    }
    assert_eq!(
        api_req(
            &app,
            Method::POST,
            &format!("/api/runs/{g_rid}/keep"),
            &[("authorization", &claim_winner)],
            Some(json!({ "commandKey": "ro-kp" })),
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // 8. Concurrent erasure alongside active writes: zero 5xx, subsequent writes fail closed (401).
    let mut er_set = JoinSet::new();
    {
        let a = app.clone();
        let auth = auth_b.clone();
        er_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/account/erase",
                &[("authorization", &auth)],
                Some(json!({ "confirmation": ERASURE_CONFIRMATION_PHRASE })),
            )
            .await
            .0
        });
    }
    for i in 0..8 {
        let a = app.clone();
        let auth = auth_b.clone();
        let pid = q_pos.clone();
        let ev = q_ver.clone();
        er_set.spawn(async move {
            api_req(
                &a,
                Method::POST,
                "/api/runs",
                &[("authorization", &auth)],
                Some(json!({
                    "commandKey": format!("er-race-{i}"),
                    "positionId": pid,
                    "exerciseVersionId": ev,
                    "mode": "STANDARD",
                    "drill": "NEXT_MOVE",
                    "linkedRunId": null
                })),
            )
            .await
            .0
        });
    }
    while let Some(res) = er_set.join_next().await {
        let st = res.unwrap();
        assert!(
            matches!(
                st,
                StatusCode::ACCEPTED
                    | StatusCode::CREATED
                    | StatusCode::UNAUTHORIZED
                    | StatusCode::NOT_FOUND
                    | StatusCode::FORBIDDEN
            ),
            "erasure race unexpected status: {st}"
        );
    }
    assert_eq!(
        api_req(
            &app,
            Method::GET,
            "/api/session",
            &[("authorization", &auth_b)],
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    drop_db(pool, &db_name).await;
}
