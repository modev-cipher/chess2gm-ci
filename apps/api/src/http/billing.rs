use super::{
    auth::{AuthContext, Principal, unauthorized},
    error::ApiError,
    valid_identifier,
};
use crate::{
    AppState,
    billing::{
        entitlements::{
            PlanTier, entitlement_view_for_principal, resolve_effective_tier_for_principal,
        },
        polar::{BillingError, CreateCheckoutInput},
    },
    identity::random_hex,
    settings,
    storage::{Repository, StorageError, accounts::ensure_primary_principal},
};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

pub(super) async fn plans(repository: Repository) -> Result<(HeaderMap, Json<Value>), ApiError> {
    let rows = sqlx::query(
        "SELECT plan_key, tier, cadence, amount_cents, currency
         FROM c2gm.billing_plans
         WHERE active
         ORDER BY amount_cents ASC, plan_key ASC",
    )
    .fetch_all(repository.pool())
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "planKey": r.get::<String, _>("plan_key"),
                "tier": r.get::<String, _>("tier"),
                "cadence": r.get::<String, _>("cadence"),
                "amountCents": r.get::<i32, _>("amount_cents"),
                "currency": r.get::<String, _>("currency"),
            })
        })
        .collect();

    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((headers, Json(json!({ "plans": list }))))
}

