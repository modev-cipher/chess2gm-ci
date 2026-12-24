CREATE TABLE c2gm.playout_attempts (
  attempt_id c2gm.entity_id PRIMARY KEY,
  run_id c2gm.entity_id NOT NULL REFERENCES c2gm.runs,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  attempt_number integer NOT NULL CHECK (attempt_number BETWEEN 1 AND 64),
  purpose text NOT NULL CHECK (purpose IN ('PRACTICE','ASSESSMENT')),
  state text NOT NULL CHECK (state IN ('ACTIVE','COMPLETED','LEFT','ABANDONED','NOT_ASSESSED')),
  stop_reason text,
  starting_fen text NOT NULL CHECK (length(starting_fen) <= 160),
  current_fen text NOT NULL CHECK (length(current_fen) <= 160),
  target_band text NOT NULL CHECK (target_band IN ('WIN','EQUAL','HOLD')),
  current_ply integer NOT NULL DEFAULT 0 CHECK (current_ply >= 0 AND current_ply <= 256),
  player_turn boolean NOT NULL DEFAULT true,
  final_band text CHECK (final_band IN ('WIN','BETTER','EQUAL','WORSE','LOSS','DRAW')),
  engine_banded boolean NOT NULL DEFAULT true,
  submission_id c2gm.entity_id REFERENCES c2gm.submissions,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  ended_at timestamptz,
  UNIQUE (run_id, attempt_number),
  CHECK ((state = 'ACTIVE') = (ended_at IS NULL))
);

CREATE UNIQUE INDEX playout_one_active_attempt_per_run
  ON c2gm.playout_attempts(run_id)
  WHERE state = 'ACTIVE';

CREATE INDEX playout_attempts_principal_run_idx
  ON c2gm.playout_attempts(principal_id, run_id, created_at);

CREATE TABLE c2gm.playout_moves (
  attempt_id c2gm.entity_id NOT NULL REFERENCES c2gm.playout_attempts,
  ply integer NOT NULL CHECK (ply BETWEEN 1 AND 256),
  actor text NOT NULL CHECK (actor IN ('PLAYER','OPPONENT')),
  uci text NOT NULL CHECK (uci ~ '^[a-h][1-8][a-h][1-8][qrbn]?$'),
  resulting_fen text NOT NULL CHECK (length(resulting_fen) <= 160),
  band text NOT NULL CHECK (band IN ('WIN','BETTER','EQUAL','WORSE','LOSS','DRAW')),
  mark text CHECK (mark IN ('KEPT','CHANGED')),
  engine_banded boolean NOT NULL DEFAULT true,
  in_tablebase boolean NOT NULL DEFAULT false,
  recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  PRIMARY KEY (attempt_id, ply)
);

CREATE INDEX playout_moves_budget_idx
  ON c2gm.playout_moves(actor, recorded_at);

REVOKE ALL ON c2gm.playout_attempts, c2gm.playout_moves FROM PUBLIC;
