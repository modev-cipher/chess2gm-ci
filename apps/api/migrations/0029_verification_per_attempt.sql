DO $$
DECLARE
  con_name name;
BEGIN
  FOR con_name IN
    SELECT conname
    FROM pg_catalog.pg_constraint
    WHERE conrelid = 'c2gm.challenge_verifications'::regclass
      AND contype = 'u'
      AND pg_catalog.pg_get_constraintdef(oid) = 'UNIQUE (challenge_id)'
  LOOP
    EXECUTE pg_catalog.format(
      'ALTER TABLE c2gm.challenge_verifications DROP CONSTRAINT %I',
      con_name
    );
  END LOOP;
END $$;

ALTER TABLE c2gm.challenge_verifications
  ADD CONSTRAINT challenge_verifications_attempt_unique UNIQUE (challenge_id, accepted_attempt_id);

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
