ALTER TABLE c2gm.audit_jobs DROP CONSTRAINT audit_jobs_kind_check;
ALTER TABLE c2gm.audit_jobs ADD CHECK (kind IN ('INITIAL','RECOVERY','REPROCESS'));
ALTER TABLE c2gm.audit_jobs ADD COLUMN max_work_units integer NOT NULL DEFAULT 16384 CHECK (max_work_units BETWEEN 1 AND 65536);
CREATE FUNCTION c2gm.guard_lease_and_plan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.max_work_units<>OLD.max_work_units THEN RAISE EXCEPTION 'Frozen job budget' USING ERRCODE='23514'; END IF;
  IF NEW.state='RUNNING' AND (OLD.state<>'RUNNING' OR NEW.lease_owner IS DISTINCT FROM OLD.lease_owner OR NEW.lease_token<>OLD.lease_token OR NEW.attempts<>OLD.attempts) THEN
    IF NOT (NEW.lease_token=OLD.lease_token+1 AND NEW.attempts=OLD.attempts+1
       AND (OLD.state='QUEUED' OR (OLD.state='RUNNING' AND OLD.lease_until<=clock_timestamp())))
    THEN RAISE EXCEPTION 'Claim/reclaim must advance the lease epoch' USING ERRCODE='23514'; END IF;
  ELSIF NEW.state='RUNNING' AND NEW.lease_until>OLD.lease_until AND OLD.lease_until<=clock_timestamp() THEN
    RAISE EXCEPTION 'Expired lease must be reclaimed' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER lease_fencing BEFORE UPDATE ON c2gm.audit_jobs FOR EACH ROW EXECUTE FUNCTION c2gm.guard_lease_and_plan();

CREATE FUNCTION c2gm.bound_work() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs;
BEGIN
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=NEW.job_id FOR UPDATE;
  IF TG_OP='INSERT' AND (SELECT count(*) FROM c2gm.work_units WHERE job_id=NEW.job_id)>=active.max_work_units
  THEN RAISE EXCEPTION 'Work budget exceeded; report partial without grading' USING ERRCODE='23514'; END IF;
  IF TG_OP='UPDATE' AND (NEW.result,NEW.accepted_lease_token,NEW.state) IS DISTINCT FROM (OLD.result,OLD.accepted_lease_token,OLD.state)
    AND (active.state<>'RUNNING' OR active.lease_until<=clock_timestamp() OR NEW.accepted_lease_token IS DISTINCT FROM active.lease_token)
  THEN RAISE EXCEPTION 'Stale work-unit completion' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER work_bounds BEFORE INSERT OR UPDATE ON c2gm.work_units FOR EACH ROW EXECUTE FUNCTION c2gm.bound_work();

CREATE OR REPLACE FUNCTION c2gm.pin_baseline() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.status='COMPLETE' AND NOT EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=NEW.submission_id)
    AND EXISTS(SELECT FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id) WHERE j.job_id=NEW.job_id AND j.kind IN ('INITIAL','RECOVERY') AND NEW.manifest_sha256=s.manifest_sha256)
  THEN INSERT INTO c2gm.audit_baselines(submission_id,audit_id) VALUES(NEW.submission_id,NEW.audit_id); END IF;
  RETURN NEW;
END $$;
CREATE OR REPLACE FUNCTION c2gm.guard_baseline() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NOT EXISTS(SELECT FROM c2gm.audits a JOIN c2gm.audit_jobs j USING(job_id) JOIN c2gm.submissions s ON s.submission_id=a.submission_id
    WHERE a.audit_id=NEW.audit_id AND a.submission_id=NEW.submission_id AND a.status='COMPLETE'
      AND j.kind IN ('INITIAL','RECOVERY') AND a.manifest_sha256=s.manifest_sha256
      AND NOT EXISTS(SELECT FROM c2gm.audits earlier JOIN c2gm.audit_jobs ej USING(job_id)
        WHERE earlier.submission_id=a.submission_id AND earlier.status='COMPLETE' AND earlier.sequence<a.sequence
          AND ej.kind IN ('INITIAL','RECOVERY') AND earlier.manifest_sha256=s.manifest_sha256))
  THEN RAISE EXCEPTION 'Original baseline requires the frozen initial evaluator and completed operational audit' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
