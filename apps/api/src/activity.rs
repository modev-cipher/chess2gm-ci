use serde_json::Value;
use sqlx::{Postgres, Transaction};

use crate::{settings, storage::StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    ItemAttempt,
    LessonView,
}

impl ActivityKind {
    fn code(self) -> &'static str {
        match self {
            Self::ItemAttempt => "ITEM_ATTEMPT",
            Self::LessonView => "LESSON_VIEW",
        }
    }
}

#[derive(Debug)]
pub struct ActivityEventInput<'a> {
    pub principal_id: &'a str,
    pub kind: ActivityKind,
    pub purpose: Option<&'a str>,
    pub skill: Option<&'a str>,
    pub theme: Option<&'a str>,
    pub depth: Option<&'a str>,
    pub run_id: Option<&'a str>,
    pub exercise_version_id: Option<&'a str>,
    pub settings_version_id: &'a str,
    pub started_at: &'a str,
    pub duration_ms: i32,
    pub capped: bool,
}

/// Only application writer to `c2gm.activity_events`.
pub async fn record(
    tx: &mut Transaction<'_, Postgres>,
    event: &ActivityEventInput<'_>,
) -> Result<String, StorageError> {
    if event.duration_ms < 0 {
        return Err(StorageError::Invalid("NEGATIVE_ACTIVITY_DURATION"));
    }
    if event.kind == ActivityKind::ItemAttempt && event.run_id.is_none() {
        return Err(StorageError::Invalid("ACTIVITY_RUN_REQUIRED"));
    }
    sqlx::query_scalar(
        "INSERT INTO c2gm.activity_events(
             event_id, principal_id, kind, purpose, skill, theme, depth,
             run_id, exercise_version_id, settings_version_id,
             started_at, duration_ms, capped
         ) VALUES(
             gen_random_uuid()::text, $1, $2, $3, $4, $5, $6,
             $7, $8, $9, $10::timestamptz, $11, $12
         )
         RETURNING event_id::text",
    )
    .bind(event.principal_id)
    .bind(event.kind.code())
    .bind(event.purpose)
    .bind(event.skill)
    .bind(event.theme)
    .bind(event.depth)
    .bind(event.run_id)
    .bind(event.exercise_version_id)
    .bind(event.settings_version_id)
    .bind(event.started_at)
    .bind(event.duration_ms)
    .bind(event.capped)
    .fetch_one(&mut **tx)
    .await
    .map_err(classify_activity_error)
}

#[derive(sqlx::FromRow)]
struct RunActivitySource {
    principal_id: String,
    purpose: Option<String>,
    exercise_version_id: Option<String>,
    skill: Option<String>,
    theme: Option<String>,
    depth: Option<String>,
    started_at: String,
    raw_duration_ms: i64,
}

pub(crate) async fn record_run_resolution(
    tx: &mut Transaction<'_, Postgres>,
    run_id: &str,
) -> Result<String, StorageError> {
    let source: RunActivitySource = sqlx::query_as(
        "SELECT r.principal_id::text AS principal_id,
                r.purpose,
                r.exercise_version_id::text AS exercise_version_id,
                ev.skill,
                ev.theme::text AS theme,
                ev.depth,
                to_char(
                  COALESCE(ex.shown_at, r.created_at) AT TIME ZONE 'UTC',
                  'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'
                ) AS started_at,
                floor(EXTRACT(EPOCH FROM (res.resolved_at - COALESCE(ex.shown_at, r.created_at))) * 1000.0)::bigint AS raw_duration_ms
         FROM c2gm.resolutions res
         JOIN c2gm.runs r USING(run_id)
         LEFT JOIN c2gm.exercise_versions ev USING(exercise_version_id)
         LEFT JOIN c2gm.exposures ex ON ex.run_id = r.run_id AND ex.source = 'RUN'
         WHERE res.run_id = $1",
    )
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StorageError::Invalid("INVALID_RESOLUTION"))?;

    let current_settings = settings::current(&mut *tx).await?;
    let activity_max_ms: i32 = current_settings
        .settings
        .get("activityMaxMs")
        .and_then(Value::as_i64)
        .filter(|&ms| ms > 0)
        .and_then(|ms| i32::try_from(ms).ok())
        .ok_or(StorageError::Invalid("MISSING_ACTIVITY_SETTING"))?;

    let (duration_ms, capped) = bound_duration(source.raw_duration_ms, activity_max_ms);
    let event = ActivityEventInput {
        principal_id: &source.principal_id,
        kind: ActivityKind::ItemAttempt,
        purpose: source.purpose.as_deref(),
        skill: source.skill.as_deref(),
        theme: source.theme.as_deref(),
        depth: source.depth.as_deref(),
        run_id: Some(run_id),
        exercise_version_id: source.exercise_version_id.as_deref(),
        settings_version_id: &current_settings.settings_version_id,
        started_at: &source.started_at,
        duration_ms,
        capped,
    };
    record(tx, &event).await
}

fn bound_duration(raw_duration_ms: i64, activity_max_ms: i32) -> (i32, bool) {
    let clamped = raw_duration_ms.max(0);
    let max_ms = i64::from(activity_max_ms);
    if clamped > max_ms {
        (activity_max_ms, true)
    } else {
        (clamped as i32, false)
    }
}

fn classify_activity_error(error: sqlx::Error) -> StorageError {
    match error
        .as_database_error()
        .and_then(|error| error.code())
        .as_deref()
    {
        Some("23505") => StorageError::Conflict,
        Some("23503" | "23514") => StorageError::Invalid("INVALID_ACTIVITY_EVENT"),
        _ => StorageError::Database(error),
    }
}

#[cfg(test)]
mod tests {
    use super::bound_duration;

    #[test]
    fn duration_bounds_and_flags_caps_cleanly() {
        assert_eq!(bound_duration(-500, 3_600_000), (0, false));
        assert_eq!(bound_duration(0, 3_600_000), (0, false));
        assert_eq!(bound_duration(3_600_000, 3_600_000), (3_600_000, false));
        assert_eq!(bound_duration(3_600_001, 3_600_000), (3_600_000, true));
        assert_eq!(
            bound_duration(86_400_000 * 14, 3_600_000),
            (3_600_000, true)
        );
    }
}
