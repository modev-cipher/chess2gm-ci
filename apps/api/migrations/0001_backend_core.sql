-- Ordinary API/worker roles must not own tables or inherit pg_database_owner.
-- Database-owner DELETE is reserved for explicit retention/erasure maintenance.
CREATE SCHEMA c2gm;
CREATE DOMAIN c2gm.entity_id AS text CHECK (length(VALUE) BETWEEN 1 AND 128);
CREATE DOMAIN c2gm.sha256 AS text CHECK (VALUE ~ '^[a-f0-9]{64}$');
CREATE DOMAIN c2gm.mode AS text CHECK (VALUE IN ('GUIDED','STANDARD','STRICT_OTB'));

CREATE TABLE c2gm.principals (
  principal_id c2gm.entity_id PRIMARY KEY,
  kind text NOT NULL CHECK (kind IN ('GUEST','ACCOUNT')),
  expires_at timestamptz,
  erased_at timestamptz,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (kind <> 'GUEST' OR expires_at IS NOT NULL)
);
CREATE TABLE c2gm.credentials (
  credential_sha256 c2gm.sha256 PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  expires_at timestamptz NOT NULL,
  revoked_at timestamptz
);
CREATE INDEX credentials_owner ON c2gm.credentials(principal_id);
CREATE TABLE c2gm.erasure_tombstones (
  principal_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.principals,
  erased_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  generation bigint NOT NULL CHECK (generation > 0)
);
CREATE TABLE c2gm.positions (
  position_id c2gm.entity_id PRIMARY KEY,
  root_fen text NOT NULL CHECK (length(root_fen) <= 160),
  history jsonb NOT NULL CHECK (jsonb_typeof(history)='object'),
  provenance jsonb NOT NULL CHECK (jsonb_typeof(provenance)='object'),
  rights_status text NOT NULL CHECK (rights_status IN ('SYNTHETIC','USABLE','PENDING'))
);
CREATE TABLE c2gm.evaluator_manifests (
  manifest_sha256 c2gm.sha256 PRIMARY KEY,
  descriptor jsonb NOT NULL CHECK (jsonb_typeof(descriptor)='object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE c2gm.exercise_versions (
  exercise_version_id c2gm.entity_id PRIMARY KEY,
  position_id c2gm.entity_id NOT NULL REFERENCES c2gm.positions,
  rubric jsonb NOT NULL CHECK (jsonb_typeof(rubric)='object'),
  status text NOT NULL CHECK (status IN ('DRAFT','VALIDATED')),
  verification_sha256 c2gm.sha256,
  CHECK (status <> 'VALIDATED' OR verification_sha256 IS NOT NULL)
);
CREATE TABLE c2gm.training_blocks (
  block_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  closed_at timestamptz,
  duration_ms bigint NOT NULL CHECK (duration_ms > 0),
  UNIQUE(block_id,principal_id)
);
CREATE TABLE c2gm.runs (
  run_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  position_id c2gm.entity_id NOT NULL REFERENCES c2gm.positions,
  exercise_version_id c2gm.entity_id REFERENCES c2gm.exercise_versions,
  mode c2gm.mode NOT NULL,
  drill text NOT NULL CHECK (drill IN ('MIXED','NEXT_MOVE','FIND_THE_WIN','QUESTION','RESOURCE_HUNT','CLEAN_CONVERSION','CHECKPOINT_369','TIMED_MIXED_BLOCK','ASSISTED_EVAL_BAR')),
  analysis_origin text NOT NULL CHECK (analysis_origin IN ('FIRST_EXPOSURE','REPEAT_EXPOSURE','RETROSPECTIVE')),
  linked_run_id c2gm.entity_id REFERENCES c2gm.runs,
  block_id c2gm.entity_id,
  state text NOT NULL DEFAULT 'ANALYZING' CHECK (state IN ('ANALYZING','AUDITING','SELF_CHECK','PINPOINT','SPARRING','RESOLVED','SUSPENDED','SKIPPED','RECOVERABLE_ERROR')),
  revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(run_id,principal_id,mode),
  FOREIGN KEY(block_id,principal_id) REFERENCES c2gm.training_blocks(block_id,principal_id),
  CHECK ((drill='TIMED_MIXED_BLOCK')=(block_id IS NOT NULL))
);
CREATE INDEX runs_owner_created ON c2gm.runs(principal_id,created_at);
CREATE TABLE c2gm.drafts (
  draft_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  base_submission_id c2gm.entity_id,
  revision bigint NOT NULL CHECK (revision >= 0),
  snapshot jsonb NOT NULL CHECK (jsonb_typeof(snapshot)='object'),
  conflict_of c2gm.entity_id REFERENCES c2gm.drafts,
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE c2gm.submissions (
  submission_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL,
  principal_id c2gm.entity_id NOT NULL,
  mode c2gm.mode NOT NULL,
  attempt_index integer NOT NULL CHECK (attempt_index BETWEEN 1 AND 1024),
  initial_submission_id c2gm.entity_id NOT NULL,
  previous_submission_id c2gm.entity_id,
  idempotency_key c2gm.entity_id NOT NULL,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  snapshot jsonb NOT NULL,
  canonical_bytes bytea NOT NULL CHECK (octet_length(canonical_bytes) <= 2097152),
  snapshot_sha256 c2gm.sha256 NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(run_id,attempt_index), UNIQUE(run_id,submission_id), UNIQUE(principal_id,idempotency_key),
  FOREIGN KEY(run_id,principal_id,mode) REFERENCES c2gm.runs(run_id,principal_id,mode),
  FOREIGN KEY(run_id,initial_submission_id) REFERENCES c2gm.submissions(run_id,submission_id) DEFERRABLE INITIALLY DEFERRED,
  FOREIGN KEY(run_id,previous_submission_id) REFERENCES c2gm.submissions(run_id,submission_id),
  CHECK (snapshot = convert_from(canonical_bytes,'UTF8')::jsonb),
  CHECK (snapshot_sha256=encode(sha256(convert_to(E'chess2gm.snapshot.v2\n','UTF8')||canonical_bytes),'hex')),
  CHECK (snapshot->>'schemaVersion'='2.0.0' AND snapshot->>'runId'=run_id AND snapshot->>'mode'=mode AND snapshot->>'lifecycle'='SUBMITTED'),
  CHECK ((attempt_index=1 AND initial_submission_id=submission_id AND previous_submission_id IS NULL)
    OR (attempt_index>1 AND initial_submission_id<>submission_id AND previous_submission_id IS NOT NULL))
);
ALTER TABLE c2gm.drafts ADD CONSTRAINT drafts_base_same_run FOREIGN KEY(run_id,base_submission_id) REFERENCES c2gm.submissions(run_id,submission_id);
CREATE TABLE c2gm.audit_jobs (
  job_id c2gm.entity_id PRIMARY KEY,
  submission_id c2gm.entity_id NOT NULL REFERENCES c2gm.submissions,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  input_sha256 c2gm.sha256 NOT NULL,
  kind text NOT NULL DEFAULT 'INITIAL' CHECK (kind IN ('INITIAL','REPROCESS')),
  state text NOT NULL DEFAULT 'QUEUED' CHECK (state IN ('QUEUED','RUNNING','COMPLETE','PARTIAL','FAILED','CANCELLED')),
  lease_token bigint NOT NULL DEFAULT 0 CHECK (lease_token >= 0),
  lease_owner c2gm.entity_id,
  lease_until timestamptz,
  attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 3),
  max_attempts integer NOT NULL DEFAULT 2 CHECK (max_attempts BETWEEN 1 AND 3),
  available_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(job_id,submission_id),
  CHECK ((state='RUNNING')=(lease_owner IS NOT NULL AND lease_until IS NOT NULL))
);
CREATE UNIQUE INDEX one_initial_job ON c2gm.audit_jobs(submission_id) WHERE kind='INITIAL';
CREATE INDEX job_admission ON c2gm.audit_jobs(available_at,created_at) WHERE state IN ('QUEUED','RUNNING');
CREATE TABLE c2gm.work_units (
  work_unit_id c2gm.entity_id PRIMARY KEY,
  job_id c2gm.entity_id NOT NULL REFERENCES c2gm.audit_jobs,
  coverage_key c2gm.entity_id NOT NULL,
  kind text NOT NULL CHECK (kind IN ('ENTERED_NODE','REQUIRED_REPLY','RUBRIC','HUMAN_POLICY')),
  input jsonb NOT NULL,
  required boolean NOT NULL,
  state text NOT NULL DEFAULT 'PENDING' CHECK (state IN ('PENDING','COMPLETE','PARTIAL','FAILED','TERMINAL')),
  result jsonb,
  accepted_lease_token bigint,
  UNIQUE(job_id,coverage_key),
  CHECK ((state='PENDING')=(result IS NULL)),
  CHECK ((state='PENDING')=(accepted_lease_token IS NULL))
);
CREATE TABLE c2gm.audits (
  audit_id c2gm.entity_id PRIMARY KEY,
  job_id c2gm.entity_id NOT NULL,
  submission_id c2gm.entity_id NOT NULL,
  sequence bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  input_sha256 c2gm.sha256 NOT NULL,
  status text NOT NULL CHECK (status IN ('COMPLETE','PARTIAL','FAILED')),
  supersedes_audit_id c2gm.entity_id,
  faults jsonb NOT NULL CHECK (jsonb_typeof(faults)='array'),
  grade jsonb,
  evidence jsonb NOT NULL CHECK (jsonb_typeof(evidence)='object'),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(submission_id,audit_id), UNIQUE(job_id),
  FOREIGN KEY(job_id,submission_id) REFERENCES c2gm.audit_jobs(job_id,submission_id),
  FOREIGN KEY(submission_id,supersedes_audit_id) REFERENCES c2gm.audits(submission_id,audit_id),
  CHECK (status='COMPLETE' OR grade IS NULL)
);
CREATE INDEX audits_submission ON c2gm.audits(submission_id,sequence);
CREATE TABLE c2gm.audit_baselines (
  submission_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.submissions,
  audit_id c2gm.entity_id NOT NULL UNIQUE,
  FOREIGN KEY(submission_id,audit_id) REFERENCES c2gm.audits(submission_id,audit_id)
);
CREATE TABLE c2gm.help_commands (
  event_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  submission_id c2gm.entity_id,
  command_key c2gm.entity_id NOT NULL,
  tier text NOT NULL CHECK (tier IN ('PINPOINT','GEOMETRIC_HINT','EVAL_BAR','SOLUTION')),
  authorized_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(run_id,command_key), UNIQUE(run_id,event_id),
  FOREIGN KEY(run_id,submission_id) REFERENCES c2gm.submissions(run_id,submission_id)
);
CREATE TABLE c2gm.help_acknowledgements (
  event_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.help_commands,
  acknowledged_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE c2gm.challenges (
  challenge_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  source_audit_id c2gm.entity_id NOT NULL REFERENCES c2gm.audits,
  fault_ids jsonb NOT NULL CHECK (jsonb_typeof(fault_ids)='array' AND jsonb_array_length(fault_ids)>0),
  legal_ancestor_fen text NOT NULL,
  UNIQUE(run_id,challenge_id)
);
CREATE TABLE c2gm.challenge_attempts (
  attempt_id c2gm.entity_id PRIMARY KEY,
  challenge_id c2gm.entity_id NOT NULL REFERENCES c2gm.challenges,
  moves jsonb NOT NULL CHECK (jsonb_typeof(moves)='array' AND jsonb_array_length(moves)>0),
  entered_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(challenge_id,attempt_id)
);
CREATE TABLE c2gm.challenge_verifications (
  verification_id c2gm.entity_id PRIMARY KEY,
  challenge_id c2gm.entity_id NOT NULL UNIQUE REFERENCES c2gm.challenges,
  accepted_attempt_id c2gm.entity_id NOT NULL,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  remaining_fault_ids jsonb NOT NULL CHECK (jsonb_typeof(remaining_fault_ids)='array'),
  evidence jsonb NOT NULL,
  completed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY(challenge_id,accepted_attempt_id) REFERENCES c2gm.challenge_attempts(challenge_id,attempt_id)
);
CREATE TABLE c2gm.resolutions (
  run_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.runs,
  initial_submission_id c2gm.entity_id NOT NULL,
  initial_audit_id c2gm.entity_id,
  final_submission_id c2gm.entity_id NOT NULL,
  outcome text NOT NULL CHECK (outcome IN ('INITIAL_SUCCESS','INITIAL_ASSISTED_SUCCESS','UNASSISTED_CORRECTION','ASSISTED_CORRECTION','GIVEN_UP')),
  verification_kind text NOT NULL CHECK (verification_kind IN ('SUBMISSION','CHALLENGES','GIVE_UP')),
  final_audit_id c2gm.entity_id,
  challenge_ids jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(challenge_ids)='array'),
  resolved_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  FOREIGN KEY(run_id,initial_submission_id) REFERENCES c2gm.submissions(run_id,submission_id),
  FOREIGN KEY(run_id,final_submission_id) REFERENCES c2gm.submissions(run_id,submission_id),
  FOREIGN KEY(initial_submission_id,initial_audit_id) REFERENCES c2gm.audits(submission_id,audit_id),
  FOREIGN KEY(final_submission_id,final_audit_id) REFERENCES c2gm.audits(submission_id,audit_id),
  CHECK ((outcome='GIVEN_UP')=(verification_kind='GIVE_UP')),
  CHECK ((verification_kind='SUBMISSION')=(final_audit_id IS NOT NULL))
);

CREATE FUNCTION c2gm.immutable_evidence() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_OP='DELETE' AND pg_has_role(current_user,'pg_database_owner','USAGE') THEN RETURN OLD; END IF;
  RAISE EXCEPTION 'Immutable evidence: append a correction; ordinary deletion is forbidden' USING ERRCODE='23514';
END $$;
DO $$ DECLARE relation text; BEGIN
  FOREACH relation IN ARRAY ARRAY['positions','evaluator_manifests','exercise_versions','submissions','audits','audit_baselines','help_commands','help_acknowledgements','challenges','challenge_attempts','challenge_verifications','resolutions','erasure_tombstones'] LOOP
    EXECUTE format('CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.%I FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence()',relation);
  END LOOP;
END $$;
CREATE FUNCTION c2gm.guard_run() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF (NEW.run_id,NEW.principal_id,NEW.mode,NEW.drill,NEW.position_id,NEW.exercise_version_id,NEW.analysis_origin,NEW.linked_run_id,NEW.block_id)
     IS DISTINCT FROM (OLD.run_id,OLD.principal_id,OLD.mode,OLD.drill,OLD.position_id,OLD.exercise_version_id,OLD.analysis_origin,OLD.linked_run_id,OLD.block_id)
  THEN RAISE EXCEPTION 'Run identity, mode and provenance are frozen' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER frozen_run BEFORE UPDATE ON c2gm.runs FOR EACH ROW EXECUTE FUNCTION c2gm.guard_run();

CREATE FUNCTION c2gm.guard_submission() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE previous c2gm.submissions; first_id c2gm.entity_id;
BEGIN
  PERFORM 1 FROM c2gm.runs WHERE run_id=NEW.run_id FOR UPDATE;
  IF EXISTS(SELECT FROM c2gm.principals WHERE principal_id=NEW.principal_id AND (erased_at IS NOT NULL OR expires_at<=clock_timestamp()))
     OR EXISTS(SELECT FROM c2gm.erasure_tombstones WHERE principal_id=NEW.principal_id)
  THEN RAISE EXCEPTION 'Expired or erased principal' USING ERRCODE='23514'; END IF;
  IF EXISTS(SELECT FROM c2gm.resolutions WHERE run_id=NEW.run_id) THEN RAISE EXCEPTION 'Run already resolved' USING ERRCODE='23514'; END IF;
  SELECT submission_id INTO first_id FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index=1;
  IF NEW.attempt_index=1 THEN
    IF first_id IS NOT NULL THEN RAISE EXCEPTION 'First submission already exists' USING ERRCODE='23514'; END IF;
  ELSE
    SELECT * INTO previous FROM c2gm.submissions WHERE submission_id=NEW.previous_submission_id AND run_id=NEW.run_id;
    IF previous.submission_id IS NULL OR previous.attempt_index<>NEW.attempt_index-1 OR first_id<>NEW.initial_submission_id
      OR EXISTS(SELECT FROM c2gm.submissions WHERE run_id=NEW.run_id AND attempt_index>=NEW.attempt_index)
    THEN RAISE EXCEPTION 'Broken attempt chain' USING ERRCODE='23514'; END IF;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER submission_chain BEFORE INSERT ON c2gm.submissions FOR EACH ROW EXECUTE FUNCTION c2gm.guard_submission();

CREATE FUNCTION c2gm.pin_baseline() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.status='COMPLETE' THEN
    INSERT INTO c2gm.audit_baselines(submission_id,audit_id) VALUES(NEW.submission_id,NEW.audit_id) ON CONFLICT(submission_id) DO NOTHING;
  END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER original_audit AFTER INSERT ON c2gm.audits FOR EACH ROW EXECUTE FUNCTION c2gm.pin_baseline();

-- Safe polling projection. Full audit/evidence tables are never learner endpoints.
CREATE VIEW c2gm.job_progress AS
 SELECT j.job_id,s.run_id,s.principal_id,j.state,j.created_at
 FROM c2gm.audit_jobs j JOIN c2gm.submissions s USING(submission_id);
REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
