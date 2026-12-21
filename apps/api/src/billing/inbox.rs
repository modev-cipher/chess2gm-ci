use super::{entitlements::recompute_account_entitlement, webhook_verify::VerifiedPolarWebhook};
use crate::{
    identity::sha256_hex,
    settings,
    storage::{StorageError, truncate_error_msg},
};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestOutcome {
    Processed,
    Duplicate,
    Ignored,
}

pub async fn ingest_and_process(
    pool: &PgPool,
    webhook: &VerifiedPolarWebhook,
    raw_body: &[u8],
) -> Result<IngestOutcome, StorageError> {
    let payload_sha = sha256_hex(&String::from_utf8_lossy(raw_body));
    let summary = sanitize_summary(webhook);
    // Read settings before opening `tx` so a concurrent webhook burst cannot deadlock
    // waiting on a second pool connection while holding the first.
    let spec = settings::current_spec(pool).await.unwrap_or_default();

    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(&webhook.webhook_id)
        .execute(&mut *tx)
        .await?;

    let existing_sha: Option<(String, String)> = sqlx::query_as(
        "SELECT payload_sha256::text, state
         FROM c2gm.billing_webhook_events
         WHERE webhook_id = $1
         FOR UPDATE",
    )
    .bind(&webhook.webhook_id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((prev_sha, prev_state)) = existing_sha {
        if prev_sha != payload_sha {
            return Err(StorageError::Conflict);
        }
        if matches!(prev_state.as_str(), "PROCESSED" | "IGNORED") {
            tx.commit().await?;
            return Ok(IngestOutcome::Duplicate);
        }
        sqlx::query(
            "UPDATE c2gm.billing_webhook_events
             SET attempts = attempts + 1
             WHERE webhook_id = $1",
        )
        .bind(&webhook.webhook_id)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO c2gm.billing_webhook_events(
               webhook_id, event_type, provider_timestamp, payload_sha256, summary, state, attempts
             ) VALUES ($1, $2, to_timestamp($3), $4, $5, 'RECEIVED', 1)",
        )
        .bind(&webhook.webhook_id)
        .bind(&webhook.event_type)
        .bind(webhook.timestamp_secs as f64)
        .bind(&payload_sha)
        .bind(&summary)
        .execute(&mut *tx)
        .await?;
    }

    let result = dispatch_event(
        &mut tx,
        webhook,
        i32::try_from(spec.billing.past_due_grace_days).unwrap_or(5),
    )
    .await;

    match result {
        Ok(processed) => {
            let final_state = if processed { "PROCESSED" } else { "IGNORED" };
            sqlx::query(
                "UPDATE c2gm.billing_webhook_events
                 SET state = $2, processed_at = clock_timestamp(), last_error = NULL
                 WHERE webhook_id = $1",
            )
            .bind(&webhook.webhook_id)
            .bind(final_state)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            Ok(if processed {
                IngestOutcome::Processed
            } else {
                IngestOutcome::Ignored
            })
        }
        Err(err) => {
            tx.rollback().await?;
            if !matches!(err, StorageError::Conflict) {
                let msg = format!("{err:?}");
                let _ = sqlx::query(
                    "INSERT INTO c2gm.billing_webhook_events(
                       webhook_id, event_type, provider_timestamp, payload_sha256, summary, state, attempts, last_error
                     ) VALUES ($1, $2, to_timestamp($3), $4, $5, 'FAILED', 1, $6)
                     ON CONFLICT (webhook_id) DO UPDATE SET
                       state = 'FAILED',
                       attempts = c2gm.billing_webhook_events.attempts + 1,
                       last_error = EXCLUDED.last_error",
                )
                .bind(&webhook.webhook_id)
                .bind(&webhook.event_type)
                .bind(webhook.timestamp_secs as f64)
                .bind(&payload_sha)
                .bind(&summary)
                .bind(truncate_error_msg(&msg, 512))
                .execute(pool)
                .await;
            }
            Err(err)
        }
    }
}

