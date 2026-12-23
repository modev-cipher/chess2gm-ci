use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};

use crate::{
    AppState,
    http::{auth::Principal, error::ApiError},
    progress::summary::build_progress_summary_for_manifest,
};

pub(crate) async fn get_summary(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let default_manifest = state
        .repository
        .as_ref()
        .and_then(|repo| repo.default_manifest_sha256());
    let summary =
        build_progress_summary_for_manifest(pool, &principal_id, default_manifest).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(summary),
    ))
}