pub(super) async fn entitlement(
    Principal(principal): Principal,
    repository: Repository,
) -> Result<(HeaderMap, Json<Value>), ApiError> {
    let view = entitlement_view_for_principal(repository.pool(), &principal).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((
        headers,
        Json(serde_json::to_value(view).map_err(|_| {
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "SERIALIZE_ERROR", false)
        })?),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CreateCheckoutBody {
    plan_key: String,
    idempotency_key: String,
    #[serde(default)]
    success_url: Option<String>,
}

pub(super) async fn checkout(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
    input: Result<Json<CreateCheckoutBody>, JsonRejection>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiError> {
    if auth.guest_decision_pending() {
        return Err(ApiError::from(StorageError::GuestDecisionPending));
    }
    let Some(ref sess) = auth.session else {
        // Guests cannot bind subscriptions to ephemeral device cookies (`403 ACCOUNT_REQUIRED`).
        if auth.guest.is_some() {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "ACCOUNT_REQUIRED",
                false,
            ));
        }
        return Err(unauthorized());
    };

    let invalid = || ApiError::new(StatusCode::BAD_REQUEST, "INVALID_REQUEST", false);
    let Json(body) = input.map_err(|_| invalid())?;
    if !valid_identifier(&body.idempotency_key)
        || !matches!(body.plan_key.as_str(), "pro_monthly" | "pro_annual")
    {
        return Err(invalid());
    }

    let success_url = match body.success_url {
        Some(ref custom) => {
            if custom.len() > 2048
                || custom.chars().any(char::is_control)
                || !state.guest.is_allowed_redirect_url(custom)
            {
                return Err(ApiError::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "INVALID_REDIRECT_URL",
                    false,
                ));
            }
            Some(custom.clone())
        }
        None => state.billing.default_success_url.clone(),
    };

    let port = state.billing.port.clone().ok_or_else(|| {
        ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "BILLING_UNAVAILABLE", true)
    })?;

    let primary_principal = match sess.primary_principal_id {
        Some(ref p) => p.clone(),
        None => ensure_primary_principal(repository.pool(), &sess.account_id).await?,
    };

    let spec = settings::current_spec(repository.pool())
        .await
        .unwrap_or_default();
    let ttl_mins =
        i32::try_from(spec.billing.checkout_session_ttl_minutes.clamp(5, 1_440)).unwrap_or(60);

    let mut tx = repository
        .pool()
        .begin()
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    // Check existing idempotent or active checkout / active subscription under account row lock.
    sqlx::query(
        "SELECT 1 FROM c2gm.accounts WHERE account_id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(&sess.account_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?
    .ok_or_else(unauthorized)?;

    if let Some(row) = sqlx::query(
        "SELECT checkout_id::text, plan_key, polar_checkout_id, checkout_url, state,
                to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                clock_timestamp() - created_at > interval '30 seconds' AS stale_pending
         FROM c2gm.billing_checkouts
         WHERE account_id = $1 AND idempotency_key = $2
         FOR UPDATE",
    )
    .bind(&sess.account_id)
    .bind(&body.idempotency_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?
    {
        let stored_plan: String = row.get("plan_key");
        if stored_plan != body.plan_key {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "IDEMPOTENCY_CONFLICT",
                false,
            ));
        }
        let existing_id: String = row.get("checkout_id");
        let existing_polar_id: Option<String> = row.get("polar_checkout_id");
        let existing_state: String = row.get("state");
        let stale_pending: bool = row.get("stale_pending");
        if existing_polar_id.is_some() {
            let mut headers = HeaderMap::new();
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return Ok((
                StatusCode::OK,
                headers,
                Json(json!({
                    "checkoutId": existing_id,
                    "polarCheckoutId": existing_polar_id,
                    "checkoutUrl": row.get::<Option<String>, _>("checkout_url"),
                    "state": existing_state,
                    "expiresAt": row.get::<String, _>("expires_at"),
                    "replayed": true,
                })),
            ));
        }
        if existing_state == "OPEN" {
            if !stale_pending {
                return Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "CHECKOUT_IN_PROGRESS",
                    true,
                ));
            }
            sqlx::query(
                "UPDATE c2gm.billing_checkouts
                 SET state = 'FAILED'
                 WHERE checkout_id = $1 AND state = 'OPEN' AND polar_checkout_id IS NULL",
            )
            .bind(&existing_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
        }
    }

    let (tier, _, _, _) = resolve_effective_tier_for_principal(&mut tx, &primary_principal).await?;
    let active_non_canceling: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT FROM c2gm.polar_subscriptions
           WHERE account_id = $1
             AND status IN ('TRIALING', 'ACTIVE')
             AND NOT cancel_at_period_end
         )",
    )
    .bind(&sess.account_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    if tier == PlanTier::Pro && active_non_canceling {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "ALREADY_SUBSCRIBED",
            false,
        ));
    }

    if let Some(open_row) = sqlx::query(
        "SELECT checkout_id::text, polar_checkout_id, checkout_url, state,
                to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                clock_timestamp() - created_at > interval '30 seconds' AS stale_pending
         FROM c2gm.billing_checkouts
         WHERE account_id = $1 AND plan_key = $2 AND state = 'OPEN' AND expires_at > clock_timestamp()
         ORDER BY created_at DESC
         LIMIT 1
         FOR UPDATE",
    )
    .bind(&sess.account_id)
    .bind(&body.plan_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?
    {
        let open_id: String = open_row.get("checkout_id");
        let open_polar_id: Option<String> = open_row.get("polar_checkout_id");
        let stale_pending: bool = open_row.get("stale_pending");
        if open_polar_id.is_some() {
            let mut headers = HeaderMap::new();
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return Ok((
                StatusCode::OK,
                headers,
                Json(json!({
                    "checkoutId": open_id,
                    "polarCheckoutId": open_polar_id,
                    "checkoutUrl": open_row.get::<Option<String>, _>("checkout_url"),
                    "state": open_row.get::<String, _>("state"),
                    "expiresAt": open_row.get::<String, _>("expires_at"),
                    "replayed": true,
                })),
            ));
        }
        if !stale_pending {
            return Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "CHECKOUT_IN_PROGRESS",
                true,
            ));
        }
        sqlx::query(
            "UPDATE c2gm.billing_checkouts
             SET state = 'FAILED'
             WHERE checkout_id = $1 AND state = 'OPEN' AND polar_checkout_id IS NULL",
        )
        .bind(&open_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    }

    let plan_row: Option<(bool, Option<String>)> = sqlx::query_as(
        "SELECT active, polar_product_id FROM c2gm.billing_plans WHERE plan_key = $1",
    )
    .bind(&body.plan_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let db_product = match plan_row {
        Some((false, _)) => {
            return Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "BILLING_PRODUCT_NOT_CONFIGURED",
                false,
            ));
        }
        Some((true, pid)) => pid,
        None => None,
    };

    let product_id = db_product
        .or_else(|| match body.plan_key.as_str() {
            "pro_monthly" => state.billing.product_monthly.clone(),
            "pro_annual" => state.billing.product_annual.clone(),
            _ => None,
        })
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "BILLING_PRODUCT_NOT_CONFIGURED",
                false,
            )
        })?;

    let existing_cust: Option<String> = sqlx::query_scalar(
        "SELECT polar_customer_id FROM c2gm.billing_customers WHERE account_id = $1",
    )
    .bind(&sess.account_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let checkout_id = format!(
        "chk-{}",
        random_hex(16).map_err(|_| ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ENTROPY_ERROR",
            false
        ))?
    );
    let reserved: Option<String> = sqlx::query_scalar(
        "INSERT INTO c2gm.billing_checkouts(
           checkout_id, account_id, plan_key, idempotency_key,
           polar_checkout_id, checkout_url, state, created_at, expires_at
         ) VALUES ($1, $2, $3, $4, NULL, NULL, 'OPEN', clock_timestamp(), clock_timestamp() + make_interval(mins => $5))
         ON CONFLICT (account_id, idempotency_key) DO UPDATE SET
           checkout_id = EXCLUDED.checkout_id,
           plan_key = EXCLUDED.plan_key,
           polar_checkout_id = NULL,
           checkout_url = NULL,
           state = 'OPEN',
           created_at = EXCLUDED.created_at,
           expires_at = EXCLUDED.expires_at
         WHERE c2gm.billing_checkouts.state IN ('FAILED', 'EXPIRED')
           AND c2gm.billing_checkouts.polar_checkout_id IS NULL
         RETURNING checkout_id::text",
    )
    .bind(&checkout_id)
    .bind(&sess.account_id)
    .bind(&body.plan_key)
    .bind(&body.idempotency_key)
    .bind(ttl_mins)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    if reserved.is_none() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "CHECKOUT_IN_PROGRESS",
            true,
        ));
    }

    tx.commit()
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let created = match port
        .create_checkout(CreateCheckoutInput {
            account_id: sess.account_id.clone(),
            plan_key: body.plan_key.clone(),
            polar_product_id: product_id,
            polar_customer_id: existing_cust,
            success_url,
        })
        .await
    {
        Ok(created) => created,
        Err(err) => {
            let _ = sqlx::query(
                "UPDATE c2gm.billing_checkouts
                 SET state = 'FAILED'
                 WHERE checkout_id = $1 AND state = 'OPEN' AND polar_checkout_id IS NULL",
            )
            .bind(&checkout_id)
            .execute(repository.pool())
            .await;
            return Err(match err {
                BillingError::Unavailable => {
                    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "BILLING_UNAVAILABLE", true)
                }
                BillingError::Rejected => {
                    ApiError::new(StatusCode::BAD_GATEWAY, "BILLING_REJECTED", false)
                }
            });
        }
    };

    let expires_at: Option<String> = sqlx::query_scalar(
        "UPDATE c2gm.billing_checkouts c
         SET polar_checkout_id = $2,
             checkout_url = $3
         FROM c2gm.accounts a
         WHERE c.checkout_id = $1
           AND c.state = 'OPEN'
           AND c.polar_checkout_id IS NULL
           AND a.account_id = c.account_id
           AND a.erased_at IS NULL
         RETURNING to_char(c.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
    )
    .bind(&checkout_id)
    .bind(&created.polar_checkout_id)
    .bind(&created.checkout_url)
    .fetch_optional(repository.pool())
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;
    let Some(expires_at) = expires_at else {
        let _ = sqlx::query(
            "UPDATE c2gm.billing_checkouts
             SET state = 'FAILED'
             WHERE checkout_id = $1 AND state = 'OPEN' AND polar_checkout_id IS NULL",
        )
        .bind(&checkout_id)
        .execute(repository.pool())
        .await;
        return Err(unauthorized());
    };

    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((
        StatusCode::CREATED,
        headers,
        Json(json!({
            "checkoutId": checkout_id,
            "polarCheckoutId": created.polar_checkout_id,
            "checkoutUrl": created.checkout_url,
            "state": "OPEN",
            "expiresAt": expires_at,
            "replayed": false,
        })),
    ))
}

