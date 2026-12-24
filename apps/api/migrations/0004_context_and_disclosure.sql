ALTER TABLE c2gm.positions ADD COLUMN owner_principal_id c2gm.entity_id REFERENCES c2gm.principals;
ALTER TABLE c2gm.runs ADD CHECK (NOT (mode='STRICT_OTB' AND drill='ASSISTED_EVAL_BAR'));
CREATE FUNCTION c2gm.guard_run_creation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner c2gm.entity_id;
BEGIN
  SELECT owner_principal_id INTO owner FROM c2gm.positions WHERE position_id=NEW.position_id;
  IF owner IS NOT NULL AND owner<>NEW.principal_id THEN RAISE EXCEPTION 'Position belongs to another principal' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER run_position_owner BEFORE INSERT ON c2gm.runs FOR EACH ROW EXECUTE FUNCTION c2gm.guard_run_creation();
CREATE FUNCTION c2gm.guard_baseline() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NOT EXISTS(SELECT FROM c2gm.audits a WHERE a.audit_id=NEW.audit_id AND a.submission_id=NEW.submission_id AND a.status='COMPLETE'
    AND NOT EXISTS(SELECT FROM c2gm.audits earlier WHERE earlier.submission_id=a.submission_id AND earlier.status='COMPLETE' AND earlier.sequence<a.sequence))
  THEN RAISE EXCEPTION 'Only the first complete audit can become the baseline' USING ERRCODE='23514'; END IF;
  RETURN NEW;
END $$;
CREATE TRIGGER fixed_baseline BEFORE INSERT ON c2gm.audit_baselines FOR EACH ROW EXECUTE FUNCTION c2gm.guard_baseline();
CREATE OR REPLACE FUNCTION c2gm.pin_baseline() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW.status='COMPLETE' AND NOT EXISTS(SELECT FROM c2gm.audit_baselines WHERE submission_id=NEW.submission_id) THEN
    INSERT INTO c2gm.audit_baselines(submission_id,audit_id) VALUES(NEW.submission_id,NEW.audit_id);
  END IF;
  RETURN NEW;
END $$;

CREATE TABLE c2gm.checkpoint_inputs (
  checkpoint_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  node_id c2gm.entity_id NOT NULL,
  declared_delta jsonb NOT NULL,
  draft_revision bigint NOT NULL CHECK (draft_revision>=0),
  provisional_snapshot jsonb,
  declared_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE c2gm.checkpoint_assessments (
  assessment_id c2gm.entity_id PRIMARY KEY,
  checkpoint_id c2gm.entity_id NOT NULL REFERENCES c2gm.checkpoint_inputs,
  manifest_sha256 c2gm.sha256 NOT NULL REFERENCES c2gm.evaluator_manifests,
  passed boolean NOT NULL,
  assessed_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE c2gm.source_games (
  source_game_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  platform text NOT NULL CHECK (platform IN ('CHESS_COM','LICHESS')),
  upstream_game_id c2gm.entity_id NOT NULL,
  root_fen text NOT NULL,
  moves jsonb NOT NULL CHECK (jsonb_typeof(moves)='array' AND jsonb_array_length(moves)<=2000),
  clocks_seconds jsonb,
  player_color text NOT NULL CHECK (player_color IN ('w','b')),
  player_rating integer CHECK (player_rating>=0),opponent_rating integer CHECK (opponent_rating>=0),
  time_control text,game_result text NOT NULL CHECK (game_result IN ('1-0','0-1','1/2-1/2','*')),
  variant text NOT NULL CHECK (variant='STANDARD'),
  source_url text,played_at timestamptz,content_sha256 c2gm.sha256 NOT NULL,
  UNIQUE(principal_id,platform,upstream_game_id),UNIQUE(source_game_id,principal_id),
  CHECK (clocks_seconds IS NULL OR (jsonb_typeof(clocks_seconds)='array' AND jsonb_array_length(clocks_seconds)=jsonb_array_length(moves)))
);
CREATE TABLE c2gm.position_sources (
  position_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.positions,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  source_game_id c2gm.entity_id NOT NULL,
  ply integer NOT NULL CHECK (ply>=0),
  source_sha256 c2gm.sha256 NOT NULL,
  FOREIGN KEY(source_game_id,principal_id) REFERENCES c2gm.source_games(source_game_id,principal_id),
  UNIQUE(principal_id,source_game_id,ply,source_sha256)
);
CREATE TABLE c2gm.import_jobs (
  import_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  platform text NOT NULL CHECK (platform IN ('CHESS_COM','LICHESS')),
  username text NOT NULL CHECK (username ~ '^[a-zA-Z0-9_-]{2,30}$'),
  idempotency_key c2gm.entity_id NOT NULL,
  state text NOT NULL CHECK (state IN ('QUEUED','RUNNING','COMPLETE','FAILED','CANCELLED')),
  cursor jsonb,
  UNIQUE(principal_id,idempotency_key)
);
CREATE TABLE c2gm.provider_cooldowns (
  provider text PRIMARY KEY CHECK (provider IN ('CHESS_COM','LICHESS')),
  not_before timestamptz NOT NULL
);
CREATE TABLE c2gm.sync_acknowledgements (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  device_id c2gm.entity_id NOT NULL,
  record_kind text NOT NULL,
  client_record_id c2gm.entity_id NOT NULL,
  checksum c2gm.sha256 NOT NULL,
  server_record_id c2gm.entity_id NOT NULL,
  verification_status text NOT NULL CHECK (verification_status IN ('CLIENT_RECORDED','SERVER_VERIFIED')),
  acknowledged_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY(principal_id,device_id,record_kind,client_record_id)
);
DO $$ DECLARE relation text; BEGIN
  FOREACH relation IN ARRAY ARRAY['checkpoint_inputs','checkpoint_assessments','source_games','position_sources','sync_acknowledgements'] LOOP
    EXECUTE format('CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.%I FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence()',relation);
  END LOOP;
END $$;
REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