async fn dispatch_event(
    tx: &mut PgConnection,
    webhook: &VerifiedPolarWebhook,
    grace_days: i32,
) -> Result<bool, StorageError> {
    let data = &webhook.data;
    match webhook.event_type.as_str() {
        "checkout.created" | "checkout.updated" => {
            let Some(polar_checkout_id) = data.get("id").and_then(Value::as_str) else {
                return Ok(false);
            };
            let state = match data.get("status").and_then(Value::as_str) {
                Some("succeeded" | "confirmed") => "COMPLETED",
                Some("expired") => "EXPIRED",
                Some("failed") => "FAILED",
                _ => "OPEN",
            };
            sqlx::query(
                "UPDATE c2gm.billing_checkouts
                 SET state = CASE
                   WHEN state = 'COMPLETED' OR $2 = 'COMPLETED' THEN 'COMPLETED'
                   WHEN state IN ('EXPIRED', 'FAILED') AND $2 = 'OPEN' THEN state
                   ELSE $2
                 END
                 WHERE polar_checkout_id = $1",
            )
            .bind(polar_checkout_id)
            .bind(state)
            .execute(&mut *tx)
            .await?;
            if let Some(cust_id) = extract_customer_id(data)
                && let Some(acct_id) = resolve_account_id(&mut *tx, data, Some(cust_id)).await?
                && lock_active_account(&mut *tx, &acct_id).await?
            {
                upsert_customer(&mut *tx, &acct_id, cust_id).await?;
            }
            Ok(true)
        }
        "subscription.created"
        | "subscription.updated"
        | "subscription.active"
        | "subscription.trialing"
        | "subscription.past_due"
        | "subscription.uncanceled"
        | "subscription.canceled"
        | "subscription.revoked" => {
            let Some(sub_id) = data.get("id").and_then(Value::as_str) else {
                return Ok(false);
            };
            let Some(cust_id) = extract_customer_id(data) else {
                return Ok(false);
            };
            let Some(acct_id) = resolve_account_id(&mut *tx, data, Some(cust_id)).await? else {
                return Ok(false);
            };
            if !lock_active_account(&mut *tx, &acct_id).await? {
                return Ok(false);
            }
            upsert_customer(&mut *tx, &acct_id, cust_id).await?;

            let status = normalize_polar_sub_status(
                webhook.event_type.as_str(),
                data.get("status").and_then(Value::as_str),
            );
            let cancel_at_period_end = data
                .get("cancel_at_period_end")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let product_id = data
                .get("product_id")
                .and_then(Value::as_str)
                .or_else(|| data.pointer("/product/id").and_then(Value::as_str));
            let plan_key = lookup_plan_key(
                &mut *tx,
                product_id,
                data.pointer("/metadata/plan_key").and_then(Value::as_str),
            )
            .await?;

            let period_start = data.get("current_period_start").and_then(Value::as_str);
            let period_end = data.get("current_period_end").and_then(Value::as_str);
            let ended_at = data.get("ended_at").and_then(Value::as_str);
            let event_ts = resolve_event_timestamp(webhook);

            let existing: Option<(String, bool)> = sqlx::query_as(
                "SELECT status,
                        last_provider_event_at > $2::timestamptz AS is_stale
                 FROM c2gm.polar_subscriptions
                 WHERE polar_subscription_id = $1
                 FOR UPDATE",
            )
            .bind(sub_id)
            .bind(&event_ts)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_timestamp_or_db_err)?;

            if let Some((old_status, is_stale)) = existing {
                if is_stale {
                    // Older/out-of-order provider event ignored cleanly without throwing retry error.
                    return Ok(true);
                }
                if old_status == "REVOKED" && status != "REVOKED" {
                    return Ok(true);
                }
            }

            // Compute grace_until when PAST_DUE cleanly in SQL.
            sqlx::query(
                "INSERT INTO c2gm.polar_subscriptions(
                   polar_subscription_id, account_id, polar_customer_id, polar_product_id,
                   plan_key, status, cancel_at_period_end,
                   current_period_start, current_period_end, ended_at, grace_until, last_provider_event_at
                 ) VALUES (
                   $1, $2, $3, $4,
                   $5, $6, $7,
                   $8::timestamptz, $9::timestamptz, $10::timestamptz,
                   CASE WHEN $6 = 'PAST_DUE'
                        THEN COALESCE($9::timestamptz, $11::timestamptz) + make_interval(days => $12)
                        ELSE NULL END,
                   $11::timestamptz
                 )
                 ON CONFLICT (polar_subscription_id) DO UPDATE SET
                   polar_product_id = COALESCE(EXCLUDED.polar_product_id, c2gm.polar_subscriptions.polar_product_id),
                   plan_key = COALESCE(EXCLUDED.plan_key, c2gm.polar_subscriptions.plan_key),
                   status = EXCLUDED.status,
                   cancel_at_period_end = EXCLUDED.cancel_at_period_end,
                   current_period_start = COALESCE(EXCLUDED.current_period_start, c2gm.polar_subscriptions.current_period_start),
                   current_period_end = COALESCE(EXCLUDED.current_period_end, c2gm.polar_subscriptions.current_period_end),
                   ended_at = EXCLUDED.ended_at,
                   grace_until = CASE
                     WHEN EXCLUDED.status = 'PAST_DUE'
                     THEN COALESCE(c2gm.polar_subscriptions.grace_until, COALESCE(EXCLUDED.current_period_end, EXCLUDED.last_provider_event_at) + make_interval(days => $12))
                     ELSE NULL
                   END,
                   last_provider_event_at = EXCLUDED.last_provider_event_at,
                   updated_at = clock_timestamp()
                 WHERE EXCLUDED.last_provider_event_at >= c2gm.polar_subscriptions.last_provider_event_at",
            )
            .bind(sub_id)
            .bind(&acct_id)
            .bind(cust_id)
            .bind(product_id)
            .bind(plan_key.as_deref())
            .bind(status)
            .bind(cancel_at_period_end)
            .bind(period_start)
            .bind(period_end)
            .bind(ended_at)
            .bind(&event_ts)
            .bind(grace_days.clamp(0, 30))
            .execute(&mut *tx)
            .await
            .map_err(map_subscription_write_err)?;

            recompute_account_entitlement(&mut *tx, &acct_id).await?;
            Ok(true)
        }
        "order.created" | "order.paid" | "order.updated" | "order.refunded" => {
            let Some(order_id) = data.get("id").and_then(Value::as_str) else {
                return Ok(false);
            };
            let cust_id = extract_customer_id(data);
            let Some(acct_id) = resolve_account_id(&mut *tx, data, cust_id).await? else {
                return Ok(false);
            };
            if !lock_active_account(&mut *tx, &acct_id).await? {
                return Ok(false);
            }
            if let Some(cid) = cust_id {
                upsert_customer(&mut *tx, &acct_id, cid).await?;
            }
            let sub_id = data.get("subscription_id").and_then(Value::as_str);
            let valid_sub: Option<String> = if let Some(sid) = sub_id {
                let found: Option<String> = sqlx::query_scalar(
                    "SELECT polar_subscription_id
                     FROM c2gm.polar_subscriptions
                     WHERE polar_subscription_id = $1 AND account_id = $2",
                )
                .bind(sid)
                .bind(&acct_id)
                .fetch_optional(&mut *tx)
                .await?;
                if found.is_none() {
                    return Err(StorageError::Retryable("BILLING_SUBSCRIPTION_PENDING"));
                }
                found
            } else {
                None
            };
            let amount_cents = i32::try_from(
                data.get("amount")
                    .or_else(|| data.get("net_amount"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0),
            )
            .unwrap_or(i32::MAX);
            let refunded_cents = i32::try_from(
                data.get("refunded_amount")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0),
            )
            .unwrap_or(i32::MAX);
            let currency = data
                .get("currency")
                .and_then(Value::as_str)
                .map(|c| c.to_ascii_lowercase())
                .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_lowercase()))
                .unwrap_or_else(|| "usd".into());
            let status = if webhook.event_type == "order.refunded"
                || data.get("status").and_then(Value::as_str) == Some("refunded")
                || (amount_cents > 0 && refunded_cents >= amount_cents)
            {
                "REFUNDED"
            } else if data.get("status").and_then(Value::as_str) == Some("partially_refunded")
                || refunded_cents > 0
            {
                "PARTIALLY_REFUNDED"
            } else if data.get("status").and_then(Value::as_str) == Some("void") {
                "VOID"
            } else {
                "PAID"
            };

            let event_ts = resolve_event_timestamp(webhook);
            let existing_order: Option<(String, bool)> = sqlx::query_as(
                "SELECT status,
                        last_provider_event_at > $2::timestamptz AS is_stale
                 FROM c2gm.billing_orders
                 WHERE polar_order_id = $1
                 FOR UPDATE",
            )
            .bind(order_id)
            .bind(&event_ts)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_timestamp_or_db_err)?;

            if let Some((_, is_stale)) = existing_order
                && is_stale
            {
                return Ok(true);
            }

            sqlx::query(
                "INSERT INTO c2gm.billing_orders(
                   polar_order_id, account_id, polar_subscription_id, polar_product_id,
                   status, amount_cents, currency, refunded_cents, last_provider_event_at
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::timestamptz)
                 ON CONFLICT (polar_order_id) DO UPDATE SET
                   polar_subscription_id = COALESCE(c2gm.billing_orders.polar_subscription_id, EXCLUDED.polar_subscription_id),
                   status = CASE
                     WHEN c2gm.billing_orders.status IN ('REFUNDED', 'VOID')
                       THEN c2gm.billing_orders.status
                     WHEN c2gm.billing_orders.status = 'PARTIALLY_REFUNDED' AND EXCLUDED.status = 'PAID'
                       THEN 'PARTIALLY_REFUNDED'
                     ELSE EXCLUDED.status
                   END,
                   refunded_cents = GREATEST(c2gm.billing_orders.refunded_cents, EXCLUDED.refunded_cents),
                   last_provider_event_at = GREATEST(c2gm.billing_orders.last_provider_event_at, EXCLUDED.last_provider_event_at)
                 WHERE EXCLUDED.last_provider_event_at >= c2gm.billing_orders.last_provider_event_at",
            )
            .bind(order_id)
            .bind(&acct_id)
            .bind(valid_sub.as_deref())
            .bind(data.get("product_id").and_then(Value::as_str))
            .bind(status)
            .bind(amount_cents)
            .bind(&currency)
            .bind(refunded_cents)
            .bind(&event_ts)
            .execute(&mut *tx)
            .await
            .map_err(map_timestamp_or_db_err)?;

            if status == "REFUNDED"
                && let Some(ref sid) = valid_sub
            {
                revoke_subscription_from_refund(&mut *tx, sid, &event_ts).await?;
            }
            recompute_account_entitlement(&mut *tx, &acct_id).await?;
            Ok(true)
        }
        "refund.created" | "refund.updated" => {
            let Some(refund_id) = data.get("id").and_then(Value::as_str) else {
                return Ok(false);
            };
            let Some(order_id) = data.get("order_id").and_then(Value::as_str) else {
                return Ok(false);
            };
            let lookup_acct: Option<String> = sqlx::query_scalar(
                "SELECT account_id::text FROM c2gm.billing_orders WHERE polar_order_id = $1",
            )
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(lookup_acct) = lookup_acct else {
                return Err(StorageError::Retryable("BILLING_ORDER_PENDING"));
            };
            if !lock_active_account(&mut *tx, &lookup_acct).await? {
                return Ok(false);
            }
            let order_info: Option<(String, Option<String>, i32, String)> = sqlx::query_as(
                "SELECT account_id::text, polar_subscription_id, amount_cents, status
                 FROM c2gm.billing_orders
                 WHERE polar_order_id = $1
                 FOR UPDATE",
            )
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some((acct_id, sub_id, amount_cents, existing_order_status)) = order_info else {
                return Err(StorageError::Retryable("BILLING_ORDER_PENDING"));
            };
            let status = match data.get("status").and_then(Value::as_str) {
                Some("succeeded") => "SUCCEEDED",
                Some("failed") => "FAILED",
                Some("canceled") => "CANCELED",
                _ => "PENDING",
            };
            let refund_amount = i32::try_from(
                data.get("amount")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0),
            )
            .unwrap_or(i32::MAX);
            let revoke_benefits = data
                .get("revoke_benefits")
                .and_then(Value::as_bool)
                .unwrap_or(false);

            let event_ts = resolve_event_timestamp(webhook);

            sqlx::query(
                "INSERT INTO c2gm.billing_refunds(
                   polar_refund_id, polar_order_id, status, amount_cents, revoked_access
                 ) VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (polar_refund_id) DO UPDATE SET
                   status = CASE
                     WHEN c2gm.billing_refunds.status = 'SUCCEEDED' THEN 'SUCCEEDED'
                     WHEN c2gm.billing_refunds.status IN ('FAILED', 'CANCELED') AND EXCLUDED.status = 'PENDING'
                       THEN c2gm.billing_refunds.status
                     ELSE EXCLUDED.status
                   END,
                   amount_cents = CASE
                     WHEN c2gm.billing_refunds.status = 'PENDING' THEN EXCLUDED.amount_cents
                     ELSE GREATEST(c2gm.billing_refunds.amount_cents, EXCLUDED.amount_cents)
                   END,
                   revoked_access = c2gm.billing_refunds.revoked_access OR EXCLUDED.revoked_access,
                   updated_at = clock_timestamp()",
            )
            .bind(refund_id)
            .bind(order_id)
            .bind(status)
            .bind(refund_amount)
            .bind(revoke_benefits)
            .execute(&mut *tx)
            .await?;

            if status == "SUCCEEDED" {
                let total_refunded: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(sum(amount_cents), 0)
                     FROM c2gm.billing_refunds
                     WHERE polar_order_id = $1 AND status = 'SUCCEEDED'",
                )
                .bind(order_id)
                .fetch_one(&mut *tx)
                .await?;
                let total_refunded_i32 = i32::try_from(total_refunded).unwrap_or(i32::MAX);
                let new_order_status = if existing_order_status == "VOID" {
                    "VOID".to_owned()
                } else if existing_order_status == "REFUNDED"
                    || (amount_cents > 0 && total_refunded_i32 >= amount_cents)
                {
                    "REFUNDED".to_owned()
                } else if existing_order_status == "PARTIALLY_REFUNDED" || total_refunded_i32 > 0 {
                    "PARTIALLY_REFUNDED".to_owned()
                } else {
                    existing_order_status
                };
                sqlx::query(
                    "UPDATE c2gm.billing_orders
                     SET refunded_cents = GREATEST(refunded_cents, $2),
                         status = $3,
                         last_provider_event_at = GREATEST(last_provider_event_at, $4::timestamptz)
                     WHERE polar_order_id = $1",
                )
                .bind(order_id)
                .bind(total_refunded_i32)
                .bind(&new_order_status)
                .bind(&event_ts)
                .execute(&mut *tx)
                .await
                .map_err(map_timestamp_or_db_err)?;

                if (revoke_benefits || new_order_status == "REFUNDED")
                    && let Some(ref sid) = sub_id
                {
                    revoke_subscription_from_refund(&mut *tx, sid, &event_ts).await?;
                }
            }
            recompute_account_entitlement(&mut *tx, &acct_id).await?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

