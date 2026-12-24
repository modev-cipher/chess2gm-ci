CREATE TABLE c2gm.source_game_revisions (
  revision_id c2gm.entity_id PRIMARY KEY,
  source_game_id c2gm.entity_id NOT NULL REFERENCES c2gm.source_games(source_game_id),
  content_sha256 c2gm.sha256 NOT NULL,
  moves jsonb NOT NULL CHECK (jsonb_typeof(moves) = 'array' AND jsonb_array_length(moves) <= 2000),
  clocks_seconds jsonb CHECK (clocks_seconds IS NULL OR (jsonb_typeof(clocks_seconds) = 'array' AND jsonb_array_length(clocks_seconds) = jsonb_array_length(moves))),
  observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE (source_game_id, content_sha256)
);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.source_game_revisions
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

CREATE TABLE c2gm.import_watermarks (
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  platform text NOT NULL CHECK (platform IN ('CHESS_COM','LICHESS')),
  username text NOT NULL,
  newest_played_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (principal_id, platform, username)
);

ALTER TABLE c2gm.import_jobs
  ADD COLUMN available_at timestamptz;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
