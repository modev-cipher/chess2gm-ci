use axum::{
    Json,
    extract::{
        Query,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::views::RunPurpose;
use serde::Deserialize;
use serde_json::json;

use super::{auth::Principal, error::ApiError, limits, valid_identifier};
use crate::{
    billing::entitlements::{PlanTier, read_effective_tier_for_principal},
    practice_mix::{
        PracticeLevel,
        serve::{ServeMixInput, serve_mix},
    },
    settings,
    storage::{
        Repository, StorageError,
        commands::{command_digest, with_entitled_receipt, with_receipt},
    },
};

const MAX_REPORTED: i64 = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct QueueQuery {
    #[serde(default)]
    mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct NextBody {
    command_key: String,
    mode: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LevelBody {
    command_key: String,
    level: String,
}

/// Curated mixed practice open to every tier. Reports only a count so nothing about the next
/// position is visible before its run starts.
pub(super) async fn queue(
    Principal(principal): Principal,
    repository: Repository,
    query: Result<Query<QueueQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) =
        query.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !matches!(
        query.mode.as_deref(),
        None | Some("GUIDED" | "STANDARD" | "STRICT_OTB")
    ) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let mut conn = repository
        .pool()
        .acquire()
        .await
        .map_err(StorageError::Database)?;
    let (tier, _, _, _) = read_effective_tier_for_principal(&mut conn, &principal).await?;
    let include_pro = tier == PlanTier::Pro;
    let available: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM (
            SELECT 1
            FROM c2gm.mix_items m
            WHERE m.fits_mix
              AND ($3::boolean OR m.access_tier = 'FREE')
              AND NOT EXISTS (
                SELECT FROM c2gm.exposures ex
                WHERE ex.position_key = m.position_key
                  AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
              )
            LIMIT $2
         ) unseen",
    )
    .bind(&principal)
    .bind(MAX_REPORTED)
    .bind(include_pro)
    .fetch_one(&mut *conn)
    .await
    .map_err(StorageError::Database)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "available": available, "reportedLimit": MAX_REPORTED })),
    ))
}

pub(super) async fn get_level(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<impl IntoResponse, ApiError> {
    let mut conn = repository
        .pool()
        .acquire()
        .await
        .map_err(StorageError::Database)?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT level, source
         FROM c2gm.practice_levels
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY level_number DESC
         LIMIT 1",
    )
    .bind(&principal)
    .fetch_optional(&mut *conn)
    .await
    .map_err(StorageError::Database)?;
    let body = match row {
        Some((level, source)) => json!({ "level": level, "source": source }),
        None => json!({ "level": PracticeLevel::default().as_str(), "source": null }),
    };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(body)))
}

pub(super) async fn put_level(
    Principal(principal): Principal,
    repository: Repository,
    body: Result<Json<LevelBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        body.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&body.command_key) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let Some(level) = PracticeLevel::parse(&body.level) else {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    };
    let spec = settings::current_spec(repository.pool())
        .await
        .unwrap_or_default();
    limits::enforce_rate_limit(
        repository.pool(),
        "auth_write",
        &principal,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;
    let digest = command_digest(json!({ "practiceLevel": level.as_str() }))?;
    let command_key = body.command_key.as_str();
    let view = with_receipt(
        repository.pool(),
        &principal,
        "SET_PRACTICE_LEVEL",
        command_key,
        &digest,
        async |tx| {
            sqlx::query(
                "INSERT INTO c2gm.practice_levels(principal_id, level, source)
                 SELECT $1, $2, 'PLAYER'
                 WHERE $2::text IS DISTINCT FROM (
                   SELECT level FROM c2gm.practice_levels
                   WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                   ORDER BY level_number DESC
                   LIMIT 1
                 )",
            )
            .bind(&principal)
            .bind(level.as_str())
            .execute(&mut **tx)
            .await?;
            Ok(json!({ "level": level.as_str(), "source": "PLAYER" }))
        },
    )
    .await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(view),
    ))
}

pub(super) async fn next(
    Principal(principal): Principal,
    repository: Repository,
    body: Result<Json<NextBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        body.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&body.command_key)
        || !matches!(body.mode.as_str(), "GUIDED" | "STANDARD" | "STRICT_OTB")
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
            false,
        ));
    }
    let digest = command_digest(json!({ "practice": "CURATED", "mode": body.mode }))?;
    let mode = body.mode.as_str();
    let command_key = body.command_key.as_str();
    let view = with_entitled_receipt(
        repository.pool(),
        &principal,
        "START_CURATED_RUN",
        command_key,
        &digest,
        async |tx| {
            serve_mix(
                tx,
                &ServeMixInput {
                    principal: &principal,
                    command_key,
                    mode,
                    target_skill: None,
                    excluded_position_keys: &[],
                    plan_slot: None,
                    session: None,
                    purpose: RunPurpose::Practice,
                },
            )
            .await
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(view),
    ))
}
