use axum::{
    Json,
    extract::{
        Path, Query,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    http::{auth::Principal, error::ApiError, identifier, limits},
    settings,
    storage::{Repository, repertoire as store},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepertoireSideQuery {
    #[serde(default)]
    side: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PutRepertoireMoveBody {
    side: String,
    root_fen: String,
    move_uci: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ImportRepertoirePgnBody {
    command_key: String,
    side: String,
    pgn: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StartRecallBody {
    command_key: String,
    mode: String,
    #[serde(default)]
    side: Option<String>,
    #[serde(default)]
    position_key: Option<String>,
}

fn bad_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}

fn valid_id_str(s: &str) -> bool {
    identifier(&Value::String(s.to_owned())).is_some()
}

pub(super) async fn list(
    Principal(principal_id): Principal,
    repo: Repository,
    query: Result<Query<RepertoireSideQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = query.map_err(|_| bad_request())?;
    let moves = store::list_repertoire(repo.pool(), &principal_id, query.side.as_deref()).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "moves": moves })),
    ))
}

pub(super) async fn put_move(
    Principal(principal_id): Principal,
    repo: Repository,
    body: Result<Json<PutRepertoireMoveBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = body.map_err(|_| bad_request())?;
    if input.root_fen.is_empty()
        || input.root_fen.len() > 256
        || input.root_fen.chars().any(char::is_control)
        || input.move_uci.is_empty()
        || input.move_uci.len() > 16
        || input.move_uci.chars().any(char::is_control)
    {
        return Err(bad_request());
    }
    let mv = store::put_repertoire_move(
        repo.pool(),
        &principal_id,
        &input.side,
        &input.root_fen,
        &input.move_uci,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(mv),
    ))
}

pub(super) async fn delete_move(
    Principal(principal_id): Principal,
    repo: Repository,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(move_id) = path.map_err(|_| bad_request())?;
    if !valid_id_str(&move_id) {
        return Err(bad_request());
    }
    store::delete_repertoire_move(repo.pool(), &principal_id, &move_id).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
    ))
}

pub(super) async fn import_pgn(
    Principal(principal_id): Principal,
    repo: Repository,
    body: Result<Json<ImportRepertoirePgnBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key) || input.pgn.contains('\0') {
        return Err(bad_request());
    }
    let spec = settings::current_spec(repo.pool())
        .await
        .unwrap_or_default();
    let quota = limits::enforce_rate_limit(
        repo.pool(),
        "auth_write",
        &principal_id,
        60,
        spec.limits.authenticated_writes_per_minute,
    )
    .await?;
    let result = store::import_repertoire_pgn(
        repo.pool(),
        &principal_id,
        &input.command_key,
        &input.side,
        &input.pgn,
    )
    .await?;
    let mut headers_out = axum::http::HeaderMap::new();
    headers_out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    quota.apply_headers(&mut headers_out);
    Ok((StatusCode::CREATED, headers_out, Json(result)))
}

pub(super) async fn proposals(
    Principal(principal_id): Principal,
    repo: Repository,
    query: Result<Query<RepertoireSideQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = query.map_err(|_| bad_request())?;
    let result = store::list_proposals(repo.pool(), &principal_id, query.side.as_deref()).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}

pub(super) async fn recall(
    Principal(principal_id): Principal,
    repo: Repository,
    body: Result<Json<StartRecallBody>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(input) = body.map_err(|_| bad_request())?;
    if !valid_id_str(&input.command_key)
        || input
            .position_key
            .as_deref()
            .is_some_and(|p| p.is_empty() || p.len() > 256 || p.chars().any(char::is_control))
    {
        return Err(bad_request());
    }
    let result = store::start_recall(
        repo.pool(),
        &principal_id,
        &input.command_key,
        input.side.as_deref(),
        input.position_key.as_deref(),
        &input.mode,
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(result),
    ))
}
