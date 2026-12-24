-- Forward-only corrections. Do not rewrite the six previously exercised migrations.
ALTER TABLE c2gm.resolutions ALTER COLUMN initial_submission_id DROP NOT NULL;
ALTER TABLE c2gm.resolutions ALTER COLUMN final_submission_id DROP NOT NULL;
ALTER TABLE c2gm.resolutions ADD CHECK (
  (initial_submission_id IS NOT NULL AND final_submission_id IS NOT NULL)
  OR (outcome='GIVEN_UP' AND initial_submission_id IS NULL AND final_submission_id IS NULL AND initial_audit_id IS NULL));
ALTER TABLE c2gm.drafts ADD CHECK (revision<=9007199254740991);
ALTER TABLE c2gm.runs ADD CHECK (revision<=9007199254740991);
ALTER TABLE c2gm.audit_jobs ADD CHECK (lease_token<=9007199254740991);

CREATE FUNCTION c2gm.valid_identity_array(value jsonb) RETURNS boolean LANGUAGE sql IMMUTABLE AS $$
 SELECT CASE WHEN jsonb_typeof(value)<>'array' THEN false ELSE
   NOT EXISTS(SELECT FROM jsonb_array_elements(value) v WHERE jsonb_typeof(v)<>'string' OR length(v#>>'{}') NOT BETWEEN 1 AND 128)
   AND (SELECT count(*)=count(DISTINCT v) FROM jsonb_array_elements(value) v) END
$$;
ALTER TABLE c2gm.challenges ADD CHECK (c2gm.valid_identity_array(fault_ids));
ALTER TABLE c2gm.challenge_verifications ADD CHECK (c2gm.valid_identity_array(remaining_fault_ids) AND jsonb_typeof(evidence)='object');
ALTER TABLE c2gm.resolutions ADD CHECK (c2gm.valid_identity_array(challenge_ids));

CREATE FUNCTION c2gm.guard_run_manifest() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE frozen c2gm.sha256;
BEGIN
  PERFORM 1 FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  SELECT manifest_sha256 INTO frozen FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  IF frozen IS NOT NULL AND NEW.manifest_sha256<>frozen THEN
    RAISE EXCEPTION 'Cognitive retries must retain the run evaluator; reprocess separately' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER frozen_run_manifest BEFORE INSERT ON c2gm.submissions FOR EACH ROW EXECUTE FUNCTION c2gm.guard_run_manifest();

CREATE OR REPLACE FUNCTION c2gm.guard_audit_purpose() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE purpose text; frozen_manifest c2gm.sha256; previous c2gm.audits;
BEGIN
  SELECT j.kind,s.manifest_sha256 INTO purpose,frozen_manifest FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id) WHERE j.job_id=NEW.job_id;
  IF (purpose IN ('INITIAL','RECOVERY') AND NEW.manifest_sha256<>frozen_manifest)
    OR (purpose='REPROCESS' AND NEW.supersedes_audit_id IS NULL)
  THEN RAISE EXCEPTION 'Audit purpose/configuration lineage mismatch' USING ERRCODE='23514'; END IF;
  IF NEW.supersedes_audit_id IS NOT NULL THEN
    SELECT * INTO previous FROM c2gm.audits WHERE audit_id=NEW.supersedes_audit_id AND submission_id=NEW.submission_id;
    IF previous.audit_id IS NULL OR NEW.supersedes_audit_id=NEW.audit_id THEN
      RAISE EXCEPTION 'Reprocessing references retained earlier evidence, never itself' USING ERRCODE='23514';
    END IF;
  END IF;
  IF EXISTS(SELECT FROM jsonb_array_elements(NEW.faults) f WHERE NOT EXISTS(
     SELECT FROM c2gm.submissions s WHERE s.submission_id=NEW.submission_id AND (s.snapshot->'nodes') ? (f->>'nodeId')))
  THEN RAISE EXCEPTION 'Fault node is outside its immutable snapshot' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.record_work(unit c2gm.entity_id,worker c2gm.entity_id,token bigint,result_state text,payload jsonb)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE job c2gm.audit_jobs; target c2gm.work_units; objective boolean;
BEGIN
  SELECT * INTO target FROM c2gm.work_units WHERE work_unit_id=unit;
  IF target.work_unit_id IS NULL THEN RETURN false; END IF;
  SELECT * INTO job FROM c2gm.audit_jobs WHERE job_id=target.job_id FOR UPDATE;
  -- Read result state after the job lock; a concurrent completion must not be overwritten.
  SELECT * INTO target FROM c2gm.work_units WHERE work_unit_id=unit FOR UPDATE;
  IF job.state<>'RUNNING' OR job.lease_owner<>worker OR job.lease_token<>token OR job.lease_until<=clock_timestamp() THEN RETURN false; END IF;
  IF result_state NOT IN ('COMPLETE','PARTIAL','FAILED','TERMINAL') OR jsonb_typeof(payload) IS DISTINCT FROM 'object' THEN RETURN false; END IF;
  IF NOT COALESCE(payload->>'jobId'=job.job_id AND payload->>'submissionId'=job.submission_id
    AND payload->>'inputSha256'=job.input_sha256 AND payload->>'evaluatorManifestSha256'=job.manifest_sha256
    AND payload->>'workUnitId'=unit AND payload->>'coverageKey'=target.coverage_key
    AND payload->>'leaseToken'=token::text AND payload->>'status'=result_state,false) THEN RETURN false; END IF;
  objective := target.kind IN ('ENTERED_NODE','REQUIRED_REPLY');
  IF (result_state='TERMINAL')<>(COALESCE(payload->>'terminal','') IN ('CHECKMATE','STALEMATE','DRAW'))
    OR (result_state='FAILED')<>(COALESCE(payload->>'error','')<>'')
    OR (result_state='COMPLETE' AND objective AND (payload->'score' IS NULL OR payload->'score'='null'::jsonb))
    OR (result_state='COMPLETE' AND NOT objective AND jsonb_typeof(payload->'assessment') IS DISTINCT FROM 'object')
    OR (result_state='TERMINAL' AND NOT objective)
  THEN RETURN false; END IF;
  IF target.state IN ('COMPLETE','TERMINAL') THEN RETURN target.result=payload AND target.accepted_lease_token=token; END IF;
  UPDATE c2gm.work_units SET state=result_state,result=payload,accepted_lease_token=token WHERE work_unit_id=unit;
  RETURN true;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_challenge() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE source c2gm.audits; audit_run c2gm.entity_id; purpose text;
BEGIN
  SELECT * INTO source FROM c2gm.audits WHERE audit_id=NEW.source_audit_id;
  SELECT s.run_id,j.kind INTO audit_run,purpose FROM c2gm.audits a
    JOIN c2gm.submissions s USING(submission_id) JOIN c2gm.audit_jobs j USING(job_id) WHERE a.audit_id=NEW.source_audit_id;
  IF source.audit_id IS NULL OR source.status<>'COMPLETE' OR purpose='REPROCESS' OR audit_run IS DISTINCT FROM NEW.run_id
    OR NOT EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=source.submission_id AND audit_id=source.audit_id)
    OR EXISTS(SELECT FROM jsonb_array_elements_text(NEW.fault_ids) f WHERE NOT EXISTS(
      SELECT FROM jsonb_array_elements(source.faults) af WHERE af->>'faultId'=f))
  THEN RAISE EXCEPTION 'Challenge requires canonical completed fault evidence in its own run' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;

