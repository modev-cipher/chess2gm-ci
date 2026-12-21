CREATE VIEW c2gm.published_outcomes AS
SELECT o.*
FROM c2gm.outcome_records o
JOIN c2gm.runs r USING(run_id)
LEFT JOIN c2gm.training_blocks b ON b.block_id = r.block_id
WHERE EXISTS (SELECT FROM c2gm.resolutions res WHERE res.run_id = o.run_id)
  AND (r.block_id IS NULL OR b.closed_at IS NOT NULL);

CREATE TABLE c2gm.progression_run_state (
  run_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.runs,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  phase_state text NOT NULL CHECK (
    phase_state IN ('UNRESOLVED', 'ASSESSMENT_PENDING', 'APPLIED')
  ),
  counted_resolution boolean NOT NULL DEFAULT false,
  first_outcome_applied boolean NOT NULL DEFAULT false,
  projection_version text NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE c2gm.evidence_projection (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  mode c2gm.mode NOT NULL,
  skill text NOT NULL,
  theme c2gm.entity_id NOT NULL,
  depth text NOT NULL,
  purpose text NOT NULL,
  truth_source_type text NOT NULL,
  exposure text NOT NULL CHECK (exposure IN ('FIRST_EXPOSURE', 'REPEAT_EXPOSURE')),
  difficulty_band smallint NOT NULL CHECK (difficulty_band BETWEEN 1 AND 5),
  projection_version text NOT NULL,
  n bigint NOT NULL DEFAULT 0 CHECK (n >= 0),
  decision_counts jsonb NOT NULL CHECK (jsonb_typeof(decision_counts) = 'object'),
  justification_counts jsonb NOT NULL CHECK (jsonb_typeof(justification_counts) = 'object'),
  not_assessed_n bigint NOT NULL DEFAULT 0 CHECK (not_assessed_n >= 0),
  last_outcome_at timestamptz,
  PRIMARY KEY (
    principal_id, mode, skill, theme, depth, purpose,
    truth_source_type, exposure, difficulty_band, projection_version
  )
);

CREATE INDEX evidence_projection_principal_idx
  ON c2gm.evidence_projection(principal_id, mode, skill, theme);

CREATE TABLE c2gm.resolution_metrics (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  mode c2gm.mode NOT NULL,
  drill text NOT NULL,
  projection_version text NOT NULL,
  assessed_first_attempts bigint NOT NULL DEFAULT 0 CHECK (assessed_first_attempts >= 0),
  initially_flawed bigint NOT NULL DEFAULT 0 CHECK (initially_flawed >= 0),
  unassisted_corrections bigint NOT NULL DEFAULT 0 CHECK (unassisted_corrections >= 0),
  corrected_at_blind_check bigint NOT NULL DEFAULT 0 CHECK (corrected_at_blind_check >= 0),
  assisted_corrections bigint NOT NULL DEFAULT 0 CHECK (assisted_corrections >= 0),
  closed_without_correction bigint NOT NULL DEFAULT 0 CHECK (closed_without_correction >= 0),
  given_up bigint NOT NULL DEFAULT 0 CHECK (given_up >= 0),
  abandoned bigint NOT NULL DEFAULT 0 CHECK (abandoned >= 0),
  unresolved bigint NOT NULL DEFAULT 0 CHECK (unresolved >= 0),
  assessment_pending bigint NOT NULL DEFAULT 0 CHECK (assessment_pending >= 0),
  skipped bigint NOT NULL DEFAULT 0 CHECK (skipped >= 0),
  PRIMARY KEY (principal_id, mode, drill, projection_version)
);

CREATE TABLE c2gm.fault_family_metrics (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  mode c2gm.mode NOT NULL,
  drill text NOT NULL,
  family text NOT NULL,
  exposure text NOT NULL CHECK (exposure IN ('FIRST_EXPOSURE', 'REPEAT_EXPOSURE')),
  difficulty_band smallint NOT NULL CHECK (difficulty_band BETWEEN 1 AND 5),
  projection_version text NOT NULL,
  assessed_n bigint NOT NULL DEFAULT 0 CHECK (assessed_n >= 0),
  present_n bigint NOT NULL DEFAULT 0 CHECK (present_n >= 0),
  PRIMARY KEY (
    principal_id, mode, drill, family, exposure, difficulty_band, projection_version
  )
);

CREATE TABLE c2gm.review_schedule (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  item_id c2gm.entity_id NOT NULL,
  theme c2gm.entity_id NOT NULL,
  kind text NOT NULL CHECK (kind IN ('RETENTION', 'TRANSFER', 'MAINTENANCE')),
  due_at timestamptz NOT NULL,
  interval_index integer NOT NULL DEFAULT 0 CHECK (interval_index >= 0),
  settings_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.settings_versions,
  last_outcome_at timestamptz NOT NULL,
  PRIMARY KEY (principal_id, item_id, theme, kind)
);

CREATE INDEX review_schedule_due_idx
  ON c2gm.review_schedule(principal_id, kind, due_at);

CREATE TABLE c2gm.item_statistics (
  item_id c2gm.entity_id NOT NULL REFERENCES c2gm.items,
  level_band integer NOT NULL CHECK (level_band BETWEEN 1 AND 10),
  projection_version text NOT NULL,
  attempts bigint NOT NULL DEFAULT 0 CHECK (attempts >= 0),
  decision_counts jsonb NOT NULL CHECK (jsonb_typeof(decision_counts) = 'object'),
  PRIMARY KEY (item_id, level_band, projection_version)
);

CREATE TABLE c2gm.goals (
  goal_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  kind text NOT NULL CHECK (kind IN ('ONLINE_RATING', 'FIDE_SELF_REPORTED', 'TRAINING_DAYS')),
  detail jsonb NOT NULL CHECK (jsonb_typeof(detail) = 'object'),
  weighting_enabled boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  ended_at timestamptz
);

CREATE INDEX goals_principal_idx ON c2gm.goals(principal_id, created_at DESC);

CREATE TABLE c2gm.weekly_targets (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  week_start date NOT NULL,
  target_days integer NOT NULL CHECK (target_days BETWEEN 1 AND 7),
  timezone text NOT NULL DEFAULT 'UTC',
  enabled boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (principal_id, week_start)
);

CREATE TABLE c2gm.kept_positions (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  item_id c2gm.entity_id NOT NULL REFERENCES c2gm.items,
  kept_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  removed_at timestamptz
);

CREATE UNIQUE INDEX kept_positions_active_unique
  ON c2gm.kept_positions(principal_id, item_id)
  WHERE removed_at IS NULL;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
