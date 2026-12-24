CREATE TABLE c2gm.review_events (
  event_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  submission_id c2gm.entity_id,
  kind text NOT NULL CHECK (kind IN ('BLIND_CHECK_OFFERED','BLIND_CHECK_CONFIRMED','SELF_CHECK_OFFERED','HELP_REQUESTED')),
  sequence bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY (run_id,submission_id) REFERENCES c2gm.submissions(run_id,submission_id)
);

CREATE UNIQUE INDEX one_blind_review_event_kind ON c2gm.review_events(run_id,kind)
WHERE kind IN ('BLIND_CHECK_OFFERED','BLIND_CHECK_CONFIRMED');
CREATE INDEX review_events_by_run ON c2gm.review_events(run_id,sequence);

CREATE FUNCTION c2gm.guard_review_event() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE current_state text;
BEGIN
  SELECT state INTO current_state FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  IF current_state='RESOLVED' OR EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=NEW.run_id)
  THEN RAISE EXCEPTION 'Resolved runs cannot record a review event' USING ERRCODE='23514'; END IF;
  -- Allocate order after locking the run, including when two inserts began in reverse commit order.
  NEW.sequence := nextval(pg_get_serial_sequence('c2gm.review_events','sequence'));
  RETURN NEW;
END $$;

CREATE TRIGGER guard_review_event BEFORE INSERT ON c2gm.review_events
FOR EACH ROW EXECUTE FUNCTION c2gm.guard_review_event();
CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.review_events
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

ALTER TABLE c2gm.submissions ADD COLUMN blind_revision_of c2gm.entity_id;
ALTER TABLE c2gm.submissions
  ADD CONSTRAINT blind_revision_same_run FOREIGN KEY (run_id,blind_revision_of)
    REFERENCES c2gm.submissions(run_id,submission_id),
  ADD CONSTRAINT blind_revision_attempt_two CHECK (
    blind_revision_of IS NULL OR (attempt_index=2 AND blind_revision_of=initial_submission_id)
  );

DO $$
DECLARE matches name[];
BEGIN
  SELECT array_agg(conname) INTO matches FROM pg_constraint
  WHERE conrelid='c2gm.runs'::regclass AND contype='c'
    AND pg_get_constraintdef(oid) LIKE '%ANALYZING%'
    AND pg_get_constraintdef(oid) LIKE '%RECOVERABLE_ERROR%';
  IF cardinality(matches) IS DISTINCT FROM 1 THEN
    RAISE EXCEPTION 'Expected one run state constraint';
  END IF;
  EXECUTE format('ALTER TABLE c2gm.runs DROP CONSTRAINT %I',matches[1]);
END $$;

ALTER TABLE c2gm.runs ADD CONSTRAINT runs_state_check CHECK (state IN (
  'ANALYZING','BLIND_CHECK','AUDITING','SELF_CHECK','PINPOINT','SPARRING','RESOLVED','SUSPENDED','SKIPPED','RECOVERABLE_ERROR'
));

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
