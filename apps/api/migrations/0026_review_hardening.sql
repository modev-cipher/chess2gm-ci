CREATE INDEX runs_awaiting_blind_check ON c2gm.runs(principal_id,run_id) WHERE state='BLIND_CHECK';

ALTER TABLE c2gm.exposures ADD CONSTRAINT exposure_run_owner
  FOREIGN KEY(run_id,principal_id) REFERENCES c2gm.runs(run_id,principal_id);

CREATE OR REPLACE FUNCTION c2gm.claim_job(worker c2gm.entity_id,lease_seconds integer)
RETURNS SETOF c2gm.audit_jobs LANGUAGE plpgsql AS $$
BEGIN
  IF lease_seconds IS NULL OR lease_seconds NOT BETWEEN 1 AND 300 THEN
    RAISE EXCEPTION 'Invalid lease duration' USING ERRCODE='23514';
  END IF;
  RETURN QUERY WITH candidate AS (
    SELECT job_id FROM c2gm.audit_jobs queued WHERE available_at<=clock_timestamp() AND attempts<max_attempts
      AND (state='QUEUED' OR (state='RUNNING' AND lease_until<=clock_timestamp()))
      AND EXISTS(
        SELECT FROM c2gm.submissions s JOIN c2gm.principals p USING(principal_id)
        WHERE s.submission_id=queued.submission_id AND p.erased_at IS NULL
          AND (p.expires_at IS NULL OR p.expires_at>clock_timestamp())
          AND NOT EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id)
      )
      ORDER BY available_at,created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1
  ) UPDATE c2gm.audit_jobs j SET state='RUNNING',lease_owner=worker,lease_until=clock_timestamp()+make_interval(secs=>lease_seconds),
      lease_token=j.lease_token+1,attempts=j.attempts+1
    FROM candidate c WHERE j.job_id=c.job_id RETURNING j.*;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_run() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (NEW.run_id,NEW.principal_id,NEW.mode,NEW.drill,NEW.position_id,NEW.exercise_version_id,
      NEW.analysis_origin,NEW.linked_run_id,NEW.block_id,NEW.purpose,NEW.review_policy,NEW.counts_toward_mastery)
     IS DISTINCT FROM (
      OLD.run_id,OLD.principal_id,OLD.mode,OLD.drill,OLD.position_id,OLD.exercise_version_id,
      OLD.analysis_origin,OLD.linked_run_id,OLD.block_id,OLD.purpose,OLD.review_policy,OLD.counts_toward_mastery)
  THEN RAISE EXCEPTION 'Run identity, mode, provenance and review context are frozen' USING ERRCODE='23514'; END IF;
  IF OLD.state='RESOLVED' AND NEW.state<>'RESOLVED'
  THEN RAISE EXCEPTION 'A resolved run stays resolved' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION c2gm.guard_resolution() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE run c2gm.runs; first c2gm.submissions; latest c2gm.submissions;
        baseline c2gm.audits; current_audit c2gm.audits; helped boolean;
