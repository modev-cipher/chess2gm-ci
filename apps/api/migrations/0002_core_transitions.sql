ALTER TABLE c2gm.runs ADD CONSTRAINT run_owner_identity UNIQUE(run_id,principal_id);
ALTER TABLE c2gm.runs ADD CONSTRAINT linked_run_owner FOREIGN KEY(linked_run_id,principal_id) REFERENCES c2gm.runs(run_id,principal_id);
ALTER TABLE c2gm.runs ADD CHECK (linked_run_id IS NULL OR linked_run_id<>run_id);
ALTER TABLE c2gm.exercise_versions ADD UNIQUE(exercise_version_id,position_id);
ALTER TABLE c2gm.runs ADD CONSTRAINT exercise_position FOREIGN KEY(exercise_version_id,position_id) REFERENCES c2gm.exercise_versions(exercise_version_id,position_id);
ALTER TABLE c2gm.submissions ADD CHECK (COALESCE(snapshot->>'schemaVersion'='2.0.0' AND snapshot->>'runId'=run_id AND snapshot->>'mode'=mode AND snapshot->>'lifecycle'='SUBMITTED',false));
ALTER TABLE c2gm.audits ADD COLUMN lease_token bigint NOT NULL CHECK (lease_token > 0);

CREATE FUNCTION c2gm.guard_job() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s c2gm.submissions;
BEGIN
  IF TG_OP='INSERT' THEN
    SELECT * INTO s FROM c2gm.submissions WHERE submission_id=NEW.submission_id;
    IF s.submission_id IS NULL OR NEW.input_sha256<>s.snapshot_sha256 OR (NEW.kind='INITIAL' AND NEW.manifest_sha256<>s.manifest_sha256)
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
CREATE TRIGGER job_protocol BEFORE INSERT OR UPDATE ON c2gm.audit_jobs FOR EACH ROW EXECUTE FUNCTION c2gm.guard_job();

CREATE FUNCTION c2gm.claim_job(worker c2gm.entity_id,lease_seconds integer)
RETURNS SETOF c2gm.audit_jobs LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds NOT BETWEEN 1 AND 300 THEN RAISE EXCEPTION 'Invalid lease duration' USING ERRCODE='23514'; END IF;
  -- Exhausted expired work becomes an operational failure, never a chess fault.
  UPDATE c2gm.audit_jobs SET state='FAILED',lease_owner=NULL,lease_until=NULL
   WHERE state='RUNNING' AND lease_until<=clock_timestamp() AND attempts>=max_attempts;
  RETURN QUERY WITH candidate AS (
    SELECT job_id FROM c2gm.audit_jobs WHERE available_at<=clock_timestamp() AND attempts<max_attempts
      AND (state='QUEUED' OR (state='RUNNING' AND lease_until<=clock_timestamp()))
    ORDER BY available_at,created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1
  ) UPDATE c2gm.audit_jobs j SET state='RUNNING',lease_owner=worker,lease_until=clock_timestamp()+make_interval(secs=>lease_seconds),
      lease_token=j.lease_token+1,attempts=j.attempts+1
    FROM candidate c WHERE j.job_id=c.job_id RETURNING j.*;
END $$;

CREATE FUNCTION c2gm.heartbeat_job(job c2gm.entity_id,worker c2gm.entity_id,token bigint,lease_seconds integer)
RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds NOT BETWEEN 1 AND 300 THEN RETURN false; END IF;
  UPDATE c2gm.audit_jobs SET lease_until=clock_timestamp()+make_interval(secs=>lease_seconds)
   WHERE job_id=job AND lease_owner=worker AND lease_token=token AND state='RUNNING' AND lease_until>clock_timestamp();
  RETURN FOUND;
END $$;

CREATE FUNCTION c2gm.record_work(unit c2gm.entity_id,worker c2gm.entity_id,token bigint,result_state text,payload jsonb)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE job c2gm.audit_jobs; target c2gm.work_units;
BEGIN
  SELECT * INTO target FROM c2gm.work_units WHERE work_unit_id=unit;
  IF target.work_unit_id IS NULL THEN RETURN false; END IF;
  SELECT * INTO job FROM c2gm.audit_jobs WHERE job_id=target.job_id FOR UPDATE;
  IF job.state<>'RUNNING' OR job.lease_owner<>worker OR job.lease_token<>token OR job.lease_until<=clock_timestamp() THEN RETURN false; END IF;
  IF result_state NOT IN ('COMPLETE','PARTIAL','FAILED','TERMINAL') OR jsonb_typeof(payload)<>'object' THEN RETURN false; END IF;
  IF NOT COALESCE(payload->>'jobId'=job.job_id AND payload->>'submissionId'=job.submission_id
    AND payload->>'inputSha256'=job.input_sha256 AND payload->>'evaluatorManifestSha256'=job.manifest_sha256
    AND payload->>'workUnitId'=unit AND payload->>'coverageKey'=target.coverage_key
    AND payload->>'leaseToken'=token::text AND payload->>'status'=result_state,false) THEN RETURN false; END IF;
  IF (result_state='TERMINAL')<>(COALESCE(payload->>'terminal','') IN ('CHECKMATE','STALEMATE','DRAW'))
    OR (result_state='FAILED')<>(COALESCE(payload->>'error','')<>'')
    OR (result_state='COMPLETE' AND (payload->'score' IS NULL OR payload->'score'='null'::jsonb))
  THEN RETURN false; END IF;
  IF target.state IN ('COMPLETE','TERMINAL') THEN
    RETURN target.result=payload AND target.accepted_lease_token=token;
  END IF;
  UPDATE c2gm.work_units SET state=result_state,result=payload,accepted_lease_token=token WHERE work_unit_id=unit;
  RETURN true;
