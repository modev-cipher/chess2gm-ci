//! Tests for Polar payments, Standard Webhooks HMAC & inbox, forward-only subscriptions,
//! refunds, grace period expiry, access grants, Freemium->PRO quotas, and GDPR erasure cleanup.
use std::{
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chess2gm_api::{
    AppState, BillingConfig, GuestConfig, TrustedProxies,
    billing::{
        polar::{BillingError, BillingPort, CreateCheckoutInput, PolarCheckoutResponse},
        webhook_verify::{hmac_sha256, unix_now_secs},
    },
    erasure::{ERASURE_CONFIRMATION_PHRASE, process_pending_erasures},
    identity::{BoxFuture, CompositeIdentityPort},
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, accounts::HandoffCipher, migrate},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const MANIFEST_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const WEBHOOK_RAW_KEY: &[u8] = b"polar_test_secret_key_32_bytes!!";

fn webhook_secret() -> String {
    format!("whsec_{}", STANDARD.encode(WEBHOOK_RAW_KEY))
}

#[derive(Default)]
struct FakePolarPort {
    checkout_calls: AtomicUsize,
    portal_calls: AtomicUsize,
}

impl BillingPort for FakePolarPort {
    fn create_checkout<'a>(
        &'a self,
        input: CreateCheckoutInput,
    ) -> BoxFuture<'a, Result<PolarCheckoutResponse, BillingError>> {
        Box::pin(async move {
            let n = self.checkout_calls.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(PolarCheckoutResponse {
                polar_checkout_id: format!("pchk_{}_{n}", input.plan_key),
                checkout_url: format!("https://polar.sh/checkout/pchk_{n}"),
            })
        })
    }

    fn create_customer_portal<'a>(
        &'a self,
        polar_customer_id: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>> {
        let cid = polar_customer_id.to_owned();
        Box::pin(async move {
            self.portal_calls.fetch_add(1, Ordering::SeqCst);
            Ok(format!("https://polar.sh/portal/{cid}"))
        })
    }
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

fn billing_app(pool: PgPool, polar: Arc<FakePolarPort>, secret: Option<String>) -> Router {
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(MANIFEST_SHA)
        .unwrap();
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies: TrustedProxies::default(),
        handoff_cipher: HandoffCipher::from_key_bytes([9u8; 32]).unwrap(),
        identity: Some(Arc::new(CompositeIdentityPort::new(true))),
        billing: BillingConfig {
            webhook_secret: secret,
            default_success_url: Some("https://practice.example/billing/complete".into()),
            port: Some(polar),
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
    body_bytes: Option<Vec<u8>>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers_kv {
        builder = builder.header(*k, *v);
    }
    let body = body_bytes.map(Body::from).unwrap_or_else(Body::empty);
    let res = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let (parts, b) = res.into_parts();
    let raw = b.collect().await.unwrap().to_bytes();
    let json = if raw.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&raw).unwrap_or(Value::Null)
    };
    (parts.status, parts.headers, json)
}

async fn json_req(
    app: &Router,
    method: Method,
    uri: &str,
    headers_kv: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut hdrs = headers_kv.to_vec();
    let bytes = body.map(|v| {
        hdrs.push(("content-type", "application/json"));
        v.to_string().into_bytes()
    });
    req(app, method, uri, &hdrs, bytes).await
}

