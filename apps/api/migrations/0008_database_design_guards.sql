-- Forward corrections to existing foundations, not a new feature schema.
-- Ordinary index builds are for the disposable/pre-release database. A populated
-- deployment needs the separately documented lock/online-index rollout rehearsal.
ALTER TABLE c2gm.drafts ADD CONSTRAINT draft_run_identity UNIQUE(run_id,draft_id);
ALTER TABLE c2gm.drafts DROP CONSTRAINT drafts_conflict_of_fkey;
ALTER TABLE c2gm.drafts ADD CONSTRAINT draft_conflict_same_run
  FOREIGN KEY(run_id,conflict_of) REFERENCES c2gm.drafts(run_id,draft_id);

CREATE FUNCTION c2gm.guard_draft_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (NEW.draft_id,NEW.run_id,NEW.conflict_of) IS DISTINCT FROM (OLD.draft_id,OLD.run_id,OLD.conflict_of)
  THEN RAISE EXCEPTION 'Draft identity and conflict origin are frozen' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER draft_identity BEFORE UPDATE ON c2gm.drafts FOR EACH ROW EXECUTE FUNCTION c2gm.guard_draft_identity();

CREATE FUNCTION c2gm.guard_block_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (NEW.block_id,NEW.principal_id,NEW.duration_ms) IS DISTINCT FROM (OLD.block_id,OLD.principal_id,OLD.duration_ms)
    OR (OLD.closed_at IS NOT NULL AND NEW.closed_at IS DISTINCT FROM OLD.closed_at)
  THEN RAISE EXCEPTION 'Block identity, timing budget and closed barrier are frozen' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER block_identity BEFORE UPDATE ON c2gm.training_blocks FOR EACH ROW EXECUTE FUNCTION c2gm.guard_block_identity();

CREATE OR REPLACE FUNCTION c2gm.guard_run_creation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner c2gm.entity_id; block c2gm.training_blocks;
BEGIN
  SELECT owner_principal_id INTO owner FROM c2gm.positions WHERE position_id=NEW.position_id;
  IF owner IS NOT NULL AND owner<>NEW.principal_id THEN RAISE EXCEPTION 'Position belongs to another principal' USING ERRCODE='23514'; END IF;
  IF NEW.block_id IS NOT NULL THEN
    SELECT * INTO block FROM c2gm.training_blocks WHERE block_id=NEW.block_id FOR UPDATE;
    IF block.closed_at IS NOT NULL THEN RAISE EXCEPTION 'Closed blocks cannot accept new runs' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

-- Access paths already used by repositories, queue cleanup and parent lookups.
-- Existing PK/unique leading prefixes cover the other hot per-run/job queries.
CREATE INDEX audit_jobs_submission ON c2gm.audit_jobs(submission_id);
CREATE INDEX jobs_expired_lease ON c2gm.audit_jobs(lease_until,job_id) WHERE state='RUNNING';
CREATE INDEX drafts_run_updated ON c2gm.drafts(run_id,updated_at DESC,draft_id);
CREATE INDEX positions_owner ON c2gm.positions(owner_principal_id) WHERE owner_principal_id IS NOT NULL;

