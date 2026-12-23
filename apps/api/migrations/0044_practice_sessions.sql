CREATE TABLE c2gm.practice_sessions (
  session_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  plan_id c2gm.entity_id REFERENCES c2gm.session_plans(plan_id),
  kind text NOT NULL CHECK (kind IN ('DAILY','CALIBRATION','AD_HOC_GROUP')),
  mode c2gm.mode NOT NULL,
  started_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  ended_at timestamptz CHECK (ended_at IS NULL OR ended_at >= started_at),
  UNIQUE (session_id, principal_id)
);

CREATE INDEX practice_sessions_principal_started
  ON c2gm.practice_sessions(principal_id, started_at DESC, session_id);

ALTER TABLE c2gm.runs
  ADD COLUMN session_id c2gm.entity_id,
  ADD COLUMN session_ordinal integer CHECK (session_ordinal IS NULL OR session_ordinal >= 0),
  ADD CONSTRAINT runs_session_pair_check CHECK ((session_id IS NULL) = (session_ordinal IS NULL)),
  ADD CONSTRAINT runs_session_owner_fkey FOREIGN KEY (session_id, principal_id)
    REFERENCES c2gm.practice_sessions(session_id, principal_id);

CREATE UNIQUE INDEX runs_session_ordinal_unique
  ON c2gm.runs(session_id, session_ordinal)
  WHERE session_id IS NOT NULL;

CREATE OR REPLACE FUNCTION c2gm.guard_run() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
BEGIN
  IF (NEW.run_id, NEW.principal_id, NEW.mode, NEW.drill, NEW.position_id, NEW.exercise_version_id,
      NEW.analysis_origin, NEW.linked_run_id, NEW.block_id, NEW.purpose, NEW.review_policy,
      NEW.counts_toward_mastery, NEW.session_id, NEW.session_ordinal)
     IS DISTINCT FROM (
      OLD.run_id, OLD.principal_id, OLD.mode, OLD.drill, OLD.position_id, OLD.exercise_version_id,
      OLD.analysis_origin, OLD.linked_run_id, OLD.block_id, OLD.purpose, OLD.review_policy,
      OLD.counts_toward_mastery, OLD.session_id, OLD.session_ordinal)
  THEN
    RAISE EXCEPTION 'Run identity, mode, provenance, review context and session membership are frozen'
      USING ERRCODE = '23514';
  END IF;
  IF OLD.state = 'RESOLVED' AND NEW.state <> 'RESOLVED' THEN
    RAISE EXCEPTION 'A resolved run stays resolved' USING ERRCODE = '23514';
  END IF;
  RETURN NEW;
END $$;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
