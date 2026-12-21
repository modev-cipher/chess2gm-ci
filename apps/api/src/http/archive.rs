use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chess2gm_contracts::{
    archive::{ArchiveEntryView, ArchiveListView},
    evidence::{EvidenceMode, ResolutionOutcome},
    exercise::ExerciseDrill,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{auth::Principal, error::ApiError, valid_identifier};
use crate::{AppState, storage::StorageError};

const DEFAULT_LIMIT: i64 = 20;
const MAX_LIMIT: i64 = 50;
const MAX_CURSOR_LEN: usize = 512;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ArchiveQuery {
    cursor: Option<String>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveCursor {
    t: String,
    r: String,
}

fn encode_cursor(resolved_at: &str, run_id: &str) -> Result<String, ApiError> {
    let payload = serde_json::to_vec(&ArchiveCursor {
        t: resolved_at.to_owned(),
        r: run_id.to_owned(),
    })
    .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false))?;
    Ok(URL_SAFE_NO_PAD.encode(payload))
}

fn decode_cursor(raw: &str) -> Result<(String, String), ApiError> {
    if raw.is_empty() || raw.len() > MAX_CURSOR_LEN {
        return Err(invalid_request());
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(raw.as_bytes())
        .map_err(|_| invalid_request())?;
    let cursor: ArchiveCursor = serde_json::from_slice(&decoded).map_err(|_| invalid_request())?;
    if cursor.t.len() > 64 || !valid_identifier(&cursor.r) {
        return Err(invalid_request());
    }
    OffsetDateTime::parse(&cursor.t, &Rfc3339).map_err(|_| invalid_request())?;
    Ok((cursor.t, cursor.r))
}

pub(crate) async fn list_archive(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
    query: Result<Query<ArchiveQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = query.map_err(|_| invalid_request())?;
    let limit = match query.limit {
        None => DEFAULT_LIMIT,
        Some(l) if (1..=MAX_LIMIT).contains(&l) => l,
        Some(_) => return Err(invalid_request()),
    };
    let cursor = query.cursor.as_deref().map(decode_cursor).transpose()?;
    let (cursor_ts, cursor_run_id) = match cursor {
        Some((ts, rid)) => (Some(ts), Some(rid)),
        None => (None, None),
    };

    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let rows = sqlx::query(
        "SELECT r.run_id::text AS run_id,
                to_char(res.resolved_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS resolved_at,
                to_jsonb(r.mode::text) AS mode_json,
                to_jsonb(r.drill) AS drill_json,
                to_jsonb(res.outcome) AS outcome_json
         FROM c2gm.resolutions res
         JOIN c2gm.runs r USING(run_id)
         LEFT JOIN c2gm.training_blocks tb ON tb.block_id = r.block_id
         WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
           AND (r.block_id IS NULL OR tb.closed_at IS NOT NULL)
           AND ($2::timestamptz IS NULL OR (res.resolved_at, r.run_id) < ($2::timestamptz, $3::text))
         ORDER BY res.resolved_at DESC, r.run_id DESC
         LIMIT $4",
    )
    .bind(&principal_id)
    .bind(cursor_ts.as_deref())
    .bind(cursor_run_id.as_deref())
    .bind(limit + 1)
    .fetch_all(pool)
    .await
    .map_err(StorageError::Database)?;

    let has_more = rows.len() > limit as usize;
    let mut items = Vec::with_capacity((rows.len()).min(limit as usize));
    for row in rows.into_iter().take(limit as usize) {
        let mode: EvidenceMode =
            serde_json::from_value(row.get::<Value, _>("mode_json")).map_err(|_| {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
            })?;
        let drill: ExerciseDrill = serde_json::from_value(row.get::<Value, _>("drill_json"))
            .map_err(|_| {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
            })?;
        let outcome: ResolutionOutcome =
            serde_json::from_value(row.get::<Value, _>("outcome_json")).map_err(|_| {
                ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
            })?;
        items.push(ArchiveEntryView {
            run_id: row.get("run_id"),
            resolved_at: row.get("resolved_at"),
            mode,
            drill,
            outcome,
        });
    }

    let next_cursor = if has_more {
        items
            .last()
            .map(|last| encode_cursor(&last.resolved_at, &last.run_id))
            .transpose()?
    } else {
        None
    };

    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(ArchiveListView { items, next_cursor }),
    ))
}

fn invalid_request() -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trip_and_malformed_rejection() {
        let encoded = encode_cursor("2026-12-11T09:15:10.123456Z", "run-42").unwrap();
        let (t, r) = decode_cursor(&encoded).unwrap();
        assert_eq!(t, "2026-12-11T09:15:10.123456Z");
        assert_eq!(r, "run-42");

        for bad in [
            "",
            "not-base64!",
            &URL_SAFE_NO_PAD.encode(b"{}"),
            &URL_SAFE_NO_PAD.encode(br#"{"t":"not-a-ts","r":"run-1"}"#),
            &URL_SAFE_NO_PAD.encode(br#"{"t":"2026-12-11T09:15:10Z","r":""}"#),
            &URL_SAFE_NO_PAD.encode(br#"{"t":"2026-12-11T09:15:10Z","r":"run-1","extra":1}"#),
        ] {
            assert!(decode_cursor(bad).is_err(), "expected error for {bad}");
        }
    }
}