BEGIN
  SELECT * INTO run FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  SELECT * INTO first FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  SELECT * INTO latest FROM c2gm.submissions WHERE run_id=NEW.run_id ORDER BY attempt_index DESC LIMIT 1;
  SELECT a.* INTO baseline FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id)
    WHERE b.submission_id=first.submission_id AND a.created_at<=NEW.resolved_at;
  SELECT a.* INTO current_audit FROM c2gm.audit_baselines b JOIN c2gm.audits a USING(audit_id)
    WHERE b.submission_id=latest.submission_id AND a.created_at<=NEW.resolved_at;
  IF first.submission_id IS DISTINCT FROM NEW.initial_submission_id
    OR latest.submission_id IS DISTINCT FROM NEW.final_submission_id
    OR baseline.audit_id IS DISTINCT FROM NEW.initial_audit_id OR latest.created_at>NEW.resolved_at
  THEN RAISE EXCEPTION 'Resolution retains the original baseline and latest committed snapshot' USING ERRCODE='23514'; END IF;
  IF NEW.outcome='GIVEN_UP' THEN RETURN NEW; END IF;

  IF NEW.outcome='ABANDONED' THEN
    IF first.submission_id IS NULL OR EXISTS(
        SELECT FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
        WHERE s.run_id=NEW.run_id AND j.state IN ('QUEUED','RUNNING')
      ) OR EXISTS(SELECT FROM c2gm.training_blocks WHERE block_id=run.block_id AND closed_at IS NULL)
    THEN RAISE EXCEPTION 'Expiry requires a stored attempt without live work or an open block' USING ERRCODE='23514'; END IF;
    RETURN NEW;
  END IF;

  IF NEW.outcome IN ('CLOSED_WITHOUT_CORRECTION','CLOSED_NOT_ASSESSED') THEN
    IF first.submission_id IS NULL OR run.review_policy IS NULL
      OR run.review_policy NOT IN ('IMMEDIATE','DEFERRED')
      OR EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id)
    THEN RAISE EXCEPTION 'Policy closure requires an unassisted attempt under an eligible review policy' USING ERRCODE='23514'; END IF;
    IF NEW.outcome='CLOSED_WITHOUT_CORRECTION' THEN
      IF baseline.audit_id IS NULL OR jsonb_array_length(baseline.faults)=0
        OR current_audit.audit_id IS NULL OR current_audit.audit_id IS DISTINCT FROM NEW.final_audit_id
        OR jsonb_array_length(current_audit.faults)=0
      THEN RAISE EXCEPTION 'Policy closure requires flawed original and current assessment' USING ERRCODE='23514'; END IF;
    ELSIF EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=latest.submission_id)
      OR EXISTS(
        SELECT FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id)
        WHERE s.run_id=NEW.run_id AND j.kind<>'REPROCESS' AND j.state IN ('QUEUED','RUNNING')
      )
      OR (NEW.final_audit_id IS NOT NULL AND NOT EXISTS(
          SELECT FROM c2gm.audits a JOIN c2gm.audit_jobs j USING(job_id)
          WHERE a.audit_id=NEW.final_audit_id AND a.submission_id=latest.submission_id
            AND a.status IN ('PARTIAL','FAILED') AND j.kind<>'REPROCESS' AND a.created_at<=NEW.resolved_at
      ))
    THEN RAISE EXCEPTION 'Unassessed closure requires an unassessed current submission' USING ERRCODE='23514'; END IF;
    RETURN NEW;
  END IF;

  SELECT EXISTS(SELECT FROM c2gm.help_commands WHERE run_id=NEW.run_id AND authorized_at<=NEW.resolved_at) INTO helped;
  IF baseline.audit_id IS NULL OR latest.submission_id IS NULL
    OR (NEW.outcome IN ('INITIAL_SUCCESS','UNASSISTED_CORRECTION') AND helped)
    OR (NEW.outcome IN ('INITIAL_ASSISTED_SUCCESS','ASSISTED_CORRECTION') AND NOT helped)
    OR (NEW.outcome IN ('INITIAL_SUCCESS','INITIAL_ASSISTED_SUCCESS') AND jsonb_array_length(baseline.faults)<>0)
    OR (NEW.outcome IN ('UNASSISTED_CORRECTION','ASSISTED_CORRECTION') AND jsonb_array_length(baseline.faults)=0)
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

CREATE OR REPLACE FUNCTION c2gm.guard_outcome_record() RETURNS trigger LANGUAGE plpgsql AS $$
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

  IF NEW.audit_id IS NULL AND NEW.decision<>'NOT_ASSESSED'
  THEN RAISE EXCEPTION 'An assessed outcome requires its complete graded audit' USING ERRCODE='23514'; END IF;

  IF NEW.audit_id IS NOT NULL THEN
    SELECT * INTO audit FROM c2gm.audits WHERE audit_id=NEW.audit_id;
    SELECT kind INTO audit_kind FROM c2gm.audit_jobs WHERE job_id=audit.job_id;
    IF audit.manifest_sha256 IS DISTINCT FROM NEW.manifest_sha256 OR audit_kind='REPROCESS'
      OR (NEW.decision='NOT_ASSESSED' AND audit.status='COMPLETE' AND audit.grade IS NOT NULL)
      OR (NEW.decision<>'NOT_ASSESSED' AND (audit.status<>'COMPLETE' OR audit.grade IS NULL))
    THEN RAISE EXCEPTION 'Outcome disagrees with the operational audit evidence' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;

CREATE FUNCTION c2gm.cancel_inactive_jobs(batch integer) RETURNS integer LANGUAGE plpgsql AS $$
DECLARE cancelled integer;
BEGIN
  WITH inactive AS (
    SELECT j.job_id FROM c2gm.audit_jobs j
    JOIN c2gm.submissions s USING(submission_id)
    JOIN c2gm.principals p ON p.principal_id=s.principal_id
    WHERE (j.state='QUEUED' OR (j.state='RUNNING' AND j.lease_until<=clock_timestamp()))
      AND (p.erased_at IS NOT NULL OR p.expires_at<=clock_timestamp()
        OR EXISTS(SELECT FROM c2gm.erasure_tombstones t WHERE t.principal_id=p.principal_id))
    ORDER BY j.job_id LIMIT batch FOR UPDATE OF j SKIP LOCKED
  ) UPDATE c2gm.audit_jobs j SET state='CANCELLED',lease_owner=NULL,lease_until=NULL
    FROM inactive WHERE j.job_id=inactive.job_id;
  GET DIAGNOSTICS cancelled = ROW_COUNT;
  RETURN cancelled;
END $$;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
