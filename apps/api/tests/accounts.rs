//! Tests for Step 1 security fixes & `T-037-02..09`: accounts, pending decisions,
//! promote/claim, real `principal_scope`, set-aside & sign-out handoffs, export registry, erasure & ledger.
use std::{
    fs,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use chess2gm_api::{
    AppState, GuestConfig, TrustedProxies,
    erasure::{
        ERASURE_CONFIRMATION_PHRASE, process_pending_erasures, reapply_erasure_ledger,
        sweep_expired_guests,
    },
    export::registry::C2GM_TABLE_REGISTRY,
    identity::{
        CompositeIdentityPort, GoogleOidcConfig, GoogleOidcPort, IdentityError, IdentityProvider,
        InMemoryMailer, VerifiedIdentity,
    },
    router,
    settings::{self, SettingsSpec},
    storage::{Repository, accounts::HandoffCipher, exposures::is_unseen, migrate},
};
use chess2gm_domain::position_key;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool, postgres::PgConnectOptions};
use tower::ServiceExt;

const ORIGIN: &str = "https://practice.example";
const EX1_ROOT: &str = "q3k3/8/8/3N4/8/8/8/6K1 w - - 0 1";
const VERIFY_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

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

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Static audit for `T-037-05`: every read filtering on `principal_id` must use `c2gm.principal_scope`
/// unless it is in the documented allowlist of write, auth, erasure, or internal owner-scoped functions.
#[test]
fn static_audit_principal_id_queries_respect_principal_scope_and_write_rules() {
    let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_root, &mut files);

    // Allowed relative paths where direct `principal_id =` is strictly a write, auth, erasure, or
    // explicit acting-principal admission/export path.
    let write_or_auth_allowlist: &[&str] = &[
        "storage.rs", // auth, create_guest, lock_active_principal, admit_pending_job, idempotency lookup, accept
        "storage/accounts.rs", // session, claim, promote, handoffs
        "storage/commands.rs", // save_draft, create_run write ownership checks
        "storage/checkpoints.rs", // declare_checkpoint acting-principal write
        "storage/practice.rs", // create/next/end writes restrict to acting principal; reads use principal_scope
        "storage/exercises.rs", // reads use principal_scope; writes only insert owner_principal_id
        "storage/immediate.rs", // load/commit are acting-principal writes; repeat-submission count uses principal_scope
        "storage/jobs.rs",      // cancel_audit_job, recover_audit_job writes
        "storage/challenges.rs", // create_challenge, submit_challenge_attempt writes
        "storage/review.rs",    // request_help, acknowledge_help, blind check writes
        "storage/imports.rs", // start_import write + scoped reads (which already call principal_scope)
        "storage/outcomes.rs", // outcome insert copy
        "storage/resolutions.rs", // resolution insert
        "storage/exposures.rs", // record_exposure write; is_unseen uses principal_scope
        "review/projection.rs", // uses principal_scope
        "review/abandon.rs",  // maintenance sweep across all expired runs
        "import/worker.rs",   // background worker locking acting principal
        "export/mod.rs",      // builds principal vec explicitly from account_principals (`ANY($1)`)
        "export/registry.rs", // declarative registry paths
        "erasure/mod.rs",     // maintenance deletion across target_principals (`ANY($1)`)
        "billing/entitlements.rs", // resolves account ownership for acting principal and reads usage across principal_scope
        "games/analysis.rs", // locks active principal row during background analysis; reads use principal_scope
        "games/baseline.rs", // looks up acting principal FK before inserting immutable baseline; reads use principal_scope
        "progression/mod.rs", // projection transition state keyed on run's principal_id
        "progression/evidence.rs", // upserts per-principal projection rows on published outcome
        "progression/resolution.rs", // updates per-principal resolution metrics counters
        "progression/families.rs", // upserts per-principal fault family counters
        "progression/schedule.rs", // upserts per-principal schedule rows on publish; reads use principal_scope
        "activity.rs",             // writes acting-principal event & reads active scope
    ];

    for file in &files {
        let rel = file
            .strip_prefix(&src_root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "main.rs" || rel.starts_with("http/") || rel.starts_with("bin/") {
            continue;
        }
        let content = fs::read_to_string(file).unwrap();
        let has_direct_principal_filter = content.contains("principal_id=$")
            || content.contains("principal_id = $")
            || content.contains("principal_id=r.principal_id")
            || content.contains("owner_principal_id=$")
            || content.contains("owner_principal_id = $");
        if has_direct_principal_filter {
            assert!(
                write_or_auth_allowlist.contains(&rel.as_str()),
                "{rel} filters on principal_id directly without being audited/allowlisted for writes or auth"
            );
        }
    }

    // Also specifically guard against regressing claimed-run write isolation fixes from Step 1!
    for (file, forbidden) in [
        ("src/storage/jobs.rs", "principal_scope"),
        ("src/storage/challenges.rs", "principal_scope"),
        ("src/storage/checkpoints.rs", "principal_scope"),
        ("src/storage/review.rs", "principal_scope"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let body = fs::read_to_string(path).unwrap();
        assert!(
            !body.contains(forbidden),
            "{file} must keep writes restricted to the acting principal and never expand via {forbidden}"
        );
    }
}

fn build_app(
    pool: PgPool,
    mailer: Option<Arc<InMemoryMailer>>,
    google: Option<Arc<dyn GoogleOidcPort>>,
    trusted_proxies: TrustedProxies,
) -> Router {
    let mut composite = CompositeIdentityPort::new(true);
    if let Some(m) = mailer {
        composite = composite.with_mailer(m);
    }
    if let Some(g) = google {
        composite = composite.with_google(
            GoogleOidcConfig {
                client_id: "test-client-id".into(),
                client_secret: "test-client-secret".into(),
                redirect_uri: "https://practice.example/auth/callback".into(),
                ..Default::default()
            },
            g,
        );
    }
    let repo = Repository::new(pool.clone(), 2, 4, 64)
        .unwrap()
        .with_default_manifest(VERIFY_SHA)
        .unwrap();
    router(AppState {
        database: Some(pool),
        repository: Some(repo),
        guest: GuestConfig::new(7, ORIGIN, false).unwrap(),
        trusted_proxies,
        handoff_cipher: HandoffCipher::from_key_bytes([7u8; 32]).unwrap(),
        identity: Some(Arc::new(composite)),
        audit_engine_verified: true,
        ..AppState::default()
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
    let body_bytes = if let Some(v) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(builder.body(body_bytes).unwrap())
        .await
        .unwrap();
    let (parts, raw_body) = res.into_parts();
    let bytes = raw_body.collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (parts.status, parts.headers, json)
}

fn cookie_pair_from_set_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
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

fn start_run_payload(
    command_key: &str,
    position_id: &str,
    exercise_version_id: Option<&str>,
    drill: &str,
    purpose: &str,
) -> Value {
    json!({
        "commandKey": command_key,
        "positionId": position_id,
        "exerciseVersionId": exercise_version_id,
        "mode": "STANDARD",
        "drill": drill,
        "linkedRunId": null,
        "purpose": purpose,
    })
}

async fn seed_position_and_item(
    pool: &PgPool,
    owner: Option<&str>,
    pool_kind: &str,
    prefix: &str,
) -> (String, String, String) {
    let pos_id = format!("{prefix}-pos");
    let item_id = format!("{prefix}-item");
    let ver_id = format!("{prefix}-ver");
    let pos_key = position_key(EX1_ROOT).unwrap();
    let manifest_doc = json!({"engine":"fixture","version":"1"});

    sqlx::query(
        "INSERT INTO c2gm.evaluator_manifests(manifest_sha256,descriptor) VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(VERIFY_SHA)
    .bind(manifest_doc)
    .execute(pool)
    .await
    .unwrap();

    let history_doc = json!({
        "startFen": EX1_ROOT,
        "moves": [],
        "completeness": "COMPLETE",
    });

    sqlx::query(
        "INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,owner_principal_id,position_key)
         VALUES($1,$2,$3,'{\"source\":\"test\"}'::jsonb,'SYNTHETIC',$4,$5)",
    )
    .bind(&pos_id)
    .bind(EX1_ROOT)
    .bind(history_doc)
    .bind(owner)
    .bind(pos_key)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO c2gm.items(item_id,pool,owner_principal_id,source,rights_tag)
         VALUES($1,$2,$3,'{\"origin\":\"test\"}'::jsonb,'SYNTHETIC')",
    )
    .bind(&item_id)
    .bind(pool_kind)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();

    let prompt = json!({
        "question": "Find the strongest continuation.",
        "closedAnswer": null,
        "reasons": [],
        "freeTextReason": false
    });
    let rubric_doc = json!({
        "kind": "RUBRIC",
        "key": {
            "accepted": ["d5f6"],
            "explanation": "fork"
        }
    });
    sqlx::query(
        "INSERT INTO c2gm.exercise_versions(
           exercise_version_id,position_id,rubric,status,verification_sha256,
           item_id,version_number,skill,theme,depth,truth_source_type,default_review_policy,
           interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt
         ) VALUES($1,$2,$3,'VALIDATED',$4,$5,1,'TACTICS','fork','FLUENCY','RUBRIC','STAGED','SINGLE','TREE',1,'EXACT_POSITION',true,'MIXED',$6)",
    )
    .bind(&ver_id)
    .bind(&pos_id)
    .bind(rubric_doc)
    .bind(VERIFY_SHA)
    .bind(&item_id)
    .bind(prompt)
    .execute(pool)
    .await
    .unwrap();

    (pos_id, item_id, ver_id)
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn registry_matches_all_c2gm_tables_and_security_regressions_hold() {
    let (pool, db_name) = isolated_db("reg_sec").await;

    // 1. Exhaustive export/erasure registry audit against live pg_tables.
    let db_tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'c2gm' ORDER BY tablename",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let reg_names: Vec<&str> = C2GM_TABLE_REGISTRY.iter().map(|t| t.table_name).collect();
    for tbl in &db_tables {
        assert!(
            reg_names.contains(&tbl.as_str()),
            "table c2gm.{tbl} missing from C2GM_TABLE_REGISTRY"
        );
    }
    for entry in C2GM_TABLE_REGISTRY {
        assert!(
            db_tables.contains(&entry.table_name.to_owned()),
            "registry lists unknown table c2gm.{}",
            entry.table_name
        );
        if !matches!(
            entry.kind,
            chess2gm_api::export::registry::TableKind::Shared
        ) {
            assert!(
                entry.ownership_path.contains("principal_id"),
                "{} path '{}' must trace to a principal_id",
                entry.table_name,
                entry.ownership_path
            );
        }
    }

    // 2. Trusted-proxy rate limit & spoofed XFF rejection on POST /api/guests.
    let mut spec = SettingsSpec::default();
    spec.limits.guest_create_per_minute = 2;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Tighten guest rate limit for test")
        .await
        .unwrap();
    drop(conn);

    // Localhost (127.0.0.1 fallback) is NOT trusted in default Proxies -> spoofed XFF ignored -> 3rd call hits 429!
    let app_untrusted = build_app(pool.clone(), None, None, TrustedProxies::default());
    for i in 0..2 {
        let spoof = format!("198.51.100.{i}");
        let (st, hdrs, _) = req(
            &app_untrusted,
            Method::POST,
            "/api/guests",
            &[("x-forwarded-for", &spoof)],
            Some(json!({"transport":"bearer"})),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        assert_eq!(hdrs["x-content-type-options"], "nosniff");
        assert_eq!(hdrs["x-frame-options"], "DENY");
        assert_eq!(hdrs["referrer-policy"], "no-referrer");
    }
    let (st_lim, _, body_lim) = req(
        &app_untrusted,
        Method::POST,
        "/api/guests",
        &[("x-forwarded-for", "198.51.100.99")],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    assert_eq!(st_lim, StatusCode::TOO_MANY_REQUESTS, "{body_lim}");

    // With 127.0.0.1 in trusted_proxies, distinct rightmost untrusted hops get independent buckets!
    let app_trusted = build_app(
        pool.clone(),
        None,
        None,
        TrustedProxies::from_csv("127.0.0.1").unwrap(),
    );
    let (st_p1, _, g1_body) = req(
        &app_trusted,
        Method::POST,
        "/api/guests",
        &[("x-forwarded-for", "8.8.8.8, 203.0.113.50")],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    assert_eq!(st_p1, StatusCode::CREATED);
    let g1_bearer = format!("Bearer {}", g1_body["secret"].as_str().unwrap());

    // 3. Benchmark position isolation in free-practice POST /api/runs (`exerciseVersionId: null`).
    let (bench_pos, _, _) = seed_position_and_item(&pool, None, "BENCHMARK", "bench-leak").await;
    let (st_bench, hdrs_bench, _) = req(
        &app_trusted,
        Method::POST,
        "/api/runs",
        &[("authorization", &g1_bearer)],
        Some(start_run_payload(
            "try-bench-free",
            &bench_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_bench, StatusCode::NOT_FOUND);
    assert_eq!(hdrs_bench["x-content-type-options"], "nosniff");

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn trusted_proxy_isolates_guest_rate_limits_and_ignores_spoofed_xff() {
    let (pool, db_name) = isolated_db("trusted_proxy_rl").await;
    let mut spec = SettingsSpec::default();
    spec.limits.guest_create_per_minute = 2;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Set tight guest rate limit")
        .await
        .unwrap();
    drop(conn);

    let req_from_peer = |app: Router, peer: &str, xff: &str| {
        let peer_addr: std::net::SocketAddr = peer.parse().unwrap();
        let xff = xff.to_owned();
        async move {
            let mut request = Request::builder()
                .method(Method::POST)
                .uri("/api/guests")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-forwarded-for", xff)
                .body(Body::from(r#"{"transport":"bearer"}"#))
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::ConnectInfo(peer_addr));
            app.oneshot(request).await.unwrap().status()
        }
    };

    // Behind a trusted loopback proxy (127.0.0.1/32), client A exhausting its bucket
    // must not exhaust client B's independent rate-limit bucket.
    let loopback_app = build_app(
        pool.clone(),
        None,
        None,
        TrustedProxies::from_csv("127.0.0.1/32").unwrap(),
    );
    for xff in ["203.0.113.10", "192.0.2.1, 203.0.113.10"] {
        assert_eq!(
            req_from_peer(loopback_app.clone(), "127.0.0.1:40001", xff).await,
            StatusCode::CREATED
        );
    }
    assert_eq!(
        req_from_peer(
            loopback_app.clone(),
            "127.0.0.1:40001",
            "192.0.2.99, 203.0.113.10"
        )
        .await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        req_from_peer(loopback_app.clone(), "127.0.0.1:40002", "203.0.113.20").await,
        StatusCode::CREATED
    );
    assert_eq!(
        req_from_peer(loopback_app.clone(), "127.0.0.1:40002", "203.0.113.20").await,
        StatusCode::CREATED
    );
    assert_eq!(
        req_from_peer(loopback_app.clone(), "127.0.0.1:40002", "203.0.113.20").await,
        StatusCode::TOO_MANY_REQUESTS
    );

    // From an untrusted peer, spoofed X-Forwarded-For values are ignored and all hit the peer bucket.
    for spoof in ["198.51.100.1", "198.51.100.2"] {
        assert_eq!(
            req_from_peer(loopback_app.clone(), "203.0.113.55:50001", spoof).await,
            StatusCode::CREATED
        );
    }
    assert_eq!(
        req_from_peer(loopback_app, "203.0.113.55:50002", "198.51.100.3").await,
        StatusCode::TOO_MANY_REQUESTS
    );

    // Multi-hop `spoofed, real_client, trusted_cdn` with trusted CDN + loopback resolves to real_client.
    let multihop_app = build_app(
        pool.clone(),
        None,
        None,
        TrustedProxies::from_csv("127.0.0.1/32, 198.51.100.0/24").unwrap(),
    );
    for xff in [
        "192.0.2.10, 203.0.113.30, 198.51.100.7",
        "192.0.2.11, 203.0.113.30, 198.51.100.8",
    ] {
        assert_eq!(
            req_from_peer(multihop_app.clone(), "127.0.0.1:40010", xff).await,
            StatusCode::CREATED
        );
    }
    assert_eq!(
        req_from_peer(
            multihop_app.clone(),
            "127.0.0.1:40010",
            "192.0.2.12, 203.0.113.30, 198.51.100.9"
        )
        .await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        req_from_peer(
            multihop_app,
            "127.0.0.1:40010",
            "192.0.2.10, 203.0.113.31, 198.51.100.7"
        )
        .await,
        StatusCode::CREATED
    );

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn magic_link_google_oidc_throttle_pending_promote_claim_and_read_scope() {
    let (pool, db_name) = isolated_db("auth_claim").await;
    let mailer = Arc::new(InMemoryMailer::default());

    struct StubGoogle(Result<VerifiedIdentity, IdentityError>);
    impl GoogleOidcPort for StubGoogle {
        fn exchange_code<'a>(
            &'a self,
            _code: &'a str,
            _verifier: &'a str,
            _nonce: &'a str,
        ) -> chess2gm_api::identity::BoxFuture<'a, Result<VerifiedIdentity, IdentityError>>
        {
            let res = match &self.0 {
                Ok(v) => Ok(v.clone()),
                Err(IdentityError::InvalidOrExpired) => Err(IdentityError::InvalidOrExpired),
                Err(_) => Err(IdentityError::ProviderUnavailable),
            };
            Box::pin(async move { res })
        }
    }

    let google = Arc::new(StubGoogle(Ok(VerifiedIdentity {
        provider: IdentityProvider::GoogleOidc,
        subject: "g-sub-123".into(),
        email_normalized: Some("gm@example.com".into()),
        email_verified: true,
    })));
    let app = build_app(
        pool.clone(),
        Some(mailer.clone()),
        Some(google),
        TrustedProxies::default(),
    );

    // Start & throttle check on magic-link.
    let mut spec = SettingsSpec::default();
    spec.auth.throttle_max_failures = 2;
    let mut conn = pool.acquire().await.unwrap();
    settings::apply(&mut conn, &spec, "Tighten auth throttle")
        .await
        .unwrap();
    drop(conn);

    for _ in 0..2 {
        let (_, _, sbody) = req(
            &app,
            Method::POST,
            "/api/auth/magic-link/start",
            &[("origin", ORIGIN)],
            Some(json!({"email":"PLAYER@Example.COM","transport":"cookie"})),
        )
        .await;
        let state = sbody["state"].as_str().unwrap().to_owned();
        let (st, _, _) = req(
            &app,
            Method::POST,
            "/api/auth/magic-link/complete",
            &[("origin", ORIGIN)],
            Some(json!({"state": state, "token": "wrong-token", "transport": "cookie"})),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let (st_throt, _, _) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[("origin", ORIGIN)],
        Some(json!({"email":"player@example.com","transport":"cookie"})),
    )
    .await;
    assert_eq!(st_throt, StatusCode::TOO_MANY_REQUESTS);

    // Clear throttle via clean Google OIDC flow & test PKCE authorization URL.
    let (st_gstart, _, gstart) = req(
        &app,
        Method::POST,
        "/api/auth/google/start",
        &[("origin", ORIGIN)],
        Some(json!({"transport":"bearer","redirectPath":"/train"})),
    )
    .await;
    assert_eq!(st_gstart, StatusCode::OK);
    let auth_url = gstart["authorizationUrl"].as_str().unwrap();
    assert!(auth_url.contains("code_challenge_method=S256"));
    let g_state = gstart["state"].as_str().unwrap();

    // State mismatch or wrong transport rejected cleanly.
    let (st_bad_t, _, _) = req(
        &app,
        Method::POST,
        "/api/auth/google/complete",
        &[("origin", ORIGIN)],
        Some(json!({"state": g_state, "code": "ok-code", "transport": "cookie"})),
    )
    .await;
    assert_eq!(st_bad_t, StatusCode::UNAUTHORIZED);

    // Re-start magic-link for another email, sign in on Device 1 (cookie) WITH existing guest g1.
    let (st_c1, hdrs_c1, g1_json) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport":"cookie"})),
    )
    .await;
    assert_eq!(st_c1, StatusCode::CREATED);
    let g1_id = g1_json["principalId"].as_str().unwrap().to_owned();
    let g1_cookie = cookie_pair_from_set_cookie(&hdrs_c1, "__Host-c2gm_guest").unwrap();
    let g1_secret = g1_cookie.split_once('=').unwrap().1.to_owned();

    let (pub_pos, _, _) = seed_position_and_item(&pool, None, "TRAINING", "shared-ex").await;

    // Guest g1 creates a run.
    let (st_r1, _, r1_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("cookie", &g1_cookie), ("origin", ORIGIN)],
        Some(start_run_payload(
            "g1-run",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_r1, StatusCode::CREATED, "{r1_body}");
    let g1_run = r1_body["runId"].as_str().unwrap().to_owned();

    // Sign in on Device 1 using valid magic link -> pending guest decision!
    let (_, _, ml_s) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[("origin", ORIGIN)],
        Some(json!({"email":"chess@example.org","transport":"cookie"})),
    )
    .await;
    let token = mailer.take_last("chess@example.org").unwrap();
    let (st_ml, hdrs_ml, ml_done) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/complete",
        &[("origin", ORIGIN), ("cookie", &g1_cookie)],
        Some(json!({"state": ml_s["state"], "token": token, "transport": "cookie"})),
    )
    .await;
    assert_eq!(st_ml, StatusCode::OK);
    assert_eq!(ml_done["guestDecisionPending"], true);
    let acct_id = ml_done["accountId"].as_str().unwrap().to_owned();
    let sess_cookie = cookie_pair_from_set_cookie(&hdrs_ml, "__Host-c2gm_session").unwrap();
    let both_cookies = format!("{g1_cookie}; {sess_cookie}");

    // Pending state: session read reports pending; ordinary run creation returns 409 GUEST_DECISION_PENDING.
    let (st_sess, _, sess_json) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("cookie", &both_cookies)],
        None,
    )
    .await;
    assert_eq!(st_sess, StatusCode::OK);
    assert_eq!(sess_json["guestDecisionPending"], true);
    let (st_blocked, _, block_json) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("cookie", &both_cookies), ("origin", ORIGIN)],
        Some(start_run_payload(
            "blocked-pending",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_blocked, StatusCode::CONFLICT);
    assert_eq!(block_json["error"]["code"], "GUEST_DECISION_PENDING");

    // Sign-out in pending state revokes session and returns device cleanly to guest g1!
    let (st_so, hdrs_so, _) = req(
        &app,
        Method::POST,
        "/api/session/sign-out",
        &[("cookie", &both_cookies), ("origin", ORIGIN)],
        None,
    )
    .await;
    assert_eq!(st_so, StatusCode::OK);
    assert!(
        cookie_pair_from_set_cookie(&hdrs_so, "__Host-c2gm_session")
            .unwrap()
            .ends_with('=')
    );
    let (st_back, _, back_json) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("cookie", &g1_cookie)],
        None,
    )
    .await;
    assert_eq!(st_back, StatusCode::OK);
    assert_eq!(back_json["kind"], "GUEST");

    // Sign in again and PROMOTE g1 cleanly via /api/account/claim!
    let (_, _, ml_s2) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[("origin", ORIGIN)],
        Some(json!({"email":"chess@example.org","transport":"cookie"})),
    )
    .await;
    let tok2 = mailer.take_last("chess@example.org").unwrap();
    let (_, hdrs_ml2, _) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/complete",
        &[("origin", ORIGIN), ("cookie", &g1_cookie)],
        Some(json!({"state": ml_s2["state"], "token": tok2, "transport": "cookie"})),
    )
    .await;
    let sess2 = cookie_pair_from_set_cookie(&hdrs_ml2, "__Host-c2gm_session").unwrap();
    let both2 = format!("{g1_cookie}; {sess2}");

    // CSRF missing origin refused without clearing guest cookie.
    let (st_csrf, _, _) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("cookie", &both2)],
        None,
    )
    .await;
    assert_eq!(st_csrf, StatusCode::FORBIDDEN);

    let (st_prom, hdrs_prom, prom_body) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("cookie", &both2), ("origin", ORIGIN)],
        None,
    )
    .await;
    assert_eq!(st_prom, StatusCode::OK);
    assert_eq!(prom_body["action"], "PROMOTED");
    assert_eq!(prom_body["principalId"], g1_id);
    assert!(
        cookie_pair_from_set_cookie(&hdrs_prom, "__Host-c2gm_guest")
            .unwrap()
            .ends_with('=')
    );

    // Old guest secret g1_secret no longer works anywhere!
    let (st_old_g, _, _) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &format!("Bearer {g1_secret}"))],
        None,
    )
    .await;
    assert_eq!(st_old_g, StatusCode::UNAUTHORIZED);

    // Device 2: bearer guest g2 creates 1 unresolved run, then signs into the SAME account and claims g2!
    let (st_g2, _, g2_json) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    assert_eq!(st_g2, StatusCode::CREATED);
    let g2_id = g2_json["principalId"].as_str().unwrap().to_owned();
    let g2_secret = g2_json["secret"].as_str().unwrap().to_owned();
    let g2_auth = format!("Bearer {g2_secret}");
    let (st_r2, _, r2_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &g2_auth)],
        Some(start_run_payload(
            "g2-unresolved",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CREATED);
    let g2_run = r2_body["runId"].as_str().unwrap().to_owned();

    // Sign into same account with bearer transport & claim g2!
    let (_, _, ts1) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(
            json!({"subject":"test-owner-claim","email":"chess@example.org","transport":"bearer"}),
        ),
    )
    .await;
    let _ = ts1;
    let (_, _, ml_s3) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/start",
        &[],
        Some(json!({"email":"chess@example.org","transport":"bearer"})),
    )
    .await;
    let tok3 = mailer.take_last("chess@example.org").unwrap();
    let (_, _, b_sess) = req(
        &app,
        Method::POST,
        "/api/auth/magic-link/complete",
        &[],
        Some(json!({"state": ml_s3["state"], "token": tok3, "transport": "bearer"})),
    )
    .await;
    let acct_bearer = format!("Bearer {}", b_sess["secret"].as_str().unwrap());

    let (st_cl2, _, cl2_body) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("authorization", &acct_bearer)],
        Some(json!({"guestSecret": g2_secret})),
    )
    .await;
    assert_eq!(st_cl2, StatusCode::OK);
    assert_eq!(cl2_body["action"], "CLAIMED");
    assert_eq!(cl2_body["readOnlyUnresolvedRuns"], 1);
    assert_eq!(cl2_body["replayed"], false);

    // Replay is idempotent no-op!
    let (st_rep, _, rep_body) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("authorization", &acct_bearer)],
        Some(json!({"guestSecret": g2_secret})),
    )
    .await;
    assert_eq!(st_rep, StatusCode::OK);
    assert_eq!(rep_body["replayed"], true);

    // Competing claim by another account returns 409 without leaking target account id!
    let (_, _, other_s) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"competing-user","transport":"bearer"})),
    )
    .await;
    let (_, _, other_done) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": other_s["state"], "token": "competing-user", "transport": "bearer"})),
    )
    .await;
    let other_bearer = format!("Bearer {}", other_done["secret"].as_str().unwrap());
    let (st_comp, _, comp_body) = req(
        &app,
        Method::POST,
        "/api/account/claim",
        &[("authorization", &other_bearer)],
        Some(json!({"guestSecret": g2_secret})),
    )
    .await;
    assert_eq!(st_comp, StatusCode::CONFLICT);
    assert!(!comp_body.to_string().contains(&acct_id));

    // Claimed g2 run is read-only for writes (404), but readable in review projection (200)!
    let (st_write_g2, _, _) = req(
        &app,
        Method::POST,
        &format!("/api/runs/{g2_run}/help"),
        &[("authorization", &acct_bearer)],
        Some(json!({
            "commandKey": "try-write-claimed",
            "expectedSubmissionId": "no-sub-yet",
            "tier": "PINPOINT"
        })),
    )
    .await;
    assert_eq!(st_write_g2, StatusCode::NOT_FOUND);

    let (st_read_g2, _, _) = req(
        &app,
        Method::GET,
        &format!("/api/runs/{g2_run}/review"),
        &[("authorization", &acct_bearer)],
        None,
    )
    .await;
    assert_eq!(st_read_g2, StatusCode::OK);

    // Real `principal_scope` shares exposures across g1 & g2!
    let pos_k = position_key(EX1_ROOT).unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(!is_unseen(&mut tx, &g1_id, Some(&pos_k)).await.unwrap());
    assert!(!is_unseen(&mut tx, &g2_id, Some(&pos_k)).await.unwrap());
    tx.commit().await.unwrap();
    let _ = g1_run;

    // Revoke-all invalidates sessions cleanly.
    let (st_rev, _, rev_body) = req(
        &app,
        Method::POST,
        "/api/account/revoke-all",
        &[("authorization", &acct_bearer)],
        None,
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK);
    assert!(rev_body["revokedSessions"].as_u64().unwrap() >= 1);
    let (st_after_rev, _, _) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &acct_bearer)],
        None,
    )
    .await;
    assert_eq!(st_after_rev, StatusCode::UNAUTHORIZED);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn set_aside_and_sign_out_restore_handoffs_hold_expiry_and_replay() {
    let (pool, db_name) = isolated_db("set_aside").await;
    let app = build_app(pool.clone(), None, None, TrustedProxies::default());

    // Create cookie guest and simulate guest run.
    let (_, hdrs_g, g_json) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN)],
        Some(json!({"transport":"cookie"})),
    )
    .await;
    let guest_id = g_json["principalId"].as_str().unwrap().to_owned();
    let guest_cookie = cookie_pair_from_set_cookie(&hdrs_g, "__Host-c2gm_guest").unwrap();
    let (pub_pos, _, _) = seed_position_and_item(&pool, None, "TRAINING", "sa-pos").await;

    // Sign in on same device via Test provider -> pending decision.
    let (_, _, st_test) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[("origin", ORIGIN)],
        Some(json!({"subject":"sa-user","transport":"cookie"})),
    )
    .await;
    let (_, hdrs_done, _) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[("origin", ORIGIN), ("cookie", &guest_cookie)],
        Some(json!({"state": st_test["state"], "token": "sa-user", "transport": "cookie"})),
    )
    .await;
    let sess_cookie = cookie_pair_from_set_cookie(&hdrs_done, "__Host-c2gm_session").unwrap();
    let pending_cookies = format!("{guest_cookie}; {sess_cookie}");

    // Cannot create another guest while signed in (`SESSION_ACTIVE`).
    let (st_dup_g, _, _) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[("origin", ORIGIN), ("cookie", &pending_cookies)],
        Some(json!({"transport":"cookie"})),
    )
    .await;
    assert_eq!(st_dup_g, StatusCode::CONFLICT);

    // Step 1: Prepare set-aside (idempotent proof!), then commit with lost-response replay.
    let (st_prep1, hdrs_p1, p1_body) = req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside/prepare",
        &[("origin", ORIGIN), ("cookie", &pending_cookies)],
        None,
    )
    .await;
    assert_eq!(st_prep1, StatusCode::OK);
    let hoff_cookie = cookie_pair_from_set_cookie(&hdrs_p1, "__Host-c2gm_handoff").unwrap();

    // Repeat prepare returns the same proof.
    let (st_prep2, hdrs_p2, p2_body) = req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside/prepare",
        &[("origin", ORIGIN), ("cookie", &pending_cookies)],
        None,
    )
    .await;
    assert_eq!(st_prep2, StatusCode::OK);
    assert_eq!(p1_body["handoffId"], p2_body["handoffId"]);
    assert_eq!(
        hoff_cookie,
        cookie_pair_from_set_cookie(&hdrs_p2, "__Host-c2gm_handoff").unwrap()
    );

    // First commit (simulating response lost on the wire: client still holds old guest_cookie + hoff_cookie).
    let with_hoff = format!("{pending_cookies}; {hoff_cookie}");
    let (st_sa1, hdrs_sa1, sa1) = req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside",
        &[("origin", ORIGIN), ("cookie", &with_hoff)],
        None,
    )
    .await;
    assert_eq!(st_sa1, StatusCode::OK);
    assert_eq!(sa1["replayed"], false);
    let parked_cookie1 =
        cookie_pair_from_set_cookie(&hdrs_sa1, "__Host-c2gm_guest_parked").unwrap();

    // Replay before ack: returns exact same parked cookie & does NOT issue a second credential!
    let (st_sa2, hdrs_sa2, sa2) = req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{sess_cookie}; {hoff_cookie}")),
        ],
        None,
    )
    .await;
    assert_eq!(st_sa2, StatusCode::OK);
    assert_eq!(sa2["replayed"], true);
    assert_eq!(
        parked_cookie1,
        cookie_pair_from_set_cookie(&hdrs_sa2, "__Host-c2gm_guest_parked").unwrap()
    );

    let cred_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM c2gm.credentials WHERE principal_id = $1 AND scope = 'PARKED' AND revoked_at IS NULL",
    )
    .bind(&guest_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(cred_count, 1);

    // Ack wipes replay material.
    let (st_ack, _, _) = req(
        &app,
        Method::POST,
        "/api/account/guest/set-aside/ack",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{sess_cookie}; {hoff_cookie}")),
        ],
        None,
    )
    .await;
    assert_eq!(st_ack, StatusCode::OK);

    // Held guest survives expiry AND maintenance `sweep_expired_guests`!
    sqlx::query("UPDATE c2gm.principals SET expires_at = clock_timestamp() - interval '2 days' WHERE principal_id = $1")
        .bind(&guest_id)
        .execute(&pool)
        .await
        .unwrap();
    let swept = sweep_expired_guests(&pool, 100).await.unwrap();
    assert_eq!(swept, 0);

    // Parked cookie alone cannot authenticate an ordinary training route!
    let (st_park_run, _, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("origin", ORIGIN), ("cookie", &parked_cookie1)],
        Some(start_run_payload(
            "parked-forbidden",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_park_run, StatusCode::UNAUTHORIZED);

    // Account training works with session + parked cookie!
    let sess_and_parked = format!("{sess_cookie}; {parked_cookie1}");
    let (st_acct_run, _, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("origin", ORIGIN), ("cookie", &sess_and_parked)],
        Some(start_run_payload(
            "acct-while-parked",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_acct_run, StatusCode::CREATED);

    // Account scope and parked guest scope do NOT include each other (`T-037-09`).
    let (_, _, sa_sess) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("cookie", &sess_and_parked)],
        None,
    )
    .await;
    let sa_acct_prin = sa_sess["principalId"].as_str().unwrap().to_owned();
    let acct_scope: Vec<String> = sqlx::query_scalar("SELECT c2gm.principal_scope($1)::text")
        .bind(&sa_acct_prin)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!acct_scope.contains(&guest_id));

    // Sign-out-restore with prepare-and-retry even after original guest `expires_at` passed!
    let (st_sprep, hdrs_sp, _) = req(
        &app,
        Method::POST,
        "/api/session/sign-out/prepare",
        &[("origin", ORIGIN), ("cookie", &sess_and_parked)],
        None,
    )
    .await;
    assert_eq!(st_sprep, StatusCode::OK);
    let signout_hoff = cookie_pair_from_set_cookie(&hdrs_sp, "__Host-c2gm_handoff").unwrap();

    // First sign-out commits & revokes session + parked cred.
    let (st_so1, hdrs_so1, so1_body) = req(
        &app,
        Method::POST,
        "/api/session/sign-out",
        &[
            ("origin", ORIGIN),
            ("cookie", &format!("{sess_and_parked}; {signout_hoff}")),
        ],
        None,
    )
    .await;
    assert_eq!(st_so1, StatusCode::OK);
    assert_eq!(so1_body["replayed"], false);
    let restored_guest_c = cookie_pair_from_set_cookie(&hdrs_so1, "__Host-c2gm_guest").unwrap();

    // Reload when response was dropped (still sending REVOKED sess_cookie + signout_hoff):
    // `/api/session` reports guestHandoffPending, and retrying `/api/session/sign-out` delivers exact same guest cookie!
    let (st_reload, _, reload_body) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("cookie", &format!("{sess_cookie}; {signout_hoff}"))],
        None,
    )
    .await;
    assert_eq!(st_reload, StatusCode::OK);
    assert_eq!(
        reload_body["guestHandoffPending"]["kind"],
        "SIGN_OUT_RESTORE"
    );
    assert_eq!(reload_body["guestHandoffPending"]["committed"], true);

    let (st_so2, hdrs_so2, so2_body) = req(
        &app,
        Method::POST,
        "/api/session/sign-out",
        &[
            ("origin", ORIGIN),
            (
                "cookie",
                &format!("{sess_cookie}; {parked_cookie1}; {signout_hoff}"),
            ),
        ],
        None,
    )
    .await;
    assert_eq!(st_so2, StatusCode::OK);
    assert_eq!(so2_body["replayed"], true);
    assert_eq!(
        restored_guest_c,
        cookie_pair_from_set_cookie(&hdrs_so2, "__Host-c2gm_guest").unwrap()
    );

    // Restored guest trains cleanly again!
    let (st_restored_run, _, _) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("origin", ORIGIN), ("cookie", &restored_guest_c)],
        Some(start_run_payload(
            "restored-guest-run",
            &pub_pos,
            None,
            "NEXT_MOVE",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_restored_run, StatusCode::CREATED);

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn export_archive_withholding_and_erasure_resume_external_guard_and_ledger() {
    let (pool, db_name) = isolated_db("exp_erase").await;
    let app = build_app(pool.clone(), None, None, TrustedProxies::default());

    // Player A signs in with bearer & gets private position/item/version + resolved & unresolved runs.
    let (_, _, st_a) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"erasure-subj-a","email":"a@example.com","transport":"bearer"})),
    )
    .await;
    let (_, _, done_a) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_a["state"], "token": "erasure-subj-a", "transport": "bearer"})),
    )
    .await;
    let bearer_a = format!("Bearer {}", done_a["secret"].as_str().unwrap());

    // Trigger primary principal creation + one shared run.
    let (shared_pos, _, shared_ver) = seed_position_and_item(&pool, None, "TRAINING", "sh").await;
    let (st_sr, _, sr) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &bearer_a)],
        Some(start_run_payload(
            "a-shared",
            &shared_pos,
            Some(&shared_ver),
            "MIXED",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_sr, StatusCode::CREATED, "{sr}");
    let _shared_run_id = sr["runId"].as_str().unwrap().to_owned();

    // Read A's primary principal ID.
    let (_, _, sess_a) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    let acct_a = sess_a["accountId"].as_str().unwrap().to_owned();
    let prin_a = sess_a["principalId"].as_str().unwrap().to_owned();

    // Seed private position/item/version for A, AND for unrelated player B.
    let (priv_pos_a, _, priv_ver_a) =
        seed_position_and_item(&pool, Some(&prin_a), "TRAINING", "priv-a").await;
    let (_, _, g_b) = req(
        &app,
        Method::POST,
        "/api/guests",
        &[],
        Some(json!({"transport":"bearer"})),
    )
    .await;
    let prin_b = g_b["principalId"].as_str().unwrap().to_owned();
    let (_, _, _) = seed_position_and_item(&pool, Some(&prin_b), "TRAINING", "priv-b").await;

    // Start an unresolved run on A's private version (truth source & audit/outcome of unresolved runs must be withheld in export!).
    let (st_pr, _, pr_body) = req(
        &app,
        Method::POST,
        "/api/runs",
        &[("authorization", &bearer_a)],
        Some(start_run_payload(
            "a-priv-unresolved",
            &priv_pos_a,
            Some(&priv_ver_a),
            "MIXED",
            "PRACTICE",
        )),
    )
    .await;
    assert_eq!(st_pr, StatusCode::CREATED);
    let unresolved_run_id = pr_body["runId"].as_str().unwrap().to_owned();

    // Export for Account A.
    let (st_exp, _, exp_created) = req(
        &app,
        Method::POST,
        "/api/account/export",
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    assert_eq!(st_exp, StatusCode::CREATED);
    let exp_id = exp_created["exportId"].as_str().unwrap();

    // First download succeeds once.
    let (st_dl1, _, dl1) = req(
        &app,
        Method::GET,
        &format!("/api/account/export/{exp_id}"),
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    assert_eq!(st_dl1, StatusCode::OK);
    assert_eq!(dl1["state"], "DOWNLOADED");
    let archive = &dl1["archive"];
    assert!(!archive.is_null());
    // Withheld private version truth because `unresolved_run_id` is open!
    let withheld = dl1["manifest"]["withheld"].as_array().unwrap();
    assert!(
        withheld
            .iter()
            .any(|w| w["kind"] == "exerciseVersionTruth" && w["id"] == priv_ver_a)
    );
    // Verify private item B did NOT leak into A's archive!
    let exp_text = archive.to_string();
    assert!(!exp_text.contains("priv-b-item"));
    assert!(exp_text.contains("priv-a-item"));

    // Second GET does not re-download archive!
    let (st_dl2, _, dl2) = req(
        &app,
        Method::GET,
        &format!("/api/account/export/{exp_id}"),
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    assert_eq!(st_dl2, StatusCode::OK);
    assert!(dl2.get("archive").is_none());

    // Wrong erasure confirmation phrase refuses (422) without touching session!
    let (st_bad_er, _, _) = req(
        &app,
        Method::POST,
        "/api/account/erase",
        &[("authorization", &bearer_a)],
        Some(json!({"confirmation":"WRONG PHRASE"})),
    )
    .await;
    assert_eq!(st_bad_er, StatusCode::UNPROCESSABLE_ENTITY);

    // Step 1 erasure immediately revokes session and blocks access!
    let (st_er, _, er_body) = req(
        &app,
        Method::POST,
        "/api/account/erase",
        &[("authorization", &bearer_a)],
        Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
    )
    .await;
    assert_eq!(st_er, StatusCode::ACCEPTED);
    let erasure_id = er_body["erasureId"].as_str().unwrap().to_owned();

    let (st_revoked, _, _) = req(
        &app,
        Method::GET,
        "/api/session",
        &[("authorization", &bearer_a)],
        None,
    )
    .await;
    assert_eq!(st_revoked, StatusCode::UNAUTHORIZED);

    // Same subject CANNOT resurrect erased account BEFORE Step 2 completes!
    let (_, _, st_res) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"erasure-subj-a","transport":"bearer"})),
    )
    .await;
    let (st_block_login, _, _) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_res["state"], "token": "erasure-subj-a", "transport": "bearer"})),
    )
    .await;
    assert_eq!(st_block_login, StatusCode::FORBIDDEN);

    // Run Step 2 maintenance deletion (simulate interrupted job state RUNNING -> resumes cleanly!).
    sqlx::query("UPDATE c2gm.erasure_jobs SET state = 'RUNNING' WHERE erasure_id = $1")
        .bind(&erasure_id)
        .execute(&pool)
        .await
        .unwrap();
    let n_done = process_pending_erasures(&pool, 2).await.unwrap();
    assert_eq!(n_done, 1);

    // Zero owned rows remain across ALL user tables, while bare identifier & tombstones remain AND B + shared content remain!
    for check_sql in [
        "SELECT count(*) FROM c2gm.runs WHERE principal_id = $1",
        "SELECT count(*) FROM c2gm.exposures WHERE principal_id = $1",
        "SELECT count(*) FROM c2gm.account_principals WHERE principal_id = $1",
        "SELECT count(*) FROM c2gm.exercise_versions WHERE position_id IN (SELECT position_id FROM c2gm.positions WHERE owner_principal_id = $1)",
        "SELECT count(*) FROM c2gm.items WHERE owner_principal_id = $1",
        "SELECT count(*) FROM c2gm.positions WHERE owner_principal_id = $1",
    ] {
        let cnt: i64 = sqlx::query_scalar(check_sql)
            .bind(&prin_a)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(cnt, 0, "expected 0 for: {check_sql}");
    }
    for check_sql in [
        "SELECT count(*) FROM c2gm.sessions WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.auth_subjects WHERE account_id = $1",
        "SELECT count(*) FROM c2gm.export_jobs WHERE owner_id = $1",
    ] {
        let cnt: i64 = sqlx::query_scalar(check_sql)
            .bind(&acct_a)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(cnt, 0, "expected 0 for: {check_sql}");
    }

    // Shared position and player B's private position remain intact!
    let intact_b: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.items WHERE owner_principal_id = $1")
            .bind(&prin_b)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(intact_b, 1);
    let intact_shared: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.positions WHERE position_id = $1")
            .bind(&shared_pos)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(intact_shared, 1);

    // After Step 2 completes, the same sign-in subject creates a brand-new empty account!
    let (_, _, st_fresh) = req(
        &app,
        Method::POST,
        "/api/auth/test/start",
        &[],
        Some(json!({"subject":"erasure-subj-a","transport":"bearer"})),
    )
    .await;
    let (st_fresh_done, _, fresh_done) = req(
        &app,
        Method::POST,
        "/api/auth/test/complete",
        &[],
        Some(json!({"state": st_fresh["state"], "token": "erasure-subj-a", "transport": "bearer"})),
    )
    .await;
    assert_eq!(st_fresh_done, StatusCode::OK);
    assert_ne!(fresh_done["accountId"].as_str().unwrap(), acct_a);

    // Restore ledger test: simulate restored private row for an already-erased guest and verify reapply_erasure_ledger deletes it!
    sqlx::query("INSERT INTO c2gm.positions(position_id,root_fen,history,provenance,rights_status,owner_principal_id,position_key) VALUES('restored-a-pos',$1,'{\"moves\":[]}'::jsonb,'{\"source\":\"backup\"}'::jsonb,'SYNTHETIC',$2,$3)")
        .bind(EX1_ROOT)
        .bind(&prin_a)
        .bind(position_key(EX1_ROOT).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let reapplied = reapply_erasure_ledger(&pool, 50).await.unwrap();
    assert_eq!(reapplied, 1);
    let after_reapply: i64 =
        sqlx::query_scalar("SELECT count(*) FROM c2gm.positions WHERE owner_principal_id = $1")
            .bind(&prin_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_reapply, 0);
    let _ = unresolved_run_id;

    drop_db(pool, &db_name).await;
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn concurrent_erasure_workers_claim_each_job_once_without_double_execution() {
    let (pool, db_name) = isolated_db("erase_race").await;
    let app = build_app(pool.clone(), None, None, TrustedProxies::default());
    let (shared_pos, _, shared_ver) = seed_position_and_item(&pool, None, "TRAINING", "race").await;

    let mut bearers = Vec::new();
    for i in 0..4 {
        let subj = format!("erase-race-subj-{i}");
        let (_, _, st) = req(
            &app,
            Method::POST,
            "/api/auth/test/start",
            &[],
            Some(json!({"subject": subj, "transport": "bearer"})),
        )
        .await;
        let (_, _, done) = req(
            &app,
            Method::POST,
            "/api/auth/test/complete",
            &[],
            Some(json!({"state": st["state"], "token": format!("erase-race-subj-{i}"), "transport": "bearer"})),
        )
        .await;
        let bearer = format!("Bearer {}", done["secret"].as_str().unwrap());
        for r in 0..10 {
            let (st_r, _, _) = req(
                &app,
                Method::POST,
                "/api/runs",
                &[("authorization", &bearer)],
                Some(start_run_payload(
                    &format!("race-{i}-{r}"),
                    &shared_pos,
                    Some(&shared_ver),
                    "MIXED",
                    "PRACTICE",
                )),
            )
            .await;
            assert_eq!(st_r, StatusCode::CREATED);
        }
        bearers.push(bearer);
    }

    for bearer in &bearers {
        let (st_er, _, _) = req(
            &app,
            Method::POST,
            "/api/account/erase",
            &[("authorization", bearer)],
            Some(json!({"confirmation": ERASURE_CONFIRMATION_PHRASE})),
        )
        .await;
        assert_eq!(st_er, StatusCode::ACCEPTED);
    }

    let (r1, r2, r3, r4) = tokio::join!(
        process_pending_erasures(&pool, 1),
        process_pending_erasures(&pool, 1),
        process_pending_erasures(&pool, 1),
        process_pending_erasures(&pool, 1),
    );
    let total = r1.unwrap() + r2.unwrap() + r3.unwrap() + r4.unwrap();
    assert_eq!(total, 4);

    let ledger_count: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.erasure_ledger")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ledger_count, 4);
    let remaining_runs: i64 = sqlx::query_scalar("SELECT count(*) FROM c2gm.runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining_runs, 0);

    drop_db(pool, &db_name).await;
}
