ALTER TABLE c2gm.items
  ADD COLUMN access_tier text NOT NULL DEFAULT 'FREE',
  ADD CONSTRAINT items_access_tier_check CHECK (access_tier IN ('FREE', 'PRO')),
  ADD CONSTRAINT items_pro_shared_training_check
    CHECK (access_tier <> 'PRO' OR (pool = 'TRAINING' AND owner_principal_id IS NULL)),
  ADD CONSTRAINT items_licensed_source_is_pro_check
    CHECK (owner_principal_id IS NOT NULL OR access_tier = 'PRO'
           OR lower(source->>'sourceId') !~ '^(book|gm)-');

CREATE FUNCTION c2gm.guard_lesson_item_access() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, c2gm, pg_temp AS $$
BEGIN
  IF EXISTS (
    SELECT FROM c2gm.exercise_versions ev
    JOIN c2gm.items i USING(item_id)
    WHERE ev.exercise_version_id = NEW.exercise_version_id
      AND i.access_tier = 'PRO'
  ) THEN
    RAISE EXCEPTION 'A lesson cannot contain a PRO exercise'
      USING ERRCODE = '23514', CONSTRAINT = 'lesson_item_free_access';
  END IF;
  RETURN NEW;
END $$;

ALTER FUNCTION c2gm.guard_lesson_item_access() OWNER TO c2gm_fn_owner;

CREATE TRIGGER lesson_item_access_guard
  BEFORE INSERT OR UPDATE ON c2gm.lesson_positions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_lesson_item_access();

REVOKE ALL ON FUNCTION c2gm.guard_lesson_item_access() FROM PUBLIC;
