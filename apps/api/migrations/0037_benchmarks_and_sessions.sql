-- Deferred-review sessions, benchmark forms/items, benchmark sessions, results, and single-submission/help guards (`T-032-01..06`).

ALTER TABLE c2gm.training_blocks
  ADD COLUMN kind text NOT NULL DEFAULT 'TIMED_BLOCK' CHECK (kind IN ('TIMED_BLOCK', 'BENCHMARK')),
  ADD COLUMN started_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  ADD COLUMN abandoned boolean NOT NULL DEFAULT false;

ALTER TABLE c2gm.training_blocks
  ALTER COLUMN duration_ms DROP NOT NULL;

ALTER TABLE c2gm.training_blocks
  ADD CONSTRAINT training_blocks_kind_duration_check
    CHECK (kind <> 'TIMED_BLOCK' OR duration_ms IS NOT NULL),
  ADD CONSTRAINT training_blocks_abandoned_closed_check
    CHECK (NOT abandoned OR closed_at IS NOT NULL);

DO $$
DECLARE
  matched integer := 0;
  target_name name;
BEGIN
  FOR target_name IN
    SELECT conname
    FROM pg_catalog.pg_constraint
    WHERE conrelid = 'c2gm.runs'::regclass
      AND contype = 'c'
      AND pg_catalog.pg_get_constraintdef(oid) LIKE '%TIMED_MIXED_BLOCK%'
      AND pg_catalog.pg_get_constraintdef(oid) LIKE '%block_id IS NOT NULL%'
  LOOP
    matched := matched + 1;
    EXECUTE pg_catalog.format('ALTER TABLE c2gm.runs DROP CONSTRAINT %I', target_name);
  END LOOP;
  IF matched <> 1 THEN
    RAISE EXCEPTION 'Expected exactly 1 timed-block constraint on c2gm.runs, found %', matched;
  END IF;
END;
$$;

ALTER TABLE c2gm.runs
  ADD CONSTRAINT runs_timed_drill_requires_block
    CHECK (drill <> 'TIMED_MIXED_BLOCK' OR block_id IS NOT NULL);

CREATE OR REPLACE FUNCTION c2gm.guard_block_identity() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF (NEW.block_id, NEW.principal_id, NEW.duration_ms, NEW.kind, NEW.started_at)
       IS DISTINCT FROM (OLD.block_id, OLD.principal_id, OLD.duration_ms, OLD.kind, OLD.started_at)
     OR (OLD.closed_at IS NOT NULL
         AND (NEW.closed_at IS DISTINCT FROM OLD.closed_at
              OR NEW.abandoned IS DISTINCT FROM OLD.abandoned))
  THEN
    RAISE EXCEPTION 'Block identity, kind, start, timing budget and closed barrier are frozen'
      USING ERRCODE = '23514';
  END IF;
  RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION c2gm.guard_run_creation() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  owner c2gm.entity_id;
  block c2gm.training_blocks;
BEGIN
  SELECT owner_principal_id INTO owner FROM c2gm.positions WHERE position_id = NEW.position_id;
  IF owner IS NOT NULL AND owner <> NEW.principal_id THEN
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

CREATE OR REPLACE FUNCTION c2gm.guard_help() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  run c2gm.runs;
  latest c2gm.submissions;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id = NEW.run_id FOR UPDATE;
  IF run.purpose = 'BENCHMARK' THEN
    RAISE EXCEPTION 'Help and give-up are refused in a benchmark' USING ERRCODE = '23514';
  END IF;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = NEW.run_id) THEN
    RAISE EXCEPTION 'Assistance classification is final' USING ERRCODE = '23514';
  END IF;

  IF (NEW.tier <> 'SOLUTION' AND run.block_id IS NOT NULL AND EXISTS(
        SELECT FROM c2gm.training_blocks WHERE block_id = run.block_id AND closed_at IS NULL
      ))
     OR (NEW.tier = 'EVAL_BAR' AND run.drill <> 'ASSISTED_EVAL_BAR')
  THEN
    RAISE EXCEPTION 'Assistance is not permitted in this stage' USING ERRCODE = '23514';
  END IF;

  IF NEW.tier IN ('PINPOINT', 'GEOMETRIC_HINT') THEN
    SELECT * INTO latest
    FROM c2gm.submissions
    WHERE run_id = NEW.run_id
    ORDER BY attempt_index DESC
    LIMIT 1;
    IF latest.submission_id IS NULL
       OR NEW.submission_id IS DISTINCT FROM latest.submission_id
       OR NOT EXISTS(
         SELECT FROM c2gm.audit_baselines b
         JOIN c2gm.audits a USING(audit_id)
         WHERE b.submission_id = latest.submission_id
           AND jsonb_array_length(a.faults) > 0
       )
    THEN
      RAISE EXCEPTION 'A clue requires the current completed flawed assessment' USING ERRCODE = '23514';
    END IF;
  END IF;

  RETURN NEW;
END;
$$;