END $$;

CREATE FUNCTION c2gm.guard_audit() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE job c2gm.audit_jobs;
BEGIN
  PERFORM 1 FROM c2gm.submissions WHERE submission_id=NEW.submission_id FOR UPDATE;
  SELECT * INTO job FROM c2gm.audit_jobs WHERE job_id=NEW.job_id FOR UPDATE;
  IF job.job_id IS NULL OR job.state<>'RUNNING' OR job.lease_token<>NEW.lease_token OR job.lease_until<=clock_timestamp()
    OR NEW.input_sha256<>job.input_sha256 OR NEW.manifest_sha256<>job.manifest_sha256
  THEN RAISE EXCEPTION 'Stale or mismatched audit completion' USING ERRCODE='23514'; END IF;
  IF NEW.status='COMPLETE' AND (NOT EXISTS(SELECT FROM c2gm.work_units WHERE job_id=NEW.job_id AND required)
    OR EXISTS(SELECT FROM c2gm.work_units WHERE job_id=NEW.job_id AND required AND state NOT IN ('COMPLETE','TERMINAL')))
  THEN RAISE EXCEPTION 'Required audit coverage incomplete' USING ERRCODE='23514'; END IF;
  IF EXISTS(SELECT FROM jsonb_array_elements(NEW.faults) f WHERE NOT COALESCE(length(f->>'faultId') BETWEEN 1 AND 128 AND length(f->>'code')>0 AND f->>'code'<>'NONE_SOUND' AND length(f->>'nodeId')>0,false))
    OR (SELECT count(*)<>count(DISTINCT f->>'faultId') FROM jsonb_array_elements(NEW.faults) f)
  THEN RAISE EXCEPTION 'Ambiguous fault identity' USING ERRCODE='23514'; END IF;
  -- Allocate order under the submission lock so the first committed COMPLETE stays first.
  NEW.sequence := nextval(pg_get_serial_sequence('c2gm.audits','sequence'));
  RETURN NEW;
END $$;
CREATE TRIGGER audit_protocol BEFORE INSERT ON c2gm.audits FOR EACH ROW EXECUTE FUNCTION c2gm.guard_audit();

CREATE FUNCTION c2gm.finish_audit(job c2gm.entity_id,worker c2gm.entity_id,token bigint,audit c2gm.entity_id,result_status text,faults jsonb,grade jsonb,evidence jsonb,supersedes c2gm.entity_id DEFAULT NULL)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs;
BEGIN
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=job FOR UPDATE;
  IF active.job_id IS NULL OR active.state<>'RUNNING' OR active.lease_owner<>worker OR active.lease_token<>token OR active.lease_until<=clock_timestamp() THEN RETURN false; END IF;
  INSERT INTO c2gm.audits(audit_id,job_id,submission_id,manifest_sha256,input_sha256,status,faults,grade,evidence,lease_token,supersedes_audit_id)
   VALUES(audit,job,active.submission_id,active.manifest_sha256,active.input_sha256,result_status,faults,grade,evidence,token,supersedes);
  UPDATE c2gm.audit_jobs SET state=result_status,lease_owner=NULL,lease_until=NULL WHERE job_id=job;
  RETURN true;
END $$;

CREATE FUNCTION c2gm.cancel_job(job c2gm.entity_id,principal c2gm.entity_id) RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
  UPDATE c2gm.audit_jobs j SET state='CANCELLED',lease_owner=NULL,lease_until=NULL FROM c2gm.submissions s
   WHERE j.job_id=job AND j.submission_id=s.submission_id AND s.principal_id=principal AND j.state IN ('QUEUED','RUNNING');
  RETURN FOUND;
END $$;

