CREATE TABLE c2gm.line_moves (
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  sequence smallint NOT NULL CHECK (sequence BETWEEN 1 AND 9),
  step smallint NOT NULL CHECK (step BETWEEN 1 AND 8),
  uci text NOT NULL CHECK (uci ~ '^[a-h][1-8][a-h][1-8][qrbn]?$'),
  verdict text NOT NULL CHECK (verdict IN ('RIGHT', 'TEMPTING', 'WRONG')),
  reply text CHECK (reply IS NULL OR reply ~ '^[a-h][1-8][a-h][1-8][qrbn]?$'),
  recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (run_id, sequence),
  CHECK (reply IS NULL OR verdict = 'RIGHT')
);

CREATE INDEX line_moves_daily_count_idx
  ON c2gm.line_moves(recorded_at)
  INCLUDE (run_id)
  WHERE sequence = 1;

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.line_moves
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON TABLE c2gm.line_moves FROM PUBLIC;

GRANT SELECT ON c2gm.line_moves TO c2gm_fn_owner;
GRANT SELECT, INSERT ON c2gm.line_moves TO c2gm_api;
GRANT SELECT, INSERT, UPDATE, DELETE ON c2gm.line_moves TO c2gm_maintenance;
GRANT SELECT ON c2gm.line_moves TO c2gm_worker;

CREATE OR REPLACE FUNCTION c2gm.refresh_mix_item(p_item_id c2gm.entity_id) RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, c2gm, pg_temp
AS $$
BEGIN
  IF p_item_id IS NULL THEN
    DELETE FROM c2gm.mix_items;
  ELSE
    DELETE FROM c2gm.mix_items WHERE item_id = p_item_id;
  END IF;

  INSERT INTO c2gm.mix_items(
    item_id,
    exercise_version_id,
    position_id,
    position_key,
    access_tier,
    position_kind,
    skill,
    theme,
    depth,
    difficulty_band,
    selection_key,
    fits_mix
  )
  SELECT
    cv.item_id,
    cv.exercise_version_id,
    ev.position_id,
    p.position_key,
    i.access_tier,
    i.position_kind,
    ev.skill,
    ev.theme,
    ev.depth,
    ev.difficulty_band,
    pg_catalog.md5(cv.exercise_version_id),
    COALESCE(
      ev.interaction = 'SINGLE'
      AND (
        (
          ev.answer_kind = 'ONE_PLY'
          AND ev.truth_source_type IN ('PREPARED_SOLUTION', 'ACCEPT_SET', 'KEYED_ANSWER', 'SOUND_MOVES')
        )
        OR (
          ev.answer_kind = 'MOVE_SEQUENCE'
          AND ev.truth_source_type = 'PREPARED_LINE'
        )
      )
      AND ev.drill IN ('NEXT_MOVE', 'FIND_THE_WIN')
      AND ev.prompt IS NOT NULL
      AND pg_catalog.jsonb_typeof(ev.prompt) = 'object'
      AND (ev.prompt->'question' IS NULL OR ev.prompt->'question' = 'null'::jsonb)
      AND (ev.prompt->'closedAnswer' IS NULL OR ev.prompt->'closedAnswer' = 'null'::jsonb)
      AND (
        ev.prompt->'reasons' IS NULL
        OR ev.prompt->'reasons' = 'null'::jsonb
        OR (
          pg_catalog.jsonb_typeof(ev.prompt->'reasons') = 'array'
          AND pg_catalog.jsonb_array_length(ev.prompt->'reasons') = 0
        )
      )
      AND COALESCE(ev.prompt->'freeTextReason', 'false'::jsonb) IN ('false'::jsonb, 'null'::jsonb),
      false
    )
  FROM c2gm.current_exercise_versions cv
  JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
  JOIN c2gm.items i ON i.item_id = cv.item_id
  JOIN c2gm.positions p ON p.position_id = ev.position_id
  WHERE (p_item_id IS NULL OR cv.item_id = p_item_id)
    AND cv.status = 'VALIDATED'
    AND i.pool = 'TRAINING'
    AND i.owner_principal_id IS NULL
    AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
    AND p.owner_principal_id IS NULL
    AND p.rights_status IN ('SYNTHETIC', 'USABLE')
    AND p.position_key IS NOT NULL
    AND ev.skill IS NOT NULL
    AND ev.theme IS NOT NULL
    AND ev.depth IS NOT NULL
    AND ev.difficulty_band IS NOT NULL;
