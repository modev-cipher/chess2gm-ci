CREATE FUNCTION c2gm.apply_erasure_marker() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  UPDATE c2gm.principals SET erased_at=NEW.erased_at WHERE principal_id=NEW.principal_id;
  UPDATE c2gm.credentials SET revoked_at=NEW.erased_at WHERE principal_id=NEW.principal_id AND revoked_at IS NULL;
  RETURN NEW;
END $$;
CREATE TRIGGER invalidate_erased_principal AFTER INSERT ON c2gm.erasure_tombstones FOR EACH ROW EXECUTE FUNCTION c2gm.apply_erasure_marker();
CREATE FUNCTION c2gm.no_identity_resurrection() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF OLD.erased_at IS NOT NULL AND NEW.erased_at IS DISTINCT FROM OLD.erased_at THEN
    RAISE EXCEPTION 'Erased identity cannot be resurrected' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER erased_principal_is_final BEFORE UPDATE ON c2gm.principals FOR EACH ROW EXECUTE FUNCTION c2gm.no_identity_resurrection();
CREATE TRIGGER retain_job_intent BEFORE DELETE ON c2gm.audit_jobs FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();
CREATE TRIGGER retain_coverage BEFORE DELETE ON c2gm.work_units FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();
CREATE FUNCTION c2gm.guard_personal_source() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NOT EXISTS(SELECT FROM c2gm.positions WHERE position_id=NEW.position_id AND owner_principal_id=NEW.principal_id)
  THEN RAISE EXCEPTION 'Personal source requires an owner-scoped position' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER personal_position_owner BEFORE INSERT ON c2gm.position_sources FOR EACH ROW EXECUTE FUNCTION c2gm.guard_personal_source();
CREATE FUNCTION c2gm.guard_audit_purpose() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE purpose text; frozen_manifest c2gm.sha256;
BEGIN
  SELECT j.kind,s.manifest_sha256 INTO purpose,frozen_manifest FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id) WHERE j.job_id=NEW.job_id;
  IF (purpose IN ('INITIAL','RECOVERY') AND NEW.manifest_sha256<>frozen_manifest)
    OR (purpose='REPROCESS' AND NEW.supersedes_audit_id IS NULL)
  THEN RAISE EXCEPTION 'Audit purpose/configuration lineage mismatch' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER audit_purpose BEFORE INSERT ON c2gm.audits FOR EACH ROW EXECUTE FUNCTION c2gm.guard_audit_purpose();
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
