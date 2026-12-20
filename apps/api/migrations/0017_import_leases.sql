ALTER TABLE c2gm.import_jobs
  ADD COLUMN lease_owner c2gm.entity_id,
  ADD COLUMN lease_until timestamptz,
  ADD COLUMN lease_token bigint NOT NULL DEFAULT 0 CHECK (lease_token>=0),
  ADD COLUMN created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
  ADD COLUMN counts jsonb NOT NULL DEFAULT '{"fetched":0,"stored":0,"duplicates":0,"unsupported":0,"refused":0}'
    CHECK (jsonb_typeof(counts)='object'),
  ADD COLUMN error_code text,
  ADD COLUMN max_games bigint NOT NULL DEFAULT 2000 CHECK (max_games BETWEEN 1 AND 4294967295);

UPDATE c2gm.import_jobs SET state='QUEUED' WHERE state='RUNNING';

WITH ranked AS (
  SELECT import_id,row_number() OVER (PARTITION BY principal_id,platform ORDER BY import_id) AS ordinal
  FROM c2gm.import_jobs WHERE state='QUEUED'
)
UPDATE c2gm.import_jobs j SET state='FAILED',error_code='LEGACY_IMPORT_CONFLICT'
FROM ranked r WHERE j.import_id=r.import_id AND r.ordinal>1;

ALTER TABLE c2gm.import_jobs
  ADD CONSTRAINT import_job_lease_state CHECK (
    (state='RUNNING' AND lease_owner IS NOT NULL AND lease_until IS NOT NULL)
    OR (state<>'RUNNING' AND lease_owner IS NULL AND lease_until IS NULL)
  );

CREATE UNIQUE INDEX import_jobs_one_live_per_platform
  ON c2gm.import_jobs(principal_id,platform) WHERE state IN ('QUEUED','RUNNING');
CREATE INDEX import_jobs_claim_order
  ON c2gm.import_jobs(created_at,import_id) WHERE state IN ('QUEUED','RUNNING');
CREATE INDEX source_games_principal_content
  ON c2gm.source_games(principal_id,platform,content_sha256);
