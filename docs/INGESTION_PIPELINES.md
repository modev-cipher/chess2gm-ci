# Research provenance and product game import boundary

This filename is retained to resolve older document references. The owner clarified that books, podcasts, articles, videos and their extractions were used to develop the idea. A shipped book OCR/transcript-ingestion tool is **not** a product requirement.

## Existing research process

The original conversation and drafts describe diagram/FEN grounding, book extraction, video transcript/clock alignment and structured pedagogical-rule prompts. Their original text remains in [historical sources](SOURCES.md). Existing `books/`, `books-extractors/`, `youtube-extractors/` and `researches/` stay unchanged. Their existence does not prove every page/video was inspected or that each mathematical claim is correct. [Rule source index](RULE_SOURCE_INDEX.md) preserves candidate IDs and locators for implementation adjudication.

## Shipped game import

The product does include public Chess.com/Lichess game import and critical-position selection. Normalize each supported game's setup position, legal move sequence, available ratings/clocks/time-control and source identity. Preserve missing values; skip unsupported variants explicitly. Game clocks are optional evidence. Do not assume clock annotations reconstruct exact wall-clock video timestamps or the user's actual thought process.

Import jobs support serial upstream limits, streaming progress, cancellation, bounded retry, deduplication and operational fallback. Requests accept allowlisted platform identifiers rather than arbitrary URLs. Mine candidate positions using objective/human evidence and a versioned predicate, then verify exercise suitability and rights. The learner sees only non-spoiling context. [Contracts](CONTRACTS_AND_SCHEMAS.md), [persistence](DATA_MODEL_AND_PERSISTENCE.md), and [audit specification](ENGINE_AND_AUDIT_SPEC.md) define this boundary.

For changed provider observations, follow the [database revision design](DATABASE_DESIGN_REVIEW.md): same game identity and content digest is a duplicate; changed content appends a retained revision before refresh support is enabled. Current immutable first-observation rows must not be overwritten.

## Training eligibility and critical-position mining

The owner confirmed mining the player's own decisions, including successful, quiet, defensive and missed-opportunity choices. All supported standard-game time controls are eligible; historical bullet/five-minute exclusions are not product policy. Preserve time-control context when interpreting evidence. A result, resignation, clock annotation or CP swing alone does not establish a calculation fault or training-ready exercise.

Select the position before the decision being trained and retain setup/history, actual side to move, source ply/revision and mining evidence. Source-game moves and later results are not the player's reconstructed analysis. Keep candidates distinct from verified exercises with authored goals, defensible alternatives and usable rights. Apply the [training review's eligibility, uncertainty and exposure rules](TRAINING_INTELLIGENCE_REVIEW.md) before daily selection. Missing inference/metadata, duplicate or adjacent decisions, multiple sound choices and unsupported strategic/endgame conclusions require explicit dispositions rather than fabricated difficulty or a blunder-only queue.
