use sqlx::{PgConnection, PgPool};

use crate::{
    settings::{self, SettingsError},
    storage::StorageError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetFeature {
    AuditObjective,
    GameAnalysis,
    PlayOut,
    ItemVerify,
}

fn map_settings_error(error: SettingsError) -> StorageError {
    match error {
        SettingsError::Database(err) => StorageError::Database(err),
        SettingsError::Invalid(_) => StorageError::Invalid("INVALID_SETTINGS"),
    }
}

async fn try_spend_inner(
    conn: &mut PgConnection,
    feature: BudgetFeature,
    units: u64,
    utc_day_override: Option<&str>,
) -> Result<bool, StorageError> {
    let _ = feature;
    let spec = settings::current_spec_conn(conn)
        .await
        .map_err(map_settings_error)?;
    let ceiling = i64::try_from(spec.limits.engine_units_per_day)
        .map_err(|_| StorageError::Invalid("INVALID_ENGINE_BUDGET_CEILING"))?;
    let Ok(units_i64) = i64::try_from(units) else {
        return Ok(false);
    };

    let updated: Option<i64> = sqlx::query_scalar(
        "INSERT INTO c2gm.engine_budget (day, units_used)
         SELECT COALESCE($1::text::date, (clock_timestamp() AT TIME ZONE 'UTC')::date), $2
         WHERE $2 <= $3
         ON CONFLICT (day) DO UPDATE
         SET units_used = c2gm.engine_budget.units_used + EXCLUDED.units_used
         WHERE c2gm.engine_budget.units_used + EXCLUDED.units_used <= $3
         RETURNING units_used",
    )
    .bind(utc_day_override)
    .bind(units_i64)
    .bind(ceiling)
    .fetch_optional(&mut *conn)
    .await?;

    if updated.is_some() {
        crate::observe::metrics::record_process_budget_spent(units);
        Ok(true)
    } else {
        crate::observe::metrics::record_process_budget_exhausted();
        Ok(false)
    }
}

pub async fn try_spend(
    tx: &mut PgConnection,
    feature: BudgetFeature,
    units: u64,
) -> Result<bool, StorageError> {
    try_spend_inner(tx, feature, units, None).await
}

pub async fn try_spend_pool(
    pool: &PgPool,
    feature: BudgetFeature,
    units: u64,
) -> Result<bool, StorageError> {
    let mut conn = pool.acquire().await?;
    try_spend(&mut conn, feature, units).await
}

pub async fn try_spend_on_day(
    tx: &mut PgConnection,
    feature: BudgetFeature,
    units: u64,
    utc_day_ymd: &str,
) -> Result<bool, StorageError> {
    try_spend_inner(tx, feature, units, Some(utc_day_ymd)).await
}

pub async fn try_spend_pool_on_day(
    pool: &PgPool,
    feature: BudgetFeature,
    units: u64,
    utc_day_ymd: &str,
) -> Result<bool, StorageError> {
    let mut conn = pool.acquire().await?;
    try_spend_on_day(&mut conn, feature, units, utc_day_ymd).await
}

pub async fn seconds_until_next_utc_day(conn: &mut PgConnection) -> Result<u64, StorageError> {
    let secs: i64 = sqlx::query_scalar(
        "SELECT GREATEST(
           1::bigint,
           CEIL(
             EXTRACT(
               EPOCH FROM (
                 (((clock_timestamp() AT TIME ZONE 'UTC')::date + 1)::timestamp AT TIME ZONE 'UTC')
                 - clock_timestamp()
               )
             )
           )::bigint
         )",
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(u64::try_from(secs).unwrap_or(1).max(1))
}

pub async fn seconds_until_next_utc_day_pool(pool: &PgPool) -> Result<u64, StorageError> {
    let mut conn = pool.acquire().await?;
    seconds_until_next_utc_day(&mut conn).await
}