CREATE OR REPLACE FUNCTION c2gm.bound_work() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs;
BEGIN
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=NEW.job_id FOR UPDATE;
  -- Recheck after acquiring the lock: the earlier fixed_work_plan trigger may
  -- have observed a running job before waiting for concurrent finalization.
  IF active.state IN ('COMPLETE','PARTIAL','FAILED','CANCELLED')
  THEN RAISE EXCEPTION 'Terminal audit work is frozen' USING ERRCODE='23514'; END IF;
  IF TG_OP='INSERT' THEN
    IF NEW.state<>'PENDING' OR NEW.result IS NOT NULL OR NEW.accepted_lease_token IS NOT NULL
    THEN RAISE EXCEPTION 'New work must enter pending' USING ERRCODE='23514'; END IF;
    IF (SELECT count(*) FROM c2gm.work_units WHERE job_id=NEW.job_id)>=active.max_work_units
    THEN RAISE EXCEPTION 'Work budget exceeded; report partial without grading' USING ERRCODE='23514'; END IF;
  ELSIF (NEW.result,NEW.accepted_lease_token,NEW.state) IS DISTINCT FROM (OLD.result,OLD.accepted_lease_token,OLD.state) THEN
    IF OLD.state IN ('COMPLETE','TERMINAL')
    THEN RAISE EXCEPTION 'Accepted complete work cannot be rewritten' USING ERRCODE='23514'; END IF;
    IF active.state<>'RUNNING' OR active.lease_until<=clock_timestamp() OR NEW.accepted_lease_token IS DISTINCT FROM active.lease_token
    THEN RAISE EXCEPTION 'Stale work-unit completion' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.claim_job(worker c2gm.entity_id,lease_seconds integer)
RETURNS SETOF c2gm.audit_jobs LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds IS NULL OR lease_seconds NOT BETWEEN 1 AND 300 THEN
    RAISE EXCEPTION 'Invalid lease duration' USING ERRCODE='23514';
  END IF;
  -- Cleanup must have the same nonblocking ownership rule as claims. A bounded
  -- batch prevents one worker sweeping an arbitrary outage backlog in one call.
  WITH exhausted AS (
    SELECT job_id FROM c2gm.audit_jobs
      WHERE state='RUNNING' AND lease_until<=clock_timestamp() AND attempts>=max_attempts
      ORDER BY lease_until,job_id FOR UPDATE SKIP LOCKED LIMIT 64
  ) UPDATE c2gm.audit_jobs j SET state='FAILED',lease_owner=NULL,lease_until=NULL
      FROM exhausted e WHERE j.job_id=e.job_id;
  RETURN QUERY WITH candidate AS (
    SELECT job_id FROM c2gm.audit_jobs WHERE available_at<=clock_timestamp() AND attempts<max_attempts
      AND (state='QUEUED' OR (state='RUNNING' AND lease_until<=clock_timestamp()))
      ORDER BY available_at,created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1
  ) UPDATE c2gm.audit_jobs j SET state='RUNNING',lease_owner=worker,lease_until=clock_timestamp()+make_interval(secs=>lease_seconds),
      lease_token=j.lease_token+1,attempts=j.attempts+1
    FROM candidate c WHERE j.job_id=c.job_id RETURNING j.*;
END $$;

CREATE OR REPLACE FUNCTION c2gm.finish_audit(job c2gm.entity_id,worker c2gm.entity_id,token bigint,audit c2gm.entity_id,result_status text,faults jsonb,grade jsonb,evidence jsonb,supersedes c2gm.entity_id DEFAULT NULL)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs; target_submission c2gm.entity_id;
BEGIN
  SELECT submission_id INTO target_submission FROM c2gm.audit_jobs WHERE job_id=job;
  IF target_submission IS NULL THEN RETURN false; END IF;
  -- Match guard_audit: submission first, then job, then work. Do not invert this
  -- order when adding recovery publication or direct maintenance transactions.
  PERFORM 1 FROM c2gm.submissions WHERE submission_id=target_submission FOR UPDATE;
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=job FOR UPDATE;
  IF active.job_id IS NULL OR active.state<>'RUNNING' OR active.lease_owner<>worker OR active.lease_token<>token OR active.lease_until<=clock_timestamp() THEN RETURN false; END IF;
  INSERT INTO c2gm.audits(audit_id,job_id,submission_id,manifest_sha256,input_sha256,status,faults,grade,evidence,lease_token,supersedes_audit_id)
    VALUES(audit,job,active.submission_id,active.manifest_sha256,active.input_sha256,result_status,faults,grade,evidence,token,supersedes);
  UPDATE c2gm.audit_jobs SET state=result_status,lease_owner=NULL,lease_until=NULL WHERE job_id=job;
  RETURN true;
END $$;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
