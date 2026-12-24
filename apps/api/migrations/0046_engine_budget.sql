CREATE TABLE c2gm.engine_budget (
  day date PRIMARY KEY,
  units_used bigint NOT NULL CHECK (units_used >= 0)
);

ALTER TABLE c2gm.audit_jobs
  ADD COLUMN IF NOT EXISTS last_error text;

CREATE OR REPLACE VIEW c2gm.job_progress AS
SELECT
  j.job_id,
  s.run_id,
  s.principal_id,
  CASE
    WHEN j.state = 'QUEUED' AND j.last_error = 'WAITING_FOR_BUDGET' THEN 'WAITING_FOR_BUDGET'
    ELSE j.state
  END AS state,
  j.created_at
FROM c2gm.audit_jobs j
JOIN c2gm.submissions s USING (submission_id);

CREATE OR REPLACE FUNCTION c2gm.claim_job(worker c2gm.entity_id, lease_seconds integer)
RETURNS SETOF c2gm.audit_jobs LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds IS NULL OR lease_seconds NOT BETWEEN 1 AND 300 THEN
    RAISE EXCEPTION 'Invalid lease duration' USING ERRCODE='23514';
  END IF;
  RETURN QUERY WITH candidate AS (
    SELECT job_id FROM c2gm.audit_jobs queued
    WHERE available_at <= clock_timestamp()
      AND attempts < max_attempts
      AND (state = 'QUEUED' OR (state = 'RUNNING' AND lease_until <= clock_timestamp()))
      AND EXISTS (
        SELECT FROM c2gm.submissions s
        JOIN c2gm.principals p USING (principal_id)
        WHERE s.submission_id = queued.submission_id
          AND p.erased_at IS NULL
          AND (p.expires_at IS NULL OR p.expires_at > clock_timestamp())
          AND NOT EXISTS (SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id = p.principal_id)
      )
    ORDER BY available_at, created_at, job_id
    FOR UPDATE SKIP LOCKED
    LIMIT 1
  ) UPDATE c2gm.audit_jobs j
    SET state = 'RUNNING',
        lease_owner = worker,
        lease_until = clock_timestamp() + make_interval(secs => lease_seconds),
        lease_token = j.lease_token + 1,
        attempts = j.attempts + 1,
        last_error = NULL
    FROM candidate c
    WHERE j.job_id = c.job_id
    RETURNING j.*;
END $$;

CREATE OR REPLACE FUNCTION c2gm.defer_job_for_budget(
  job c2gm.entity_id,
  worker c2gm.entity_id,
  token bigint,
  retry_delay_seconds integer DEFAULT 60
) RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  IF retry_delay_seconds IS NULL OR retry_delay_seconds < 0 THEN
    RETURN false;
  END IF;
  UPDATE c2gm.audit_jobs
  SET state = 'QUEUED',
      lease_owner = NULL,
      lease_until = NULL,
      attempts = GREATEST(0, attempts - 1),
      available_at = clock_timestamp() + make_interval(secs => retry_delay_seconds),
      last_error = 'WAITING_FOR_BUDGET'
  WHERE job_id = job
    AND state = 'RUNNING'
    AND lease_owner = worker
    AND lease_token = token
    AND lease_until > clock_timestamp();
  RETURN FOUND;
END $$;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
