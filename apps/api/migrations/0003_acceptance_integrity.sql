-- The remote acceptance transaction may not commit an orphaned submission.
CREATE FUNCTION c2gm.require_durable_intent() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NOT EXISTS(SELECT FROM c2gm.audit_jobs WHERE submission_id=NEW.submission_id AND kind='INITIAL')
  THEN RAISE EXCEPTION 'Durable initial audit intent required before commit' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE CONSTRAINT TRIGGER durable_acceptance AFTER INSERT ON c2gm.submissions DEFERRABLE INITIALLY DEFERRED
 FOR EACH ROW EXECUTE FUNCTION c2gm.require_durable_intent();
CREATE FUNCTION c2gm.freeze_work_plan() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_OP='UPDATE' AND (NEW.work_unit_id,NEW.job_id,NEW.coverage_key,NEW.kind,NEW.input,NEW.required)
    IS DISTINCT FROM (OLD.work_unit_id,OLD.job_id,OLD.coverage_key,OLD.kind,OLD.input,OLD.required)
  THEN RAISE EXCEPTION 'Work-unit input and coverage are frozen' USING ERRCODE='23514'; END IF;
  IF EXISTS(SELECT FROM c2gm.audit_jobs WHERE job_id=NEW.job_id AND state IN ('COMPLETE','PARTIAL','FAILED','CANCELLED'))
  THEN RAISE EXCEPTION 'Terminal audit work is frozen' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER fixed_work_plan BEFORE INSERT OR UPDATE ON c2gm.work_units FOR EACH ROW EXECUTE FUNCTION c2gm.freeze_work_plan();
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
