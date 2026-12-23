ALTER TABLE c2gm.runs
  ADD COLUMN purpose text CHECK (purpose IN (
    'PRACTICE','LESSON_ATTEMPT','REVIEW','MASTERY_CHECK','BENCHMARK','CALIBRATION'
  )),
  ADD COLUMN review_policy text CHECK (review_policy IN ('STAGED','DEFERRED','IMMEDIATE')),
  ADD COLUMN counts_toward_mastery boolean,
  ADD CONSTRAINT run_context_fields_together CHECK (
    num_nonnulls(purpose,review_policy,counts_toward_mastery) IN (0,3)
  ),
  ADD CONSTRAINT run_context_mastery CHECK (
    purpose NOT IN ('LESSON_ATTEMPT','CALIBRATION') OR counts_toward_mastery=false
  ),
  ADD CONSTRAINT run_context_benchmark CHECK (
    purpose<>'BENCHMARK' OR review_policy='DEFERRED'
  ),
  DROP CONSTRAINT runs_drill_check,
  ADD CONSTRAINT runs_drill_check CHECK (drill IN (
    'MIXED','NEXT_MOVE','FIND_THE_WIN','QUESTION','RESOURCE_HUNT','CLEAN_CONVERSION',
    'CHECKPOINT_369','TIMED_MIXED_BLOCK','ASSISTED_EVAL_BAR','PLAY_OUT'
  ));

CREATE OR REPLACE FUNCTION c2gm.guard_run() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (NEW.run_id,NEW.principal_id,NEW.mode,NEW.drill,NEW.position_id,NEW.exercise_version_id,
      NEW.analysis_origin,NEW.linked_run_id,NEW.block_id,NEW.purpose,NEW.review_policy,NEW.counts_toward_mastery)
     IS DISTINCT FROM (
      OLD.run_id,OLD.principal_id,OLD.mode,OLD.drill,OLD.position_id,OLD.exercise_version_id,
      OLD.analysis_origin,OLD.linked_run_id,OLD.block_id,OLD.purpose,OLD.review_policy,OLD.counts_toward_mastery)
  THEN RAISE EXCEPTION 'Run identity, mode, provenance and review context are frozen' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
