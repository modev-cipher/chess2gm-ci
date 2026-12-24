ALTER TABLE c2gm.exercise_versions
  DROP CONSTRAINT exercise_versions_truth_source_type_check,
  ADD CONSTRAINT exercise_versions_truth_source_type_check CHECK (
    truth_source_type IN (
      'RUBRIC',
      'PREPARED_SOLUTION',
      'ACCEPT_SET',
      'KEYED_ANSWER',
      'TABLEBASE',
      'REPERTOIRE',
      'SOUND_MOVES',
      'PREPARED_LINE'
    )
  ),
  DROP CONSTRAINT exercise_versions_admission_route_check,
  ADD CONSTRAINT exercise_versions_admission_route_check CHECK (
    admission_route IS NULL
    OR admission_route IN (
      'PUBLISHED_ANNOTATION',
      'SECOND_REVIEWER',
      'SELF_REKEY',
      'ENGINE_ONLY',
      'ENGINE_TOLERANCE',
      'TABLEBASE_ONLY',
      'REPERTOIRE_OWNER'
    )
  );

ALTER TABLE c2gm.outcome_records
  DROP CONSTRAINT outcome_records_truth_source_type_check,
  ADD CONSTRAINT outcome_records_truth_source_type_check CHECK (
    truth_source_type IN (
      'RUBRIC',
      'PREPARED_SOLUTION',
      'ACCEPT_SET',
      'KEYED_ANSWER',
      'TABLEBASE',
      'REPERTOIRE',
      'SOUND_MOVES',
      'PREPARED_LINE'
    )
  );

ALTER TABLE c2gm.key_verifications
  ADD COLUMN policy text NOT NULL DEFAULT 'cp-margin-1',
  ADD CONSTRAINT key_verifications_policy_check
    CHECK (pg_catalog.char_length(policy) BETWEEN 1 AND 64);

DROP INDEX c2gm.key_verifications_definitive_scope_idx;

CREATE UNIQUE INDEX key_verifications_definitive_scope_idx
  ON c2gm.key_verifications(exercise_version_id, manifest_sha256, depth, margin_cp, policy)
  WHERE result <> 'INCONCLUSIVE';

CREATE FUNCTION c2gm.guard_sound_moves_position_kind() RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, c2gm, pg_temp
AS $$
DECLARE
  v_kind text;
BEGIN
  IF NEW.item_id IS NULL OR NEW.truth_source_type IS DISTINCT FROM 'SOUND_MOVES' THEN
    RETURN NEW;
  END IF;

  SELECT position_kind INTO v_kind
  FROM c2gm.items
  WHERE item_id = NEW.item_id;

  IF v_kind IS DISTINCT FROM 'NO_TACTIC' THEN
    RAISE EXCEPTION 'SOUND_MOVES versions require NO_TACTIC items'
      USING ERRCODE = '23514', CONSTRAINT = 'sound_moves_requires_no_tactic';
  END IF;

  RETURN NEW;
END $$;

ALTER FUNCTION c2gm.guard_sound_moves_position_kind() OWNER TO c2gm_fn_owner;
REVOKE ALL ON FUNCTION c2gm.guard_sound_moves_position_kind() FROM PUBLIC;

CREATE TRIGGER sound_moves_position_kind_guard
  BEFORE INSERT OR UPDATE OF truth_source_type, item_id ON c2gm.exercise_versions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_sound_moves_position_kind();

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
      AND ev.answer_kind = 'ONE_PLY'
      AND ev.truth_source_type IN ('PREPARED_SOLUTION', 'ACCEPT_SET', 'KEYED_ANSWER', 'SOUND_MOVES')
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

REVOKE ALL ON TABLE c2gm.key_verifications, c2gm.exercise_versions, c2gm.outcome_records FROM PUBLIC;
