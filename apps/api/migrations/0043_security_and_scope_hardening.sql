-- Hardens PL/pgSQL search_path across legacy functions, enforces global lock order in complete_inline_audit,
-- and allows claimed accounts to start runs on personal positions owned within their principal_scope.

DO $$
DECLARE
  fn record;
BEGIN
  FOR fn IN
    SELECT pg_catalog.format(
             '%I.%I(%s)',
             n.nspname,
             p.proname,
             pg_catalog.pg_get_function_identity_arguments(p.oid)
           ) AS sig,
           p.prokind
    FROM pg_catalog.pg_proc p
    JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
    WHERE n.nspname = 'c2gm'
      AND p.prokind IN ('f', 'p')
      AND (
        p.proconfig IS NULL
        OR NOT EXISTS (
          SELECT 1
          FROM pg_catalog.unnest(p.proconfig) AS cfg
          WHERE cfg LIKE 'search_path=%'
        )
      )
  LOOP
    IF fn.prokind = 'p' THEN
      EXECUTE 'ALTER PROCEDURE ' || fn.sig || ' SET search_path = pg_catalog, c2gm, public';
    ELSE
      EXECUTE 'ALTER FUNCTION ' || fn.sig || ' SET search_path = pg_catalog, c2gm, public';
    END IF;
  END LOOP;
END;
$$;

CREATE OR REPLACE FUNCTION c2gm.guard_run_creation() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  owner c2gm.entity_id;
  block c2gm.training_blocks;
BEGIN
  SELECT owner_principal_id INTO owner FROM c2gm.positions WHERE position_id = NEW.position_id;
  IF owner IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM c2gm.principal_scope(NEW.principal_id) AS s WHERE s = owner
  ) THEN
    RAISE EXCEPTION 'Position belongs to another principal' USING ERRCODE = '23514';
  END IF;

  IF NEW.block_id IS NULL THEN
    IF NEW.drill = 'TIMED_MIXED_BLOCK' THEN
      RAISE EXCEPTION 'Timed-block drill requires a timed block' USING ERRCODE = '23514';
    END IF;
    IF NEW.purpose = 'BENCHMARK' THEN
      RAISE EXCEPTION 'Benchmark runs require a benchmark session block' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
  END IF;

  SELECT * INTO block FROM c2gm.training_blocks WHERE block_id = NEW.block_id FOR UPDATE;
  IF block.closed_at IS NOT NULL THEN
    RAISE EXCEPTION 'Closed blocks cannot accept new runs' USING ERRCODE = '23514';
  END IF;

  IF block.kind = 'TIMED_BLOCK' THEN
    IF NEW.drill <> 'TIMED_MIXED_BLOCK' OR NEW.purpose = 'BENCHMARK' THEN
      RAISE EXCEPTION 'Timed block requires TIMED_MIXED_BLOCK drill and non-benchmark purpose'
        USING ERRCODE = '23514';
    END IF;
  ELSIF block.kind = 'BENCHMARK' THEN
    IF NEW.purpose IS DISTINCT FROM 'BENCHMARK' OR NEW.drill = 'TIMED_MIXED_BLOCK' THEN
      RAISE EXCEPTION 'Benchmark block requires purpose BENCHMARK and item drill'
        USING ERRCODE = '23514';
    END IF;
  END IF;

  RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION c2gm.complete_inline_audit(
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
  -- Acquire runs -> submissions -> audit_jobs -> work_units consistently with finish_audit.
  PERFORM 1
  FROM c2gm.runs r
  JOIN c2gm.submissions s USING(run_id)
  JOIN c2gm.audit_jobs j USING(submission_id)
  WHERE j.job_id = job
  FOR UPDATE OF r;
  IF NOT FOUND THEN
    RETURN false;
  END IF;

  PERFORM 1
  FROM c2gm.submissions s
  JOIN c2gm.audit_jobs j USING(submission_id)
  WHERE j.job_id = job
  FOR UPDATE OF s;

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

REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
