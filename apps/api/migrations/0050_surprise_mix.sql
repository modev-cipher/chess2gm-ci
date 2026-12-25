ALTER TABLE c2gm.items
  ADD COLUMN position_kind text NOT NULL DEFAULT 'STANDARD',
  ADD CONSTRAINT items_position_kind_check CHECK (position_kind IN ('STANDARD', 'NO_TACTIC'));

CREATE TABLE c2gm.mix_items (
  item_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.items(item_id) ON DELETE CASCADE,
  exercise_version_id c2gm.entity_id NOT NULL UNIQUE
    REFERENCES c2gm.exercise_versions(exercise_version_id) ON DELETE CASCADE,
  position_id c2gm.entity_id NOT NULL REFERENCES c2gm.positions(position_id) ON DELETE CASCADE,
  position_key text NOT NULL,
  access_tier text NOT NULL CHECK (access_tier IN ('FREE', 'PRO')),
  position_kind text NOT NULL CHECK (position_kind IN ('STANDARD', 'NO_TACTIC')),
  theme c2gm.entity_id NOT NULL,
  depth text NOT NULL CHECK (depth IN ('FLUENCY', 'DECISION', 'DEEP_ANALYSIS')),
  difficulty_band smallint NOT NULL CHECK (difficulty_band BETWEEN 1 AND 5),
  selection_key text NOT NULL CHECK (selection_key ~ '^[0-9a-f]{32}$')
);

CREATE INDEX mix_items_kind_band_sel
  ON c2gm.mix_items(position_kind, difficulty_band, selection_key);

CREATE INDEX mix_items_sel
  ON c2gm.mix_items(selection_key);

CREATE FUNCTION c2gm.sync_mix_item() RETURNS trigger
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

    DELETE FROM c2gm.mix_items WHERE item_id = v_item_id;

    INSERT INTO c2gm.mix_items(
      item_id,
      exercise_version_id,
      position_id,
      position_key,
      access_tier,
      position_kind,
      theme,
      depth,
      difficulty_band,
      selection_key
    )
    SELECT
      cv.item_id,
      cv.exercise_version_id,
      ev.position_id,
      p.position_key,
      i.access_tier,
      i.position_kind,
      ev.theme,
      ev.depth,
      ev.difficulty_band,
      pg_catalog.md5(cv.exercise_version_id)
    FROM c2gm.current_exercise_versions cv
    JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
    JOIN c2gm.items i ON i.item_id = cv.item_id
    JOIN c2gm.positions p ON p.position_id = ev.position_id
    WHERE cv.item_id = v_item_id
      AND cv.status = 'VALIDATED'
      AND i.pool = 'TRAINING'
      AND i.owner_principal_id IS NULL
      AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
      AND p.owner_principal_id IS NULL
      AND p.rights_status IN ('SYNTHETIC', 'USABLE')
      AND p.position_key IS NOT NULL
      AND ev.interaction = 'SINGLE'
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
      AND COALESCE(ev.prompt->'freeTextReason', 'false'::jsonb) IN ('false'::jsonb, 'null'::jsonb);
  END LOOP;

  RETURN NULL;
END $$;

ALTER FUNCTION c2gm.sync_mix_item() OWNER TO c2gm_fn_owner;

CREATE TRIGGER exercise_versions_sync_mix_item
  AFTER INSERT OR UPDATE OR DELETE ON c2gm.exercise_versions
  FOR EACH ROW EXECUTE FUNCTION c2gm.sync_mix_item();

INSERT INTO c2gm.mix_items(
  item_id,
  exercise_version_id,
  position_id,
  position_key,
  access_tier,
  position_kind,
  theme,
  depth,
  difficulty_band,
  selection_key
)
SELECT
  cv.item_id,
  cv.exercise_version_id,
  ev.position_id,
  p.position_key,
  i.access_tier,
  i.position_kind,
  ev.theme,
  ev.depth,
  ev.difficulty_band,
  pg_catalog.md5(cv.exercise_version_id)
