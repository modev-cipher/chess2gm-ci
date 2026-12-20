ALTER TABLE c2gm.settings_versions ADD COLUMN reason text;

ALTER TABLE c2gm.settings_versions
  ADD CONSTRAINT settings_versions_reason_valid CHECK (
    reason IS NULL OR (length(btrim(reason)) BETWEEN 1 AND 512 AND reason !~ '[[:cntrl:]]')
  );

INSERT INTO c2gm.settings_versions(settings_version_id, settings, reason) VALUES (
  'foundation-provisional-3',
  '{
    "provisional": true,
    "justificationFullAt": 1.0,
    "justificationPartialAt": 0.5,
    "importMaxGames": 2000,
    "reliableChange": null,
    "minimumGames": null,
    "minimumItems": null,
    "baselineRule": null,
    "benchmarkLength": null,
    "benchmarkCadence": null,
    "subscoreCriteria": null,
    "gameAnalysis": null,
    "runAbandonAfterDays": 14,
    "challengeMoveLimit": 32,
    "activityMaxMs": 3600000,
    "responseTimeSlackMs": 5000,
    "immediateRatePerMinute": 60
  }'::jsonb,
  'Seed M5 activity cap, response-time slack, and immediate rate provisional bounds'
);

CREATE TABLE c2gm.activity_events (
  event_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  kind text NOT NULL CHECK (kind IN ('ITEM_ATTEMPT', 'LESSON_VIEW')),
  purpose text CHECK (
    purpose IS NULL
    OR purpose IN ('PRACTICE', 'LESSON_ATTEMPT', 'REVIEW', 'MASTERY_CHECK', 'BENCHMARK', 'CALIBRATION')
  ),
  skill text CHECK (
    skill IS NULL
    OR skill IN ('TACTICS', 'CALCULATION', 'POSITIONAL', 'STRATEGY', 'ENDGAME', 'OPENING')
  ),
  theme c2gm.entity_id,
  depth text CHECK (
    depth IS NULL
    OR depth IN ('FLUENCY', 'DECISION', 'DEEP_ANALYSIS')
  ),
  run_id c2gm.entity_id UNIQUE REFERENCES c2gm.runs,
  exercise_version_id c2gm.entity_id REFERENCES c2gm.exercise_versions,
  settings_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.settings_versions,
  started_at timestamptz NOT NULL,
  duration_ms integer NOT NULL CHECK (duration_ms >= 0),
  capped boolean NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (kind <> 'ITEM_ATTEMPT' OR run_id IS NOT NULL)
);

CREATE INDEX activity_events_principal_started
  ON c2gm.activity_events(principal_id, started_at);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.activity_events
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE FUNCTION c2gm.guard_activity_event() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  run c2gm.runs;
  exercise c2gm.exercise_versions;
  resolved boolean;
BEGIN
  IF NEW.kind = 'ITEM_ATTEMPT' THEN
    SELECT * INTO run FROM c2gm.runs WHERE run_id = NEW.run_id;
    IF NOT FOUND THEN
      RAISE EXCEPTION 'Activity item attempt requires an existing run' USING ERRCODE = '23503';
    END IF;
    SELECT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = NEW.run_id) INTO resolved;
    IF NOT resolved THEN
      RAISE EXCEPTION 'Unresolved runs cannot record activity events' USING ERRCODE = '23514';
    END IF;
    IF NEW.principal_id IS DISTINCT FROM run.principal_id
      OR NEW.purpose IS DISTINCT FROM run.purpose
      OR NEW.exercise_version_id IS DISTINCT FROM run.exercise_version_id
    THEN
      RAISE EXCEPTION 'Activity event must retain the resolved run context' USING ERRCODE = '23514';
    END IF;
    IF run.exercise_version_id IS NOT NULL THEN
      SELECT * INTO exercise FROM c2gm.exercise_versions
        WHERE exercise_version_id = run.exercise_version_id;
      IF NEW.skill IS DISTINCT FROM exercise.skill
        OR NEW.theme IS DISTINCT FROM exercise.theme
        OR NEW.depth IS DISTINCT FROM exercise.depth
      THEN
        RAISE EXCEPTION 'Activity event must retain the exercise metadata' USING ERRCODE = '23514';
      END IF;
    ELSIF NEW.skill IS NOT NULL OR NEW.theme IS NOT NULL OR NEW.depth IS NOT NULL THEN
      RAISE EXCEPTION 'Activity event without an exercise cannot classify skill, theme, or depth' USING ERRCODE = '23514';
    END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE TRIGGER activity_event_binding
  BEFORE INSERT ON c2gm.activity_events
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_activity_event();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
