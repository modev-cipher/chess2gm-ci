DO $$
DECLARE matches name[];
BEGIN
  SELECT array_agg(conname) INTO matches FROM pg_constraint
  WHERE conrelid = 'c2gm.work_units'::regclass AND contype = 'c'
    AND pg_get_constraintdef(oid) LIKE '%ENTERED_NODE%'
    AND pg_get_constraintdef(oid) LIKE '%COVERAGE_PLAN%';
  IF cardinality(matches) IS DISTINCT FROM 1 THEN
    RAISE EXCEPTION 'Expected one work unit kind constraint';
  END IF;
  EXECUTE format('ALTER TABLE c2gm.work_units DROP CONSTRAINT %I', matches[1]);
END $$;

ALTER TABLE c2gm.work_units ADD CONSTRAINT work_units_kind_check
  CHECK (kind IN ('ENTERED_NODE','REQUIRED_REPLY','RUBRIC','HUMAN_POLICY','COVERAGE_PLAN','KEY_GRADE'));

CREATE FUNCTION c2gm.complete_inline_audit(
  job c2gm.entity_id,
  audit c2gm.entity_id,
  plan_sha256 c2gm.sha256,
  unit_payload jsonb,
  faults jsonb,
  grade jsonb,
  evidence jsonb
) RETURNS boolean
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  active c2gm.audit_jobs;
  job_xmin xid;
  unit c2gm.work_units;
  result_status text;
BEGIN
  PERFORM 1
  FROM c2gm.submissions s
  JOIN c2gm.audit_jobs j USING(submission_id)
  WHERE j.job_id = job
  FOR UPDATE OF s;
  IF NOT FOUND THEN
    RETURN false;
  END IF;

  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id = job FOR UPDATE;
  SELECT xmin INTO job_xmin FROM c2gm.audit_jobs WHERE job_id = job;
  IF active.job_id IS NULL
    OR active.state <> 'QUEUED'
    OR active.lease_token <> 0
    OR active.attempts <> 0
    OR active.max_work_units <> 1
    OR active.sealed_plan_eligible IS NOT TRUE
    OR pg_catalog.pg_current_xact_id_if_assigned() IS NULL
    OR job_xmin::text::bigint <> (pg_catalog.pg_current_xact_id()::text::bigint & 4294967295::bigint)
  THEN
    RAISE EXCEPTION 'Inline audit requires a queued job created in the current transaction' USING ERRCODE = '23514';
  END IF;

  SELECT * INTO unit FROM c2gm.work_units WHERE job_id = job FOR UPDATE;
  IF NOT FOUND
    OR unit.kind <> 'KEY_GRADE'
    OR unit.state <> 'PENDING'
    OR unit.required IS NOT TRUE
    OR (SELECT count(*) FROM c2gm.work_units WHERE job_id = job) <> 1
  THEN
    RAISE EXCEPTION 'Inline audit requires a single pending KEY_GRADE unit' USING ERRCODE = '23514';
  END IF;

  UPDATE c2gm.audit_jobs
  SET state = 'RUNNING',
      lease_owner = 'inline',
      lease_until = clock_timestamp() + interval '30 seconds',
      lease_token = 1,
      attempts = 1
  WHERE job_id = job;

  IF NOT c2gm.seal_plan(job, 'inline', 1, plan_sha256) THEN
    RAISE EXCEPTION 'Inline plan seal rejected' USING ERRCODE = '23514';
  END IF;

  UPDATE c2gm.work_units
  SET state = 'COMPLETE',
      accepted_lease_token = 1,
      result = unit_payload
  WHERE work_unit_id = unit.work_unit_id;

  result_status := CASE WHEN grade IS NULL THEN 'PARTIAL' ELSE 'COMPLETE' END;
  RETURN c2gm.finish_audit(job, 'inline', 1, audit, result_status, faults, grade, evidence, NULL);
END $$;

ALTER TABLE c2gm.outcome_records
  ADD COLUMN client_response_ms bigint CHECK (client_response_ms IS NULL OR client_response_ms >= 0),
  ADD COLUMN server_interval_ms bigint CHECK (server_interval_ms IS NULL OR server_interval_ms >= 0),
  ADD COLUMN response_time_usable boolean;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