CREATE FUNCTION c2gm.guard_help() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE run c2gm.runs;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=NEW.run_id) THEN RAISE EXCEPTION 'Resolution already records the assistance classification' USING ERRCODE='23514'; END IF;
  IF run.block_id IS NOT NULL AND EXISTS(SELECT FROM c2gm.training_blocks WHERE block_id=run.block_id AND closed_at IS NULL)
    OR (NEW.tier='EVAL_BAR' AND run.drill<>'ASSISTED_EVAL_BAR')
    OR (NEW.tier<>'EVAL_BAR' AND NEW.submission_id IS NULL)
  THEN RAISE EXCEPTION 'Assistance not permitted in this stage' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER help_protocol BEFORE INSERT ON c2gm.help_commands FOR EACH ROW EXECUTE FUNCTION c2gm.guard_help();

CREATE FUNCTION c2gm.guard_challenge() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE audit_run c2gm.entity_id;
BEGIN
  SELECT s.run_id INTO audit_run FROM c2gm.audits a JOIN c2gm.submissions s USING(submission_id) WHERE a.audit_id=NEW.source_audit_id AND a.status='COMPLETE';
  IF audit_run IS DISTINCT FROM NEW.run_id OR EXISTS(SELECT FROM jsonb_array_elements_text(NEW.fault_ids) f WHERE NOT EXISTS(
    SELECT FROM c2gm.audits a,jsonb_array_elements(a.faults) af WHERE a.audit_id=NEW.source_audit_id AND af->>'faultId'=f))
  THEN RAISE EXCEPTION 'Challenge must reference retained faults in its own run' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER challenge_protocol BEFORE INSERT ON c2gm.challenges FOR EACH ROW EXECUTE FUNCTION c2gm.guard_challenge();

CREATE FUNCTION c2gm.guard_resolution() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE first c2gm.submissions; baseline c2gm.audits; final c2gm.audits; helped boolean;
BEGIN
  PERFORM 1 FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  SELECT * INTO first FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  SELECT a.* INTO baseline FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id) WHERE b.submission_id=first.submission_id;
  IF first.submission_id IS DISTINCT FROM NEW.initial_submission_id OR baseline.audit_id IS DISTINCT FROM NEW.initial_audit_id
  THEN RAISE EXCEPTION 'Original submission/audit baseline is fixed' USING ERRCODE='23514'; END IF;
  SELECT EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id AND authorized_at<=NEW.resolved_at) INTO helped;
  IF NEW.outcome='GIVEN_UP' THEN RETURN NEW; END IF;
  IF baseline.audit_id IS NULL OR (NEW.outcome IN ('INITIAL_SUCCESS','UNASSISTED_CORRECTION') AND helped)
    OR (NEW.outcome IN ('INITIAL_ASSISTED_SUCCESS','ASSISTED_CORRECTION') AND NOT helped)
    OR (NEW.outcome LIKE 'INITIAL_%' AND (jsonb_array_length(baseline.faults)<>0 OR NEW.final_submission_id<>NEW.initial_submission_id))
    OR (NEW.outcome LIKE '%CORRECTION' AND jsonb_array_length(baseline.faults)=0)
  THEN RAISE EXCEPTION 'Outcome conflicts with original/assistance evidence' USING ERRCODE='23514'; END IF;
  IF NEW.verification_kind='SUBMISSION' THEN
    SELECT * INTO final FROM c2gm.audits WHERE audit_id=NEW.final_audit_id;
    IF final.audit_id IS NULL OR final.status<>'COMPLETE' OR jsonb_array_length(final.faults)<>0 OR final.created_at>NEW.resolved_at
      OR (NEW.outcome='UNASSISTED_CORRECTION' AND NEW.initial_submission_id=NEW.final_submission_id)
    THEN RAISE EXCEPTION 'Sound completed final evidence required' USING ERRCODE='23514'; END IF;
  ELSIF NEW.verification_kind='CHALLENGES' THEN
    IF NEW.outcome<>'ASSISTED_CORRECTION' OR jsonb_array_length(NEW.challenge_ids)=0
      OR (SELECT count(*)<>count(DISTINCT id) FROM jsonb_array_elements_text(NEW.challenge_ids) id)
      OR EXISTS(SELECT FROM jsonb_array_elements_text(NEW.challenge_ids) id WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c JOIN c2gm.challenge_verifications v USING(challenge_id)
        WHERE c.challenge_id=id AND c.run_id=NEW.run_id AND c.source_audit_id=baseline.audit_id
          AND v.manifest_sha256=baseline.manifest_sha256 AND v.remaining_fault_ids='[]' AND v.completed_at<=NEW.resolved_at))
      OR EXISTS(SELECT FROM jsonb_array_elements(baseline.faults) f WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c WHERE c.challenge_id IN (SELECT jsonb_array_elements_text(NEW.challenge_ids)) AND c.fault_ids ? (f->>'faultId')))
    THEN RAISE EXCEPTION 'Every required fault needs verified assisted repair' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER resolution_protocol BEFORE INSERT ON c2gm.resolutions FOR EACH ROW EXECUTE FUNCTION c2gm.guard_resolution();

REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