CREATE FUNCTION c2gm.guard_benchmark_single_submission() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF NEW.attempt_index > 1 AND EXISTS(
    SELECT FROM c2gm.runs r WHERE r.run_id = NEW.run_id AND r.purpose = 'BENCHMARK'
  ) THEN
    RAISE EXCEPTION 'Benchmark runs accept at most one submission'
      USING ERRCODE = '23514', CONSTRAINT = 'benchmark_single_submission';
  END IF;
  RETURN NEW;
END;
$$;

CREATE TRIGGER benchmark_single_submission
  BEFORE INSERT ON c2gm.submissions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_benchmark_single_submission();

CREATE TABLE c2gm.benchmark_forms (
  form_id c2gm.entity_id PRIMARY KEY,
  form_family text NOT NULL,
  skill_mix jsonb NOT NULL CHECK (jsonb_typeof(skill_mix) = 'object'),
  difficulty_band integer CHECK (difficulty_band IS NULL OR difficulty_band BETWEEN 1 AND 10),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.benchmark_forms
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE TABLE c2gm.benchmark_form_items (
  form_id c2gm.entity_id NOT NULL REFERENCES c2gm.benchmark_forms,
  item_id c2gm.entity_id NOT NULL UNIQUE REFERENCES c2gm.items,
  exercise_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.exercise_versions,
  ordinal integer NOT NULL CHECK (ordinal > 0),
  PRIMARY KEY (form_id, ordinal),
  UNIQUE (form_id, exercise_version_id)
);

CREATE INDEX benchmark_form_items_version ON c2gm.benchmark_form_items(exercise_version_id);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.benchmark_form_items
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE FUNCTION c2gm.guard_benchmark_form_item() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  item_pool text;
  cur_ver c2gm.entity_id;
  cur_status text;
BEGIN
  SELECT pool INTO item_pool FROM c2gm.items WHERE item_id = NEW.item_id FOR SHARE;
  IF item_pool IS DISTINCT FROM 'BENCHMARK' THEN
    RAISE EXCEPTION 'Only BENCHMARK pool items may belong to benchmark forms'
      USING ERRCODE = '23514', CONSTRAINT = 'benchmark_item_pool';
  END IF;

  SELECT exercise_version_id, status
  INTO cur_ver, cur_status
  FROM c2gm.current_exercise_versions
  WHERE item_id = NEW.item_id;

  IF cur_ver IS DISTINCT FROM NEW.exercise_version_id OR cur_status IS DISTINCT FROM 'VALIDATED' THEN
    RAISE EXCEPTION 'Benchmark form items require current VALIDATED versions'
      USING ERRCODE = '23514', CONSTRAINT = 'benchmark_item_validated';
  END IF;

  RETURN NEW;
END;
$$;

CREATE TRIGGER benchmark_form_item_guard
  BEFORE INSERT ON c2gm.benchmark_form_items
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_benchmark_form_item();

CREATE TABLE c2gm.benchmark_sessions (
  block_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  form_id c2gm.entity_id NOT NULL REFERENCES c2gm.benchmark_forms,
  conditions jsonb NOT NULL CHECK (jsonb_typeof(conditions) = 'object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY (block_id, principal_id) REFERENCES c2gm.training_blocks(block_id, principal_id),
  UNIQUE (principal_id, form_id)
);

CREATE INDEX benchmark_sessions_principal_created
  ON c2gm.benchmark_sessions(principal_id, created_at DESC, block_id);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.benchmark_sessions
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE FUNCTION c2gm.guard_benchmark_session() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  blk_kind text;
BEGIN
  SELECT kind INTO blk_kind
  FROM c2gm.training_blocks
  WHERE block_id = NEW.block_id
  FOR UPDATE;

  IF blk_kind IS DISTINCT FROM 'BENCHMARK' THEN
    RAISE EXCEPTION 'Benchmark sessions require a BENCHMARK training_blocks row'
      USING ERRCODE = '23514';
  END IF;

  RETURN NEW;
END;
$$;

CREATE TRIGGER benchmark_session_guard
  BEFORE INSERT ON c2gm.benchmark_sessions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_benchmark_session();

CREATE TABLE c2gm.benchmark_close_requests (
  block_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.benchmark_sessions(block_id),
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  abandoned boolean NOT NULL DEFAULT false,
  requested_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.benchmark_close_requests
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE TABLE c2gm.benchmark_results (
  result_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  block_id c2gm.entity_id NOT NULL UNIQUE REFERENCES c2gm.benchmark_sessions(block_id),
  form_id c2gm.entity_id NOT NULL REFERENCES c2gm.benchmark_forms,
  kind text NOT NULL CHECK (kind IN ('BASELINE', 'RETEST', 'INCOMPLETE')),
  conditions jsonb NOT NULL CHECK (jsonb_typeof(conditions) = 'object'),
  figures jsonb CHECK (figures IS NULL OR jsonb_typeof(figures) = 'object'),
  served_members integer NOT NULL CHECK (served_members >= 0),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (kind = 'INCOMPLETE' OR figures IS NOT NULL)
);

CREATE INDEX benchmark_results_principal_created
  ON c2gm.benchmark_results(principal_id, created_at DESC, result_id DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.benchmark_results
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
