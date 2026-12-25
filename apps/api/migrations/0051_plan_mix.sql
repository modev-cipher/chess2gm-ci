ALTER TABLE c2gm.mix_items
  ADD COLUMN skill text,
  ADD COLUMN fits_mix boolean;

CREATE FUNCTION c2gm.refresh_mix_item(p_item_id c2gm.entity_id) RETURNS void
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
      AND ev.truth_source_type IN ('PREPARED_SOLUTION', 'ACCEPT_SET', 'KEYED_ANSWER')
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

CREATE OR REPLACE FUNCTION c2gm.sync_mix_item() RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, c2gm, pg_temp
AS $$
DECLARE
  v_item_id c2gm.entity_id;
  v_targets c2gm.entity_id[];
BEGIN
  IF TG_OP = 'INSERT' THEN
    v_targets := ARRAY[NEW.item_id];
  ELSIF TG_OP = 'DELETE' THEN
    v_targets := ARRAY[OLD.item_id];
  ELSIF OLD.item_id IS DISTINCT FROM NEW.item_id THEN
    v_targets := ARRAY[OLD.item_id, NEW.item_id];
  ELSE
    v_targets := ARRAY[NEW.item_id];
  END IF;

  FOREACH v_item_id IN ARRAY v_targets LOOP
    IF v_item_id IS NULL THEN
      CONTINUE;
    END IF;
    PERFORM c2gm.refresh_mix_item(v_item_id);
  END LOOP;

  RETURN NULL;
END $$;

ALTER FUNCTION c2gm.sync_mix_item() OWNER TO c2gm_fn_owner;
REVOKE ALL ON FUNCTION c2gm.sync_mix_item() FROM PUBLIC;

SELECT c2gm.refresh_mix_item(NULL);

ALTER TABLE c2gm.mix_items
  ALTER COLUMN skill SET NOT NULL,
  ALTER COLUMN fits_mix SET NOT NULL;

DROP INDEX c2gm.mix_items_kind_band_sel;
DROP INDEX c2gm.mix_items_sel;

CREATE INDEX mix_items_skill_kind_band_sel
  ON c2gm.mix_items(skill, position_kind, difficulty_band, selection_key)
  WHERE fits_mix;

CREATE INDEX mix_items_kind_band_sel
  ON c2gm.mix_items(position_kind, difficulty_band, selection_key)
  WHERE fits_mix;

CREATE INDEX mix_items_skill_depth_sel
  ON c2gm.mix_items(skill, depth, selection_key);

ALTER TABLE c2gm.practice_bags
  ADD COLUMN easier_added smallint NOT NULL DEFAULT 0 CHECK (easier_added BETWEEN 0 AND 3),
  ADD COLUMN level_number bigint NOT NULL DEFAULT 0 CHECK (level_number >= 0);

ALTER TABLE c2gm.practice_servings
  ADD COLUMN plan_id c2gm.entity_id REFERENCES c2gm.session_plans(plan_id),
  ADD COLUMN plan_ordinal integer,
  ADD COLUMN level_number bigint NOT NULL DEFAULT 0 CHECK (level_number >= 0),
  ADD CONSTRAINT practice_servings_plan_slot_check
    CHECK (
      (plan_id IS NULL) = (plan_ordinal IS NULL)
      AND (plan_ordinal IS NULL OR plan_ordinal >= 1)
    );

CREATE UNIQUE INDEX practice_servings_plan_slot_unique
  ON c2gm.practice_servings(plan_id, plan_ordinal)
  WHERE plan_id IS NOT NULL;
