use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

use crate::{
    AppState,
    games::{
        analysis::enqueue_game_analysis, baseline::compute_or_fetch_baselines,
        classify_time_control,
    },
    http::{auth::Principal, error::ApiError, limits, valid_identifier},
    settings::{self, GameAnalysisConfig},
    storage::StorageError,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AnalyzeGamesRequest {
    source_game_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListGamesQuery {
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    offset: Option<i64>,
}

pub(crate) async fn analyze(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    input: Result<Json<AnalyzeGamesRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) =
        input.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if body.source_game_ids.is_empty()
        || body.source_game_ids.len() > 50
        || body.source_game_ids.iter().any(|id| !valid_identifier(id))
    {
        return Err(StorageError::Invalid("INVALID_GAME_BATCH").into());
    }
    let repo = state.repository.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let quota = limits::enforce_rate_limit(
        pool,
        "auth_write",
        &principal_id,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;

    let manifest = repo
        .default_manifest_sha256()
        .ok_or(StorageError::EvaluatorUnavailable)?;
    let jobs =
        enqueue_game_analysis(pool, &principal_id, &body.source_game_ids, manifest, 10).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut headers);
    Ok((StatusCode::ACCEPTED, headers, Json(json!({ "jobs": jobs }))))
}

pub(crate) async fn list_games(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    query: Result<Query<ListGamesQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) =
        query.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let repo = state.repository.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let limit = query.limit.unwrap_or(20).clamp(1, 50);
    let offset = query.offset.unwrap_or(0).clamp(0, 10_000);

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let manifest = repo.default_manifest_sha256().unwrap_or("");
    let config_version = cfg.config_version(manifest);

    let rows = sqlx::query(
        "SELECT sg.source_game_id::text, sg.platform, sg.upstream_game_id::text,
                sg.player_color, sg.player_rating, sg.opponent_rating,
                sg.time_control, sg.game_result,
                to_char(sg.played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS played_at,
                COALESCE(j.state, 'NOT_QUEUED') AS analysis_state,
                COALESCE(j.plies_done, 0) AS plies_done,
                jsonb_array_length(sg.moves)::integer AS total_plies,
                (gm.source_game_id IS NOT NULL) AS measures_ready
         FROM c2gm.source_games sg
         LEFT JOIN c2gm.game_analysis_jobs j
           ON j.source_game_id = sg.source_game_id AND j.config_version = $2
         LEFT JOIN c2gm.game_measures gm
           ON gm.source_game_id = sg.source_game_id AND gm.config_version = $2
         WHERE sg.principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY sg.played_at DESC NULLS LAST, sg.source_game_id DESC
         LIMIT $3 OFFSET $4",
    )
    .bind(&principal_id)
    .bind(&config_version)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
    .map_err(StorageError::Database)?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let tc_raw: Option<String> = r.get("time_control");
            let tc_class = classify_time_control(tc_raw.as_deref());
            json!({
                "sourceGameId": r.get::<String, _>("source_game_id"),
                "platform": r.get::<String, _>("platform"),
                "upstreamGameId": r.get::<String, _>("upstream_game_id"),
                "playerColor": r.get::<String, _>("player_color"),
                "playerRating": r.get::<Option<i32>, _>("player_rating"),
                "opponentRating": r.get::<Option<i32>, _>("opponent_rating"),
                "timeControl": tc_raw,
                "timeControlClass": tc_class,
                "gameResult": r.get::<String, _>("game_result"),
                "playedAt": r.get::<Option<String>, _>("played_at"),
                "analysisState": r.get::<String, _>("analysis_state"),
                "pliesDone": r.get::<i32, _>("plies_done"),
                "totalPlies": r.get::<i32, _>("total_plies"),
                "measuresReady": r.get::<bool, _>("measures_ready"),
                "configVersion": config_version,
            })
        })
        .collect();

    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({
            "games": items,
            "limit": limit,
            "offset": offset,
            "configVersion": config_version,
        })),
    ))
}

pub(crate) async fn game_measures(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(game_id) =
        path.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false))?;
    if !valid_identifier(&game_id) {
        return Err(StorageError::NotFound.into());
    }
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let repo = state.repository.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let manifest = repo.default_manifest_sha256().unwrap_or("");
    let config_version = cfg.config_version(manifest);

    let row = sqlx::query(
        "SELECT sg.source_game_id::text, sg.platform, sg.time_control,
                to_char(sg.played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS played_at,
                COALESCE(j.state, 'NOT_QUEUED') AS analysis_state,
                gm.measures,
                EXISTS(
                  SELECT FROM c2gm.position_sources ps
                  JOIN c2gm.runs r ON r.position_id = ps.position_id
                  LEFT JOIN c2gm.resolutions res USING(run_id)
                  WHERE ps.source_game_id = sg.source_game_id
                    AND ps.principal_id IN (SELECT c2gm.principal_scope($1))
                    AND r.principal_id IN (SELECT c2gm.principal_scope($1))
                    AND res.run_id IS NULL
                ) AS has_unresolved_exercise
         FROM c2gm.source_games sg
         LEFT JOIN c2gm.game_analysis_jobs j
           ON j.source_game_id = sg.source_game_id AND j.config_version = $3
         LEFT JOIN c2gm.game_measures gm
           ON gm.source_game_id = sg.source_game_id AND gm.config_version = $3
         WHERE sg.source_game_id = $2
           AND sg.principal_id IN (SELECT c2gm.principal_scope($1))",
    )
    .bind(&principal_id)
    .bind(&game_id)
    .bind(&config_version)
    .fetch_optional(pool)
    .await
    .map_err(StorageError::Database)?
    .ok_or(StorageError::NotFound)?;

    let tc_raw: Option<String> = row.get("time_control");
    let has_unresolved: bool = row.get("has_unresolved_exercise");
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({
            "sourceGameId": row.get::<String, _>("source_game_id"),
            "platform": row.get::<String, _>("platform"),
            "timeControl": tc_raw,
            "timeControlClass": classify_time_control(tc_raw.as_deref()),
            "playedAt": row.get::<Option<String>, _>("played_at"),
            "analysisState": row.get::<String, _>("analysis_state"),
            "configVersion": config_version,
            "sample": { "games": 1 },
            "withheldDueToUnresolvedExercise": has_unresolved,
            "measures": if has_unresolved { Value::Null } else { row.get::<Option<Value>, _>("measures").unwrap_or(Value::Null) },
        })),
    ))
}

pub(crate) async fn baselines(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;
    let repo = state.repository.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let cfg = GameAnalysisConfig::from_settings_value(spec.game_analysis.as_ref())
        .map_err(|_| StorageError::Invalid("INVALID_GAME_ANALYSIS_SETTINGS"))?;
    let manifest = repo.default_manifest_sha256().unwrap_or("");
    let config_version = cfg.config_version(manifest);

    let list = compute_or_fetch_baselines(pool, &principal_id, &config_version).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({
            "configVersion": config_version,
            "baselines": list,
        })),
    ))
}
