-- Account foundation (T-037-02..09), rate limiting, set-aside handoffs, export & erasure registry tables.

CREATE TABLE c2gm.rate_limit_buckets (
  bucket_key text PRIMARY KEY CHECK (length(bucket_key) BETWEEN 1 AND 256),
  window_start timestamptz NOT NULL,
  hits integer NOT NULL CHECK (hits >= 0)
);
CREATE INDEX rate_limit_buckets_window ON c2gm.rate_limit_buckets(window_start);

CREATE FUNCTION c2gm.consume_rate_limit(
  p_bucket text,
  p_window_seconds integer,
  p_limit integer
) RETURNS TABLE(allowed boolean, remaining integer, reset_after_seconds integer)
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  now_ts timestamptz := clock_timestamp();
  row_out c2gm.rate_limit_buckets;
  reset_secs integer;
BEGIN
  IF p_window_seconds IS NULL OR p_window_seconds < 1 OR p_limit IS NULL OR p_limit < 1 THEN
    RAISE EXCEPTION 'Invalid rate-limit configuration' USING ERRCODE = '23514';
  END IF;

  INSERT INTO c2gm.rate_limit_buckets(bucket_key, window_start, hits)
  VALUES (p_bucket, now_ts, 1)
  ON CONFLICT (bucket_key) DO UPDATE SET
    window_start = CASE
      WHEN c2gm.rate_limit_buckets.window_start + make_interval(secs => p_window_seconds) <= now_ts
      THEN now_ts
      ELSE c2gm.rate_limit_buckets.window_start
    END,
    hits = CASE
      WHEN c2gm.rate_limit_buckets.window_start + make_interval(secs => p_window_seconds) <= now_ts
      THEN 1
      ELSE LEAST(c2gm.rate_limit_buckets.hits + 1, p_limit + 1)
    END
  RETURNING * INTO row_out;

  reset_secs := GREATEST(
    1,
    ceil(extract(epoch FROM (row_out.window_start + make_interval(secs => p_window_seconds) - now_ts)))::integer
  );

  RETURN QUERY SELECT
    (row_out.hits <= p_limit),
    GREATEST(0, p_limit - row_out.hits),
    reset_secs;
END $$;

ALTER TABLE c2gm.principals ADD COLUMN retention_hold_at timestamptz;
ALTER TABLE c2gm.principals
  ADD CONSTRAINT principals_retention_hold_valid CHECK (
    retention_hold_at IS NULL OR (kind = 'GUEST' AND erased_at IS NULL)
  );

ALTER TABLE c2gm.credentials
  ADD COLUMN scope text NOT NULL DEFAULT 'GUEST' CHECK (scope IN ('GUEST', 'PARKED'));
CREATE INDEX credentials_principal_scope
  ON c2gm.credentials(principal_id, scope)
  WHERE revoked_at IS NULL;

CREATE OR REPLACE FUNCTION c2gm.apply_erasure_marker() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  UPDATE c2gm.principals
  SET erased_at = NEW.erased_at,
      retention_hold_at = NULL
  WHERE principal_id = NEW.principal_id;

  UPDATE c2gm.credentials
  SET revoked_at = NEW.erased_at
  WHERE principal_id = NEW.principal_id AND revoked_at IS NULL;

  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_submission() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE previous c2gm.submissions; first_id c2gm.entity_id;
BEGIN
  PERFORM 1 FROM c2gm.runs WHERE run_id = NEW.run_id FOR UPDATE;
  IF EXISTS(
    SELECT FROM c2gm.principals
    WHERE principal_id = NEW.principal_id
      AND (erased_at IS NOT NULL OR (expires_at IS NOT NULL AND expires_at <= clock_timestamp() AND retention_hold_at IS NULL))
  ) OR EXISTS(
    SELECT FROM c2gm.erasure_tombstones WHERE principal_id = NEW.principal_id
  ) OR EXISTS(
    SELECT FROM c2gm.account_principals ap
    JOIN c2gm.accounts a USING(account_id)
    WHERE ap.principal_id = NEW.principal_id AND a.erased_at IS NOT NULL
  ) THEN
    RAISE EXCEPTION 'Expired or erased principal' USING ERRCODE = '23514';
  END IF;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = NEW.run_id) THEN
    RAISE EXCEPTION 'Run already resolved' USING ERRCODE = '23514';
  END IF;
  SELECT submission_id INTO first_id FROM c2gm.submissions WHERE run_id = NEW.run_id AND attempt_index = 1;
  IF NEW.attempt_index = 1 THEN
    IF first_id IS NOT NULL THEN
      RAISE EXCEPTION 'First submission already exists' USING ERRCODE = '23514';
    END IF;
  ELSE
    SELECT * INTO previous FROM c2gm.submissions WHERE submission_id = NEW.previous_submission_id AND run_id = NEW.run_id;
    IF previous.submission_id IS NULL OR previous.attempt_index <> NEW.attempt_index - 1 OR first_id <> NEW.initial_submission_id
      OR EXISTS(SELECT FROM c2gm.submissions WHERE run_id = NEW.run_id AND attempt_index >= NEW.attempt_index)
    THEN
      RAISE EXCEPTION 'Broken attempt chain' USING ERRCODE = '23514';
    END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE TABLE c2gm.accounts (
  account_id c2gm.entity_id PRIMARY KEY,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  erased_at timestamptz
);

