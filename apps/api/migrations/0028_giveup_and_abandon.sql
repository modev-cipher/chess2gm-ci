CREATE OR REPLACE FUNCTION c2gm.guard_help() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  run c2gm.runs;
  latest c2gm.submissions;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id = NEW.run_id FOR UPDATE;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id = NEW.run_id) THEN
    RAISE EXCEPTION 'Assistance classification is final' USING ERRCODE = '23514';
  END IF;

  -- Pre-resolution give-up can authorize SOLUTION inside an open block; receipt stays blocked until closed_at.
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

ALTER TABLE c2gm.review_events
  ADD COLUMN settings_version_id c2gm.entity_id REFERENCES c2gm.settings_versions;

DO $$
DECLARE
  match_name name;
BEGIN
  FOR match_name IN
    SELECT conname
    FROM pg_catalog.pg_constraint
    WHERE conrelid = 'c2gm.review_events'::regclass
      AND contype = 'c'
      AND pg_catalog.pg_get_constraintdef(oid) LIKE '%BLIND_CHECK_OFFERED%'
  LOOP
    EXECUTE pg_catalog.format('ALTER TABLE c2gm.review_events DROP CONSTRAINT %I', match_name);
  END LOOP;
END;
$$;

ALTER TABLE c2gm.review_events
  ADD CONSTRAINT review_events_kind_check CHECK (
    kind IN (
      'BLIND_CHECK_OFFERED',
      'BLIND_CHECK_CONFIRMED',
      'SELF_CHECK_OFFERED',
      'HELP_REQUESTED',
      'RUN_ABANDONED'
    )
  ),
  ADD CONSTRAINT review_events_abandoned_settings CHECK (
    kind <> 'RUN_ABANDONED' OR settings_version_id IS NOT NULL
  );

INSERT INTO c2gm.settings_versions(settings_version_id, settings) VALUES (
  'foundation-provisional-2',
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
    "challengeMoveLimit": 32
  }'::jsonb
);

CREATE INDEX runs_unresolved ON c2gm.runs(principal_id, run_id) WHERE state <> 'RESOLVED';

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
