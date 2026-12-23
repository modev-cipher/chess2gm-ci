CREATE OR REPLACE FUNCTION c2gm.finish_audit(job c2gm.entity_id,worker c2gm.entity_id,token bigint,audit c2gm.entity_id,result_status text,faults jsonb,grade jsonb,evidence jsonb,supersedes c2gm.entity_id DEFAULT NULL)
RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE active c2gm.audit_jobs; target_run c2gm.entity_id; target_submission c2gm.entity_id;
BEGIN
  SELECT s.run_id,s.submission_id INTO target_run,target_submission
    FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id) WHERE j.job_id=job;
  IF NOT FOUND THEN RETURN false; END IF;
  -- A learner's next commit locks the run before referencing the previous submission.
  PERFORM 1 FROM c2gm.runs WHERE run_id=target_run FOR UPDATE;
  PERFORM 1 FROM c2gm.submissions WHERE submission_id=target_submission FOR UPDATE;
  SELECT * INTO active FROM c2gm.audit_jobs WHERE job_id=job FOR UPDATE;
  IF NOT FOUND OR active.state<>'RUNNING' OR active.lease_owner IS DISTINCT FROM worker
    OR active.lease_token IS DISTINCT FROM token OR active.lease_until<=clock_timestamp()
  THEN RETURN false; END IF;
  INSERT INTO c2gm.audits(audit_id,job_id,submission_id,manifest_sha256,input_sha256,status,faults,grade,evidence,lease_token,supersedes_audit_id)
    VALUES(audit,job,active.submission_id,active.manifest_sha256,active.input_sha256,result_status,faults,grade,evidence,token,supersedes);
  UPDATE c2gm.audit_jobs SET state=result_status,lease_owner=NULL,lease_until=NULL WHERE job_id=job;
  RETURN true;
END $$;