CREATE FUNCTION c2gm.no_account_resurrection() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF OLD.erased_at IS NOT NULL AND NEW.erased_at IS DISTINCT FROM OLD.erased_at THEN
    RAISE EXCEPTION 'Erased account cannot be resurrected' USING ERRCODE = '23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER erased_account_is_final
  BEFORE UPDATE ON c2gm.accounts
  FOR EACH ROW EXECUTE FUNCTION c2gm.no_account_resurrection();

CREATE TABLE c2gm.auth_subjects (
  provider text NOT NULL CHECK (provider IN ('MAGIC_LINK', 'GOOGLE_OIDC', 'TEST')),
  subject text NOT NULL CHECK (length(subject) BETWEEN 1 AND 256),
  subject_sha256 c2gm.sha256 NOT NULL,
  email_normalized text CHECK (email_normalized IS NULL OR length(email_normalized) BETWEEN 3 AND 320),
  email_verified boolean NOT NULL DEFAULT false,
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (provider, subject)
);
CREATE INDEX auth_subjects_account ON c2gm.auth_subjects(account_id);
CREATE INDEX auth_subjects_subject_hash ON c2gm.auth_subjects(subject_sha256);

CREATE TABLE c2gm.account_principals (
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  principal_id c2gm.entity_id NOT NULL UNIQUE REFERENCES c2gm.principals,
  role text NOT NULL CHECK (role IN ('PRIMARY', 'CLAIMED')),
  claimed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (account_id, principal_id)
);
CREATE UNIQUE INDEX account_principals_one_primary
  ON c2gm.account_principals(account_id)
  WHERE role = 'PRIMARY';

CREATE FUNCTION c2gm.guard_account_principal_link() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF EXISTS (SELECT FROM c2gm.accounts WHERE account_id = NEW.account_id AND erased_at IS NOT NULL) THEN
    RAISE EXCEPTION 'Cannot link principal to an erased account' USING ERRCODE = '23514';
  END IF;
  IF EXISTS (SELECT FROM c2gm.principals WHERE principal_id = NEW.principal_id AND erased_at IS NOT NULL)
    OR EXISTS (SELECT FROM c2gm.erasure_tombstones WHERE principal_id = NEW.principal_id)
  THEN
    RAISE EXCEPTION 'Cannot link erased principal to an account' USING ERRCODE = '23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER guard_account_principal_link
  BEFORE INSERT OR UPDATE ON c2gm.account_principals
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_account_principal_link();

CREATE TABLE c2gm.sessions (
  session_sha256 c2gm.sha256 PRIMARY KEY,
  account_id c2gm.entity_id NOT NULL REFERENCES c2gm.accounts,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  expires_at timestamptz NOT NULL,
  last_seen_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  revoked_at timestamptz,
  CHECK (expires_at > created_at)
);
CREATE INDEX sessions_active_account
  ON c2gm.sessions(account_id)
  WHERE revoked_at IS NULL;

CREATE TABLE c2gm.sign_in_challenges (
  state_sha256 c2gm.sha256 PRIMARY KEY,
  provider text NOT NULL CHECK (provider IN ('MAGIC_LINK', 'GOOGLE_OIDC', 'TEST')),
  transport text NOT NULL CHECK (transport IN ('cookie', 'bearer')),
  subject_sha256 c2gm.sha256,
  code_verifier text,
  nonce_sha256 c2gm.sha256,
  redirect_path text,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  expires_at timestamptz NOT NULL,
  consumed_at timestamptz,
  CHECK (expires_at > created_at)
);
CREATE INDEX sign_in_challenges_subject_hash
  ON c2gm.sign_in_challenges(subject_sha256)
  WHERE subject_sha256 IS NOT NULL;

