CREATE TABLE c2gm.lessons (
  lesson_id c2gm.entity_id PRIMARY KEY,
  theme c2gm.entity_id NOT NULL UNIQUE,
  skill text NOT NULL CHECK (skill IN ('TACTICS','CALCULATION','POSITIONAL','STRATEGY','ENDGAME','OPENING')),
  title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
  rights_tag text NOT NULL CHECK (rights_tag IN ('SYNTHETIC','USABLE','PENDING')),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE c2gm.lesson_versions (
  lesson_version_id c2gm.entity_id PRIMARY KEY,
  lesson_id c2gm.entity_id NOT NULL REFERENCES c2gm.lessons,
  version_number bigint NOT NULL CHECK (version_number BETWEEN 1 AND 9007199254740991),
  status text NOT NULL DEFAULT 'PUBLISHED' CHECK (status IN ('DRAFT','PUBLISHED')),
  content jsonb NOT NULL CHECK (jsonb_typeof(content)='object'),
  content_sha256 c2gm.sha256 NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (lesson_id, version_number)
);

CREATE TABLE c2gm.lesson_positions (
  lesson_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.lesson_versions,
  ordinal integer NOT NULL CHECK (ordinal BETWEEN 0 AND 256),
  position_key text NOT NULL CHECK (position_key ~ '^[^ ]+ [wb] [KQkq-]+ (-|[a-h][36])$'),
  role text NOT NULL CHECK (role IN ('TEACHING_BOARD','PRACTICE_ITEM')),
  exercise_version_id c2gm.entity_id REFERENCES c2gm.exercise_versions,
  PRIMARY KEY (lesson_version_id, ordinal, position_key),
  CHECK ((role = 'PRACTICE_ITEM') = (exercise_version_id IS NOT NULL))
);

CREATE UNIQUE INDEX lesson_practice_ordinal
  ON c2gm.lesson_positions(lesson_version_id, ordinal)
  WHERE role = 'PRACTICE_ITEM';

CREATE INDEX lesson_positions_key_idx
  ON c2gm.lesson_positions(position_key);

CREATE OR REPLACE FUNCTION c2gm.guard_pool_separation() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  new_pool text;
  pos_key text;
BEGIN
  IF NEW.item_id IS NULL THEN
    RETURN NEW;
  END IF;

  SELECT pool INTO new_pool FROM c2gm.items WHERE item_id = NEW.item_id FOR SHARE;
  IF NOT FOUND THEN
    RAISE EXCEPTION 'Unknown exercise item %', NEW.item_id USING ERRCODE = '23503';
  END IF;

  SELECT position_key INTO pos_key FROM c2gm.positions WHERE position_id = NEW.position_id;
  IF pos_key IS NULL THEN
    RAISE EXCEPTION 'Item version position requires a normalized position_key' USING ERRCODE = '23514';
  END IF;

  PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('c2gm.pool_guard:' || pos_key));

  IF EXISTS (
    SELECT FROM c2gm.exercise_versions ev
    JOIN c2gm.items i USING(item_id)
    JOIN c2gm.positions p USING(position_id)
    WHERE p.position_key = pos_key
      AND i.pool IS DISTINCT FROM new_pool
  ) THEN
    RAISE EXCEPTION 'Benchmark and training pools cannot share position_key %', pos_key
      USING ERRCODE = '23514', CONSTRAINT = 'pool_position_disjoint';
  END IF;

  IF new_pool = 'BENCHMARK' AND EXISTS (
    SELECT FROM c2gm.lesson_positions lp WHERE lp.position_key = pos_key
  ) THEN
    RAISE EXCEPTION 'Benchmark and lesson pools cannot share position_key %', pos_key
      USING ERRCODE = '23514', CONSTRAINT = 'pool_position_disjoint';
  END IF;

  RETURN NEW;
END $$;

CREATE FUNCTION c2gm.guard_lesson_position_pool() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, public AS $$
DECLARE
  ev_pool text;
  ev_owner c2gm.entity_id;
  ev_pos_key text;
BEGIN
  PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('c2gm.pool_guard:' || NEW.position_key));

  IF EXISTS (
    SELECT FROM c2gm.exercise_versions ev
    JOIN c2gm.items i USING(item_id)
    JOIN c2gm.positions p USING(position_id)
    WHERE p.position_key = NEW.position_key
      AND i.pool = 'BENCHMARK'
  ) THEN
    RAISE EXCEPTION 'Lesson position cannot collide with benchmark position_key %', NEW.position_key
      USING ERRCODE = '23514', CONSTRAINT = 'pool_position_disjoint';
  END IF;

  IF NEW.exercise_version_id IS NOT NULL THEN
    SELECT i.pool, i.owner_principal_id, p.position_key
      INTO ev_pool, ev_owner, ev_pos_key
    FROM c2gm.exercise_versions ev
    JOIN c2gm.items i USING(item_id)
    JOIN c2gm.positions p USING(position_id)
    WHERE ev.exercise_version_id = NEW.exercise_version_id;
    IF NOT FOUND OR ev_pool <> 'TRAINING' OR ev_owner IS NOT NULL OR ev_pos_key IS DISTINCT FROM NEW.position_key THEN
      RAISE EXCEPTION 'Lesson practice item must belong to shared TRAINING pool with matching position_key'
        USING ERRCODE = '23514', CONSTRAINT = 'lesson_item_pool_valid';
    END IF;
  END IF;

  RETURN NEW;
END $$;

CREATE TRIGGER lesson_position_pool_guard
  BEFORE INSERT OR UPDATE ON c2gm.lesson_positions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_lesson_position_pool();

REVOKE ALL ON c2gm.lessons, c2gm.lesson_versions, c2gm.lesson_positions FROM PUBLIC;
REVOKE ALL ON FUNCTION c2gm.guard_pool_separation(), c2gm.guard_lesson_position_pool() FROM PUBLIC;
