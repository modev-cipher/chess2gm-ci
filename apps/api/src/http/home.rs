use std::collections::BTreeMap;

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use chess2gm_contracts::progression::{ConsistencySummaryView, GoalView};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Row};

use super::{auth::Principal, error::ApiError};
use crate::{
    AppState,
    progression::{consistency, schedule::due_reviews_for_scope},
    storage::StorageError,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeResumableSession {
    pub session_id: String,
    pub kind: String,
    pub plan_id: Option<String>,
    pub started_at: String,
    pub completed_slots: usize,
    pub total_slots: usize,
    pub next_slot_ordinal: Option<i32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeDueReviewItem {
    pub item_id: Option<String>,
    pub kind: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeDueReviews {
    pub total: usize,
    pub retention: usize,
    pub transfer: usize,
    pub maintenance: usize,
    pub items: Vec<HomeDueReviewItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub resumable_session: Option<HomeResumableSession>,
    pub due_reviews: HomeDueReviews,
    pub consistency: ConsistencySummaryView,
    pub goals: Vec<GoalView>,
    pub calibration_completed: bool,
    pub has_benchmark_baseline: bool,
    pub pending_runs: u64,
}

async fn load_resumable_session(
    pool: &PgPool,
    principal_id: &str,
) -> Result<Option<HomeResumableSession>, StorageError> {
    let Some(session_row) = sqlx::query(
        "SELECT ps.session_id::text AS session_id,
                ps.kind,
                ps.plan_id::text AS plan_id,
                to_char(ps.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS started_at,
                sp.items AS plan_items
         FROM c2gm.practice_sessions ps
         LEFT JOIN c2gm.session_plans sp ON sp.plan_id = ps.plan_id
         WHERE ps.principal_id = $1
           AND ps.ended_at IS NULL
         ORDER BY ps.started_at DESC, ps.session_id DESC
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };

    let session_id: String = session_row.get("session_id");
    let kind: String = session_row.get("kind");
    let plan_id: Option<String> = session_row.get("plan_id");
    let started_at: String = session_row.get("started_at");
    let plan_items: Option<Value> = session_row.get("plan_items");

    let run_rows = sqlx::query(
        "SELECT r.session_ordinal,
                r.state AS run_state,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
         FROM c2gm.runs r
         WHERE r.session_id = $1
         ORDER BY r.session_ordinal ASC, r.run_id ASC",
    )
    .bind(&session_id)
    .fetch_all(pool)
    .await?;

    let mut by_ordinal: BTreeMap<i32, (String, bool)> = BTreeMap::new();
    let mut attached: Vec<(i32, String, bool)> = Vec::with_capacity(run_rows.len());
    for row in run_rows {
        let ordinal: i32 = row.get("session_ordinal");
        let run_state: String = row.get("run_state");
        let resolved: bool = row.get("resolved");
        by_ordinal.insert(ordinal, (run_state.clone(), resolved));
        attached.push((ordinal, run_state, resolved));
    }

    let (completed_slots, total_slots, next_slot_ordinal) = if plan_id.is_some() {
        let arr = plan_items
            .as_ref()
            .and_then(Value::as_array)
            .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
        let mut ordinals = Vec::with_capacity(arr.len());
        for entry in arr {
            let ord = entry
                .get("ordinal")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .filter(|&n| n >= 0)
                .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
            ordinals.push(ord);
        }
        ordinals.sort_unstable();
        let total = ordinals.len();
        let completed = ordinals
            .iter()
            .filter(|ord| {
                by_ordinal
                    .get(ord)
                    .is_some_and(|(state, resolved)| *resolved || state == "SKIPPED")
            })
            .count();
        let next_ord = ordinals.into_iter().find(|ord| {
            by_ordinal
                .get(ord)
                .is_none_or(|(state, resolved)| !*resolved && state != "SKIPPED")
        });
        (completed, total, next_ord)
    } else {
        let total = attached.len();
        let completed = attached
            .iter()
            .filter(|(_, state, resolved)| *resolved || state == "SKIPPED")
            .count();
        let next_ord = attached
            .iter()
            .find(|(_, state, resolved)| !*resolved && state != "SKIPPED")
            .map(|(ord, _, _)| *ord);
        (completed, total, next_ord)
    };

    Ok(Some(HomeResumableSession {
        session_id,
        kind,
        plan_id,
        started_at,
        completed_slots,
        total_slots,
        next_slot_ordinal,
    }))
}

pub(crate) async fn get_home(
    State(state): State<AppState>,
    Principal(principal_id): Principal,
) -> Result<impl IntoResponse, ApiError> {
    let pool = state.database.as_ref().ok_or(ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "DATABASE_UNAVAILABLE",
        true,
    ))?;

    let resumable_session = load_resumable_session(pool, &principal_id).await?;
    let mut due = due_reviews_for_scope(pool, &principal_id).await?;
    for reviews in [&mut due.retention, &mut due.transfer, &mut due.maintenance] {
        reviews.retain(|review| review.available);
    }
    let retention = due.retention.len();
    let transfer = due.transfer.len();
    let maintenance = due.maintenance.len();
    let total = retention + transfer + maintenance;
    let items = due
        .retention
        .into_iter()
        .chain(due.transfer)
        .chain(due.maintenance)
        .map(|item| HomeDueReviewItem {
            item_id: item.item_id,
            kind: item.kind,
        })
        .collect();

    let consistency = consistency::consistency_summary(pool, &principal_id).await?;
    let goals = consistency::list_goals(pool, &principal_id).await?;

    let flags_row = sqlx::query(
        "SELECT
            EXISTS(
                SELECT FROM c2gm.practice_sessions
                WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                  AND kind = 'CALIBRATION'
                  AND ended_at IS NOT NULL
            ) AS calibration_completed,
            EXISTS(
                SELECT FROM c2gm.training_blocks
                WHERE principal_id IN (SELECT c2gm.principal_scope($1))
                  AND kind = 'BENCHMARK'
                  AND closed_at IS NOT NULL
            ) AS has_benchmark_baseline,
            (
                SELECT count(*)::bigint
                FROM c2gm.runs r
                WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
                  AND NOT EXISTS (SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id)
                  AND EXISTS (SELECT FROM c2gm.submissions s WHERE s.run_id = r.run_id)
            ) AS pending_runs",
    )
    .bind(&principal_id)
    .fetch_one(pool)
    .await
    .map_err(StorageError::Database)?;

    let calibration_completed: bool = flags_row.get("calibration_completed");
    let has_benchmark_baseline: bool = flags_row.get("has_benchmark_baseline");
    let pending_runs = u64::try_from(flags_row.get::<i64, _>("pending_runs").max(0)).unwrap_or(0);

    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(HomeView {
            resumable_session,
            due_reviews: HomeDueReviews {
                total,
                retention,
                transfer,
                maintenance,
                items,
            },
            consistency,
            goals,
            calibration_completed,
            has_benchmark_baseline,
            pending_runs,
        }),
    ))
}
