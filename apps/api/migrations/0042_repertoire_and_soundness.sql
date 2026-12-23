CREATE TABLE c2gm.repertoire_moves (
  move_id c2gm.entity_id PRIMARY KEY,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  side text NOT NULL CHECK (side IN ('w', 'b')),
  position_key text NOT NULL CHECK (position_key ~ '^[^ ]+ [wb] [KQkq-]+ (-|[a-h][36])$'),
  root_fen text NOT NULL CHECK (char_length(root_fen) BETWEEN 1 AND 256),
  move_uci text NOT NULL CHECK (move_uci ~ '^[a-h][1-8][a-h][1-8][qrbn]?$'),
  source text NOT NULL DEFAULT 'MANUAL' CHECK (source IN ('MANUAL', 'PGN_IMPORT')),
  active boolean NOT NULL DEFAULT true,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  removed_at timestamptz,
  CHECK ((active = true AND removed_at IS NULL) OR (active = false AND removed_at IS NOT NULL))
);

CREATE UNIQUE INDEX repertoire_moves_active_unique
  ON c2gm.repertoire_moves(principal_id, side, position_key, move_uci)
  WHERE active;

CREATE INDEX repertoire_moves_principal_side_idx
  ON c2gm.repertoire_moves(principal_id, side, position_key)
  WHERE active;

CREATE TABLE c2gm.recall_soundness (
  run_id c2gm.entity_id PRIMARY KEY REFERENCES c2gm.runs,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  evaluated_move_uci text NOT NULL CHECK (evaluated_move_uci ~ '^[a-h][1-8][a-h][1-8][qrbn]?$'),
  assessment text NOT NULL CHECK (assessment IN ('SOUND', 'UNSOUND', 'NOT_ASSESSED')),
  cp_loss integer CHECK (cp_loss IS NULL OR cp_loss >= 0),
  manifest_sha256 c2gm.sha256,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE INDEX recall_soundness_principal_idx
  ON c2gm.recall_soundness(principal_id, created_at DESC);

CREATE TRIGGER immutable_evidence
  BEFORE UPDATE OR DELETE ON c2gm.recall_soundness
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

REVOKE ALL ON c2gm.repertoire_moves, c2gm.recall_soundness FROM PUBLIC;
