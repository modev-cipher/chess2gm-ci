CREATE TABLE c2gm.game_analysis_jobs (
  job_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  source_game_id c2gm.entity_id NOT NULL,
  config_version c2gm.sha256 NOT NULL,
  manifest_sha256 c2gm.sha256 NOT NULL,
  state text NOT NULL CHECK (
    state IN ('QUEUED', 'WAITING_FOR_BUDGET', 'RUNNING', 'COMPLETE', 'CANCELLED', 'FAILED')
  ),
  priority integer NOT NULL DEFAULT 10,
  plies_done integer NOT NULL DEFAULT 0 CHECK (plies_done >= 0),
  lease_owner c2gm.entity_id,
  lease_until timestamptz,
  lease_token bigint NOT NULL DEFAULT 0 CHECK (lease_token >= 0),
  error_code text,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY (source_game_id, principal_id)
    REFERENCES c2gm.source_games(source_game_id, principal_id),
  UNIQUE (source_game_id, config_version),
  CHECK (
    (state = 'RUNNING' AND lease_owner IS NOT NULL AND lease_until IS NOT NULL)
    OR (state <> 'RUNNING' AND lease_owner IS NULL AND lease_until IS NULL)
  )
);

CREATE INDEX game_analysis_jobs_claim_idx
  ON c2gm.game_analysis_jobs(priority, created_at, job_id)
  WHERE state IN ('QUEUED', 'WAITING_FOR_BUDGET', 'RUNNING');

CREATE INDEX game_analysis_jobs_principal_idx
  ON c2gm.game_analysis_jobs(principal_id, created_at DESC);

CREATE TABLE c2gm.game_move_evals (
  source_game_id c2gm.entity_id NOT NULL REFERENCES c2gm.source_games,
  config_version c2gm.sha256 NOT NULL,
  ply integer NOT NULL CHECK (ply >= 0),
  eval jsonb NOT NULL CHECK (jsonb_typeof(eval) = 'object'),
  evaluated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (source_game_id, config_version, ply)
);

CREATE INDEX game_move_evals_daily_idx
  ON c2gm.game_move_evals(evaluated_at);

CREATE TABLE c2gm.game_measures (
  source_game_id c2gm.entity_id NOT NULL REFERENCES c2gm.source_games,
  config_version c2gm.sha256 NOT NULL,
  measures jsonb NOT NULL CHECK (jsonb_typeof(measures) = 'object'),
  computed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (source_game_id, config_version)
);

CREATE TABLE c2gm.game_baselines (
  baseline_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  time_control_class text NOT NULL CHECK (
    time_control_class IN ('BULLET', 'BLITZ', 'RAPID', 'CLASSICAL', 'UNKNOWN')
  ),
  handle text NOT NULL CHECK (length(btrim(handle)) BETWEEN 1 AND 128),
  platform text NOT NULL CHECK (platform IN ('CHESS_COM', 'LICHESS')),
  rule_version text NOT NULL CHECK (length(btrim(rule_version)) BETWEEN 1 AND 64),
  period_start timestamptz NOT NULL,
  period_end timestamptz NOT NULL,
  game_count integer NOT NULL CHECK (game_count >= 0),
  config_version c2gm.sha256 NOT NULL,
  figures jsonb CHECK (figures IS NULL OR jsonb_typeof(figures) = 'object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (period_end >= period_start),
  UNIQUE (
    principal_id, platform, handle, time_control_class,
    rule_version, period_start, period_end, config_version
  )
);

CREATE INDEX game_baselines_principal_idx
  ON c2gm.game_baselines(principal_id, platform, time_control_class, created_at DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.game_baselines
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