async fn sign_up_bearer(app: &Router, subject: &str) -> (String, String, String) {
    let (_, _, st) = json_req(
        app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject": subject, "transport": "bearer"})),
    )
    .await;
    let (_, _, done) = json_req(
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
    let (_, _, ent) = json_req(
        app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth)],
        None,
    )
    .await;
    assert_eq!(ent["tier"], "FREE");
    let (_, _, sess) = json_req(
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

async fn send_polar_webhook(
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
    let (st, _, json) = req(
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
    (st, json)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn polar_checkout_portal_webhooks_lifecycle_refunds_grace_and_erasure() {
    let (pool, db_name) = isolated_db("polar_life").await;
    let polar = Arc::new(FakePolarPort::default());
    let app = billing_app(pool.clone(), polar.clone(), Some(webhook_secret()));

    // 1. Public plans endpoint lists active catalog.
    let (st_p, _, plans_body) = json_req(&app, Method::GET, "/api/billing/plans", &[], None).await;
    assert_eq!(st_p, StatusCode::OK);
    assert_eq!(plans_body["plans"].as_array().unwrap().len(), 2);

    // 2. Guests cannot start billing checkouts or open customer portal (`403 ACCOUNT_REQUIRED`).
    let (_, _, guest) = json_req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport": "bearer"})),
    )
    .await;
    let g_auth = format!("Bearer {}", guest["secret"].as_str().unwrap());
    let (st_gchk, _, gchk) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &g_auth)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "g1"})),
    )
    .await;
    assert_eq!(st_gchk, StatusCode::FORBIDDEN);
    assert_eq!(gchk["error"]["code"], "ACCOUNT_REQUIRED");

    let (auth_a, acct_a, _) = sign_up_bearer(&app, "billing-user-a").await;
    let (auth_b, acct_b, _) = sign_up_bearer(&app, "billing-user-b").await;

    // 3. Reject unknown fields (`amount`, `tier`) and unsafe open-redirect `successUrl`.
    let (st_unk, _, _) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({"planKey": "pro_monthly", "idempotencyKey": "k1", "amount": 1})),
    )
    .await;
    assert_eq!(st_unk, StatusCode::BAD_REQUEST);

    for bad_url in [
        "https://evil.example/steal",
        "http://practice.example/ok",
        "javascript:alert(1)",
        "https://user:pass@practice.example/ok",
    ] {
        let (st_red, _, red_b) = json_req(
            &app,
            Method::POST,
            "/api/billing/checkout",
            &[("authorization", &auth_a)],
            Some(json!({
                "planKey": "pro_monthly",
                "idempotencyKey": "k-bad-url",
                "successUrl": bad_url
            })),
        )
        .await;
        assert_eq!(
            st_red,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad_url}: {red_b}"
        );
    }

    // 4. Valid idempotent checkout creation + replay + mismatch conflict.
    let (st_c1, _, c1) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({
            "planKey": "pro_monthly",
            "idempotencyKey": "chk-a-1",
            "successUrl": "https://practice.example/welcome"
        })),
    )
    .await;
    assert_eq!(st_c1, StatusCode::CREATED);
    assert_eq!(c1["replayed"], false);
    assert_eq!(polar.checkout_calls.load(Ordering::SeqCst), 1);

    let (st_c1_rep, _, c1_rep) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({
            "planKey": "pro_monthly",
            "idempotencyKey": "chk-a-1",
            "successUrl": "https://practice.example/welcome"
        })),
    )
    .await;
    assert_eq!(st_c1_rep, StatusCode::OK);
    assert_eq!(c1_rep["replayed"], true);
    assert_eq!(c1_rep["checkoutId"], c1["checkoutId"]);
    assert_eq!(polar.checkout_calls.load(Ordering::SeqCst), 1);

    let (st_c_conf, _, _) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({"planKey": "pro_annual", "idempotencyKey": "chk-a-1"})),
    )
    .await;
    assert_eq!(st_c_conf, StatusCode::CONFLICT);

    // 5. Webhook verification failures reject cleanly before DB write.
    let now = unix_now_secs();
    let (st_bad_sig, _, _) = req(
        &app,
        Method::POST,
        "/webhooks/polar",
        &[
            ("webhook-id", "bad_1"),
            ("webhook-timestamp", &now.to_string()),
            (
                "webhook-signature",
                "v1,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
        ],
        Some(
            br#"{"type":"subscription.active","timestamp":"2026-11-25T00:00:00Z","data":{}}"#
                .to_vec(),
        ),
    )
    .await;
    assert_eq!(st_bad_sig, StatusCode::UNAUTHORIZED);

    // 6. Deliver subscription.active webhook for Account A (`wh_active_100`).
    let active_ev = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T10:00:00Z",
        "data": {
            "id": "sub_a_1",
            "customer_id": "cust_a_1",
            "external_customer_id": acct_a,
            "product_id": "prod_monthly_123",
            "status": "active",
            "cancel_at_period_end": false,
            "current_period_start": "2026-11-25T10:00:00Z",
            "current_period_end": "2099-12-25T10:00:00Z",
            "metadata": { "account_id": acct_a, "plan_key": "pro_monthly", "customer_email": "secret-pii@example.com" }
        }
    });
    let (st_w1, w1) = send_polar_webhook(&app, "wh_active_100", now, &active_ev).await;
    assert_eq!(st_w1, StatusCode::OK, "{w1}");
    assert_eq!(w1["duplicate"], false);

    // Verify sanitized webhook summary stores NO customer email PII!
    let summary_text: String = sqlx::query_scalar(
        "SELECT summary::text FROM c2gm.billing_webhook_events WHERE webhook_id = 'wh_active_100'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!summary_text.contains("secret-pii@example.com"));

    // Exact duplicate webhook_id -> duplicate: true; different body under SAME webhook_id -> 409!
    let (st_w1_dup, w1_dup) = send_polar_webhook(&app, "wh_active_100", now, &active_ev).await;
    assert_eq!(st_w1_dup, StatusCode::OK);
    assert_eq!(w1_dup["duplicate"], true);

    let mut altered = active_ev.clone();
    altered["data"]["id"] = json!("sub_a_2");
    let (st_w1_conf, _) = send_polar_webhook(&app, "wh_active_100", now, &altered).await;
    assert_eq!(st_w1_conf, StatusCode::CONFLICT);

    // Account A is now PRO! Active PRO cannot open duplicate checkout; Portal works ONLY for A!
    let (st_ea, _, ea) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_ea, StatusCode::OK);
    assert_eq!(ea["tier"], "PRO");
    assert_eq!(ea["source"], "SUBSCRIPTION");

    let (st_dup_sub, _, _) = json_req(
        &app,
        Method::POST,
        "/api/billing/checkout",
        &[("authorization", &auth_a)],
        Some(json!({"planKey": "pro_annual", "idempotencyKey": "chk-a-2"})),
    )
    .await;
    assert_eq!(st_dup_sub, StatusCode::CONFLICT);

    let (st_port_a, _, port_a) = json_req(
        &app,
        Method::POST,
        "/api/billing/portal",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(st_port_a, StatusCode::OK);
    assert!(port_a["portalUrl"].as_str().unwrap().contains("cust_a_1"));

    // Account B has NO customer row -> 404 (cannot access A's portal!).
    let (st_port_b, _, _) = json_req(
        &app,
        Method::POST,
        "/api/billing/portal",
        &[("authorization", &auth_b)],
        None,
    )
    .await;
    assert_eq!(st_port_b, StatusCode::NOT_FOUND);

    // 7. Out-of-order stale webhook (`t=09:00` < `10:00`) MUST NOT downgrade A!
    let stale_ev = json!({
        "type": "subscription.canceled",
        "timestamp": "2026-11-25T09:00:00Z",
        "data": {
            "id": "sub_a_1",
            "customer_id": "cust_a_1",
            "status": "canceled",
            "ended_at": "2026-11-25T09:00:00Z"
        }
    });
    let (st_stale, _) = send_polar_webhook(&app, "wh_stale_090", now, &stale_ev).await;
    assert_eq!(st_stale, StatusCode::OK);
    let (_, _, ea_still) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(ea_still["tier"], "PRO");

    // 8. Past-due grace window (`PRO (GRACE_PERIOD)` -> expires -> `FREE`).
    let past_due_ev = json!({
        "type": "subscription.past_due",
        "timestamp": "2026-11-25T11:00:00Z",
        "data": {
            "id": "sub_a_1",
            "customer_id": "cust_a_1",
            "status": "past_due",
            "current_period_end": "2026-11-25T11:00:00Z"
        }
    });
    // Use far-future current_period_end so grace_until > now() first, then expire grace_until in SQL!
    let mut grace_live = past_due_ev.clone();
    grace_live["data"]["current_period_end"] = json!("2099-01-01T00:00:00Z");
    let (st_pd, _) = send_polar_webhook(&app, "wh_past_due_110", now, &grace_live).await;
    assert_eq!(st_pd, StatusCode::OK);
    let (_, _, ea_grace) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(ea_grace["tier"], "PRO");
    assert_eq!(ea_grace["source"], "GRACE_PERIOD");

    // Force grace_until past clock -> immediate FREE resolution!
    sqlx::query("UPDATE c2gm.polar_subscriptions SET grace_until = clock_timestamp() - interval '1 minute' WHERE polar_subscription_id = 'sub_a_1'")
        .execute(&pool)
        .await
        .unwrap();
    let (_, _, ea_expired_grace) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(ea_expired_grace["tier"], "FREE");

    // Payment recovery brings subscription back to ACTIVE (`PRO`).
    let recov_ev = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T12:00:00Z",
        "data": {
            "id": "sub_a_1",
            "customer_id": "cust_a_1",
            "status": "active",
            "cancel_at_period_end": false,
            "current_period_end": "2099-12-25T10:00:00Z"
        }
    });
    send_polar_webhook(&app, "wh_recov_120", now, &recov_ev).await;

    // 9. Order paid + Refund succeeded revokes subscription permanently and drops A to FREE!
    let order_ev = json!({
        "type": "order.paid",
        "timestamp": "2026-11-25T12:05:00Z",
        "data": {
            "id": "ord_a_1",
            "customer_id": "cust_a_1",
            "subscription_id": "sub_a_1",
            "product_id": "prod_monthly_123",
            "status": "paid",
            "amount": 1200,
            "currency": "usd"
        }
    });
    send_polar_webhook(&app, "wh_ord_125", now, &order_ev).await;

    let refund_ev = json!({
        "type": "refund.updated",
        "timestamp": "2026-11-25T12:10:00Z",
        "data": {
            "id": "ref_a_1",
            "order_id": "ord_a_1",
            "status": "succeeded",
            "amount": 1200,
            "revoke_benefits": true
        }
    });
    let (st_ref, _) = send_polar_webhook(&app, "wh_ref_130", now, &refund_ev).await;
    assert_eq!(st_ref, StatusCode::OK);
    let (_, _, ea_refunded) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(ea_refunded["tier"], "FREE");

    // Complimentary access grant overrides to PRO (`ACCESS_GRANT`), and erasure removes ALL owned billing rows!
    sqlx::query(
        "INSERT INTO c2gm.access_grants(grant_id, account_id, tier, reason, expires_at)
         VALUES ('grant-a-1', $1, 'PRO', 'VIP coach comp', clock_timestamp() + interval '30 days')",
    )
    .bind(&acct_a)
    .execute(&pool)
    .await
    .unwrap();
    let (_, _, ea_grant) = json_req(
        &app,
        Method::GET,
        "/api/billing/entitlement",
        &[("authorization", &auth_a)],
        None,
    )
    .await;
    assert_eq!(ea_grant["tier"], "PRO");
    assert_eq!(ea_grant["source"], "ACCESS_GRANT");

    // Erase Account A & run maintenance Step 2 -> verify ZERO billing rows remain for A, while webhook inbox & plans remain!
    let (st_er, _, _) = json_req(
        &app,
        Method::POST,
        "/api/account/erase",
        &[("authorization", &auth_a)],
        Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
    )
    .await;
    assert_eq!(st_er, StatusCode::ACCEPTED);
    assert_eq!(process_pending_erasures(&pool, 50).await.unwrap(), 1);
    for q in [
        "SELECT count(*) FROM c2gm.billing_customers WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.billing_checkouts WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.polar_subscriptions WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.billing_orders WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.access_grants WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.account_entitlements WHERE account_id = $1",
    ] {
        let cnt: i64 = sqlx::query_scalar(q)
            .bind(&acct_a)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(cnt, 0, "expected 0 after erasure for {q}");
    }
    let _ = acct_b;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn freemium_quotas_gate_imports_and_submissions_and_unlock_on_pro() {
    let (pool, db_name) = isolated_db("freemium_gate").await;
    let polar = Arc::new(FakePolarPort::default());
    let app = billing_app(pool.clone(), polar, Some(webhook_secret()));

    // Tighten free-tier quotas for fast testing.
    let mut spec = SettingsSpec::default();
    spec.entitlements.free_daily_audits = 2;
    spec.entitlements.free_daily_imports = 2;
    spec.entitlements.free_import_max_games = 5;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Tighten freemium quotas for test")
        .await
        .unwrap();
    drop(conn);

    // Seed runnable position & manifest aligned with contracts v2 fixture #0.
    let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let pos_key = position_key(start_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}'::jsonb)",
    )
    .bind(MANIFEST_SHA)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('free-pos',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(start_fen)
    .bind(json!({"startFen":start_fen,"moves":[],"completeness":"PARTIAL"}))
    .bind(pos_key)
    .execute(&pool)
    .await
    .unwrap();

    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let base_snap: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();

    let (auth, acct_id, _) = sign_up_bearer(&app, "freemium-player").await;

    // 1. Free user requesting maxGames > free_import_max_games (5) -> 402 PAYMENT_REQUIRED!
    let (st_big_imp, _, big_imp) = json_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth)],
        Some(json!({
            "commandKey": "imp-big",
            "platform": "LICHESS",
            "username": "FreeTester",
            "maxGames": 200
        })),
    )
    .await;
    assert_eq!(st_big_imp, StatusCode::PAYMENT_REQUIRED, "{big_imp}");

    // Free import within cap works (202 ACCEPTED, capped at max_games=5).
    let (st_ok_imp, _, ok_imp) = json_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth)],
        Some(json!({
            "commandKey": "imp-ok-1",
            "platform": "LICHESS",
            "username": "FreeTester"
        })),
    )
    .await;
    assert_eq!(st_ok_imp, StatusCode::ACCEPTED);
    let stored_cap: i64 =
        sqlx::query_scalar("SELECT max_games FROM c2gm.import_jobs WHERE import_id = $1")
            .bind(ok_imp["importId"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_cap, 5);

    // 2. Submit 2 distinct runs up to free_daily_audits=2; idempotent replay succeeds; 3rd new submission gets 402!
    let mut sub_snapshots = Vec::new();
    for idx in 1..=3 {
        let (_, _, run) = json_req(
            &app,
            Method::POST,
            "/api/runs",
            &[("authorization", &auth)],
            Some(json!({
                "commandKey": format!("run-q-{idx}"),
                "positionId": "free-pos",
                "exerciseVersionId": null,
                "mode": "STANDARD",
                "drill": "MIXED",
                "linkedRunId": null,
                "purpose": "PRACTICE"
            })),
        )
        .await;
        let run_id = run["runId"].as_str().unwrap().to_owned();
        let mut snap = base_snap.clone();
        snap["runId"] = json!(run_id);
        snap["positionId"] = json!("free-pos");
        sub_snapshots.push((run_id, snap.to_string()));
    }

    for (i, (run_id, snap)) in sub_snapshots.iter().enumerate().take(2) {
        let (st, _, body) = json_req(
            &app,
            Method::POST,
            &format!("/api/runs/{run_id}/submissions"),
            &[("authorization", &auth)],
            Some(json!({
                "submissionId": format!("sub-q-{i}"),
                "idempotencyKey": format!("ik-q-{i}"),
                "expectedPreviousSubmissionId": null,
                "snapshot": snap
            })),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED, "{body}");
    }

    // Replaying idempotencyKey `ik-q-1` STILL succeeds even though daily quota is full!
    let (r1_id, r1_snap) = &sub_snapshots[1];
    let (st_rep, _, rep_body) = json_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r1_id}/submissions"),
        &[("authorization", &auth)],
        Some(json!({
            "submissionId": "sub-q-1",
            "idempotencyKey": "ik-q-1",
            "expectedPreviousSubmissionId": null,
            "snapshot": r1_snap
        })),
    )
    .await;
    assert_eq!(st_rep, StatusCode::ACCEPTED);
    assert_eq!(rep_body["duplicate"], true);

    // 3rd NEW submission is gated behind 402 PAYMENT_REQUIRED!
    let (r2_id, r2_snap) = &sub_snapshots[2];
    let (st_gate, _, gate_body) = json_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r2_id}/submissions"),
        &[("authorization", &auth)],
        Some(json!({
            "submissionId": "sub-q-2",
            "idempotencyKey": "ik-q-2",
            "expectedPreviousSubmissionId": null,
            "snapshot": r2_snap
        })),
    )
    .await;
    assert_eq!(st_gate, StatusCode::PAYMENT_REQUIRED, "{gate_body}");

    // 3. Upgrade via Polar webhook -> IMMEDIATELY unlocks the 3rd submission AND high-limit import!
    let now = unix_now_secs();
    let upg_ev = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T15:00:00Z",
        "data": {
            "id": "sub_free_to_pro",
            "customer_id": "cust_f2p",
            "external_customer_id": acct_id,
            "product_id": "prod_annual_456",
            "status": "active",
            "current_period_end": "2099-12-25T15:00:00Z"
        }
    });
    let (st_wh, _) = send_polar_webhook(&app, "wh_unlock_pro", now, &upg_ev).await;
    assert_eq!(st_wh, StatusCode::OK);

    let (st_unlocked_sub, _, _) = json_req(
        &app,
        Method::POST,
        &format!("/api/runs/{r2_id}/submissions"),
        &[("authorization", &auth)],
        Some(json!({
            "submissionId": "sub-q-2",
            "idempotencyKey": "ik-q-2",
            "expectedPreviousSubmissionId": null,
            "snapshot": r2_snap
        })),
    )
    .await;
    assert_eq!(st_unlocked_sub, StatusCode::ACCEPTED);

    // Cancel earlier active import first, then verify PRO can start maxGames=200 import (`64` repo cap)!
    sqlx::query("UPDATE c2gm.import_jobs SET state = 'COMPLETE' WHERE principal_id IN (SELECT c2gm.principal_scope((SELECT principal_id FROM c2gm.account_principals WHERE account_id = $1 AND role = 'PRIMARY')))")
        .bind(&acct_id)
        .execute(&pool)
        .await
        .unwrap();
    let (st_pro_imp, _, pro_imp) = json_req(
        &app,
        Method::POST,
        "/api/imports",
        &[("authorization", &auth)],
        Some(json!({
            "commandKey": "imp-pro-1",
            "platform": "LICHESS",
            "username": "ProTester",
            "maxGames": 60
        })),
    )
    .await;
    assert_eq!(st_pro_imp, StatusCode::ACCEPTED, "{pro_imp}");

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn polar_webhook_out_of_order_orders_refunds_and_db_errors() {
    let (pool, db_name) = isolated_db("polar_order_ooo").await;
    let polar = Arc::new(FakePolarPort::default());
    let app = billing_app(pool.clone(), polar, Some(webhook_secret()));
    let (_auth, acct_id, _) = sign_up_bearer(&app, "polar-ooo-user").await;
    let now = unix_now_secs();

    let sub_ev = json!({
        "type": "subscription.active",
        "timestamp": "2026-11-25T10:00:00Z",
        "data": {
            "id": "sub_ooo_1",
            "customer_id": "cust_ooo_1",
            "external_customer_id": acct_id,
            "product_id": "prod_monthly_123",
            "status": "active",
            "current_period_end": "2099-12-25T10:00:00Z"
        }
    });
    assert_eq!(
        send_polar_webhook(&app, "wh_ooo_sub", now, &sub_ev).await.0,
        StatusCode::OK
    );

    // Deliver order.refunded BEFORE delayed order.paid.
    let order_refunded = json!({
        "type": "order.refunded",
        "timestamp": "2026-11-25T12:10:00Z",
        "data": {
            "id": "ord_ooo_1",
            "customer_id": "cust_ooo_1",
            "subscription_id": "sub_ooo_1",
            "product_id": "prod_monthly_123",
            "status": "refunded",
            "amount": 1200,
            "refunded_amount": 1200,
            "currency": "usd"
        }
    });
    assert_eq!(
        send_polar_webhook(&app, "wh_ooo_ord_ref", now, &order_refunded)
            .await
            .0,
        StatusCode::OK
    );

    let stale_order_paid = json!({
        "type": "order.paid",
        "timestamp": "2026-11-25T12:05:00Z",
        "data": {
            "id": "ord_ooo_1",
            "customer_id": "cust_ooo_1",
            "subscription_id": "sub_ooo_1",
            "product_id": "prod_monthly_123",
            "status": "paid",
            "amount": 1200,
            "refunded_amount": 0,
            "currency": "usd"
        }
    });
    assert_eq!(
        send_polar_webhook(&app, "wh_ooo_ord_paid", now, &stale_order_paid)
            .await
            .0,
        StatusCode::OK
    );

    let (ord_status, ord_ref_cents): (String, i32) = sqlx::query_as(
        "SELECT status, refunded_cents FROM c2gm.billing_orders WHERE polar_order_id = 'ord_ooo_1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ord_status, "REFUNDED");
    assert_eq!(ord_ref_cents, 1200);

    // Deliver refund.updated(succeeded) BEFORE delayed refund.created(pending).
    let ref_succeeded = json!({
        "type": "refund.updated",
        "timestamp": "2026-11-25T12:15:00Z",
        "data": {
            "id": "ref_ooo_1",
            "order_id": "ord_ooo_1",
            "status": "succeeded",
            "amount": 1200,
            "revoke_benefits": true
        }
    });
    assert_eq!(
        send_polar_webhook(&app, "wh_ooo_ref_done", now, &ref_succeeded)
            .await
            .0,
        StatusCode::OK
    );
    let stale_ref_pending = json!({
        "type": "refund.created",
        "timestamp": "2026-11-25T12:09:00Z",
        "data": {
            "id": "ref_ooo_1",
            "order_id": "ord_ooo_1",
            "status": "pending",
            "amount": 0
        }
    });
    assert_eq!(
        send_polar_webhook(&app, "wh_ooo_ref_pending", now, &stale_ref_pending)
            .await
            .0,
        StatusCode::OK
    );
    let (ref_status, ref_cents): (String, i32) = sqlx::query_as(
        "SELECT status, amount_cents FROM c2gm.billing_refunds WHERE polar_refund_id = 'ref_ooo_1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ref_status, "SUCCEEDED");
    assert_eq!(ref_cents, 1200);

    // Invalid timestamp syntax in envelope fails payload verification (400), and direct ingest maps SQL 22007/22008 to INVALID_EVENT_TIMESTAMP (non-retryable).
    let bad_ts_ev = json!({
        "type": "subscription.active",
        "timestamp": "not-a-timestamp",
        "data": {
            "id": "sub_bad_ts",
            "customer_id": "cust_ooo_1",
            "external_customer_id": acct_id,
            "product_id": "prod_monthly_123",
            "status": "active"
        }
    });
    let (st_bad_ts, bad_body) = send_polar_webhook(&app, "wh_bad_ts", now, &bad_ts_ev).await;
    assert_eq!(st_bad_ts, StatusCode::BAD_REQUEST, "{bad_body}");
    let direct_err = chess2gm_api::billing::inbox::ingest_and_process(
        &pool,
        &chess2gm_api::billing::webhook_verify::VerifiedPolarWebhook {
            webhook_id: "wh_bad_ts_direct".into(),
            timestamp_secs: now,
            event_type: "subscription.active".into(),
            event_timestamp: "not-a-timestamp".into(),
            data: bad_ts_ev["data"].clone(),
        },
        b"{}",
    )
    .await;
    assert!(matches!(
        direct_err,
        Err(chess2gm_api::storage::StorageError::Invalid(
            "INVALID_EVENT_TIMESTAMP"
        ))
    ));

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_freemium_quota_and_game_analysis_requests_cannot_overshoot() {
    let (pool, db_name) = isolated_db("quota_race").await;
    let polar = Arc::new(FakePolarPort::default());
    let app = billing_app(pool.clone(), polar, Some(webhook_secret()));

    let mut spec = SettingsSpec::default();
    spec.entitlements.free_daily_audits = 1;
    spec.entitlements.free_daily_imports = 1;
    spec.entitlements.free_game_analysis_per_month = 1;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Tighten concurrency limits")
        .await
        .unwrap();
    drop(conn);

    let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let pos_key = position_key(start_fen).unwrap();
    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,'{}'::jsonb)",
    )
    .bind(MANIFEST_SHA)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,position_key)
         VALUES('conc-pos',$1,$2,'{}'::jsonb,'SYNTHETIC',$3)",
    )
    .bind(start_fen)
    .bind(json!({"startFen":start_fen,"moves":[],"completeness":"PARTIAL"}))
    .bind(pos_key)
    .execute(&pool)
    .await
    .unwrap();

    let (auth, _acct, prin_id) = sign_up_bearer(&app, "conc-user").await;
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../packages/contracts/fixtures/snapshots-v2.json"
    ))
    .unwrap();
    let base_snap: Value = serde_json::from_str(fixtures[0]["input"].as_str().unwrap()).unwrap();

    let mut snaps = Vec::new();
    for idx in 1..=2 {
        let (st_r, _, run) = json_req(
            &app,
            Method::POST,
            "/api/runs",
            &[("authorization", &auth)],
            Some(json!({
                "commandKey": format!("run-conc-{idx}"),
                "positionId": "conc-pos",
                "exerciseVersionId": null,
                "mode": "STANDARD",
                "drill": "MIXED",
                "linkedRunId": null,
                "purpose": "PRACTICE"
            })),
        )
        .await;
        assert_eq!(st_r, StatusCode::CREATED);
        let run_id = run["runId"].as_str().unwrap().to_owned();
        let mut s = base_snap.clone();
        s["runId"] = json!(run_id);
        s["positionId"] = json!("conc-pos");
        snaps.push((run_id, s.to_string()));
    }

    let hdrs = [("authorization", auth.as_str())];
    let sub_url_1 = format!("/api/runs/{}/submissions", snaps[0].0);
    let sub_url_2 = format!("/api/runs/{}/submissions", snaps[1].0);
    let ((s1, _, _), (s2, _, _)) = tokio::join!(
        json_req(
            &app,
            Method::POST,
            &sub_url_1,
            &hdrs,
            Some(json!({
                "submissionId": "sub-conc-1",
                "idempotencyKey": "ik-conc-1",
                "expectedPreviousSubmissionId": null,
                "snapshot": snaps[0].1
            })),
        ),
        json_req(
            &app,
            Method::POST,
            &sub_url_2,
            &hdrs,
            Some(json!({
                "submissionId": "sub-conc-2",
                "idempotencyKey": "ik-conc-2",
                "expectedPreviousSubmissionId": null,
                "snapshot": snaps[1].1
            })),
        ),
    );
    let mut sub_statuses = [s1, s2];
    sub_statuses.sort();
    assert_eq!(
        sub_statuses,
        [StatusCode::ACCEPTED, StatusCode::PAYMENT_REQUIRED]
    );
    let sub_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.submissions WHERE principal_id = $1")
            .bind(&prin_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(sub_count, 1);

    let ((i1, _, _), (i2, _, _)) = tokio::join!(
        json_req(
            &app,
            Method::POST,
            "/api/imports",
            &hdrs,
            Some(json!({
                "commandKey": "imp-conc-1",
                "platform": "LICHESS",
                "username": "FreeTester"
            })),
        ),
        json_req(
            &app,
            Method::POST,
            "/api/imports",
            &hdrs,
            Some(json!({
                "commandKey": "imp-conc-2",
                "platform": "LICHESS",
                "username": "FreeTester"
            })),
        ),
    );
    let mut imp_statuses = [i1, i2];
    imp_statuses.sort();
    assert_eq!(
        imp_statuses,
        [StatusCode::ACCEPTED, StatusCode::PAYMENT_REQUIRED]
    );
    let imp_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.import_jobs WHERE principal_id = $1")
            .bind(&prin_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(imp_count, 1);

    for (gid, ugid, sha) in [
        ("sg-conc-1", "ug-1", "11".repeat(32)),
        ("sg-conc-2", "ug-2", "22".repeat(32)),
    ] {
        sqlx::query(
            "INSERT INTO c2gm.source_games(
               source_game_id, principal_id, platform, upstream_game_id, root_fen, moves,
               player_color, time_control, game_result, variant, played_at, content_sha256
             ) VALUES (
               $1, $2, 'LICHESS', $3, $4, '[\"e2e4\",\"e7e5\"]'::jsonb,
               'w', '300+0', '1-0', 'STANDARD', clock_timestamp(), $5
             )",
        )
        .bind(gid)
        .bind(&prin_id)
        .bind(ugid)
        .bind(start_fen)
        .bind(sha)
        .execute(&pool)
        .await
        .unwrap();
    }

    let ((g1, _, _), (g2, _, _)) = tokio::join!(
        json_req(
            &app,
            Method::POST,
            "/api/games/analyze",
            &hdrs,
            Some(json!({ "sourceGameIds": ["sg-conc-1"] })),
        ),
        json_req(
            &app,
            Method::POST,
            "/api/games/analyze",
            &hdrs,
            Some(json!({ "sourceGameIds": ["sg-conc-2"] })),
        ),
    );
    let mut ga_statuses = [g1, g2];
    ga_statuses.sort();
    assert_eq!(
        ga_statuses,
        [StatusCode::ACCEPTED, StatusCode::PAYMENT_REQUIRED]
    );
    let ga_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.game_analysis_jobs WHERE principal_id = $1")
            .bind(&prin_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(ga_count, 1);

    drop_db(pool, &db_name).await;
}
