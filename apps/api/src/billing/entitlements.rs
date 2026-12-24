use crate::{
    settings::{self, SettingsSpec},
    storage::StorageError,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool, Row};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanTier {
    Free,
    Pro,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementFeatures {
    pub daily_audit_limit: u32,
    pub daily_audits_used: i64,
    pub daily_immediate_limit: u32,
    pub daily_imports_limit: u32,
    pub daily_imports_used: i64,
    pub max_import_games: u32,
    pub game_analysis_monthly_limit: u32,
    pub benchmarks: bool,
    pub adaptive_queues: bool,
    pub play_out: bool,
    pub recall: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementView {
    pub tier: PlanTier,
    pub source: String,
    pub valid_until: Option<String>,
    pub subscription_status: Option<String>,
    pub cancel_at_period_end: bool,
    pub current_period_end: Option<String>,
    pub grace_until: Option<String>,
    pub features: EntitlementFeatures,
}

async fn evaluate_account_entitlement_readonly(
    conn: &mut PgConnection,
    account_id: &str,
) -> Result<(PlanTier, &'static str, Option<String>), StorageError> {
    let grant_until: Option<String> = sqlx::query_scalar(
        "SELECT to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM c2gm.access_grants
         WHERE account_id = $1
           AND revoked_at IS NULL
           AND starts_at <= clock_timestamp()
           AND expires_at > clock_timestamp()
         ORDER BY expires_at DESC
         LIMIT 1",
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;

    if grant_until.is_some() {
        return Ok((PlanTier::Pro, "ACCESS_GRANT", grant_until));
    }

    let active_sub: Option<Option<String>> = sqlx::query_scalar(
        "SELECT to_char(current_period_end AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM c2gm.polar_subscriptions
         WHERE account_id = $1
           AND (
             status IN ('TRIALING', 'ACTIVE')
             OR (status = 'CANCELED' AND cancel_at_period_end AND current_period_end > clock_timestamp())
           )
           AND (ended_at IS NULL OR ended_at > clock_timestamp())
           AND (current_period_end IS NULL OR current_period_end > clock_timestamp())
         ORDER BY current_period_end DESC NULLS LAST, updated_at DESC
         LIMIT 1",
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;

    if let Some(period_end) = active_sub {
        return Ok((PlanTier::Pro, "SUBSCRIPTION", period_end));
    }

    let grace_sub: Option<String> = sqlx::query_scalar(
        "SELECT to_char(grace_until AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM c2gm.polar_subscriptions
         WHERE account_id = $1
           AND status = 'PAST_DUE'
           AND grace_until IS NOT NULL
           AND grace_until > clock_timestamp()
         ORDER BY grace_until DESC
         LIMIT 1",
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(g_until) = grace_sub {
        Ok((PlanTier::Pro, "GRACE_PERIOD", Some(g_until)))
    } else {
        Ok((PlanTier::Free, "FREE_DEFAULT", None))
    }
}

/// Recomputes materialized entitlement for an account in exact precedence:
/// 1) Active unexpired access_grants -> PRO (ACCESS_GRANT)
/// 2) Active / trialing / cancel-at-period-end (unexpired) subscription -> PRO (SUBSCRIPTION)
/// 3) Past-due subscription within grace window -> PRO (GRACE_PERIOD)
/// 4) Fallback -> FREE (FREE_DEFAULT)
pub async fn recompute_account_entitlement(
    tx: &mut PgConnection,
    account_id: &str,
) -> Result<(PlanTier, &'static str, Option<String>), StorageError> {
    // Lock account before reading/updating entitlements so concurrent webhooks or erasure stay ordered.
    let active: Option<bool> = sqlx::query_scalar(
        "SELECT erased_at IS NULL FROM c2gm.accounts WHERE account_id = $1 FOR UPDATE",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    if !matches!(active, Some(true)) {
        return Ok((PlanTier::Free, "FREE_DEFAULT", None));
    }

    let (tier, source, valid_until) = evaluate_account_entitlement_readonly(tx, account_id).await?;

    let tier_str = match tier {
        PlanTier::Free => "FREE",
        PlanTier::Pro => "PRO",
    };

    sqlx::query(
        "INSERT INTO c2gm.account_entitlements(account_id, tier, source, valid_until, updated_at)
         VALUES ($1, $2, $3, $4::timestamptz, clock_timestamp())
         ON CONFLICT (account_id) DO UPDATE SET
           tier = EXCLUDED.tier,
           source = EXCLUDED.source,
           valid_until = EXCLUDED.valid_until,
           updated_at = EXCLUDED.updated_at",
    )
    .bind(account_id)
    .bind(tier_str)
    .bind(source)
    .bind(valid_until.as_deref())
    .execute(&mut *tx)
    .await?;

    Ok((tier, source, valid_until))
}

async fn resolve_principal_account(
    connection: &mut PgConnection,
    principal_id: &str,
) -> Result<Option<String>, StorageError> {
    let has_billing: bool = sqlx::query_scalar(
        "SELECT pg_catalog.to_regclass('c2gm.account_entitlements') IS NOT NULL",
    )
    .fetch_one(&mut *connection)
    .await?;
    if !has_billing {
        return Ok(None);
    }

    sqlx::query_scalar(
        "SELECT ap.account_id::text
         FROM c2gm.account_principals ap
         JOIN c2gm.accounts a USING(account_id)
         WHERE ap.principal_id = $1 AND a.erased_at IS NULL
         LIMIT 1",
    )
    .bind(principal_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(Into::into)
}

pub async fn read_effective_tier_for_principal(
    connection: &mut PgConnection,
    principal_id: &str,
) -> Result<(PlanTier, String, Option<String>, Option<String>), StorageError> {
    let Some(acct_id) = resolve_principal_account(connection, principal_id).await? else {
        return Ok((PlanTier::Free, "FREE_DEFAULT".to_owned(), None, None));
    };
    let (tier, source, valid_until) =
        evaluate_account_entitlement_readonly(connection, &acct_id).await?;
    Ok((tier, source.to_owned(), valid_until, Some(acct_id)))
}

pub async fn resolve_effective_tier_for_principal(
    connection: &mut PgConnection,
    principal_id: &str,
) -> Result<(PlanTier, String, Option<String>, Option<String>), StorageError> {
    let Some(acct_id) = resolve_principal_account(connection, principal_id).await? else {
        return Ok((PlanTier::Free, "FREE_DEFAULT".to_owned(), None, None));
    };

    // Re-evaluate and materialize under account lock so write paths/materialization stay ordered.
    let (tier, source, valid_until) =
        recompute_account_entitlement(&mut *connection, &acct_id).await?;
    Ok((tier, source.to_owned(), valid_until, Some(acct_id)))
}

pub async fn entitlement_view_for_principal(
    pool: &PgPool,
    principal_id: &str,
) -> Result<EntitlementView, StorageError> {
    let spec = settings::current_spec(pool).await.unwrap_or_default();
    let mut conn = pool.acquire().await?;
    let (tier, source, valid_until, account_id) =
        read_effective_tier_for_principal(&mut conn, principal_id).await?;

    let (audits_used, imports_used) = daily_usage(&mut conn, principal_id).await?;

    let sub_row = if let Some(ref acct) = account_id {
        sqlx::query(
            "SELECT status, cancel_at_period_end,
                    to_char(current_period_end AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS current_period_end,
                    to_char(grace_until AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS grace_until
             FROM c2gm.polar_subscriptions
             WHERE account_id = $1
             ORDER BY updated_at DESC
             LIMIT 1",
        )
        .bind(acct)
        .fetch_optional(&mut *conn)
        .await?
    } else {
        None
    };

    Ok(build_entitlement_view(
        tier,
        source,
        valid_until,
        audits_used,
        imports_used,
        sub_row,
        &spec,
    ))
}

fn build_entitlement_view(
    tier: PlanTier,
    source: String,
    valid_until: Option<String>,
    daily_audits_used: i64,
    daily_imports_used: i64,
    sub_row: Option<sqlx::postgres::PgRow>,
    spec: &SettingsSpec,
) -> EntitlementView {
    let is_pro = tier == PlanTier::Pro;
    let features = EntitlementFeatures {
        daily_audit_limit: if is_pro {
            spec.entitlements.pro_daily_audits
        } else {
            spec.entitlements.free_daily_audits
        },
        daily_audits_used,
        daily_immediate_limit: if is_pro {
            spec.entitlements.pro_daily_immediate
        } else {
            spec.entitlements.free_daily_immediate
        },
        daily_imports_limit: if is_pro {
            spec.entitlements.pro_daily_imports
        } else {
            spec.entitlements.free_daily_imports
        },
        daily_imports_used,
        max_import_games: if is_pro {
            spec.import_max_games
        } else {
            spec.entitlements
                .free_import_max_games
                .min(spec.import_max_games)
        },
        game_analysis_monthly_limit: if is_pro {
            u32::MAX
        } else {
            spec.entitlements.free_game_analysis_per_month
        },
        benchmarks: is_pro,
        adaptive_queues: is_pro,
        play_out: is_pro,
        recall: is_pro,
    };
    EntitlementView {
        tier,
        source,
        valid_until,
        subscription_status: sub_row.as_ref().map(|r| r.get("status")),
        cancel_at_period_end: sub_row
            .as_ref()
            .is_some_and(|r| r.get::<bool, _>("cancel_at_period_end")),
        current_period_end: sub_row.as_ref().and_then(|r| r.get("current_period_end")),
        grace_until: sub_row.as_ref().and_then(|r| r.get("grace_until")),
        features,
    }
}

pub async fn lock_principal_quota_scope(
    connection: &mut PgConnection,
    principal_id: &str,
) -> Result<(), StorageError> {
    let has_accounts: bool =
        sqlx::query_scalar("SELECT pg_catalog.to_regclass('c2gm.account_principals') IS NOT NULL")
            .fetch_one(&mut *connection)
            .await?;
    if !has_accounts {
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 1398034509))")
            .bind(principal_id)
            .execute(&mut *connection)
            .await?;
        return Ok(());
    }
    sqlx::query(
        "SELECT pg_advisory_xact_lock(
           hashtextextended(
             COALESCE(
               (SELECT ap.account_id::text
                FROM c2gm.account_principals ap
                WHERE ap.principal_id = $1
                LIMIT 1),
               $1
             ),
             1398034509
           )
         )",
    )
    .bind(principal_id)
    .execute(&mut *connection)
    .await?;
    Ok(())
}

pub async fn daily_usage(
    connection: &mut PgConnection,
    principal_id: &str,
) -> Result<(i64, i64), StorageError> {
    let has_line_moves: bool =
        sqlx::query_scalar("SELECT pg_catalog.to_regclass('c2gm.line_moves') IS NOT NULL")
            .fetch_one(&mut *connection)
            .await?;
    let audits_used: i64 = if has_line_moves {
        sqlx::query_scalar(
            "SELECT
               (SELECT count(*)
                FROM c2gm.submissions s
                WHERE s.principal_id IN (SELECT c2gm.principal_scope($1))
                  AND s.created_at > clock_timestamp() - interval '24 hours'
                  AND NOT EXISTS (
                    SELECT FROM c2gm.line_moves lm WHERE lm.run_id = s.run_id
                  ))
               + (SELECT count(*)
                  FROM c2gm.line_moves lm
                  JOIN c2gm.runs r ON r.run_id = lm.run_id
                  WHERE r.principal_id IN (SELECT c2gm.principal_scope($1))
                    AND lm.sequence = 1
                    AND lm.recorded_at > clock_timestamp() - interval '24 hours')",
        )
        .bind(principal_id)
        .fetch_one(&mut *connection)
        .await?
    } else {
        sqlx::query_scalar(
            "SELECT count(*)
             FROM c2gm.submissions s
             WHERE s.principal_id IN (SELECT c2gm.principal_scope($1))
               AND s.created_at > clock_timestamp() - interval '24 hours'",
        )
        .bind(principal_id)
        .fetch_one(&mut *connection)
        .await?
    };

    let has_import_created: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM pg_catalog.pg_attribute a
           JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
           JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
           WHERE n.nspname = 'c2gm' AND c.relname = 'import_jobs' AND a.attname = 'created_at'
         )",
    )
    .fetch_one(&mut *connection)
    .await?;
    let imports_used: i64 = if has_import_created {
        sqlx::query_scalar(
            "SELECT count(*)
             FROM c2gm.import_jobs ij
             WHERE ij.principal_id IN (SELECT c2gm.principal_scope($1))
               AND ij.created_at > clock_timestamp() - interval '24 hours'",
        )
        .bind(principal_id)
        .fetch_one(&mut *connection)
        .await?
    } else {
        0
    };

    Ok((audits_used, imports_used))
}

pub async fn enforce_submission_quota_in_tx(
    tx: &mut PgConnection,
    principal_id: &str,
    run_id: &str,
    idempotency_key: &str,
) -> Result<(), StorageError> {
    let replay_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.submissions
           WHERE principal_id = $1 AND idempotency_key = $2
         )",
    )
    .bind(principal_id)
    .bind(idempotency_key)
    .fetch_one(&mut *tx)
    .await?;
    if replay_exists {
        return Ok(());
    }
    enforce_daily_quota_in_tx(tx, principal_id, run_id).await
}

pub(crate) async fn enforce_daily_quota_in_tx(
    tx: &mut PgConnection,
    principal_id: &str,
    run_id: &str,
) -> Result<(), StorageError> {
    let has_billing: bool = sqlx::query_scalar(
        "SELECT pg_catalog.to_regclass('c2gm.account_entitlements') IS NOT NULL",
    )
    .fetch_one(&mut *tx)
    .await?;
    if !has_billing {
        return Ok(());
    }

    let is_immediate: bool = sqlx::query_scalar(
        "SELECT COALESCE(pg_catalog.to_jsonb(r)->>'review_policy', 'STAGED') = 'IMMEDIATE'
         FROM c2gm.runs r
         WHERE r.run_id = $1 AND r.principal_id = $2",
    )
    .bind(run_id)
    .bind(principal_id)
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or(false);

    let spec = settings::current_spec_conn(&mut *tx)
        .await
        .unwrap_or_default();
    let (tier, _, _, _) = resolve_effective_tier_for_principal(&mut *tx, principal_id).await?;
    let (audits_used, _) = daily_usage(&mut *tx, principal_id).await?;

    let limit = match (tier, is_immediate) {
        (PlanTier::Pro, true) => spec.entitlements.pro_daily_immediate,
        (PlanTier::Pro, false) => spec.entitlements.pro_daily_audits,
        (PlanTier::Free, true) => spec.entitlements.free_daily_immediate,
        (PlanTier::Free, false) => spec.entitlements.free_daily_audits,
    };

    if audits_used >= i64::from(limit) {
        return Err(StorageError::PaymentRequired);
    }
    Ok(())
}

pub async fn enforce_submission_quota(
    pool: &PgPool,
    principal_id: &str,
    run_id: &str,
    idempotency_key: &str,
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    enforce_submission_quota_in_tx(&mut tx, principal_id, run_id, idempotency_key).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn require_pro_in_tx(
    conn: &mut PgConnection,
    principal_id: &str,
) -> Result<(), StorageError> {
    let has_billing: bool = sqlx::query_scalar(
        "SELECT pg_catalog.to_regclass('c2gm.account_entitlements') IS NOT NULL",
    )
    .fetch_one(&mut *conn)
    .await?;
    if !has_billing {
        return Ok(());
    }
    let (tier, _, _, _) = resolve_effective_tier_for_principal(conn, principal_id).await?;
    if tier != PlanTier::Pro {
        return Err(StorageError::PaymentRequired);
    }
    Ok(())
}

pub async fn effective_import_limit_and_check_quota_in_tx(
    tx: &mut PgConnection,
    principal_id: &str,
    idempotency_key: &str,
    requested_max_games: Option<u32>,
    repo_max_games: u32,
) -> Result<u32, StorageError> {
    lock_principal_quota_scope(&mut *tx, principal_id).await?;
    let spec = settings::current_spec_conn(&mut *tx)
        .await
        .unwrap_or_default();
    let (tier, _, _, _) = resolve_effective_tier_for_principal(&mut *tx, principal_id).await?;
    crate::storage::lock_active_principal(&mut *tx, principal_id).await?;
    let existing_max_games: Option<i64> = sqlx::query_scalar(
        "SELECT max_games
         FROM c2gm.import_jobs
         WHERE principal_id = $1 AND idempotency_key = $2",
    )
    .bind(principal_id)
    .bind(idempotency_key)
    .fetch_optional(&mut *tx)
    .await?;

    let (_, imports_used) = daily_usage(&mut *tx, principal_id).await?;

    let (import_limit, cap_games) = match tier {
        PlanTier::Pro => (spec.entitlements.pro_daily_imports, repo_max_games),
        PlanTier::Free => (
            spec.entitlements.free_daily_imports,
            repo_max_games.min(spec.entitlements.free_import_max_games),
        ),
    };

    if let Some(prev_max) = existing_max_games {
        if let Some(req_max) = requested_max_games
            && i64::from(req_max) != prev_max
        {
            return Err(StorageError::Conflict);
        }
        return Ok(requested_max_games
            .unwrap_or_else(|| u32::try_from(prev_max).unwrap_or(cap_games).max(1)));
    }

    if imports_used >= i64::from(import_limit) {
        return Err(StorageError::PaymentRequired);
    }
    if let Some(req_max) = requested_max_games
        && req_max > cap_games
    {
        return Err(StorageError::PaymentRequired);
    }

    Ok(requested_max_games.map_or(cap_games, |m| m.min(cap_games)))
}

pub async fn effective_import_limit_and_check_quota(
    pool: &PgPool,
    principal_id: &str,
    idempotency_key: &str,
    requested_max_games: Option<u32>,
    repo_max_games: u32,
) -> Result<u32, StorageError> {
    let mut tx = pool.begin().await?;
    let limit = effective_import_limit_and_check_quota_in_tx(
        &mut tx,
        principal_id,
        idempotency_key,
        requested_max_games,
        repo_max_games,
    )
    .await?;
    tx.commit().await?;
    Ok(limit)
}
