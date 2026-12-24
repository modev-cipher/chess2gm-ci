CREATE VIEW c2gm.rubric_outcome_candidates AS
SELECT s.submission_id::text,s.run_id::text,s.manifest_sha256::text,e.exercise_version_id::text,
       jsonb_build_object(
         'purpose',r.purpose,'effectiveReviewPolicy',r.review_policy,
         'countsTowardMastery',r.counts_toward_mastery
       ) AS run_context,
       a.audit_id::text AS baseline_id,a.grade,
       COALESCE(a.evidence->>'decision',CASE a.evidence->'familyResults'->>'DECISION'
         WHEN 'ABSENT' THEN 'FULL' WHEN 'PRESENT' THEN 'NOT_YET' END) AS decision,
       a.evidence AS baseline_evidence,limited.evidence AS limited_evidence,
       EXISTS(SELECT FROM c2gm.resolutions x WHERE x.run_id=r.run_id) AS resolved,
       EXISTS(SELECT FROM c2gm.audit_jobs j WHERE j.submission_id=s.submission_id
              AND j.state IN ('QUEUED','RUNNING')) AS has_live_job,
       (SELECT count(*) FROM c2gm.audit_jobs j WHERE j.submission_id=s.submission_id
        AND j.kind='RECOVERY') AS recovery_count
FROM c2gm.submissions s
JOIN c2gm.runs r USING(run_id)
JOIN c2gm.exercise_versions e USING(exercise_version_id)
LEFT JOIN c2gm.audit_baselines b USING(submission_id)
LEFT JOIN c2gm.audits a ON a.audit_id=b.audit_id
LEFT JOIN LATERAL (
  SELECT recent.evidence
  FROM c2gm.audits recent JOIN c2gm.audit_jobs j USING(job_id)
  WHERE recent.submission_id=s.submission_id AND j.kind IN ('INITIAL','RECOVERY')
    AND recent.status IN ('PARTIAL','FAILED')
  ORDER BY recent.created_at DESC,recent.audit_id DESC LIMIT 1
) limited ON true
WHERE r.purpose IS NOT NULL
  AND COALESCE(e.truth_source_type,'RUBRIC')='RUBRIC'
  AND COALESCE(e.interaction,'SINGLE')='SINGLE'
  AND NOT EXISTS(SELECT FROM c2gm.outcome_records o WHERE o.submission_id=s.submission_id);

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
