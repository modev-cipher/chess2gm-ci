CREATE TABLE c2gm.command_receipts (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  operation text NOT NULL,
  command_key c2gm.entity_id NOT NULL,
  request_sha256 c2gm.sha256 NOT NULL,
  result jsonb NOT NULL CHECK (jsonb_typeof(result) = 'object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (principal_id, operation, command_key)
);

CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.command_receipts
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE FUNCTION c2gm.principal_scope(p c2gm.entity_id) RETURNS SETOF c2gm.entity_id
LANGUAGE sql STABLE AS $$ SELECT p $$;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
