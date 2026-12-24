CREATE TABLE c2gm.submission_legality (
  submission_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.submissions,
  rules_version text NOT NULL,
  facts jsonb NOT NULL CHECK (jsonb_typeof(facts) = 'object')
);

CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.submission_legality
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
