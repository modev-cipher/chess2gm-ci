use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Serialize;
use serde_json::json;
use sqlx::Row;

use crate::{
    AppState,
    http::{auth::Principal, error::ApiError},
    storage::StorageError,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalListItem {
    pub exercise_version_id: String,
    pub position_id: String,
    pub created_at: String,
    pub attempted: bool,
}

/// Neutral header-only list of personal practice positions (`T-015-05`):
/// deliberately excludes theme, kind, opponent, source game, ply, and result.
pub(crate) async fn list_personal(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let rows = sqlx::query(
        "SELECT cv.exercise_version_id::text AS exercise_version_id,
                ps.position_id::text AS position_id,
                to_char(i.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                EXISTS(
                  SELECT FROM c2gm.runs r
                  WHERE r.position_id = ps.position_id
                    AND r.principal_id IN (SELECT c2gm.principal_scope($1))
                ) AS attempted
         FROM c2gm.position_sources ps
         JOIN c2gm.positions p ON p.position_id = ps.position_id
         JOIN c2gm.current_exercise_versions cv ON cv.position_id = p.position_id
         JOIN c2gm.items i ON i.item_id = cv.item_id
         WHERE ps.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY i.created_at DESC, cv.exercise_version_id ASC",
    )
    .bind(&principal_id)
    .fetch_all(pool)
    .await
    .map_err(StorageError::Database)?;

    let items: Vec<PersonalListItem> = rows
        .into_iter()
        .map(|row| PersonalListItem {
            exercise_version_id: row.get("exercise_version_id"),
            position_id: row.get("position_id"),
            created_at: row.get("created_at"),
            attempted: row.get("attempted"),
        })
        .collect();

    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "items": items })),
    ))
}
