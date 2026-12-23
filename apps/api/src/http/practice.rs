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
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Postgres, Transaction};

use super::{auth::Principal, error::ApiError, valid_identifier};
use crate::{
    billing::entitlements::{
        PlanTier, read_effective_tier_for_principal, resolve_effective_tier_for_principal,
    },
    storage::{
        Repository, StorageError,
        commands::{StartRun, command_digest, create_run, with_entitled_receipt},
    },
};

const MAX_REPORTED: i64 = 50;

const UNSEEN_CURATED: &str = "FROM c2gm.current_exercise_versions cv
     JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
     JOIN c2gm.items i ON i.item_id = cv.item_id
     JOIN c2gm.positions p ON p.position_id = ev.position_id
     WHERE cv.status = 'VALIDATED'
       AND i.pool = 'TRAINING'
       AND i.owner_principal_id IS NULL
       AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
       AND p.owner_principal_id IS NULL
       AND p.rights_status IN ('SYNTHETIC', 'USABLE')
       AND (ev.drill IS NULL OR ev.drill NOT IN ('PLAY_OUT', 'TIMED_MIXED_BLOCK'))
       AND NOT EXISTS (
         SELECT FROM c2gm.exposures ex
         WHERE ex.position_key = p.position_key
           AND ex.principal_id IN (SELECT c2gm.principal_scope($1))
       )";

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

/// Curated practice open to every tier. Reports only a count so nothing about the next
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
    let available: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT count(*)::bigint FROM (
            SELECT 1 {UNSEEN_CURATED}
              AND ($4::boolean OR i.access_tier = 'FREE')
              AND NOT (ev.drill IS NOT DISTINCT FROM 'ASSISTED_EVAL_BAR' AND $3 IS NOT DISTINCT FROM 'STRICT_OTB')
            LIMIT $2
         ) unseen"
    )))
    .bind(&principal)
    .bind(MAX_REPORTED)
    .bind(query.mode.as_deref())
    .bind(include_pro)
    .fetch_one(&mut *conn)
    .await
    .map_err(StorageError::Database)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "available": available, "reportedLimit": MAX_REPORTED })),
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
        async |tx| start_next(tx, &principal, command_key, mode).await,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(view),
    ))
}

async fn start_next(
    tx: &mut Transaction<'_, Postgres>,
    principal: &str,
    command_key: &str,
    mode: &str,
) -> Result<Value, StorageError> {
    let (tier, _, _, _) = resolve_effective_tier_for_principal(tx, principal).await?;
    let include_pro = tier == PlanTier::Pro;
    let picked: Option<(String, String, Option<String>)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT cv.exercise_version_id::text, ev.position_id::text, ev.drill
         {UNSEEN_CURATED}
           AND ($3::boolean OR i.access_tier = 'FREE')
           AND NOT (ev.drill IS NOT DISTINCT FROM 'ASSISTED_EVAL_BAR' AND $2 = 'STRICT_OTB')
         ORDER BY ev.difficulty_band ASC, md5($1 || ':' || cv.item_id) ASC
         LIMIT 1"
    )))
    .bind(principal)
    .bind(mode)
    .bind(include_pro)
    .fetch_optional(&mut **tx)
    .await?;
    let (exercise_version_id, position_id, drill) =
        picked.ok_or(StorageError::Invalid("NO_CURATED_CONTENT"))?;
    create_run(
        tx,
        principal,
        &StartRun {
            command_key,
            position_id: &position_id,
            exercise_version_id: Some(&exercise_version_id),
            mode,
            drill: drill.as_deref().unwrap_or("MIXED"),
            linked_run_id: None,
            purpose: RunPurpose::Practice,
        },
    )
    .await
}