CREATE FUNCTION c2gm.guard_challenge_verification() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE frozen c2gm.sha256; entered timestamptz;
BEGIN
  SELECT a.manifest_sha256 INTO frozen FROM c2gm.challenges c JOIN c2gm.audits a ON a.audit_id=c.source_audit_id WHERE c.challenge_id=NEW.challenge_id;
  SELECT entered_at INTO entered FROM c2gm.challenge_attempts WHERE challenge_id=NEW.challenge_id AND attempt_id=NEW.accepted_attempt_id;
  IF NEW.manifest_sha256 IS DISTINCT FROM frozen OR entered IS NULL OR NEW.completed_at<entered THEN
    RAISE EXCEPTION 'Challenge verification must retain its evaluator and actual attempt' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER challenge_verification_protocol BEFORE INSERT ON c2gm.challenge_verifications FOR EACH ROW EXECUTE FUNCTION c2gm.guard_challenge_verification();

CREATE OR REPLACE FUNCTION c2gm.guard_resolution() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE first c2gm.submissions; latest c2gm.submissions; baseline c2gm.audits; current_audit c2gm.audits; helped boolean;
BEGIN
  PERFORM 1 FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  SELECT * INTO first FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  SELECT * INTO latest FROM c2gm.submissions WHERE run_id=NEW.run_id ORDER BY attempt_index DESC LIMIT 1;
  SELECT a.* INTO baseline FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id) WHERE b.submission_id=first.submission_id AND a.created_at<=NEW.resolved_at;
  SELECT a.* INTO current_audit FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id) WHERE b.submission_id=latest.submission_id AND a.created_at<=NEW.resolved_at;
  IF first.submission_id IS DISTINCT FROM NEW.initial_submission_id OR latest.submission_id IS DISTINCT FROM NEW.final_submission_id
    OR baseline.audit_id IS DISTINCT FROM NEW.initial_audit_id OR latest.created_at>NEW.resolved_at
  THEN RAISE EXCEPTION 'Resolution retains the original baseline and latest committed snapshot' USING ERRCODE='23514'; END IF;
  SELECT EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id AND authorized_at<=NEW.resolved_at) INTO helped;
  IF NEW.outcome='GIVEN_UP' THEN RETURN NEW; END IF;
  IF baseline.audit_id IS NULL OR latest.submission_id IS NULL
    OR (NEW.outcome IN ('INITIAL_SUCCESS','UNASSISTED_CORRECTION') AND helped)
    OR (NEW.outcome IN ('INITIAL_ASSISTED_SUCCESS','ASSISTED_CORRECTION') AND NOT helped)
    OR (NEW.outcome LIKE 'INITIAL_%' AND jsonb_array_length(baseline.faults)<>0)
    OR (NEW.outcome LIKE '%CORRECTION' AND jsonb_array_length(baseline.faults)=0)
  THEN RAISE EXCEPTION 'Outcome conflicts with original/assistance evidence' USING ERRCODE='23514'; END IF;
  IF NEW.verification_kind='SUBMISSION' THEN
    IF current_audit.audit_id IS NULL OR current_audit.audit_id<>NEW.final_audit_id OR jsonb_array_length(current_audit.faults)<>0
      OR (NEW.outcome='UNASSISTED_CORRECTION' AND NEW.initial_submission_id=NEW.final_submission_id)
    THEN RAISE EXCEPTION 'Success requires the sound canonical baseline of the current snapshot' USING ERRCODE='23514'; END IF;
  ELSIF NEW.verification_kind='CHALLENGES' THEN
    IF NEW.outcome NOT IN ('ASSISTED_CORRECTION','INITIAL_ASSISTED_SUCCESS') OR current_audit.audit_id IS NULL
      OR jsonb_array_length(current_audit.faults)=0 OR jsonb_array_length(NEW.challenge_ids)=0
      OR EXISTS(SELECT FROM jsonb_array_elements_text(NEW.challenge_ids) id WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c JOIN c2gm.challenge_verifications v USING(challenge_id)
        WHERE c.challenge_id=id AND c.run_id=NEW.run_id AND c.source_audit_id=current_audit.audit_id
          AND v.manifest_sha256=current_audit.manifest_sha256 AND v.remaining_fault_ids='[]' AND v.completed_at<=NEW.resolved_at))
      OR EXISTS(SELECT FROM jsonb_array_elements(current_audit.faults) f WHERE NOT EXISTS(
        SELECT FROM c2gm.challenges c WHERE c.challenge_id IN (SELECT jsonb_array_elements_text(NEW.challenge_ids)) AND c.fault_ids ? (f->>'faultId')))
    THEN RAISE EXCEPTION 'Every current-snapshot fault needs verified assisted repair' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_help() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE run c2gm.runs; latest c2gm.submissions;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=NEW.run_id) THEN RAISE EXCEPTION 'Assistance classification is final' USING ERRCODE='23514'; END IF;
  IF run.block_id IS NOT NULL AND EXISTS(SELECT FROM c2gm.training_blocks WHERE block_id=run.block_id AND closed_at IS NULL)
    OR (NEW.tier='EVAL_BAR' AND run.drill<>'ASSISTED_EVAL_BAR')
  THEN RAISE EXCEPTION 'Assistance is not permitted in this stage' USING ERRCODE='23514'; END IF;
  IF NEW.tier IN ('PINPOINT','GEOMETRIC_HINT') THEN
    SELECT * INTO latest FROM c2gm.submissions WHERE run_id=NEW.run_id ORDER BY attempt_index DESC LIMIT 1;
    IF latest.submission_id IS NULL OR NEW.submission_id IS DISTINCT FROM latest.submission_id OR NOT EXISTS(
      SELECT FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id) WHERE b.submission_id=latest.submission_id AND jsonb_array_length(a.faults)>0)
    THEN RAISE EXCEPTION 'A clue requires the current completed flawed assessment' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;
CREATE FUNCTION c2gm.solution_requires_giveup() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.tier='SOLUTION' AND NOT EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=NEW.run_id AND outcome='GIVEN_UP')
  THEN RAISE EXCEPTION 'Solution authorization and give-up must commit together' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE CONSTRAINT TRIGGER terminal_solution AFTER INSERT ON c2gm.help_commands DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION c2gm.solution_requires_giveup();
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
