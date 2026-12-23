use std::collections::BTreeMap;

use chess2gm_contracts::views::RunPurpose;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};

use crate::{
    identity::random_hex,
    storage::{
        StorageError,
        commands::{
            StartRun, command_digest, create_run_in_session, run_start_view, with_entitled_receipt,
            with_receipt,
        },
        lock_active_principal,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSlotView {
    pub ordinal: i32,
    pub item_id: Option<String>,
    pub exercise_version_id: Option<String>,
    pub purpose: Option<String>,
    pub run_id: Option<String>,
    pub run_state: Option<String>,
    pub resolved: bool,
    pub skipped: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSessionView {
    pub session_id: String,
    pub kind: String,
    pub mode: String,
    pub plan_id: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub slots: Vec<SessionSlotView>,
    pub next_slot_ordinal: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryRunView {
    pub ordinal: i32,
    pub run_id: String,
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution_outcome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justification_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSessionSummaryView {
    pub session_id: String,
    pub kind: String,
    pub mode: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub runs: Vec<SessionSummaryRunView>,
}

pub struct CreatePracticeSessionInput<'a> {
    pub command_key: &'a str,
    pub kind: &'a str,
    pub mode: &'a str,
    pub plan_id: Option<&'a str>,
}

pub struct NextPracticeSessionRunInput<'a> {
    pub command_key: &'a str,
    pub position_id: Option<&'a str>,
    pub exercise_version_id: Option<&'a str>,
    pub drill: Option<&'a str>,
    pub purpose: Option<RunPurpose>,
}

struct StoredPlanSlot {
    ordinal: i32,
    item_id: Option<String>,
    exercise_version_id: String,
    purpose: Option<String>,
}

struct AttachedSessionRun {
    ordinal: i32,
    run_id: String,
    run_state: String,
    exercise_version_id: Option<String>,
    purpose: Option<String>,
    resolved: bool,
}

fn parse_plan_slots(items: &Value) -> Result<Vec<StoredPlanSlot>, StorageError> {
    let arr = items
        .as_array()
        .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
    let mut slots = Vec::with_capacity(arr.len());
    for entry in arr {
        let ordinal = entry
            .get("ordinal")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|&n| n >= 0)
            .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
        let exercise_version_id = entry
            .get("exerciseVersionId")
            .and_then(Value::as_str)
            .filter(|id| crate::http::valid_identifier(id))
            .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?
            .to_owned();
        let item_id = entry
            .get("itemId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let purpose = entry
            .get("purpose")
            .and_then(Value::as_str)
            .map(str::to_owned);
        slots.push(StoredPlanSlot {
            ordinal,
            item_id,
            exercise_version_id,
            purpose,
        });
    }
    slots.sort_by_key(|s| s.ordinal);
    Ok(slots)
}

async fn load_attached_runs(
    conn: &mut PgConnection,
    session_id: &str,
) -> Result<Vec<AttachedSessionRun>, StorageError> {
    let rows = sqlx::query(
        "SELECT r.session_ordinal,
                r.run_id::text AS run_id,
                r.state AS run_state,
                r.exercise_version_id::text AS exercise_version_id,
                r.purpose,
                EXISTS(SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id) AS resolved
         FROM c2gm.runs r
         WHERE r.session_id = $1
         ORDER BY r.session_ordinal ASC, r.run_id ASC",
    )
    .bind(session_id)
    .fetch_all(&mut *conn)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| AttachedSessionRun {
            ordinal: row.get("session_ordinal"),
            run_id: row.get("run_id"),
            run_state: row.get("run_state"),
            exercise_version_id: row.get("exercise_version_id"),
            purpose: row.get("purpose"),
            resolved: row.get("resolved"),
        })
        .collect())
}

async fn build_session_view_in_tx(
    conn: &mut PgConnection,
    viewer_principal_id: &str,
    session_id: &str,
) -> Result<PracticeSessionView, StorageError> {
    let session_row = sqlx::query(
        "SELECT ps.session_id::text,
                ps.kind,
                ps.mode::text AS mode,
                ps.plan_id::text AS plan_id,
                to_char(ps.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS started_at,
                CASE WHEN ps.ended_at IS NULL THEN NULL
                     ELSE to_char(ps.ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
                END AS ended_at,
                sp.items AS plan_items
         FROM c2gm.practice_sessions ps
         LEFT JOIN c2gm.session_plans sp ON sp.plan_id = ps.plan_id
         WHERE ps.session_id = $1
           AND ps.principal_id IN (SELECT c2gm.principal_scope($2))",
    )
    .bind(session_id)
    .bind(viewer_principal_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageError::NotFound)?;

    let plan_id: Option<String> = session_row.get("plan_id");
    let ended_at: Option<String> = session_row.get("ended_at");
    let attached = load_attached_runs(conn, session_id).await?;

    let slots: Vec<SessionSlotView> = if plan_id.is_some() {
        let plan_items: Value = session_row
            .get::<Option<Value>, _>("plan_items")
            .ok_or(StorageError::Invalid("INVALID_PLAN_SLOTS"))?;
        let parsed = parse_plan_slots(&plan_items)?;
        let mut by_ordinal: BTreeMap<i32, AttachedSessionRun> =
            attached.into_iter().map(|run| (run.ordinal, run)).collect();
        parsed
            .into_iter()
            .map(|slot| {
                let run = by_ordinal.remove(&slot.ordinal);
                let resolved = run.as_ref().is_some_and(|r| r.resolved);
                let skipped = run.as_ref().is_some_and(|r| r.run_state == "SKIPPED");
                SessionSlotView {
                    ordinal: slot.ordinal,
                    item_id: slot.item_id,
                    exercise_version_id: Some(slot.exercise_version_id),
                    purpose: slot.purpose,
                    run_id: run.as_ref().map(|r| r.run_id.clone()),
                    run_state: run.map(|r| r.run_state),
                    resolved,
                    skipped,
                }
            })
            .collect()
    } else {
        attached
            .into_iter()
            .map(|run| {
                let skipped = run.run_state == "SKIPPED";
                SessionSlotView {
                    ordinal: run.ordinal,
                    item_id: None,
                    exercise_version_id: run.exercise_version_id,
                    purpose: run.purpose,
                    run_id: Some(run.run_id),
                    run_state: Some(run.run_state),
                    resolved: run.resolved,
                    skipped,
                }
            })
            .collect()
    };

    let next_slot_ordinal = if ended_at.is_some() {
        None
    } else {
        slots
            .iter()
            .find(|slot| !slot.resolved && !slot.skipped)
            .map(|slot| slot.ordinal)
    };

    Ok(PracticeSessionView {
        session_id: session_row.get("session_id"),
        kind: session_row.get("kind"),
        mode: session_row.get("mode"),
        plan_id,
        started_at: session_row.get("started_at"),
        ended_at,
        slots,
        next_slot_ordinal,
    })
}

pub async fn create_practice_session(
    pool: &PgPool,
    principal_id: &str,
    input: CreatePracticeSessionInput<'_>,
) -> Result<Value, StorageError> {
    if !matches!(input.kind, "DAILY" | "CALIBRATION" | "AD_HOC_GROUP") {
        return Err(StorageError::Invalid("INVALID_SESSION_KIND"));
    }
    if !matches!(input.mode, "GUIDED" | "STANDARD" | "STRICT_OTB") {
        return Err(StorageError::Invalid("INVALID_MODE"));
    }
    if input.kind == "AD_HOC_GROUP" && input.plan_id.is_some() {
        return Err(StorageError::Invalid("INVALID_SESSION_PLAN"));
    }

    let digest = command_digest(json!({
        "kind": input.kind,
        "mode": input.mode,
        "planId": input.plan_id,
    }))?;

    with_receipt(
        pool,
        principal_id,
        "CREATE_PRACTICE_SESSION",
        input.command_key,
        &digest,
        async |tx| {
            if let Some(plan_id) = input.plan_id {
                let plan_exists: Option<i32> = sqlx::query_scalar(
                    "SELECT 1 FROM c2gm.session_plans
                     WHERE plan_id = $1
                       AND principal_id IN (SELECT c2gm.principal_scope($2))",
                )
                .bind(plan_id)
                .bind(principal_id)
                .fetch_optional(&mut **tx)
                .await?;
                if plan_exists.is_none() {
                    return Err(StorageError::NotFound);
                }
            }

            let session_id = format!(
                "sess-{}",
                random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
            );
            sqlx::query(
                "INSERT INTO c2gm.practice_sessions(session_id, principal_id, plan_id, kind, mode)
                 VALUES($1, $2, $3, $4, $5::c2gm.mode)",
            )
            .bind(&session_id)
            .bind(principal_id)
            .bind(input.plan_id)
            .bind(input.kind)
            .bind(input.mode)
            .execute(&mut **tx)
            .await?;

            let view = build_session_view_in_tx(tx, principal_id, &session_id).await?;
            serde_json::to_value(view).map_err(|_| StorageError::Invalid("INVALID_SESSION_VIEW"))
        },
    )
    .await
}

pub async fn get_practice_session(
    pool: &PgPool,
    principal_id: &str,
    session_id: &str,
) -> Result<PracticeSessionView, StorageError> {
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;
    let view = build_session_view_in_tx(&mut tx, principal_id, session_id).await?;
    tx.commit().await?;
    Ok(view)
}

pub async fn next_practice_session_run(
    pool: &PgPool,
    principal_id: &str,
    session_id: &str,
    input: NextPracticeSessionRunInput<'_>,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!({
        "sessionId": session_id,
        "positionId": input.position_id,
        "exerciseVersionId": input.exercise_version_id,
        "drill": input.drill,
        "purpose": input.purpose,
    }))?;

    with_entitled_receipt(
        pool,
        principal_id,
        "NEXT_PRACTICE_SESSION_RUN",
        input.command_key,
        &digest,
        async |tx| {
            let session_row = sqlx::query(
                "SELECT ps.plan_id::text AS plan_id,
                        ps.kind,
                        ps.mode::text AS mode,
                        ps.ended_at IS NOT NULL AS ended
                 FROM c2gm.practice_sessions ps
                 WHERE ps.session_id = $1 AND ps.principal_id = $2
                 FOR UPDATE",
            )
            .bind(session_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(StorageError::NotFound)?;

            if session_row.get::<bool, _>("ended") {
                return Err(StorageError::ConflictWith("SESSION_ENDED"));
            }

            let plan_id: Option<String> = session_row.get("plan_id");
            let kind: String = session_row.get("kind");
            let mode: String = session_row.get("mode");

            if let Some(plan_id) = plan_id {
                let items: Value =
                    sqlx::query_scalar("SELECT items FROM c2gm.session_plans WHERE plan_id = $1")
                        .bind(&plan_id)
                        .fetch_one(&mut **tx)
                        .await?;
                let slots = parse_plan_slots(&items)?;
                let attached = load_attached_runs(tx, session_id).await?;
                let by_ordinal: BTreeMap<i32, AttachedSessionRun> =
                    attached.into_iter().map(|run| (run.ordinal, run)).collect();

                let Some(next_slot) = slots.iter().find(|slot| {
                    by_ordinal
                        .get(&slot.ordinal)
                        .is_none_or(|r| !r.resolved && r.run_state != "SKIPPED")
                }) else {
                    return Err(StorageError::ConflictWith("SESSION_COMPLETE"));
                };

                if let Some(existing) = by_ordinal.get(&next_slot.ordinal) {
                    let view = run_start_view(tx, &existing.run_id).await?;
                    return serde_json::to_value(view)
                        .map_err(|_| StorageError::Invalid("INVALID_RUN_VIEW"));
                }

                let ev_row = sqlx::query(
                    "SELECT ev.position_id::text AS position_id,
                            ev.drill,
                            (cv.exercise_version_id IS NOT DISTINCT FROM ev.exercise_version_id
                             AND cv.status = 'VALIDATED') AS is_current_validated
                     FROM c2gm.exercise_versions ev
                     LEFT JOIN c2gm.current_exercise_versions cv ON cv.item_id = ev.item_id
                     WHERE ev.exercise_version_id = $1",
                )
                .bind(&next_slot.exercise_version_id)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(StorageError::ItemVersionNotCurrent)?;

                if !ev_row.get::<bool, _>("is_current_validated") {
                    return Err(StorageError::ItemVersionNotCurrent);
                }

                let position_id: String = ev_row.get("position_id");
                let drill: String = ev_row.get("drill");
                let purpose = if kind == "CALIBRATION" {
                    RunPurpose::Calibration
                } else if next_slot.purpose.as_deref() == Some("REVIEW") {
                    RunPurpose::Review
                } else {
                    RunPurpose::Practice
                };

                create_run_in_session(
                    tx,
                    principal_id,
                    &StartRun {
                        command_key: input.command_key,
                        position_id: &position_id,
                        exercise_version_id: Some(&next_slot.exercise_version_id),
                        mode: &mode,
                        drill: &drill,
                        linked_run_id: None,
                        purpose,
                        force_next_move_immediate: false,
                    },
                    Some((session_id, next_slot.ordinal)),
                )
                .await
            } else {
                let position_id = input
                    .position_id
                    .ok_or(StorageError::Invalid("POSITION_AND_DRILL_REQUIRED"))?;
                let drill = input
                    .drill
                    .ok_or(StorageError::Invalid("POSITION_AND_DRILL_REQUIRED"))?;
                let next_ordinal: i32 = sqlx::query_scalar(
                    "SELECT COALESCE(MAX(session_ordinal) + 1, 0)
                     FROM c2gm.runs
                     WHERE session_id = $1",
                )
                .bind(session_id)
                .fetch_one(&mut **tx)
                .await?;
                let purpose = input.purpose.unwrap_or(if kind == "CALIBRATION" {
                    RunPurpose::Calibration
                } else {
                    RunPurpose::Practice
                });

                create_run_in_session(
                    tx,
                    principal_id,
                    &StartRun {
                        command_key: input.command_key,
                        position_id,
                        exercise_version_id: input.exercise_version_id,
                        mode: &mode,
                        drill,
                        linked_run_id: None,
                        purpose,
                        force_next_move_immediate: false,
                    },
                    Some((session_id, next_ordinal)),
                )
                .await
            }
        },
    )
    .await
}

pub async fn end_practice_session(
    pool: &PgPool,
    principal_id: &str,
    session_id: &str,
    command_key: &str,
) -> Result<Value, StorageError> {
    let digest = command_digest(json!({ "sessionId": session_id }))?;
    with_receipt(
        pool,
        principal_id,
        "END_PRACTICE_SESSION",
        command_key,
        &digest,
        async |tx| {
            let owned: Option<i32> = sqlx::query_scalar(
                "SELECT 1 FROM c2gm.practice_sessions
                 WHERE session_id = $1 AND principal_id = $2
                 FOR UPDATE",
            )
            .bind(session_id)
            .bind(principal_id)
            .fetch_optional(&mut **tx)
            .await?;
            if owned.is_none() {
                return Err(StorageError::NotFound);
            }

            sqlx::query(
                "UPDATE c2gm.practice_sessions
                 SET ended_at = COALESCE(ended_at, clock_timestamp())
                 WHERE session_id = $1",
            )
            .bind(session_id)
            .execute(&mut **tx)
            .await?;

            let view = build_session_view_in_tx(tx, principal_id, session_id).await?;
            serde_json::to_value(view).map_err(|_| StorageError::Invalid("INVALID_SESSION_VIEW"))
        },
    )
    .await
}

pub async fn get_practice_session_summary(
    pool: &PgPool,
    principal_id: &str,
    session_id: &str,
) -> Result<PracticeSessionSummaryView, StorageError> {
    let mut tx = pool.begin().await?;
    lock_active_principal(&mut tx, principal_id).await?;

    let session_row = sqlx::query(
        "SELECT ps.session_id::text,
                ps.kind,
                ps.mode::text AS mode,
                to_char(ps.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS started_at,
                CASE WHEN ps.ended_at IS NULL THEN NULL
                     ELSE to_char(ps.ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
                END AS ended_at
         FROM c2gm.practice_sessions ps
         WHERE ps.session_id = $1
           AND ps.principal_id IN (SELECT c2gm.principal_scope($2))",
    )
    .bind(session_id)
    .bind(principal_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(StorageError::NotFound)?;

    let run_rows = sqlx::query(
        "SELECT r.session_ordinal,
                r.run_id::text AS run_id,
                res.outcome AS resolution_outcome,
                (res.run_id IS NOT NULL) AS has_resolution,
                (r.block_id IS NOT NULL AND tb.closed_at IS NULL) AS block_open,
                o.decision AS decision_level,
                o.justification AS justification_level
         FROM c2gm.runs r
         LEFT JOIN c2gm.training_blocks tb ON tb.block_id = r.block_id
         LEFT JOIN c2gm.resolutions res ON res.run_id = r.run_id
         LEFT JOIN c2gm.outcome_records o ON o.submission_id = res.final_submission_id
         WHERE r.session_id = $1
         ORDER BY r.session_ordinal ASC, r.run_id ASC",
    )
    .bind(session_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;

    let runs = run_rows
        .into_iter()
        .map(|row| {
            let ordinal: i32 = row.get("session_ordinal");
            let run_id: String = row.get("run_id");
            let has_resolution: bool = row.get("has_resolution");
            let block_open: bool = row.get("block_open");
            if has_resolution && !block_open {
                let receipt_path = format!("/api/runs/{run_id}/receipt");
                SessionSummaryRunView {
                    ordinal,
                    run_id,
                    state: "RESOLVED",
                    resolution_outcome: row.get("resolution_outcome"),
                    decision_level: row.get("decision_level"),
                    justification_level: row.get("justification_level"),
                    receipt_path: Some(receipt_path),
                }
            } else {
                SessionSummaryRunView {
                    ordinal,
                    run_id,
                    state: "UNFINISHED",
                    resolution_outcome: None,
                    decision_level: None,
                    justification_level: None,
                    receipt_path: None,
                }
            }
        })
        .collect();

    Ok(PracticeSessionSummaryView {
        session_id: session_row.get("session_id"),
        kind: session_row.get("kind"),
        mode: session_row.get("mode"),
        started_at: session_row.get("started_at"),
        ended_at: session_row.get("ended_at"),
        runs,
    })
}