CREATE TABLE c2gm.email_magic_tokens (
  token_sha256 c2gm.sha256 PRIMARY KEY,
  state_sha256 c2gm.sha256 REFERENCES c2gm.sign_in_challenges,
  subject_sha256 c2gm.sha256 NOT NULL,
  email_normalized text NOT NULL CHECK (length(email_normalized) BETWEEN 3 AND 320),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  expires_at timestamptz NOT NULL,
  consumed_at timestamptz,
  CHECK (expires_at > created_at)
);
CREATE INDEX email_magic_tokens_subject_hash ON c2gm.email_magic_tokens(subject_sha256, created_at);

CREATE TABLE c2gm.sign_in_throttle (
  throttle_key text PRIMARY KEY CHECK (length(throttle_key) BETWEEN 1 AND 320),
  window_start timestamptz NOT NULL,
  failures integer NOT NULL CHECK (failures >= 0),
  locked_until timestamptz
);

CREATE TABLE c2gm.guest_handoffs (
  handoff_id c2gm.entity_id PRIMARY KEY,
  kind text NOT NULL CHECK (kind IN ('SET_ASIDE', 'SIGN_OUT_RESTORE')),
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  initiating_session_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.sessions(session_sha256),
  source_credential_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.credentials(credential_sha256),
  proof_sha256 c2gm.sha256 NOT NULL UNIQUE,
  state text NOT NULL CHECK (state IN ('PREPARED', 'COMMITTED')),
  sealed_prepared_proof bytea NOT NULL,
  prepared_nonce bytea NOT NULL,
  replacement_credential_sha256 c2gm.sha256 REFERENCES c2gm.credentials(credential_sha256),
  sealed_replay bytea,
  replay_nonce bytea,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  retry_expires_at timestamptz NOT NULL,
  UNIQUE (kind, source_credential_sha256),
  CHECK (retry_expires_at > created_at)
);
CREATE INDEX guest_handoffs_principal ON c2gm.guest_handoffs(principal_id);
CREATE INDEX guest_handoffs_session ON c2gm.guest_handoffs(initiating_session_sha256);

CREATE FUNCTION c2gm.promote_guest(p_principal c2gm.entity_id, p_account c2gm.entity_id)
RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  acc c2gm.accounts;
  princ c2gm.principals;
BEGIN
  SELECT * INTO acc FROM c2gm.accounts WHERE account_id = p_account FOR UPDATE;
  IF NOT FOUND OR acc.erased_at IS NOT NULL THEN
    RAISE EXCEPTION 'Account is unavailable or erased' USING ERRCODE = '23514';
  END IF;

  SELECT * INTO princ FROM c2gm.principals WHERE principal_id = p_principal FOR UPDATE;
  IF NOT FOUND
    OR princ.erased_at IS NOT NULL
    OR EXISTS (SELECT FROM c2gm.erasure_tombstones WHERE principal_id = p_principal)
    OR (princ.expires_at IS NOT NULL AND princ.expires_at <= clock_timestamp() AND princ.retention_hold_at IS NULL)
  THEN
    RAISE EXCEPTION 'Principal cannot be promoted' USING ERRCODE = '23514';
  END IF;

  INSERT INTO c2gm.account_principals(account_id, principal_id, role)
  VALUES (p_account, p_principal, 'PRIMARY');

  UPDATE c2gm.principals
  SET kind = 'ACCOUNT',
      expires_at = NULL,
      retention_hold_at = NULL
  WHERE principal_id = p_principal;

  UPDATE c2gm.credentials
  SET revoked_at = clock_timestamp()
  WHERE principal_id = p_principal AND revoked_at IS NULL;
END $$;

CREATE FUNCTION c2gm.claim_guest(p_principal c2gm.entity_id, p_account c2gm.entity_id)
RETURNS integer LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  acc c2gm.accounts;
  princ c2gm.principals;
  unresolved_count integer;