pub(super) async fn portal(
    State(state): State<AppState>,
    auth: AuthContext,
    repository: Repository,
) -> Result<(HeaderMap, Json<Value>), ApiError> {
    if auth.guest_decision_pending() {
        return Err(ApiError::from(StorageError::GuestDecisionPending));
    }
    let Some(ref sess) = auth.session else {
        if auth.guest.is_some() {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "ACCOUNT_REQUIRED",
                false,
            ));
        }
        return Err(unauthorized());
    };
    let port = state.billing.port.clone().ok_or_else(|| {
        ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "BILLING_UNAVAILABLE", true)
    })?;

    let customer_id: Option<String> = sqlx::query_scalar(
        "SELECT bc.polar_customer_id
         FROM c2gm.billing_customers bc
         JOIN c2gm.accounts a USING(account_id)
         WHERE bc.account_id = $1 AND a.erased_at IS NULL",
    )
    .bind(&sess.account_id)
    .fetch_optional(repository.pool())
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "DATABASE_ERROR", true))?;

    let Some(cid) = customer_id else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "BILLING_CUSTOMER_NOT_FOUND",
            false,
        ));
    };

    let portal_url = port
        .create_customer_portal(&cid)
        .await
        .map_err(|err| match err {
            BillingError::Unavailable => {
                ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "BILLING_UNAVAILABLE", true)
            }
            BillingError::Rejected => {
                ApiError::new(StatusCode::BAD_GATEWAY, "BILLING_REJECTED", false)
            }
        })?;

    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((headers, Json(json!({ "portalUrl": portal_url }))))
}