END $$;

ALTER FUNCTION c2gm.refresh_mix_item(c2gm.entity_id) OWNER TO c2gm_fn_owner;
REVOKE ALL ON FUNCTION c2gm.refresh_mix_item(c2gm.entity_id) FROM PUBLIC;

SELECT c2gm.refresh_mix_item(NULL);

DO $$
DECLARE evidence_check text;
BEGIN
  SELECT conname::text INTO STRICT evidence_check
  FROM pg_constraint
  WHERE conrelid='c2gm.resolutions'::regclass AND contype='c'
    AND pg_get_constraintdef(oid) LIKE '%GIVEN_UP%initial_submission_id IS NULL%';
  EXECUTE format('ALTER TABLE c2gm.resolutions DROP CONSTRAINT %I', evidence_check);
END $$;

ALTER TABLE c2gm.resolutions
  ADD CONSTRAINT resolution_submission_evidence CHECK (
    (initial_submission_id IS NOT NULL AND final_submission_id IS NOT NULL)
    OR (outcome IN ('GIVEN_UP','ABANDONED') AND initial_submission_id IS NULL
        AND final_submission_id IS NULL AND initial_audit_id IS NULL)
  );

CREATE OR REPLACE FUNCTION c2gm.guard_resolution() RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, c2gm, pg_temp
AS $$
DECLARE run c2gm.runs; first c2gm.submissions; latest c2gm.submissions;
        baseline c2gm.audits; current_audit c2gm.audits; helped boolean;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  SELECT * INTO first FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  SELECT * INTO latest FROM c2gm.submissions WHERE run_id=NEW.run_id ORDER BY attempt_index DESC LIMIT 1;
  SELECT a.* INTO baseline FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id)
    WHERE b.submission_id=first.submission_id AND a.created_at<=NEW.resolved_at;
  SELECT a.* INTO current_audit FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id)
    WHERE b.submission_id=latest.submission_id AND a.created_at<=NEW.resolved_at;
  IF first.submission_id IS DISTINCT FROM NEW.initial_submission_id
    OR latest.submission_id IS DISTINCT FROM NEW.final_submission_id
    OR baseline.audit_id IS DISTINCT FROM NEW.initial_audit_id OR latest.created_at>NEW.resolved_at
  THEN RAISE EXCEPTION 'Resolution retains the original baseline and latest committed snapshot' USING ERRCODE='23514'; END IF;
  IF NEW.outcome='GIVEN_UP' THEN RETURN NEW; END IF;

  IF NEW.outcome='ABANDONED' THEN
    IF (first.submission_id IS NULL
          AND NOT EXISTS(SELECT FROM c2gm.line_moves WHERE run_id=NEW.run_id))
      OR EXISTS(
        SELECT FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
        WHERE s.run_id=NEW.run_id AND j.state IN ('QUEUED','RUNNING')
      ) OR EXISTS(SELECT FROM c2gm.training_blocks WHERE block_id=run.block_id AND closed_at IS NULL)
    THEN RAISE EXCEPTION 'Expiry requires a stored attempt without live work or an open block' USING ERRCODE='23514'; END IF;
    RETURN NEW;
  END IF;

  IF NEW.outcome IN ('CLOSED_WITHOUT_CORRECTION','CLOSED_NOT_ASSESSED') THEN
    IF first.submission_id IS NULL OR run.review_policy IS NULL
      OR run.review_policy NOT IN ('IMMEDIATE','DEFERRED')
      OR EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id)
    THEN RAISE EXCEPTION 'Policy closure requires an unassisted attempt under an eligible review policy' USING ERRCODE='23514'; END IF;
    IF NEW.outcome='CLOSED_WITHOUT_CORRECTION' THEN
      IF baseline.audit_id IS NULL OR jsonb_array_length(baseline.faults)=0
        OR current_audit.audit_id IS NULL OR current_audit.audit_id IS DISTINCT FROM NEW.final_audit_id
        OR jsonb_array_length(current_audit.faults)=0
      THEN RAISE EXCEPTION 'Policy closure requires flawed original and current assessment' USING ERRCODE='23514'; END IF;
    ELSIF EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=latest.submission_id)
      OR EXISTS(
        SELECT FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
        WHERE s.run_id=NEW.run_id AND j.kind<>'REPROCESS' AND j.state IN ('QUEUED','RUNNING')
      )
      OR (NEW.final_audit_id IS NOT NULL AND NOT EXISTS(
          SELECT FROM c2gm.audits a JOIN c2gm.audit_jobs j USING(job_id)
          WHERE a.audit_id=NEW.final_audit_id AND a.submission_id=latest.submission_id
            AND a.status IN ('PARTIAL','FAILED') AND j.kind<>'REPROCESS' AND a.created_at<=NEW.resolved_at
      ))
    THEN RAISE EXCEPTION 'Unassessed closure requires an unassessed current submission' USING ERRCODE='23514'; END IF;
    RETURN NEW;
  END IF;

  SELECT EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id AND authorized_at<=NEW.resolved_at) INTO helped;
  IF baseline.audit_id IS NULL OR latest.submission_id IS NULL
    OR (NEW.outcome IN ('INITIAL_SUCCESS','UNASSISTED_CORRECTION') AND helped)
    OR (NEW.outcome IN ('INITIAL_ASSISTED_SUCCESS','ASSISTED_CORRECTION') AND NOT helped)
    OR (NEW.outcome IN ('INITIAL_SUCCESS','INITIAL_ASSISTED_SUCCESS') AND jsonb_array_length(baseline.faults)<>0)
    OR (NEW.outcome IN ('UNASSISTED_CORRECTION','ASSISTED_CORRECTION') AND jsonb_array_length(baseline.faults)=0)
  THEN RAISE EXCEPTION 'Outcome conflicts with original/assistance evidence' USING ERRCODE='23514'; END IF;
  IF NEW.verification_kind='SUBMISSION' THEN
    IF current_audit.audit_id IS NULL OR current_audit.audit_id<>NEW.final_audit_id OR jsonb_array_length(current_audit.faults)<>0
      OR (NEW.outcome='UNASSISTED_CORRECTION' AND NEW.initial_submission_id=NEW.final_submission_id)
    THEN RAISE EXCEPTION 'Success requires the sound canonical baseline of the current snapshot' USING ERRCODE='23514'; END IF;
  ELSIF NEW.verification_kind='CHALLENGES' THEN
    IF NEW.outcome NOT IN ('ASSISTED_CORRECTION','INITIAL_ASSISTED_SUCCESS') OR current_audit.audit_id IS NULL
      OR jsonb_array_length(current_audit.faults)=0 OR jsonb_array_length(NEW.challenge_ids)=0
      OR EXISTS(SELECT FROM jsonb_array_elements_text(NEW.challenge_ids) id WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c JOIN c2gm.challenge_verifications v USING(challenge_id)
        WHERE c.challenge_id=id AND c.run_id=NEW.run_id AND c.source_audit_id=current_audit.audit_id
          AND v.manifest_sha256=current_audit.manifest_sha256 AND v.remaining_fault_ids='[]' AND v.completed_at<=NEW.resolved_at))
      OR EXISTS(SELECT FROM jsonb_array_elements(current_audit.faults) f WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c WHERE c.challenge_id IN (SELECT jsonb_array_elements_text(NEW.challenge_ids)) AND c.fault_ids ? (f->>'faultId')))
    THEN RAISE EXCEPTION 'Every current-snapshot fault needs verified assisted repair' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

ALTER FUNCTION c2gm.guard_resolution() OWNER TO c2gm_fn_owner;
REVOKE ALL ON FUNCTION c2gm.guard_resolution() FROM PUBLIC;
