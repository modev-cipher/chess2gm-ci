use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use chess2gm_api::{AppState, router};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn unknown_path_returns_the_error_envelope() {
    let response = router(AppState::default())
        .oneshot(
            Request::builder()
                .uri("/api/missing")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
        serde_json::json!({"error":{"code":"NOT_FOUND","retryable":false}})
    );
}

#[tokio::test]
async fn unsupported_method_returns_the_error_envelope_and_allow_header() {
    let response = router(AppState::default())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    let allowed = response.headers()["allow"].to_str().unwrap();
    assert!(allowed.split(',').any(|method| method.trim() == "GET"));
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
        serde_json::json!({"error":{"code":"METHOD_NOT_ALLOWED","retryable":false}})
    );
}

#[tokio::test]
async fn enforces_the_body_limit_without_a_content_length() {
    let app = router(AppState::default());
    for (length, status, code) in [
        (2_300_001, StatusCode::PAYLOAD_TOO_LARGE, "INPUT_LIMIT"),
        (2_300_000, StatusCode::NOT_FOUND, "NOT_FOUND"),
    ] {
        let stream = Body::from(vec![b'x'; length]).into_data_stream();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/missing")
                    .body(Body::from_stream(stream))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"error":{"code":code,"retryable":false}})
        );
    }
}

#[tokio::test]
async fn liveness_does_not_claim_database_readiness_or_leak_configuration() {
    let app = router(AppState::default());
    for (path, status, body_status) in [
        ("/api/health/live", StatusCode::OK, "ok"),
        (
            "/api/health/ready",
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
        ),
    ] {
        let res = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), status);
        if path == "/api/health/ready" {
            assert_eq!(res.headers()["x-chess2gm-audit-engine"], "unavailable");
        } else {
            assert!(res.headers().get("x-chess2gm-audit-engine").is_none());
        }
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"status":body_status,"service":"chess2gm-api","apiVersion":"1"})
        );
    }
}
#[tokio::test]
#[ignore = "Requires a real PostgreSQL DATABASE_URL; run explicitly with --ignored"]
async fn readiness_queries_real_postgres() {
    let url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL is required for this explicit integration test");
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let app = router(AppState {
        database: Some(pool.clone()),
        ..AppState::default()
    });
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/health/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    pool.close().await;
}

#[test]
fn startup_rejects_invalid_admission_configuration() {
    for (name, value) in [
        ("CHESS2GM_MAX_PENDING_PER_PRINCIPAL", "0"),
        ("CHESS2GM_MAX_PENDING_PER_PRINCIPAL", "1"),
        ("CHESS2GM_MAX_PENDING_GLOBAL", "invalid"),
        ("CHESS2GM_VALIDATION_PARALLELISM", "9223372036854775807"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_chess2gm-api"))
            .env_clear()
            .env("DATABASE_URL", "invalid-postgres-url")
            .env(name, value)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{name}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(name), "{stderr}");
        assert!(!stderr.contains("panicked"), "{stderr}");
    }
}
