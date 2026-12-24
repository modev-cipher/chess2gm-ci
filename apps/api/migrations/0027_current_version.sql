CREATE VIEW c2gm.current_exercise_versions AS
SELECT DISTINCT ON (item_id)
  exercise_version_id,
  position_id,
  item_id,
  version_number,
  status,
  verification_sha256
FROM c2gm.exercise_versions
WHERE item_id IS NOT NULL
ORDER BY item_id, version_number DESC;

CREATE FUNCTION c2gm.guard_run_current_version() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_item_id text;
  v_current_id text;
  v_current_status text;
BEGIN
  IF NEW.exercise_version_id IS NULL THEN
    RETURN NEW;
  END IF;

  SELECT e.item_id
  INTO v_item_id
  FROM c2gm.exercise_versions e
  WHERE e.exercise_version_id = NEW.exercise_version_id;

  IF NOT FOUND OR v_item_id IS NULL THEN
    RETURN NEW;
  END IF;

  -- Serializes with insert_exercise_version's item FOR UPDATE lock so run starts cannot read a stale version.
  PERFORM 1
  FROM c2gm.items i
  WHERE i.item_id = v_item_id
  FOR SHARE;

  SELECT c.exercise_version_id, c.status
  INTO v_current_id, v_current_status
  FROM c2gm.current_exercise_versions c
  WHERE c.item_id = v_item_id;

  IF v_current_id IS DISTINCT FROM NEW.exercise_version_id
     OR (v_current_status <> 'VALIDATED' AND NEW.counts_toward_mastery IS DISTINCT FROM false) THEN
    RAISE EXCEPTION 'exercise version % is not the current scorable version for item %',
      NEW.exercise_version_id, v_item_id
      USING ERRCODE = '23514', CONSTRAINT = 'run_current_version';
  END IF;

  RETURN NEW;
END;
$$;

CREATE TRIGGER run_current_version
  BEFORE INSERT ON c2gm.runs
  FOR EACH ROW
  EXECUTE FUNCTION c2gm.guard_run_current_version();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
