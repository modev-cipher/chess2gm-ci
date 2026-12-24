DO $$
DECLARE audit_check text;
BEGIN
  SELECT conname::text INTO STRICT audit_check
  FROM pg_constraint
  WHERE conrelid='c2gm.resolutions'::regclass AND contype='c'
    AND pg_get_constraintdef(oid) LIKE '%verification_kind%SUBMISSION%final_audit_id IS NOT NULL%';
  EXECUTE format('ALTER TABLE c2gm.resolutions DROP CONSTRAINT %I',audit_check);
END $$;

ALTER TABLE c2gm.resolutions
  DROP CONSTRAINT resolutions_outcome_check,
  DROP CONSTRAINT resolutions_verification_kind_check,
  ADD CONSTRAINT resolutions_outcome_check CHECK (outcome IN (
    'INITIAL_SUCCESS','INITIAL_ASSISTED_SUCCESS','UNASSISTED_CORRECTION','ASSISTED_CORRECTION',
    'GIVEN_UP','CLOSED_WITHOUT_CORRECTION','CLOSED_NOT_ASSESSED','ABANDONED'
  )),
  ADD CONSTRAINT resolutions_verification_kind_check CHECK (verification_kind IN (
    'SUBMISSION','CHALLENGES','GIVE_UP','REVIEW_POLICY','EXPIRY'
  )),
  ADD CONSTRAINT resolution_policy_verification CHECK (
    (outcome IN ('CLOSED_WITHOUT_CORRECTION','CLOSED_NOT_ASSESSED'))=(verification_kind='REVIEW_POLICY')
    AND (outcome='ABANDONED')=(verification_kind='EXPIRY')
    AND (verification_kind NOT IN ('REVIEW_POLICY','EXPIRY') OR challenge_ids='[]'::jsonb)
  ),
  ADD CONSTRAINT resolution_final_audit_evidence CHECK (
    CASE verification_kind
      WHEN 'SUBMISSION' THEN final_audit_id IS NOT NULL
      WHEN 'REVIEW_POLICY' THEN outcome='CLOSED_NOT_ASSESSED' OR final_audit_id IS NOT NULL
      ELSE final_audit_id IS NULL
    END
  );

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