FROM c2gm.current_exercise_versions cv
JOIN c2gm.exercise_versions ev ON ev.exercise_version_id = cv.exercise_version_id
JOIN c2gm.items i ON i.item_id = cv.item_id
JOIN c2gm.positions p ON p.position_id = ev.position_id
WHERE cv.status = 'VALIDATED'
  AND i.pool = 'TRAINING'
  AND i.owner_principal_id IS NULL
  AND i.rights_tag IN ('SYNTHETIC', 'USABLE')
  AND p.owner_principal_id IS NULL
  AND p.rights_status IN ('SYNTHETIC', 'USABLE')
  AND p.position_key IS NOT NULL
  AND ev.interaction = 'SINGLE'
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
  AND COALESCE(ev.prompt->'freeTextReason', 'false'::jsonb) IN ('false'::jsonb, 'null'::jsonb);

CREATE TABLE c2gm.practice_levels (
  -- Order comes from this counter: the server clock can step backwards.
  level_number bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals(principal_id),
  level text NOT NULL CHECK (level IN ('EASY', 'MEDIUM', 'HARD')),
  source text NOT NULL CHECK (source IN ('PLAYER', 'ACCEPTED_SUGGESTION')),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE INDEX practice_levels_principal_latest
  ON c2gm.practice_levels(principal_id, level_number DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.practice_levels
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE TABLE c2gm.practice_bags (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals(principal_id),
  bag_number integer NOT NULL CHECK (bag_number >= 1),
  roles text[] NOT NULL CHECK (
    pg_catalog.array_ndims(roles) = 1
    AND pg_catalog.array_lower(roles, 1) = 1
    AND pg_catalog.array_length(roles, 1) = 20
    AND pg_catalog.array_position(roles, NULL) IS NULL
    AND roles <@ ARRAY['OWN', 'EASIER', 'HARDER', 'SOUND']::text[]
  ),
  settings_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.settings_versions(settings_version_id),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (principal_id, bag_number)
);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.practice_bags
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE TABLE c2gm.practice_servings (
  run_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.runs(run_id),
  serving_number bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals(principal_id),
  bag_principal_id c2gm.entity_id NOT NULL,
  bag_number integer NOT NULL,
  slot smallint NOT NULL CHECK (slot BETWEEN 0 AND 19),
  level text NOT NULL CHECK (level IN ('EASY', 'MEDIUM', 'HARD')),
  requested_role text NOT NULL CHECK (requested_role IN ('OWN', 'EASIER', 'HARDER', 'SOUND')),
  served_role text NOT NULL CHECK (served_role IN ('OWN', 'EASIER', 'HARDER', 'SOUND')),
  difficulty_band smallint NOT NULL CHECK (difficulty_band BETWEEN 1 AND 5),
  theme c2gm.entity_id NOT NULL,
  fallback text CHECK (fallback IS NULL OR pg_catalog.char_length(fallback) BETWEEN 1 AND 128),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (bag_principal_id, bag_number, slot),
  FOREIGN KEY (bag_principal_id, bag_number) REFERENCES c2gm.practice_bags(principal_id, bag_number),
  FOREIGN KEY (run_id, principal_id) REFERENCES c2gm.runs(run_id, principal_id)
);

CREATE INDEX practice_servings_principal_latest
  ON c2gm.practice_servings(principal_id, serving_number DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.practice_servings
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON TABLE
  c2gm.mix_items,
  c2gm.practice_levels,
  c2gm.practice_bags,
  c2gm.practice_servings
FROM PUBLIC;

REVOKE ALL ON FUNCTION c2gm.sync_mix_item() FROM PUBLIC;

GRANT SELECT, INSERT, UPDATE, DELETE ON c2gm.mix_items TO c2gm_fn_owner;
GRANT SELECT ON c2gm.mix_items TO c2gm_api, c2gm_worker;
GRANT SELECT, INSERT, UPDATE, DELETE ON c2gm.mix_items TO c2gm_maintenance;

GRANT SELECT, INSERT ON
  c2gm.practice_levels,
  c2gm.practice_bags,
  c2gm.practice_servings
TO c2gm_api;

GRANT SELECT, INSERT, UPDATE, DELETE ON
  c2gm.practice_levels,
  c2gm.practice_bags,
  c2gm.practice_servings
TO c2gm_maintenance;
