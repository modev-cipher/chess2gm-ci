use std::collections::BTreeMap;

use chess2gm_contracts::progression::{
    ConsistencySummaryView, ConsistencyWeekView, GoalView, OnlineRatingSnapshot,
};
use serde_json::Value;
use sqlx::{PgPool, Row};

use crate::{games::TimeControlClass, identity::random_hex, storage::StorageError};

const MAX_GOAL_DETAIL_BYTES: usize = 16_384;
const MAX_GOAL_DETAIL_DEPTH: usize = 16;

fn valid_json_for_pg(value: &Value, depth: usize) -> bool {
    if depth > MAX_GOAL_DETAIL_DEPTH {
        return false;
    }
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => true,
        Value::String(s) => !s.contains('\0'),
        Value::Array(items) => items.iter().all(|item| valid_json_for_pg(item, depth + 1)),
        Value::Object(map) => map
            .iter()
            .all(|(k, v)| !k.contains('\0') && valid_json_for_pg(v, depth + 1)),
    }
}

pub async fn upsert_goal(
    pool: &PgPool,
    principal_id: &str,
    kind: &str,
    detail: &Value,
    weighting_enabled: bool,
) -> Result<String, StorageError> {
    if !matches!(
        kind,
        "ONLINE_RATING" | "FIDE_SELF_REPORTED" | "TRAINING_DAYS"
    ) {
        return Err(StorageError::Invalid("INVALID_GOAL_KIND"));
    }
    if !detail.is_object()
        || !valid_json_for_pg(detail, 0)
        || serde_json::to_vec(detail).is_ok_and(|b| b.len() > MAX_GOAL_DETAIL_BYTES)
    {
        return Err(StorageError::Invalid("INVALID_GOAL_DETAIL"));
    }
    let goal_id = format!(
        "goal-{}",
        random_hex(12).map_err(|_| StorageError::Invalid("ENTROPY_UNAVAILABLE"))?
    );
    let mut tx = pool.begin().await?;
    crate::storage::lock_active_principal(&mut tx, principal_id).await?;
    sqlx::query(
        "INSERT INTO c2gm.goals(goal_id, principal_id, kind, detail, weighting_enabled)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&goal_id)
    .bind(principal_id)
    .bind(kind)
    .bind(detail)
    .bind(weighting_enabled)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(goal_id)
}

pub async fn end_goal(
    pool: &PgPool,
    principal_id: &str,
    goal_id: &str,
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    crate::storage::lock_active_principal(&mut tx, principal_id).await?;
    let updated = sqlx::query(
        "UPDATE c2gm.goals
         SET ended_at = clock_timestamp()
         WHERE goal_id = $2
           AND principal_id IN (SELECT c2gm.principal_scope($1))
           AND ended_at IS NULL",
    )
    .bind(principal_id)
    .bind(goal_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(StorageError::NotFound);
    }
    tx.commit().await?;
    Ok(())
}

pub async fn set_weekly_target(
    pool: &PgPool,
    principal_id: &str,
    target_days: i32,
    timezone: &str,
    enabled: bool,
) -> Result<(), StorageError> {
    if !(1..=7).contains(&target_days) {
        return Err(StorageError::Invalid("INVALID_WEEKLY_TARGET"));
    }
    if timezone.trim().is_empty() || timezone.len() > 64 || timezone.chars().any(char::is_control) {
        return Err(StorageError::Invalid("INVALID_TIMEZONE"));
    }
    let mut tx = pool.begin().await?;
    crate::storage::lock_active_principal(&mut tx, principal_id).await?;
    // Validate timezone against PostgreSQL timezone catalog safely.
    let tz_ok: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM pg_timezone_names WHERE name = $1)")
            .bind(timezone)
            .fetch_one(&mut *tx)
            .await?;
    if !tz_ok {
        return Err(StorageError::Invalid("INVALID_TIMEZONE"));
    }

    sqlx::query(
        "INSERT INTO c2gm.weekly_targets(principal_id, week_start, target_days, timezone, enabled)
         VALUES (
           $1,
           date_trunc('week', clock_timestamp() AT TIME ZONE $3)::date,
           $2, $3, $4
         )
         ON CONFLICT (principal_id, week_start) DO UPDATE SET
           target_days = EXCLUDED.target_days,
           timezone = EXCLUDED.timezone,
           enabled = EXCLUDED.enabled",
    )
    .bind(principal_id)
    .bind(target_days)
    .bind(timezone)
    .bind(enabled)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_goals(pool: &PgPool, principal_id: &str) -> Result<Vec<GoalView>, StorageError> {
    let rows = sqlx::query(
        "SELECT goal_id::text, kind, detail, weighting_enabled,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                to_char(ended_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS ended_at
         FROM c2gm.goals
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY created_at DESC, goal_id DESC",
    )
    .bind(principal_id)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let kind: String = r.get("kind");
        let detail: Value = r.get("detail");
        let label = if kind == "FIDE_SELF_REPORTED" {
            Some("SELF_REPORTED".to_owned())
        } else {
            None
        };
        let latest_online_rating = if kind == "ONLINE_RATING" {
            let platform = detail.get("platform").and_then(Value::as_str);
            let tc = detail.get("timeControl").and_then(Value::as_str);
            match (platform, tc) {
                (Some(plat), Some(tc_str)) => {
                    latest_rating_from_source_games(pool, principal_id, plat, tc_str).await?
                }
                _ => None,
            }
        } else {
            None
        };
        out.push(GoalView {
            goal_id: r.get("goal_id"),
            kind,
            detail,
            weighting_enabled: r.get("weighting_enabled"),
            label,
            latest_online_rating,
            created_at: r.get("created_at"),
            ended_at: r.get("ended_at"),
        });
    }
    Ok(out)
}

