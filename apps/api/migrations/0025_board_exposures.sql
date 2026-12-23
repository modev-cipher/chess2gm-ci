CREATE TABLE c2gm.exposures (
  exposure_id c2gm.entity_id PRIMARY KEY DEFAULT gen_random_uuid()::text,
  principal_id c2gm.entity_id NOT NULL REFERENCES c2gm.principals,
  position_key text NOT NULL CHECK (
    length(position_key)<=160 AND position_key ~ '^[^ ]+ [wb] [KQkq-]+ (-|[a-h][36])$'
  ),
  source text NOT NULL CHECK (source IN ('RUN','LESSON','REVIEW','PLAY_OUT','OWN_LINE')),
  run_id c2gm.entity_id UNIQUE REFERENCES c2gm.runs,
  purpose text CHECK (purpose IN ('PRACTICE','LESSON_ATTEMPT','REVIEW','MASTERY_CHECK','BENCHMARK','CALIBRATION')),
  shown_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK ((source='RUN')=(run_id IS NOT NULL)),
  CHECK ((source='RUN')=(purpose IS NOT NULL))
);

CREATE INDEX exposures_by_player_and_position ON c2gm.exposures(principal_id,position_key);
CREATE UNIQUE INDEX first_exposure_outside_run ON c2gm.exposures(principal_id,position_key)
  WHERE source<>'RUN';
CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.exposures
  FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

INSERT INTO c2gm.exposures(principal_id,position_key,source,run_id,purpose,shown_at)
SELECT r.principal_id,p.position_key,'RUN',r.run_id,COALESCE(r.purpose,'PRACTICE'),receipt.created_at
FROM c2gm.command_receipts receipt
JOIN c2gm.runs r ON r.run_id=receipt.result->>'runId' AND r.principal_id=receipt.principal_id
JOIN c2gm.positions p USING(position_id)
WHERE receipt.operation='START_RUN' AND p.position_key IS NOT NULL
  AND receipt.result#>>'{position,positionId}'=p.position_id
  AND receipt.result#>>'{position,rootFen}'=p.root_fen
ORDER BY receipt.created_at
ON CONFLICT(run_id) DO NOTHING;

REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
