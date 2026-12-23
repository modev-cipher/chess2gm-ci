-- Item verification evidence, item content/admission provenance, and DB-enforced pool separation (T-031-01..06).

CREATE TABLE c2gm.key_verifications (
  verification_id c2gm.entity_id PRIMARY KEY,
  exercise_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.exercise_versions,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  depth integer NOT NULL CHECK (depth > 0),
  margin_cp integer NOT NULL CHECK (margin_cp >= 0),
  readings jsonb NOT NULL CHECK (jsonb_typeof(readings) = 'array'),
  result text NOT NULL CHECK (result IN ('PASS', 'FAIL', 'INCONCLUSIVE')),
  details jsonb NOT NULL CHECK (jsonb_typeof(details) = 'object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (exercise_version_id, manifest_sha256)
);
CREATE INDEX key_verifications_version_created
  ON c2gm.key_verifications(exercise_version_id, created_at DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.key_verifications
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

ALTER TABLE c2gm.exercise_versions
  ADD COLUMN content_sha256 c2gm.sha256,
  ADD COLUMN admission_route text CHECK (
    admission_route IS NULL
    OR admission_route IN (
      'PUBLISHED_ANNOTATION',
      'SECOND_REVIEWER',
      'SELF_REKEY',
      'ENGINE_ONLY',
      'TABLEBASE_ONLY',
      'REPERTOIRE_OWNER'
    )
  ),
  ADD COLUMN withdrawn_from c2gm.entity_id REFERENCES c2gm.exercise_versions;

CREATE INDEX exercise_versions_item_content
  ON c2gm.exercise_versions(item_id, content_sha256)
  WHERE content_sha256 IS NOT NULL;

CREATE INDEX positions_position_key
  ON c2gm.positions(position_key)
  WHERE position_key IS NOT NULL;

CREATE FUNCTION c2gm.guard_pool_separation() RETURNS trigger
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

  -- Serialize concurrent insertions claiming the same position_key across TRAINING vs BENCHMARK (`T-031-04`).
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

  RETURN NEW;
END $$;

CREATE TRIGGER pool_separation_guard
  BEFORE INSERT ON c2gm.exercise_versions
  FOR EACH ROW EXECUTE FUNCTION c2gm.guard_pool_separation();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
