-- Allow key verification retries after INCONCLUSIVE runs or under different (depth, margin_cp) settings.

ALTER TABLE c2gm.key_verifications
  DROP CONSTRAINT key_verifications_exercise_version_id_manifest_sha256_key;

CREATE UNIQUE INDEX key_verifications_definitive_scope_idx
  ON c2gm.key_verifications(exercise_version_id, manifest_sha256, depth, margin_cp)
  WHERE result <> 'INCONCLUSIVE';

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
