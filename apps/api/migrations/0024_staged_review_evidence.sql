CREATE VIEW c2gm.staged_review_evidence AS
SELECT r.run_id,r.state,
       original.submission_id AS initial_submission_id,initial_audit.audit_id AS initial_audit_id,
       jsonb_array_length(initial_audit.faults)>0 AS initial_faults,
       latest.submission_id AS latest_submission_id,latest_audit.audit_id AS latest_audit_id,
       jsonb_array_length(latest_audit.faults)>0 AS latest_faults,
       EXISTS(SELECT FROM c2gm.review_events offered WHERE offered.run_id=r.run_id
                AND offered.kind='BLIND_CHECK_OFFERED'
                AND NOT EXISTS(SELECT FROM c2gm.review_events confirmed WHERE confirmed.run_id=r.run_id
                  AND confirmed.kind='BLIND_CHECK_CONFIRMED' AND confirmed.sequence>offered.sequence)) AS blind_pending,
       EXISTS(SELECT FROM c2gm.help_commands h WHERE h.run_id=r.run_id) AS help_authorized,
       EXISTS(SELECT FROM c2gm.review_events offered WHERE offered.run_id=r.run_id
                AND offered.kind='SELF_CHECK_OFFERED' AND offered.submission_id=latest.submission_id) AS self_check_offered,
       CASE WHEN missing.submission_id IS NULL THEN NULL
            WHEN EXISTS(SELECT FROM c2gm.audit_jobs j WHERE j.submission_id=missing.submission_id
                 AND j.kind IN ('INITIAL','RECOVERY') AND j.state IN ('QUEUED','RUNNING')) THEN 'AUDITING'
            ELSE 'RECOVERABLE_ERROR' END AS pending_audit_state
FROM c2gm.runs r
JOIN c2gm.submissions original ON original.run_id=r.run_id AND original.attempt_index=1
CROSS JOIN LATERAL (
  SELECT s.submission_id FROM c2gm.submissions s WHERE s.run_id=r.run_id ORDER BY s.attempt_index DESC LIMIT 1
) latest
LEFT JOIN c2gm.audit_baselines first_pin ON first_pin.submission_id=original.submission_id
LEFT JOIN c2gm.audits initial_audit ON initial_audit.audit_id=first_pin.audit_id
LEFT JOIN c2gm.audit_baselines latest_pin ON latest_pin.submission_id=latest.submission_id
LEFT JOIN c2gm.audits latest_audit ON latest_audit.audit_id=latest_pin.audit_id
CROSS JOIN LATERAL (
  SELECT CASE WHEN latest_pin.audit_id IS NULL THEN latest.submission_id
              WHEN first_pin.audit_id IS NULL THEN original.submission_id END AS submission_id
) missing
WHERE r.review_policy='STAGED' AND r.state<>'RESOLVED'
  AND NOT EXISTS(SELECT FROM c2gm.resolutions x WHERE x.run_id=r.run_id);

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
