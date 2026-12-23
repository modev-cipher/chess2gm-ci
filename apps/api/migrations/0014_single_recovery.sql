CREATE UNIQUE INDEX one_live_operational_job
ON c2gm.audit_jobs(submission_id)
WHERE kind IN ('INITIAL','RECOVERY') AND state IN ('QUEUED','RUNNING');

CREATE OR REPLACE FUNCTION c2gm.guard_job() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s c2gm.submissions;
BEGIN
  IF TG_OP='INSERT' THEN
    SELECT * INTO s FROM c2gm.submissions WHERE submission_id=NEW.submission_id;
    IF s.submission_id IS NULL OR NEW.input_sha256<>s.snapshot_sha256 OR (NEW.kind IN ('INITIAL','RECOVERY') AND NEW.manifest_sha256<>s.manifest_sha256)
    THEN RAISE EXCEPTION 'Job input/configuration mismatch' USING ERRCODE='23514'; END IF;
  ELSE
    IF (NEW.job_id,NEW.submission_id,NEW.input_sha256,NEW.manifest_sha256,NEW.kind,NEW.max_attempts)
      IS DISTINCT FROM (OLD.job_id,OLD.submission_id,OLD.input_sha256,OLD.manifest_sha256,OLD.kind,OLD.max_attempts)
      OR (OLD.state IN ('COMPLETE','PARTIAL','FAILED','CANCELLED') AND NEW IS DISTINCT FROM OLD)
    THEN RAISE EXCEPTION 'Frozen or terminal job' USING ERRCODE='23514'; END IF;
    IF NEW.lease_token<>OLD.lease_token AND NOT (NEW.state='RUNNING' AND NEW.lease_token=OLD.lease_token+1 AND NEW.attempts=OLD.attempts+1 AND
      (OLD.state='QUEUED' OR (OLD.state='RUNNING' AND OLD.lease_until<=clock_timestamp())))
    THEN RAISE EXCEPTION 'Invalid lease transition' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;
REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
