use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use chess2gm_api::{
    AppState, GuestConfig, router,
    storage::{Repository, migrate},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn fixture(config: GuestConfig) -> (Router, PgPool) {
    let pool = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    migrate(&pool).await.unwrap();
    let app = router(AppState {
        repository: Some(Repository::new(pool.clone(), 2, 4, 64).unwrap()),
        database: Some(pool.clone()),
        guest: config,
        ..AppState::default()
    });
    (app, pool)
}

async fn create(app: &Router, input: &str, origin: Option<&str>) -> Response {
    let mut request = Request::post("/api/guests").header(header::CONTENT_TYPE, "application/json");
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
    }
    app.clone()
        .oneshot(request.body(Body::from(input.to_owned())).unwrap())
        .await
        .unwrap()
}

async fn session(app: &Router, bearer: Option<&str>, cookie: Option<&str>) -> Response {
    let mut request = Request::get("/api/session");
    if let Some(secret) = bearer {
        request = request.header(header::AUTHORIZATION, format!("Bearer {secret}"));
    }
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn body(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn assert_unauthorized(response: Response) {
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers()[header::WWW_AUTHENTICATE], "Bearer");
    assert!(body(response).await == json!({"error":{"code":"UNAUTHORIZED","retryable":false}}));
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn bearer_guest_can_read_its_session() {
    let (app, _) = fixture(GuestConfig::default()).await;
    let response = create(&app, r#"{"transport":"bearer"}"#, None).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let guest = body(response).await;
    let response = session(&app, guest["secret"].as_str(), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(body(response).await == json!({"principalId":guest["principalId"],"kind":"GUEST"}));
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn cookie_guest_can_read_its_session_and_cannot_use_both_transports() {
    for (insecure, origin, cookie_name) in [
        (false, "https://practice.example", "__Host-c2gm_guest"),
        (true, "http://127.0.0.1:5173", "c2gm_guest"),
    ] {
        let (app, _) = fixture(GuestConfig::new(7, origin, insecure).unwrap()).await;
        let response = create(&app, r#"{"transport":"cookie"}"#, Some(origin)).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let header = &response.headers()[header::SET_COOKIE];
        assert!(header.is_sensitive());
        let mut parts = header.to_str().unwrap().split("; ");
        let cookie = parts.next().unwrap().to_owned();
        assert!(cookie.starts_with(&format!("{cookie_name}=")));
        let attributes: Vec<_> = parts.collect();
        for expected in ["Max-Age=604800", "Path=/", "HttpOnly", "SameSite=Strict"] {
            assert!(attributes.contains(&expected), "missing {expected}");
        }
        assert_eq!(attributes.contains(&"Secure"), !insecure);
        assert!(
            !attributes
                .iter()
                .any(|attribute| attribute.starts_with("Domain="))
        );
        let guest = body(response).await;
        assert!(guest == json!({"principalId":guest["principalId"]}));
        let response = session(&app, None, Some(&cookie)).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(body(response).await == json!({"principalId":guest["principalId"],"kind":"GUEST"}));
        let (_, secret) = cookie.split_once('=').unwrap();
        assert_unauthorized(session(&app, Some(secret), Some(&cookie)).await).await;
        let duplicate_cookie = format!("{cookie}; {cookie}");
        assert_unauthorized(session(&app, None, Some(&duplicate_cookie)).await).await;
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn expired_revoked_and_erased_guests_are_unauthorized() {
    let (app, pool) = fixture(GuestConfig::default()).await;
    for mutation in [
        "UPDATE c2gm.credentials SET expires_at=clock_timestamp()-interval '1 second' WHERE principal_id=$1",
        "UPDATE c2gm.credentials SET revoked_at=clock_timestamp() WHERE principal_id=$1",
        "INSERT INTO c2gm.erasure_tombstones(principal_id,generation) VALUES($1,1)",
    ] {
        let response = create(&app, r#"{"transport":"bearer"}"#, None).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let guest = body(response).await;
        sqlx::query(mutation)
            .bind(guest["principalId"].as_str().unwrap())
            .execute(&pool)
            .await
            .unwrap();
        assert_unauthorized(session(&app, guest["secret"].as_str(), None).await).await;
    }
}

#[tokio::test]
#[ignore = "Requires disposable PostgreSQL: npm run test:postgres"]
async fn guest_issuance_rejects_foreign_origins_and_payload_principals() {
    let (app, pool) =
        fixture(GuestConfig::new(30, "https://practice.example", false).unwrap()).await;
    let count =
        || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM c2gm.principals").fetch_one(&pool);
    let before = count().await.unwrap();
    for origin in [
        None,
        Some("http://practice.example"),
        Some("https://other.example"),
    ] {
        let response = create(&app, r#"{"transport":"cookie"}"#, origin).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!response.headers().contains_key(header::SET_COOKIE));
    }
    for invalid in [
        r#"{"transport":"bearer","principalId":"other"}"#,
        r#"{"transport":"other"}"#,
        "{",
    ] {
        let response = create(&app, invalid, None).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body(response).await,
            json!({"error":{"code":"INVALID_REQUEST","retryable":false}})
        );
    }
    assert_eq!(count().await.unwrap(), before);
}

#[tokio::test]
async fn missing_credentials_are_unauthorized_and_issuance_requires_storage() {
    let app = router(AppState::default());
    assert_unauthorized(session(&app, None, None).await).await;
    let response = create(&app, r#"{"transport":"bearer"}"#, None).await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[test]
fn startup_rejects_insecure_cookies_for_nonlocal_or_production_binds() {
    for (configuration, value) in [
        ("CHESS2GM_BIND", "0.0.0.0:3001"),
        ("CHESS2GM_ENV", "production"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_chess2gm-api"))
            .env_clear()
            .env("DATABASE_URL", "invalid-postgres-url")
            .env("CHESS2GM_DEV_INSECURE_COOKIE", "1")
            .env(configuration, value)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("CHESS2GM_DEV_INSECURE_COOKIE"));
    }
}

#[test]
fn startup_rejects_test_identity_for_nonlocal_or_production_binds() {
    for args in [
        vec![
            ("CHESS2GM_BIND", "0.0.0.0:3001"),
            (
                "CHESS2GM_HANDOFF_KEY_HEX",
                "0101010101010101010101010101010101010101010101010101010101010101",
            ),
        ],
        vec![
            ("CHESS2GM_ENV", "production"),
            (
                "CHESS2GM_HANDOFF_KEY_HEX",
                "0101010101010101010101010101010101010101010101010101010101010101",
            ),
        ],
    ] {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_chess2gm-api"));
        cmd.env_clear()
            .env("DATABASE_URL", "invalid-postgres-url")
            .env("CHESS2GM_TEST_IDENTITY", "1");
        for (k, v) in args {
            cmd.env(k, v);
        }
        let output = cmd.output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("CHESS2GM_TEST_IDENTITY"));
    }
}