async fn revoke_subscription_from_refund(
    tx: &mut PgConnection,
    sub_id: &str,
    event_ts: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "UPDATE c2gm.polar_subscriptions
         SET status = 'REVOKED',
             ended_at = COALESCE(ended_at, $2::timestamptz),
             grace_until = NULL,
             last_provider_event_at = GREATEST(last_provider_event_at, $2::timestamptz),
             updated_at = clock_timestamp()
         WHERE polar_subscription_id = $1 AND status <> 'REVOKED'",
    )
    .bind(sub_id)
    .bind(event_ts)
    .execute(&mut *tx)
    .await
    .map_err(map_subscription_write_err)?;
    Ok(())
}

fn resolve_event_timestamp(webhook: &VerifiedPolarWebhook) -> String {
    if !webhook.event_timestamp.is_empty() {
        webhook.event_timestamp.clone()
    } else {
        time::OffsetDateTime::from_unix_timestamp(webhook.timestamp_secs)
            .map(|dt| {
                dt.format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default()
            })
            .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
    }
}

fn is_invalid_timestamp_code(code: &str) -> bool {
    code == "22007" || code == "22008"
}

fn map_timestamp_or_db_err(err: sqlx::Error) -> StorageError {
    if err
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| is_invalid_timestamp_code(code.as_ref()))
    {
        StorageError::Invalid("INVALID_EVENT_TIMESTAMP")
    } else {
        StorageError::Database(err)
    }
}