async fn latest_rating_from_source_games(
    pool: &PgPool,
    principal_id: &str,
    platform: &str,
    time_control_class_or_exact: &str,
) -> Result<Option<OnlineRatingSnapshot>, StorageError> {
    let rows = sqlx::query(
        "SELECT sg.platform, sg.time_control, sg.player_rating,
                to_char(sg.played_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS played_at
         FROM c2gm.source_games sg
         WHERE sg.principal_id IN (SELECT c2gm.principal_scope($1))
           AND sg.platform = $2
           AND sg.player_rating IS NOT NULL
         ORDER BY sg.played_at DESC NULLS LAST, sg.source_game_id DESC
         LIMIT 50",
    )
    .bind(principal_id)
    .bind(platform)
    .fetch_all(pool)
    .await?;

    let wanted_upper = time_control_class_or_exact.to_ascii_uppercase();
    for r in rows {
        let raw_tc: String = r
            .get::<Option<String>, _>("time_control")
            .unwrap_or_default();
        let class_str = crate::games::classify_time_control(Some(&raw_tc)).as_str();
        if raw_tc == time_control_class_or_exact
            || TimeControlClass::from_db(&wanted_upper).as_str() == class_str
                && !raw_tc.is_empty()
                && wanted_upper == class_str
        {
            return Ok(Some(OnlineRatingSnapshot {
                platform: r.get("platform"),
                time_control: raw_tc,
                rating: r.get("player_rating"),
                played_at: r.get::<Option<String>, _>("played_at").unwrap_or_default(),
            }));
        }
    }
    Ok(None)
}

/// Computes weekly training-day streak where any day with a resolved run counts, target changes apply
/// from the week they start, and the week in progress never breaks a streak (`T-016-05`).
pub async fn consistency_summary(
    pool: &PgPool,
    principal_id: &str,
) -> Result<ConsistencySummaryView, StorageError> {
    let target_rows = sqlx::query(
        "SELECT to_char(week_start, 'YYYY-MM-DD') AS week_start,
                target_days, timezone, enabled
         FROM c2gm.weekly_targets
         WHERE principal_id IN (SELECT c2gm.principal_scope($1))
         ORDER BY week_start ASC, (principal_id = ANY(ARRAY[$1])) ASC, created_at ASC",
    )
    .bind(principal_id)
    .fetch_all(pool)
    .await?;

    let (enabled, timezone, latest_target) = match target_rows.last() {
        Some(r) => (
            r.get::<bool, _>("enabled"),
            r.get::<String, _>("timezone"),
            Some(r.get::<i32, _>("target_days")),
        ),
        None => (true, "UTC".to_owned(), None),
    };

    if !enabled {
        return Ok(ConsistencySummaryView {
            enabled: false,
            timezone,
            current_streak_weeks: 0,
            current_week_active_days: 0,
            current_target_days: None,
            recent_weeks: Vec::new(),
        });
    }

    let current_week_iso: String = sqlx::query_scalar(
        "SELECT to_char(date_trunc('week', clock_timestamp() AT TIME ZONE $1)::date, 'YYYY-MM-DD')",
    )
    .bind(&timezone)
    .fetch_one(pool)
    .await?;

    let day_rows = sqlx::query(
        "SELECT DISTINCT
                to_char(date_trunc('week', COALESCE(b.closed_at, res.resolved_at) AT TIME ZONE $2)::date, 'YYYY-MM-DD') AS week_start,
                to_char((COALESCE(b.closed_at, res.resolved_at) AT TIME ZONE $2)::date, 'YYYY-MM-DD') AS training_day
         FROM c2gm.resolutions res
         JOIN c2gm.runs r USING(run_id)
         LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
         WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
           AND (r.block_id IS NULL OR b.closed_at IS NOT NULL)
         ORDER BY week_start DESC, training_day DESC",
    )
    .bind(principal_id)
    .bind(&timezone)
    .fetch_all(pool)
    .await?;

    let mut days_by_week: BTreeMap<String, u32> = BTreeMap::new();
    for r in day_rows {
        let wk: String = r.get("week_start");
        *days_by_week.entry(wk).or_default() += 1;
    }

    let target_history: Vec<(String, i32)> = target_rows
        .iter()
        .map(|r| (r.get("week_start"), r.get("target_days")))
        .collect();

    let target_for_week = |wk: &str| -> i32 {
        let _ = &latest_target;
        let mut active = 3;
        for (start, td) in &target_history {
            if start.as_str() <= wk {
                active = *td;
            }
        }
        active
    };

    let current_week_active_days = days_by_week.get(&current_week_iso).copied().unwrap_or(0);
    let mut recent_weeks = Vec::new();
    let calendar_weeks: Vec<String> = sqlx::query_scalar(
        "SELECT to_char(
                  (date_trunc('week', clock_timestamp() AT TIME ZONE $1)::date - (g.n * 7)),
                  'YYYY-MM-DD'
                )
         FROM generate_series(0, 25) AS g(n)
         ORDER BY g.n ASC",
    )
    .bind(&timezone)
    .fetch_all(pool)
    .await?;

    for wk in calendar_weeks {
        let active_days = days_by_week.get(&wk).copied().unwrap_or(0);
        let td = target_for_week(&wk);
        let in_progress = wk == current_week_iso;
        recent_weeks.push(ConsistencyWeekView {
            week_start: wk,
            target_days: td,
            active_days,
            met: active_days >= td as u32,
            in_progress,
        });
    }

    // Completed weeks break streak if target missed; week in progress counts only if met and never breaks streak!
    let mut streak = 0u32;
    for w in &recent_weeks {
        if w.in_progress {
            if w.met {
                streak += 1;
            }
            continue;
        }
        if w.met {
            streak += 1;
        } else {
            break;
        }
    }

    Ok(ConsistencySummaryView {
        enabled: true,
        timezone,
        current_streak_weeks: streak,
        current_week_active_days,
        current_target_days: latest_target.or(Some(3)),
        recent_weeks,
    })
}
