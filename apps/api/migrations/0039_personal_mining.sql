ALTER TABLE c2gm.position_sources
  ADD COLUMN mining_version text
    CHECK (mining_version IS NULL OR char_length(mining_version) BETWEEN 1 AND 64),
  ADD COLUMN revision_id text
    CHECK (revision_id IS NULL OR char_length(revision_id) BETWEEN 1 AND 64);