BEGIN
  SELECT * INTO acc FROM c2gm.accounts WHERE account_id = p_account FOR UPDATE;
  IF NOT FOUND OR acc.erased_at IS NOT NULL THEN
    RAISE EXCEPTION 'Account is unavailable or erased' USING ERRCODE = '23514';
  END IF;

  IF NOT EXISTS (
    SELECT FROM c2gm.account_principals WHERE account_id = p_account AND role = 'PRIMARY'
  ) THEN
    RAISE EXCEPTION 'Account requires a primary principal before claiming' USING ERRCODE = '23514';
  END IF;

  SELECT * INTO princ FROM c2gm.principals WHERE principal_id = p_principal FOR UPDATE;
  IF NOT FOUND
    OR princ.erased_at IS NOT NULL
    OR EXISTS (SELECT FROM c2gm.erasure_tombstones WHERE principal_id = p_principal)
    OR (princ.expires_at IS NOT NULL AND princ.expires_at <= clock_timestamp() AND princ.retention_hold_at IS NULL)
  THEN
    RAISE EXCEPTION 'Principal cannot be claimed' USING ERRCODE = '23514';
  END IF;

  INSERT INTO c2gm.account_principals(account_id, principal_id, role)
  VALUES (p_account, p_principal, 'CLAIMED');

  UPDATE c2gm.principals
  SET kind = 'ACCOUNT',
      expires_at = NULL,
      retention_hold_at = NULL
  WHERE principal_id = p_principal;

  UPDATE c2gm.credentials
  SET revoked_at = clock_timestamp()
  WHERE principal_id = p_principal AND revoked_at IS NULL;

  SELECT count(*)::integer INTO unresolved_count
  FROM c2gm.runs r
  WHERE r.principal_id = p_principal
    AND NOT EXISTS (SELECT FROM c2gm.resolutions res WHERE res.run_id = r.run_id);

  RETURN unresolved_count;
END $$;

CREATE OR REPLACE FUNCTION c2gm.principal_scope(p c2gm.entity_id)
RETURNS SETOF c2gm.entity_id LANGUAGE sql STABLE SET search_path = pg_catalog, c2gm, public AS $$
  SELECT ap2.principal_id
  FROM c2gm.account_principals ap1
  JOIN c2gm.account_principals ap2 ON ap2.account_id = ap1.account_id
  JOIN c2gm.accounts a ON a.account_id = ap1.account_id
  WHERE ap1.principal_id = p AND a.erased_at IS NULL
  UNION
  SELECT p
$$;

CREATE TABLE c2gm.export_jobs (
  export_id c2gm.entity_id PRIMARY KEY,
  owner_kind text NOT NULL CHECK (owner_kind IN ('ACCOUNT', 'GUEST')),
  owner_id c2gm.entity_id NOT NULL,
  acting_principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  state text NOT NULL CHECK (state IN ('QUEUED', 'READY', 'DOWNLOADED', 'EXPIRED', 'FAILED')),
  manifest jsonb,
  archive jsonb,
  error_code text,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  expires_at timestamptz NOT NULL,
  downloaded_at timestamptz,
  CHECK (expires_at > created_at)
);
CREATE INDEX export_jobs_owner ON c2gm.export_jobs(owner_kind, owner_id, created_at DESC);
CREATE INDEX export_jobs_principal ON c2gm.export_jobs(acting_principal_id);

CREATE TABLE c2gm.erasure_jobs (
  erasure_id c2gm.entity_id PRIMARY KEY,
  owner_kind text NOT NULL CHECK (owner_kind IN ('ACCOUNT', 'GUEST')),
  owner_id c2gm.entity_id NOT NULL,
  target_account_id c2gm.entity_id REFERENCES c2gm.accounts,
  target_principals jsonb NOT NULL CHECK (c2gm.valid_identity_array(target_principals)),
  state text NOT NULL CHECK (state IN ('PENDING_DELETE', 'RUNNING', 'COMPLETE', 'FAILED')),
  completed_tables jsonb NOT NULL DEFAULT '[]'::jsonb,
  last_error text,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  started_at timestamptz,
  completed_at timestamptz
);
CREATE INDEX erasure_jobs_state ON c2gm.erasure_jobs(state, created_at);

CREATE TABLE c2gm.erasure_ledger (
  ledger_id c2gm.entity_id PRIMARY KEY,
  erasure_id c2gm.entity_id NOT NULL,
  owner_kind text NOT NULL CHECK (owner_kind IN ('ACCOUNT', 'GUEST')),
  owner_id c2gm.entity_id NOT NULL,
  target_account_id c2gm.entity_id,
  target_principals jsonb NOT NULL CHECK (c2gm.valid_identity_array(target_principals)),
  erased_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.erasure_ledger
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
