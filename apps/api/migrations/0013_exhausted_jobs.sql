CREATE OR REPLACE FUNCTION c2gm.claim_job(worker c2gm.entity_id,lease_seconds integer)
RETURNS SETOF c2gm.audit_jobs LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds IS NULL OR lease_seconds NOT BETWEEN 1 AND 300 THEN
    RAISE EXCEPTION 'Invalid lease duration' USING ERRCODE='23514';
  END IF;
  RETURN QUERY WITH candidate AS (
    SELECT job_id FROM c2gm.audit_jobs WHERE available_at<=clock_timestamp() AND attempts<max_attempts
      AND (state='QUEUED' OR (state='RUNNING' AND lease_until<=clock_timestamp()))
      ORDER BY available_at,created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1
  ) UPDATE c2gm.audit_jobs j SET state='RUNNING',lease_owner=worker,lease_until=clock_timestamp()+make_interval(secs=>lease_seconds),
      lease_token=j.lease_token+1,attempts=j.attempts+1
    FROM candidate c WHERE j.job_id=c.job_id RETURNING j.*;
END $$;

CREATE FUNCTION c2gm.end_exhausted_job(target_job c2gm.entity_id)
RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  WITH exhausted AS (
    SELECT job_id FROM c2gm.audit_jobs
    WHERE job_id=target_job AND state='RUNNING' AND lease_until<=clock_timestamp() AND attempts>=max_attempts
    FOR UPDATE SKIP LOCKED
  ) UPDATE c2gm.audit_jobs j SET state='FAILED',lease_owner=NULL,lease_until=NULL
  FROM exhausted e WHERE j.job_id=e.job_id;
  RETURN FOUND;
END $$;

CREATE VIEW c2gm.recoverable_audit_runs AS
SELECT r.run_id,s.submission_id
FROM c2gm.runs r
CROSS JOIN LATERAL (
  SELECT submission_id FROM c2gm.submissions WHERE run_id=r.run_id ORDER BY attempt_index DESC LIMIT 1
) s
WHERE r.state='AUDITING'
AND NOT EXISTS(SELECT FROM c2gm.resolutions x WHERE x.run_id=r.run_id)
AND NOT EXISTS(SELECT FROM c2gm.audit_baselines b WHERE b.submission_id=s.submission_id)
AND NOT EXISTS(SELECT FROM c2gm.audit_jobs j WHERE j.submission_id=s.submission_id AND j.state IN ('QUEUED','RUNNING'));

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
