-- Adaptive skill/depth allocation and immutable session plans (`T-035-02`, `T-035-03`).

CREATE TABLE c2gm.session_plans (
  plan_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  settings_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.settings_versions,
  idempotency_key c2gm.entity_id NOT NULL,
  parent_plan_id c2gm.entity_id REFERENCES c2gm.session_plans(plan_id),
  minutes integer NOT NULL CHECK (minutes BETWEEN 1 AND 240),
  allocation jsonb NOT NULL CHECK (jsonb_typeof(allocation) = 'object'),
  reasons jsonb NOT NULL CHECK (jsonb_typeof(reasons) = 'object'),
  items jsonb NOT NULL CHECK (jsonb_typeof(items) = 'array'),
  difficulty_suggestion jsonb CHECK (
    difficulty_suggestion IS NULL OR jsonb_typeof(difficulty_suggestion) = 'object'
  ),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (principal_id, idempotency_key)
);

CREATE INDEX session_plans_principal_created
  ON c2gm.session_plans(principal_id, created_at DESC, plan_id);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.session_plans
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
