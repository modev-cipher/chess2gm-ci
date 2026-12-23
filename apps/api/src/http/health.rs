use crate::AppState;
use axum::{
    Json,
    extract::State,
    http::{HeaderName, StatusCode},
    response::IntoResponse,
};
use chess2gm_contracts::{HealthResponse, HealthStatus};

pub(super) async fn live() -> Json<HealthResponse> {
    Json(HealthResponse::new(HealthStatus::Ok))
}

pub(super) async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let (status, health) = if state.database_ready().await {
        (StatusCode::OK, HealthStatus::Ok)
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, HealthStatus::Unavailable)
    };
    let verification = if state.audit_engine_verified {
        "verified"
    } else {
        "unavailable"
    };
    let header = HeaderName::from_static("x-chess2gm-audit-engine");
    (
        status,
        [(header, verification)],
        Json(HealthResponse::new(health)),
    )
}