fn map_subscription_write_err(err: sqlx::Error) -> StorageError {
    match err.as_database_error().and_then(|db| db.code()).as_deref() {
        Some(code) if is_invalid_timestamp_code(code) => {
            StorageError::Invalid("INVALID_EVENT_TIMESTAMP")
        }
        Some("23514") => StorageError::ConflictWith("SUBSCRIPTION_GUARD_VIOLATION"),
        _ => StorageError::Database(err),
    }
}

async fn upsert_customer(
    tx: &mut PgConnection,
    account_id: &str,
    polar_customer_id: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO c2gm.billing_customers(account_id, polar_customer_id)
         VALUES ($1, $2)
         ON CONFLICT (account_id) DO NOTHING",
    )
    .bind(account_id)
    .bind(polar_customer_id)
    .execute(tx)
    .await?;
    Ok(())
}

async fn lock_active_account(
    tx: &mut PgConnection,
    account_id: &str,
) -> Result<bool, StorageError> {
    let active: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(account_id)
    .fetch_optional(tx)
    .await?;
    Ok(active.is_some())
}

async fn resolve_account_id(
    tx: &mut PgConnection,
    data: &Value,
    customer_id: Option<&str>,
) -> Result<Option<String>, StorageError> {
    let candidate = data
        .pointer("/metadata/account_id")
        .and_then(Value::as_str)
        .or_else(|| {
            data.pointer("/customer/external_id")
                .and_then(Value::as_str)
        })
        .or_else(|| data.get("external_customer_id").and_then(Value::as_str));
    if let Some(acct) = candidate {
        let active: Option<String> = sqlx::query_scalar(
            "SELECT account_id::text FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL",
        )
        .bind(acct)
        .fetch_optional(&mut *tx)
        .await?;
        if active.is_some() {
            return Ok(active);
        }
    }
    if let Some(cid) = customer_id {
        let mapped: Option<String> = sqlx::query_scalar(
            "SELECT c.account_id::text
             FROM c2gm.billing_customers c
             JOIN c2gm.accounts a USING(account_id)
             WHERE c.polar_customer_id = $1 AND a.erased_at IS NULL",
        )
        .bind(cid)
        .fetch_optional(&mut *tx)
        .await?;
        return Ok(mapped);
    }
    Ok(None)
}

