CREATE TABLE c2gm.objective_cache (
  cache_key c2gm.sha256 PRIMARY KEY,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  result jsonb NOT NULL CHECK (
    jsonb_typeof(result)='object' AND result->>'status' IS NOT DISTINCT FROM 'COMPLETE'
  ),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
