DO $$
DECLARE matching text[];
DECLARE constraint_name text;
BEGIN
  SELECT array_agg(conname::text ORDER BY conname) INTO matching
  FROM pg_constraint
  WHERE conrelid='c2gm.submissions'::regclass AND contype='c'
    AND pg_get_constraintdef(oid) LIKE '%schemaVersion%2.0.0%';
  IF cardinality(matching) IS DISTINCT FROM 2 THEN
    RAISE EXCEPTION 'Expected the two version 2.0 submission checks';
  END IF;
  FOREACH constraint_name IN ARRAY matching LOOP
    EXECUTE format('ALTER TABLE c2gm.submissions DROP CONSTRAINT %I',constraint_name);
  END LOOP;
END $$;

ALTER TABLE c2gm.submissions ADD CONSTRAINT submission_snapshot_version CHECK (
  COALESCE(
    snapshot->>'schemaVersion' IN ('2.0.0','2.1.0')
    AND snapshot->>'runId'=run_id
    AND snapshot->>'mode'=mode
    AND snapshot->>'lifecycle'='SUBMITTED',
    false
  )
);
