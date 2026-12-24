use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::{
    AppState,
    billing::entitlements::{PlanTier, read_effective_tier_for_principal},
    http::{auth::Principal, error::ApiError, valid_identifier},
    progression::schedule,
    storage::{StorageError, commands::with_receipt},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KeepPositionRequest {
    command_key: String,
}

/// `POST /api/runs/{runId}/keep` (`T-016-08`): idempotent keep via `with_receipt`.
/// Refuses unresolved runs (`409`), runs without a training item (`422`), and cross-principal (`404`).
pub(crate) async fn keep_run_position(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<KeepPositionRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) =
        path.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&run_id) {
        return Err(StorageError::NotFound.into());
    }
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&body.command_key) {
        return Err(StorageError::Invalid("INVALID_REQUEST").into());
    }
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let digest = format!("{:x}", Sha256::digest(format!("keep:{run_id}").as_bytes()));
    let res = with_receipt(
        pool,
        &principal_id,
        "KEEP_POSITION",
        &body.command_key,
        &digest,
        async |tx| {
            let row = sqlx::query(
                "SELECT r.principal_id::text, r.exercise_version_id::text,
                        EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved,
                        (r.block_id IS NOT NULL AND b.closed_at IS NULL) AS block_open,
                        ev.item_id::text, ev.theme::text, i.pool
                 FROM c2gm.runs r
                 LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
                 LEFT JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = r.exercise_version_id
                 LEFT JOIN c2gm.items i ON i.item_id = ev.item_id
                 WHERE r.run_id = $1 AND r.principal_id IN (SELECT c2gm.principal_scope($2))
                 FOR UPDATE OF r",
            )
            .bind(&run_id)
            .bind(&principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            let resolved: bool = row.get("resolved");
            let block_open: bool = row.get("block_open");
            if !resolved || block_open {
                return Err(StorageError::Conflict);
            }

            let Some(item_id) = row.get::<Option<String>, _>("item_id") else {
                return Err(StorageError::Invalid("TRAINING_ITEM_REQUIRED"));
            };
            let pool_kind: Option<String> = row.get("pool");
            if pool_kind.as_deref() != Some("TRAINING") {
                return Err(StorageError::Invalid("BENCHMARK_CANNOT_BE_KEPT"));
            }

            let owner_principal: String = row.get("principal_id");
            let theme: String = row
                .get::<Option<String>, _>("theme")
                .unwrap_or_else(|| "unassigned".to_owned());

            let already_kept: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT FROM c2gm.kept_positions
                   WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                     AND item_id = $2
                     AND removed_at IS NULL
                 )",
            )
            .bind(&principal_id)
            .bind(&item_id)
            .fetch_one(&mut **tx)
            .await?;

            if !already_kept {
                sqlx::query(
                    "INSERT INTO c2gm.kept_positions(principal_id, item_id)
                     VALUES ($1, $2)
                     ON CONFLICT (principal_id, item_id) WHERE removed_at IS NULL DO NOTHING",
                )
                .bind(&owner_principal)
                .bind(&item_id)
                .execute(&mut **tx)
                .await?;
            }

            schedule::schedule_kept_item(tx, &owner_principal, &item_id, &theme).await?;

            Ok(json!({
                "kept": true,
                "itemId": item_id,
                "runId": run_id,
            }))
        },
    )
    .await?;

    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(res),
    ))
}

pub(crate) async fn remove_kept_item(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(item_id) =
        path.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&item_id) {
        return Err(StorageError::NotFound.into());
    }
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let mut tx = pool.begin().await.map_err(StorageError::Database)?;
    let updated_principals: Vec<String> = sqlx::query_scalar(
        "UPDATE c2gm.kept_positions
         SET removed_at = clock_timestamp()
         WHERE item_id = $2
           AND principal_id IN (SELECT c2gm.principal_scope($1))
           AND removed_at IS NULL
         RETURNING principal_id::text",
    )
    .bind(&principal_id)
    .bind(&item_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(StorageError::Database)?;

    if updated_principals.is_empty() {
        return Err(StorageError::NotFound.into());
    }

    // Stop future kept schedules across every cleared principal in scope while preserving
    // resolution/outcome history; retain rows only if the item itself requires them.
    sqlx::query(
        "DELETE FROM c2gm.review_schedule rs
         WHERE rs.principal_id = ANY($1)
           AND rs.item_id = $2
           AND rs.kind IN ('RETENTION', 'MAINTENANCE')
           AND NOT EXISTS(
             SELECT FROM c2gm.current_exercise_versions cv
             JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
             WHERE cv.item_id = $2 AND (ev.must_know OR ev.review_form = 'EXACT_POSITION')
           )",
    )
    .bind(&updated_principals)
    .bind(&item_id)
    .execute(&mut *tx)
    .await
    .map_err(StorageError::Database)?;

    tx.commit().await.map_err(StorageError::Database)?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "removed": true, "itemId": item_id })),
    ))
}

pub(crate) async fn list_kept_items(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let mut conn = pool.acquire().await.map_err(StorageError::Database)?;
    let (tier, _, _, _) = read_effective_tier_for_principal(&mut conn, &principal_id).await?;
    let include_pro = tier == PlanTier::Pro;

    let rows = sqlx::query(
        "SELECT kp.item_id::text,
                to_char(kp.kept_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS kept_at,
                cur.exercise_version_id, cur.position_id, cur.drill,
                cur.exercise_version_id IS NOT NULL AS available
         FROM c2gm.kept_positions kp
         LEFT JOIN LATERAL (
           SELECT cv.exercise_version_id::text AS exercise_version_id,
                  ev.position_id::text AS position_id, ev.drill
           FROM c2gm.current_exercise_versions cv
           JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
           JOIN c2gm.items i ON i.item_id = cv.item_id
           WHERE cv.item_id = kp.item_id
             AND cv.status = 'VALIDATED'
             AND ($2::boolean OR i.access_tier = 'FREE')
           ORDER BY cv.exercise_version_id DESC
           LIMIT 1
         ) cur ON true
         WHERE kp.principal_id IN (SELECT c2gm.principal_scope($1))
           AND kp.removed_at IS NULL
         ORDER BY kp.kept_at DESC, kp.item_id ASC",
    )
    .bind(&principal_id)
    .bind(include_pro)
    .fetch_all(&mut *conn)
    .await
    .map_err(StorageError::Database)?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "itemId": r.get::<String, _>("item_id"),
                "keptAt": r.get::<String, _>("kept_at"),
                "available": r.get::<bool, _>("available"),
                "exerciseVersionId": r.get::<Option<String>, _>("exercise_version_id"),
                "positionId": r.get::<Option<String>, _>("position_id"),
                "drill": r.get::<Option<String>, _>("drill"),
            })
        })
        .collect();
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "keptPositions": items })),
    ))
}