async fn lookup_plan_key(
    tx: &mut PgConnection,
    product_id: Option<&str>,
    metadata_plan: Option<&str>,
) -> Result<Option<String>, StorageError> {
    if let Some(pid) = product_id
        && let Some(key) = sqlx::query_scalar::<_, String>(
            "SELECT plan_key FROM c2gm.billing_plans WHERE polar_product_id = $1",
        )
        .bind(pid)
        .fetch_optional(&mut *tx)
        .await?
    {
        return Ok(Some(key));
    }
    if let Some(mp) = metadata_plan
        && matches!(mp, "pro_monthly" | "pro_annual")
    {
        return Ok(Some(mp.to_owned()));
    }
    Ok(None)
}

fn extract_customer_id(data: &Value) -> Option<&str> {
    data.get("customer_id")
        .and_then(Value::as_str)
        .or_else(|| data.pointer("/customer/id").and_then(Value::as_str))
}

fn normalize_polar_sub_status(event_type: &str, raw_status: Option<&str>) -> &'static str {
    match event_type {
        "subscription.revoked" => "REVOKED",
        _ => match raw_status {
            Some("incomplete") => "INCOMPLETE",
            Some("incomplete_expired") => "INCOMPLETE_EXPIRED",
            Some("trialing") => "TRIALING",
            Some("active") => "ACTIVE",
            Some("past_due") => "PAST_DUE",
            Some("unpaid") => "UNPAID",
            Some("canceled") => "CANCELED",
            Some("revoked") => "REVOKED",
            _ => match event_type {
                "subscription.active" | "subscription.uncanceled" => "ACTIVE",
                "subscription.trialing" => "TRIALING",
                "subscription.past_due" => "PAST_DUE",
                "subscription.canceled" => "CANCELED",
                _ => "INCOMPLETE",
            },
        },
    }
}

fn sanitize_summary(webhook: &VerifiedPolarWebhook) -> Value {
    json!({
        "type": webhook.event_type,
        "timestamp": webhook.event_timestamp,
        "objectId": webhook.data.get("id").and_then(Value::as_str),
        "status": webhook.data.get("status").and_then(Value::as_str),
        "productId": webhook.data.get("product_id").and_then(Value::as_str),
        "orderId": webhook.data.get("order_id").and_then(Value::as_str),
        "subscriptionId": webhook.data.get("subscription_id").and_then(Value::as_str),
    })
}
