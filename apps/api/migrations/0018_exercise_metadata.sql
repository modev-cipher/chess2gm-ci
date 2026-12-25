CREATE TABLE c2gm.items (
  item_id c2gm.entity_id PRIMARY KEY,
  pool text NOT NULL CHECK (pool IN ('TRAINING','BENCHMARK')),
  owner_principal_id c2gm.entity_id REFERENCES c2gm.principals,
  source jsonb NOT NULL CHECK (jsonb_typeof(source)='object'),
  rights_tag text NOT NULL CHECK (rights_tag IN ('SYNTHETIC','USABLE','PENDING')),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK (pool<>'BENCHMARK' OR owner_principal_id IS NULL)
);

CREATE TRIGGER immutable_evidence BEFORE UPDATE OR DELETE ON c2gm.items
FOR EACH ROW EXECUTE FUNCTION c2gm.immutable_evidence();

ALTER TABLE c2gm.positions ADD COLUMN position_key text CHECK (
  position_key IS NULL OR (
    position_key ~ '^[^ ]+ [wb] [KQkq-]+ (-|[a-h][36])$'
    AND split_part(position_key,' ',1)=split_part(root_fen,' ',1)
    AND split_part(position_key,' ',2)=split_part(root_fen,' ',2)
  )
);

ALTER TABLE c2gm.exercise_versions
  ADD COLUMN item_id c2gm.entity_id REFERENCES c2gm.items,
  ADD COLUMN version_number bigint CHECK (version_number BETWEEN 1 AND 9007199254740991),
  ADD COLUMN skill text CHECK (skill IN ('TACTICS','CALCULATION','POSITIONAL','STRATEGY','ENDGAME','OPENING')),
  ADD COLUMN theme c2gm.entity_id,
  ADD COLUMN depth text CHECK (depth IN ('FLUENCY','DECISION','DEEP_ANALYSIS')),
  ADD COLUMN truth_source_type text CHECK (truth_source_type IN ('RUBRIC','PREPARED_SOLUTION','ACCEPT_SET','KEYED_ANSWER','TABLEBASE','REPERTOIRE')),
  ADD COLUMN default_review_policy text CHECK (default_review_policy IN ('STAGED','DEFERRED','IMMEDIATE')),
  ADD COLUMN interaction text CHECK (interaction IN ('SINGLE','PLAY_OUT')),
  ADD COLUMN answer_kind text CHECK (answer_kind IN ('TREE','ONE_PLY','MOVE_AND_REPLY','CLOSED_ANSWER','MOVE_SEQUENCE')),
  ADD COLUMN difficulty_band smallint CHECK (difficulty_band BETWEEN 1 AND 5),
  ADD COLUMN review_form text CHECK (review_form IN ('EXACT_POSITION','SAME_THEME')),
  ADD COLUMN must_know boolean,
  ADD COLUMN drill text CHECK (drill IN (
    'MIXED','NEXT_MOVE','FIND_THE_WIN','QUESTION','RESOURCE_HUNT','CLEAN_CONVERSION',
    'CHECKPOINT_369','TIMED_MIXED_BLOCK','ASSISTED_EVAL_BAR','PLAY_OUT'
  )),
  ADD COLUMN prompt jsonb CHECK (jsonb_typeof(prompt)='object'),
  ADD UNIQUE(item_id,version_number),
  ADD CONSTRAINT exercise_version_metadata_complete CHECK (
    num_nonnulls(version_number,skill,theme,depth,truth_source_type,default_review_policy,
      interaction,answer_kind,difficulty_band,review_form,must_know,drill,prompt)
    = CASE WHEN item_id IS NULL THEN 0 ELSE 13 END
  );

CREATE FUNCTION c2gm.guard_exercise_metadata() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE item_owner c2gm.entity_id; position_owner c2gm.entity_id; normalized_key text;
BEGIN
  IF NEW.item_id IS NULL THEN RETURN NEW; END IF;
  SELECT owner_principal_id INTO item_owner FROM c2gm.items WHERE item_id=NEW.item_id FOR NO KEY UPDATE;
  IF NOT FOUND THEN RAISE EXCEPTION 'Unknown exercise item' USING ERRCODE='23503'; END IF;
  SELECT owner_principal_id,position_key INTO position_owner,normalized_key
    FROM c2gm.positions WHERE position_id=NEW.position_id;
  IF normalized_key IS NULL OR position_owner IS DISTINCT FROM item_owner THEN
    RAISE EXCEPTION 'Exercise position requires a key and matching item owner' USING ERRCODE='23514';
  END IF;
  IF EXISTS(SELECT FROM c2gm.exercise_versions WHERE item_id=NEW.item_id AND skill IS DISTINCT FROM NEW.skill) THEN
    RAISE EXCEPTION 'Exercise item skill is frozen across versions' USING ERRCODE='23514';
  END IF;
  RETURN NEW;
END $$;

CREATE TRIGGER exercise_metadata_guard BEFORE INSERT ON c2gm.exercise_versions
FOR EACH ROW EXECUTE FUNCTION c2gm.guard_exercise_metadata();

REVOKE ALL ON c2gm.items FROM PUBLIC;
REVOKE ALL ON FUNCTION c2gm.guard_exercise_metadata() FROM PUBLIC;
