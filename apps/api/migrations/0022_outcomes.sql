CREATE TABLE c2gm.settings_versions (
  settings_version_id c2gm.entity_id PRIMARY KEY,
  settings jsonb NOT NULL CHECK (jsonb_typeof(settings)='object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.settings_versions
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

INSERT INTO c2gm.settings_versions(settings_version_id,settings) VALUES (
  'foundation-provisional-1',
  '{
    "provisional":true,
    "justificationFullAt":1.0,
    "justificationPartialAt":0.5,
    "importMaxGames":2000,
    "reliableChange":null,
    "minimumGames":null,
    "minimumItems":null,
    "baselineRule":null,
    "benchmarkLength":null,
    "benchmarkCadence":null,
    "subscoreCriteria":null,
    "gameAnalysis":null
  }'
);

CREATE FUNCTION c2gm.valid_outcome_families(value jsonb,unassessed boolean)
RETURNS boolean LANGUAGE sql IMMUTABLE AS $$
  SELECT CASE WHEN jsonb_typeof(value)<>'array' THEN false ELSE
    NOT EXISTS (
      SELECT FROM jsonb_array_elements(value) AS elem(item)
      WHERE CASE WHEN jsonb_typeof(item)='object' THEN
        item-'family'-'status'<>'{}' OR NOT COALESCE(
          jsonb_typeof(item->'family')='string'
          AND length(item->>'family') BETWEEN 1 AND 128
          AND item->>'status' IN ('PRESENT','ABSENT','NOT_ASSESSED')
          AND (NOT unassessed OR item->>'status'='NOT_ASSESSED'),false)
      ELSE true END
    )
    AND (SELECT count(*)=count(DISTINCT item->>'family') FROM jsonb_array_elements(value) AS elem(item))
  END
$$;

CREATE TABLE c2gm.outcome_records (
  submission_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  audit_id c2gm.entity_id,
  decision text NOT NULL CHECK (decision IN ('FULL','PARTIAL','NOT_YET','NOT_ASSESSED')),
  justification text CHECK (justification IN ('FULL','PARTIAL','NOT_YET','NOT_ASSESSED')),
  truth_source_type text NOT NULL CHECK (truth_source_type IN (
    'RUBRIC','PREPARED_SOLUTION','ACCEPT_SET','KEYED_ANSWER','TABLEBASE','REPERTOIRE'
  )),
  purpose text NOT NULL,
  review_policy text NOT NULL,
  counts_toward_mastery boolean NOT NULL,
  exercise_version_id c2gm.entity_id REFERENCES c2gm.exercise_versions,
  settings_version_id c2gm.entity_id NOT NULL REFERENCES c2gm.settings_versions,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  fault_families jsonb NOT NULL CHECK (
    c2gm.valid_outcome_families(fault_families,decision='NOT_ASSESSED')
  ),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY(run_id,submission_id) REFERENCES c2gm.submissions(run_id,submission_id),
  FOREIGN KEY(submission_id,audit_id) REFERENCES c2gm.audits(submission_id,audit_id)
);

CREATE FUNCTION c2gm.guard_outcome_record() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE run c2gm.runs; submission c2gm.submissions; audit c2gm.audits;
        authored_truth text; audit_kind text;
BEGIN
  SELECT * INTO submission FROM c2gm.submissions WHERE submission_id=NEW.submission_id;
  SELECT * INTO run FROM c2gm.runs WHERE run_id=submission.run_id;
  IF run.purpose IS NULL OR (NEW.run_id,NEW.principal_id,NEW.manifest_sha256)
      IS DISTINCT FROM (submission.run_id,submission.principal_id,submission.manifest_sha256)
    OR (NEW.exercise_version_id,NEW.purpose,NEW.review_policy,NEW.counts_toward_mastery)
      IS DISTINCT FROM (run.exercise_version_id,run.purpose,run.review_policy,run.counts_toward_mastery)
  THEN RAISE EXCEPTION 'Outcome must retain the submitted run context and evaluator' USING ERRCODE='23514'; END IF;

  SELECT truth_source_type INTO authored_truth FROM c2gm.exercise_versions
    WHERE exercise_version_id=run.exercise_version_id;
  IF NEW.truth_source_type<>COALESCE(authored_truth,'RUBRIC')
  THEN RAISE EXCEPTION 'Outcome must retain the exercise truth source' USING ERRCODE='23514'; END IF;

  IF NEW.audit_id IS NOT NULL THEN
    SELECT * INTO audit FROM c2gm.audits WHERE audit_id=NEW.audit_id;
    SELECT kind INTO audit_kind FROM c2gm.audit_jobs WHERE job_id=audit.job_id;
    IF audit.manifest_sha256 IS DISTINCT FROM NEW.manifest_sha256 OR audit_kind='REPROCESS'
      OR (NEW.decision='NOT_ASSESSED' AND audit.status='COMPLETE' AND audit.grade IS NOT NULL)
    THEN RAISE EXCEPTION 'Outcome disagrees with the operational audit evidence' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE TRIGGER outcome_record_binding BEFORE INSERT ON c2gm.outcome_records
FOR EACH ROW EXECUTE FUNCTION c2gm.guard_outcome_record();

CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.outcome_records
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON c2gm.settings_versions,c2gm.outcome_records FROM PUBLIC;
REVOKE ALL ON FUNCTION c2gm.valid_outcome_families(jsonb,boolean),c2gm.guard_outcome_record() FROM PUBLIC;
