-- Polar billing, webhook inbox, forward-only subscriptions/orders/refunds, grants, and Freemium->PRO entitlements.

CREATE TABLE c2gm.billing_plans (
  plan_key text PRIMARY KEY CHECK (plan_key IN ('pro_monthly', 'pro_annual')),
  tier text NOT NULL CHECK (tier IN ('PRO')),
  cadence text NOT NULL CHECK (cadence IN ('MONTHLY', 'ANNUAL')),
  polar_product_id text UNIQUE,
  amount_cents integer NOT NULL CHECK (amount_cents > 0),
  currency text NOT NULL DEFAULT 'usd' CHECK (currency ~ '^[a-z]{3}$'),
  active boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

INSERT INTO c2gm.billing_plans(plan_key, tier, cadence, amount_cents, currency, active) VALUES
  ('pro_monthly', 'PRO', 'MONTHLY', 1200, 'usd', true),
  ('pro_annual', 'PRO', 'ANNUAL', 9600, 'usd', true)
ON CONFLICT (plan_key) DO NOTHING;

CREATE TABLE c2gm.billing_customers (
  account_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.accounts,
  polar_customer_id text NOT NULL UNIQUE CHECK (length(polar_customer_id) BETWEEN 1 AND 128),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE c2gm.billing_checkouts (
  checkout_id c2gm.entity_id PRIMARY KEY,
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  plan_key text NOT NULL REFERENCES c2gm.billing_plans,
  idempotency_key c2gm.entity_id NOT NULL,
  polar_checkout_id text UNIQUE CHECK (polar_checkout_id IS NULL OR length(polar_checkout_id) BETWEEN 1 AND 128),
  checkout_url text,
  state text NOT NULL CHECK (state IN ('OPEN', 'COMPLETED', 'EXPIRED', 'FAILED')),
  expires_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (account_id, idempotency_key),
  CHECK (expires_at > created_at)
);
CREATE INDEX billing_checkouts_open ON c2gm.billing_checkouts(account_id, plan_key) WHERE state = 'OPEN';

CREATE TABLE c2gm.polar_subscriptions (
  polar_subscription_id text PRIMARY KEY CHECK (length(polar_subscription_id) BETWEEN 1 AND 128),
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  polar_customer_id text NOT NULL CHECK (length(polar_customer_id) BETWEEN 1 AND 128),
  polar_product_id text,
  plan_key text REFERENCES c2gm.billing_plans,
  status text NOT NULL CHECK (
    status IN ('INCOMPLETE', 'INCOMPLETE_EXPIRED', 'TRIALING', 'ACTIVE', 'PAST_DUE', 'UNPAID', 'CANCELED', 'REVOKED')
  ),
  cancel_at_period_end boolean NOT NULL DEFAULT false,
  current_period_start timestamptz,
  current_period_end timestamptz,
  ended_at timestamptz,
  grace_until timestamptz,
  last_provider_event_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX polar_subscriptions_account ON c2gm.polar_subscriptions(account_id, updated_at DESC);

CREATE FUNCTION c2gm.guard_polar_subscription() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF EXISTS (SELECT FROM c2gm.accounts WHERE account_id = NEW.account_id AND erased_at IS NOT NULL) THEN
    RAISE EXCEPTION 'Cannot assign subscription to an erased account' USING ERRCODE = '23514';
  END IF;

  IF TG_OP = 'UPDATE' THEN
    IF NEW.account_id IS DISTINCT FROM OLD.account_id OR NEW.polar_customer_id IS DISTINCT FROM OLD.polar_customer_id THEN
      RAISE EXCEPTION 'Subscription account and customer ownership are immutable' USING ERRCODE = '23514';
    END IF;
    IF NEW.last_provider_event_at < OLD.last_provider_event_at THEN
      RAISE EXCEPTION 'Stale out-of-order subscription transition refused' USING ERRCODE = '23514';
    END IF;
    IF OLD.status = 'REVOKED' AND NEW.status <> 'REVOKED' THEN
      RAISE EXCEPTION 'Revoked subscription cannot be resurrected' USING ERRCODE = '23514';
    END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE TRIGGER guard_polar_subscription
  BEFORE INSERT OR UPDATE ON c2gm.polar_subscriptions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_polar_subscription();

CREATE TABLE c2gm.billing_orders (
  polar_order_id text PRIMARY KEY CHECK (length(polar_order_id) BETWEEN 1 AND 128),
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  polar_subscription_id text REFERENCES c2gm.polar_subscriptions,
  polar_product_id text,
  status text NOT NULL CHECK (status IN ('PAID', 'PARTIALLY_REFUNDED', 'REFUNDED', 'VOID')),
  amount_cents integer NOT NULL CHECK (amount_cents >= 0),
  currency text NOT NULL DEFAULT 'usd' CHECK (currency ~ '^[a-z]{3}$'),
  refunded_cents integer NOT NULL DEFAULT 0 CHECK (refunded_cents >= 0),
  last_provider_event_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX billing_orders_account ON c2gm.billing_orders(account_id, created_at DESC);

CREATE TABLE c2gm.billing_refunds (
  polar_refund_id text PRIMARY KEY CHECK (length(polar_refund_id) BETWEEN 1 AND 128),
  polar_order_id text NOT NULL REFERENCES c2gm.billing_orders,
  status text NOT NULL CHECK (status IN ('PENDING', 'SUCCEEDED', 'FAILED', 'CANCELED')),
  amount_cents integer NOT NULL CHECK (amount_cents >= 0),
  revoked_access boolean NOT NULL DEFAULT false,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX billing_refunds_order ON c2gm.billing_refunds(polar_order_id);

CREATE TABLE c2gm.access_grants (
  grant_id c2gm.entity_id PRIMARY KEY,
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  tier text NOT NULL CHECK (tier IN ('PRO')),
  reason text NOT NULL CHECK (length(btrim(reason)) BETWEEN 1 AND 256),
  starts_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  expires_at timestamptz NOT NULL,
  revoked_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (expires_at > starts_at)
);
CREATE INDEX access_grants_active ON c2gm.access_grants(account_id, expires_at DESC) WHERE revoked_at IS NULL;

CREATE TABLE c2gm.account_entitlements (
  account_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.accounts,
  tier text NOT NULL CHECK (tier IN ('FREE', 'PRO')),
  source text NOT NULL CHECK (source IN ('FREE_DEFAULT', 'SUBSCRIPTION', 'GRACE_PERIOD', 'ACCESS_GRANT')),
  valid_until timestamptz,
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE c2gm.billing_webhook_events (
  webhook_id text PRIMARY KEY CHECK (length(webhook_id) BETWEEN 1 AND 128),
  event_type text NOT NULL CHECK (length(event_type) BETWEEN 1 AND 128),
  provider_timestamp timestamptz NOT NULL,
  payload_sha256 c2gm.sha256 NOT NULL,
  summary jsonb NOT NULL CHECK (jsonb_typeof(summary) = 'object'),
  state text NOT NULL CHECK (state IN ('RECEIVED', 'PROCESSED', 'IGNORED', 'FAILED')),
  attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
  last_error text,
  received_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  processed_at timestamptz
);

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
