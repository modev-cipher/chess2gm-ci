use super::{auth::Principal, error::ApiError, identifier, valid_identifier};
use crate::storage::{
    Repository,
    checkpoints::{
        DeclareCheckpoint, DeclaredDelta, MAX_MOVED_PIECES, MAX_PAWN_FILES_CHANGED,
        MAX_REMOVED_SQUARES, MovedPieceDelta, valid_file_str, valid_square_str,
    },
};
use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde_json::Value;

const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

pub(super) async fn declare(
    Principal(principal): Principal,
    repository: Repository,
    path: Result<Path<String>, PathRejection>,
    input: Result<Json<Value>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Path(run_id) = path.map_err(|_| invalid_request())?;
    if !valid_identifier(&run_id) {
        return Err(invalid_request());
    }
    let Json(input) = input.map_err(|_| invalid_request())?;
    let command = parse(&input).ok_or_else(invalid_request)?;
    let result = repository
        .declare_checkpoint(&principal, &run_id, command)
        .await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(result),
    ))
}

fn parse(input: &Value) -> Option<DeclareCheckpoint<'_>> {
    let fields = input.as_object().filter(|fields| fields.len() == 4)?;
    let command_key = identifier(fields.get("commandKey")?)?;
    let node_id = identifier(fields.get("nodeId")?)?;
    let draft_revision = fields
        .get("draftRevision")?
        .as_i64()
        .filter(|&rev| (0..=MAX_SAFE_INTEGER).contains(&rev))?;
    let declared_delta = parse_delta(fields.get("declaredDelta")?)?;
    Some(DeclareCheckpoint {
        command_key,
        node_id,
        draft_revision,
        declared_delta,
    })
}

fn parse_delta(value: &Value) -> Option<DeclaredDelta> {
    let fields = value.as_object().filter(|fields| fields.len() == 3)?;
    let moved_raw = fields
        .get("movedPieces")?
        .as_array()
        .filter(|items| items.len() <= MAX_MOVED_PIECES)?;
    let mut moved_pieces = Vec::with_capacity(moved_raw.len());
    for item in moved_raw {
        let obj = item.as_object().filter(|obj| obj.len() == 2)?;
        let from = obj
            .get("from")?
            .as_str()
            .filter(|sq| valid_square_str(sq))?;
        let to = obj.get("to")?.as_str().filter(|sq| valid_square_str(sq))?;
        moved_pieces.push(MovedPieceDelta {
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }

    let removed_raw = fields
        .get("removedSquares")?
        .as_array()
        .filter(|items| items.len() <= MAX_REMOVED_SQUARES)?;
    let mut removed_squares = Vec::with_capacity(removed_raw.len());
    for item in removed_raw {
        let sq = item.as_str().filter(|sq| valid_square_str(sq))?;
        removed_squares.push(sq.to_owned());
    }

    let files_raw = fields
        .get("pawnFilesChanged")?
        .as_array()
        .filter(|items| items.len() <= MAX_PAWN_FILES_CHANGED)?;
    let mut pawn_files_changed = Vec::with_capacity(files_raw.len());
    for item in files_raw {
        let file = item.as_str().filter(|f| valid_file_str(f))?;
        pawn_files_changed.push(file.to_owned());
    }

    Some(DeclaredDelta {
        moved_pieces,
        removed_squares,
        pawn_files_changed,
    })
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}
