ALTER TABLE c2gm.audit_jobs
  ADD COLUMN plan_sha256 c2gm.sha256,
  ADD COLUMN plan_sealed_at timestamptz,
  ADD COLUMN required_units integer,
  ADD COLUMN sealed_plan_eligible boolean;

-- Set the default separately so existing jobs keep their legacy eligibility.
ALTER TABLE c2gm.audit_jobs ALTER COLUMN sealed_plan_eligible SET DEFAULT true;
ALTER TABLE c2gm.audit_jobs ADD CONSTRAINT audit_job_plan_shape CHECK (
  (plan_sha256 IS NULL AND plan_sealed_at IS NULL AND required_units IS NULL)
  OR (sealed_plan_eligible IS TRUE AND plan_sha256 IS NOT NULL AND plan_sealed_at IS NOT NULL
      AND required_units IS NOT NULL AND required_units BETWEEN 0 AND max_work_units)
);

DO $$
DECLARE matches name[];
BEGIN
  SELECT array_agg(conname) INTO matches FROM pg_constraint
  WHERE conrelid = 'c2gm.work_units'::regclass AND contype = 'c'
    AND pg_get_constraintdef(oid) LIKE '%ENTERED_NODE%'
    AND pg_get_constraintdef(oid) LIKE '%REQUIRED_REPLY%'
    AND pg_get_constraintdef(oid) LIKE '%HUMAN_POLICY%';
  IF cardinality(matches) IS DISTINCT FROM 1 THEN
    RAISE EXCEPTION 'Expected one work unit kind constraint';
  END IF;
  EXECUTE format('ALTER TABLE c2gm.work_units DROP CONSTRAINT %I', matches[1]);
END $$;

ALTER TABLE c2gm.work_units ADD CONSTRAINT work_units_kind_check
  CHECK (kind IN ('ENTERED_NODE','REQUIRED_REPLY','RUBRIC','HUMAN_POLICY','COVERAGE_PLAN'));

CREATE FUNCTION c2gm.seal_plan(target_job c2gm.entity_id, worker c2gm.entity_id, token bigint, digest c2gm.sha256)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs; expected_units integer;
BEGIN
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=target_job FOR UPDATE;
  IF NOT FOUND OR active.sealed_plan_eligible IS NOT TRUE OR active.state<>'RUNNING'
    OR active.lease_owner IS DISTINCT FROM worker OR active.lease_token IS DISTINCT FROM token
    OR active.lease_until<=clock_timestamp() OR active.plan_sealed_at IS NOT NULL OR digest IS NULL
  THEN RETURN false; END IF;

  SELECT count(*) INTO expected_units FROM c2gm.work_units WHERE job_id=target_job AND required;
  UPDATE c2gm.audit_jobs SET plan_sha256=digest, plan_sealed_at=clock_timestamp(), required_units=expected_units
  WHERE job_id=target_job AND lease_until>clock_timestamp();
  RETURN FOUND;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_lease_and_plan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.max_work_units<>OLD.max_work_units THEN RAISE EXCEPTION 'Frozen job budget' USING ERRCODE='23514'; END IF;
  IF NEW.sealed_plan_eligible IS DISTINCT FROM OLD.sealed_plan_eligible
    OR (OLD.plan_sealed_at IS NOT NULL
      AND (NEW.plan_sha256,NEW.plan_sealed_at,NEW.required_units) IS DISTINCT FROM
          (OLD.plan_sha256,OLD.plan_sealed_at,OLD.required_units))
  THEN RAISE EXCEPTION 'Frozen work plan' USING ERRCODE='23514'; END IF;
  IF NEW.state='RUNNING' AND (OLD.state<>'RUNNING' OR NEW.lease_owner IS DISTINCT FROM OLD.lease_owner OR NEW.lease_token<>OLD.lease_token OR NEW.attempts<>OLD.attempts) THEN
    IF NOT (NEW.lease_token=OLD.lease_token+1 AND NEW.attempts=OLD.attempts+1
       AND (OLD.state='QUEUED' OR (OLD.state='RUNNING' AND OLD.lease_until<=clock_timestamp())))
    THEN RAISE EXCEPTION 'Claim/reclaim must advance the lease epoch' USING ERRCODE='23514'; END IF;
  ELSIF NEW.state='RUNNING' AND NEW.lease_until>OLD.lease_until AND OLD.lease_until<=clock_timestamp() THEN
    RAISE EXCEPTION 'Expired lease must be reclaimed' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.bound_work() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs;
BEGIN
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=NEW.job_id FOR UPDATE;
  IF active.state IN ('COMPLETE','PARTIAL','FAILED','CANCELLED')
  THEN RAISE EXCEPTION 'Terminal audit work is frozen' USING ERRCODE='23514'; END IF;
  IF TG_OP='INSERT' THEN
    IF NEW.state<>'PENDING' OR NEW.result IS NOT NULL OR NEW.accepted_lease_token IS NOT NULL
    THEN RAISE EXCEPTION 'New work must enter pending' USING ERRCODE='23514'; END IF;
    IF NEW.required AND active.plan_sealed_at IS NOT NULL
    THEN RAISE EXCEPTION 'Cannot add required work to a sealed plan' USING ERRCODE='23514'; END IF;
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

CREATE OR REPLACE FUNCTION c2gm.guard_audit() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE job c2gm.audit_jobs; required_count integer; covered boolean;
BEGIN
  PERFORM 1 FROM c2gm.submissions WHERE submission_id=NEW.submission_id FOR UPDATE;
  SELECT * INTO job FROM c2gm.audit_jobs WHERE job_id=NEW.job_id FOR UPDATE;
  IF job.job_id IS NULL OR job.state<>'RUNNING' OR job.lease_token<>NEW.lease_token OR job.lease_until<=clock_timestamp()
    OR NEW.input_sha256<>job.input_sha256 OR NEW.manifest_sha256<>job.manifest_sha256
  THEN RAISE EXCEPTION 'Stale or mismatched audit completion' USING ERRCODE='23514'; END IF;
  IF NEW.status='COMPLETE' THEN
    IF job.plan_sealed_at IS NULL
    THEN RAISE EXCEPTION 'A complete audit requires a sealed work plan' USING ERRCODE='23514'; END IF;
    SELECT count(*), bool_and(state IN ('COMPLETE','TERMINAL')) INTO required_count, covered
      FROM c2gm.work_units WHERE job_id=NEW.job_id AND required;
    IF required_count=0 OR required_count<>job.required_units OR covered IS NOT TRUE
    THEN RAISE EXCEPTION 'Required audit coverage incomplete' USING ERRCODE='23514'; END IF;
  END IF;
  IF EXISTS(SELECT FROM jsonb_array_elements(NEW.faults) f WHERE NOT COALESCE(length(f->>'faultId') BETWEEN 1 AND 128 AND length(f->>'code')>0 AND f->>'code'<>'NONE_SOUND' AND length(f->>'nodeId')>0,false))
    OR (SELECT count(*)<>count(DISTINCT f->>'faultId') FROM jsonb_array_elements(NEW.faults) f)
  THEN RAISE EXCEPTION 'Ambiguous fault identity' USING ERRCODE='23514'; END IF;
  NEW.sequence := nextval(pg_get_serial_sequence('c2gm.audits','sequence'));
  RETURN NEW;
END $$;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
