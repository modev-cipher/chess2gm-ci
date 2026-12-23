# Backend core blueprint and implementer handoff

Updated 2026-10-25. Current assignment: correct the core logic/specification and preserve existing implementation. Further backend feature implementation belongs to the next implementer. Frontend, mobile and UI/UX work are outside this pass. This changes the current work scope, not the product's retained capabilities.

## Authority and implementation status

[Product decisions](PRODUCT_DECISIONS.md) still control modes, deterministic chess truth, immutable Attempt 1, self-check before assistance and receipt after resolution. [The readiness review](BACKEND_CORE_READINESS_REVIEW.md) records the earlier baseline and reproduced gaps; this document records their design resolution and handoff. An implemented table or schema is not a complete training feature.

Preserved work includes the [Rust capture contracts](../packages/contracts/rust/training.rs), [canonical snapshot parser](../packages/contracts/rust/canonical.rs), [rules/history adapter](../packages/chess-domain/src/rules.rs), [repository](../apps/api/src/storage.rs), eight forward [PostgreSQL migrations](../apps/api/migrations), [version-2 executable specification](specification/backend-core.ts) and regression checks. The HTTP router still exposes only health/readiness. No new public submission, identity, grading or engine endpoint is claimed. No deployed database has been migrated.

## Core ownership

| Owner | Authoritative inputs and outputs | Boundary |
| --- | --- | --- |
| Capture contracts | Raw tree, mode, declarations, source/history context and snapshot identity | Shape/graph validation does not establish legal chess or truthful client metadata |
| Chess rules | Independent replay, legal ancestors, exact counters, repetition identity and supported terminal facts | No LLM or client legality flag supplies truth; unsupported dead-position cases remain unassessed |
| Training repository | Principal/run ownership, optimistic drafts, immutable submissions and atomic durable audit intent | A successful acknowledgement follows commit; a lost response is an operational retry |
| Audit coordinator | Immutable evaluator manifest, required coverage plan, durable jobs, fencing and bounded admission | Incomplete work cannot produce a final assessment; extra capacity does not alter the rubric |
| Objective/human adapters | Verified objective evidence and separately labeled human plausibility | Exact artifacts/settings/rights require their own evidence; human likelihood is not correctness |
| Assessment | Authored exercise/rubric, alternatives, deterministic detector evidence and assessment scope | A first engine PV is not the rubric; unassessed requirements cannot become a zero or a pass |
| Review controller | Durable baseline, assistance authorization, verified repair and resolution | Every learner read uses stage-safe projections; raw audit tables are internal |
| Progression | Original completed assessment, repair outcome, assistance, drill and repeat/retrospective provenance | Reprocessing appends evidence and cannot silently rewrite original weakness rates |

These are modules within the approved system. Separate worker processes are required for independent capacity/lifecycle management; a message broker, event-sourcing framework or additional service fleet is not required by this design.

The later [core execution review](CORE_EXECUTION_REVIEW.md) specifies operation preconditions/replay, worker input identity and review ordering in detail. It corrects the unreleased V2 specification while leaving new runtime features to the implementer. It does not supersede the database lock/immutability rules or any product invariant.

## Contract versions and wire identity

- `specification/contracts.ts` retains version 1 for legacy evidence, documented examples and compatibility fixtures. Its known review gaps are historical behavior, not permission for new server writes.
- `specification/backend-core.ts` defines draft version-2 submission/audit/worker/repair semantics. Version 2.0.0 is not a released/stable public API; capture parity does not establish full boundary migration. Rust owns the implemented version-2 capture shape and validator. Generated TypeScript declarations do not replace runtime validation. The remaining audit/resolution Rust migration is future implementation work.
- New repository submissions require `schemaVersion: "2.0.0"`. Do not relabel a version-1 record or recompute its stored digest in place. A compatibility adapter must preserve the old record/digest, explicitly mark missing history, and create a separately identified converted record when needed.
- Snapshot canonicalization is a deliberately restricted protocol, not a claim to implement RFC 8785: unique decoded JSON keys, decoded safe-integer numeric values, UTF-8 byte ordering of object keys, valid Unicode scalar strings without normalization, preserved array order, closed snapshot objects, no absent/null substitution and SHA-256 over `chess2gm.snapshot.v2\n` followed by canonical UTF-8 JSON bytes. Prototype-sensitive keys and lone UTF-16 surrogates are rejected; equivalent integral numeric spellings canonicalize to the same integer. The shared [corpus](../packages/contracts/fixtures/snapshots-v2.json) is the observable compatibility contract, not proof over every possible payload.
- The snapshot digest covers the tree, declarations, elapsed capture time and history. The evaluator manifest is separately frozen on submission/job; deduplication compares both. A 64-bit board hash is not this digest or a complete cache identity.
- Initial resource limits are 2 MiB of both raw and canonical snapshot JSON, 4,096 nodes, depth 256 and 4,096 preceding history plies. These are explicit operational input limits, not cognitive ceilings. Rejection preserves the draft; accepted work is never silently truncated. Any limit change is versioned/configured and checked against admission capacity.

## Database model

The subsequent [database design review](DATABASE_DESIGN_REVIEW.md) defines the effective schema, targeted corrections in migration 0008, role/lock ordering, query/scaling constraints, additive column changes and explicit future feature tables. It supplements this handoff without claiming full schema or production acceptance.

The preserved SQL migrations use the application-owned `c2gm` schema. Timestamps are PostgreSQL `timestamptz`; wire timestamps are separately validated safe integer milliseconds. Never serialize arbitrary database rows as a public contract.

| Record group | Keys and references | Required invariants |
| --- | --- | --- |
| `principals`, `credentials`, `erasure_tombstones` | Server-issued principal; unique credential hash; monotonic erasure marker | Raw guest secrets are returned once and never persisted. Revocation/expiry/erasure blocks access. A payload owner ID is not authority. |
| `positions`, `evaluator_manifests`, `exercise_versions` | Position/history/provenance; manifest hash; position-specific rubric version | Version corrections. Private positions have a principal owner. A validated exercise needs verification evidence; a row alone does not establish rights or grading accuracy. |
| `training_blocks`, `runs` | Principal/run/mode identity; optional linked run and block | Mode, position, drill and exposure provenance are frozen. Linked runs and blocks remain within the owner. A timed block has a durable release barrier. |
| `drafts` | Draft ID, run, base submission, revision and optional conflict parent | Compare the base revision under a lock. Stale edits fork rather than overwrite another revision. A fork is a draft, not another cognitive attempt. |
| `submissions` | Submission ID; unique `(run_id, attempt_index)` and `(principal_id, idempotency_key)` | Append-only raw snapshot, canonical bytes, digest, mode and frozen manifest. Attempt 1 self-references; later attempts link to the immediately preceding attempt in the same run. |
| `audit_jobs`, `work_units` | Durable job/submission identity; unique job/coverage key; current lease epoch | Persist intent with submission acceptance. Required coverage, input/configuration and operational retries are explicit. A stale worker cannot publish after reclaim/cancel. |
| `audits`, `audit_baselines` | Unique audit/job; submission/audit foreign keys; fixed original completed audit | Partial/failed work cannot become the baseline. Reprocessing keeps lineage and cannot replace the original evaluator's first completed operational audit. |
| `help_commands`, `help_acknowledgements` | Stable run/command identity; authorization and later acknowledgement | Commit authorization before returning a clue. A missing acknowledgement cannot prove the clue was unseen. Retries reuse the command/event. |
| `challenges`, `challenge_attempts`, `challenge_verifications` | Source audit/fault IDs; retained moves; exact accepted attempt and evaluator manifest | Challenges stay in the source run. Only verified repair of every required fault can resolve the run through sparring. Never rewrite the flawed submission to make a challenge look sound. |
| `resolutions` | One canonical resolution per run; original submission/audit; final evidence | Initial correctness, independent/assisted repair and give-up remain distinct. Receipt access requires this durable record and any block barrier. |
| `checkpoint_inputs`, `checkpoint_assessments` | Immutable declaration/snapshot; separate assessment version | Assessing a checkpoint appends evidence instead of changing what was declared. Mode/disclosure rules still govern release. |
| `source_games`, `position_sources`, `import_jobs`, `provider_cooldowns` | Owner/platform/game identity; ply plus source hash; durable import identity; shared cooldown | Preserve optional metadata, standard-variant disposition and source identity. Coordinate provider limits across workers. Import normalization/HTTP adapters remain to implement. |
| `sync_acknowledgements` | Owner/device/kind/client-record key and checksum | Individual acknowledgements; conflict on changed content; distinguish client-recorded from server-verified evidence. Full sync/claim/export/erasure workflows remain to implement. |

### Transaction and mutation rules

1. Authenticate an active principal independently of submitted data. Guest capability issuance already uses an OS-generated 256-bit opaque secret and stores its hash. The next implementer must define secure transport/origin handling before exposing it publicly. The issuer requires an explicit 1–90 day credential lifetime. Thirty days is a test/example proposal, not an approved public lifetime/retention default; credential expiry does not establish physical data erasure or backup retention. Public policy is an open owner gate.
2. Bound raw input and blocking validation. Validate the version-2 graph, compare immutable run/position/history context and replay legal paths independently. Preserve Strict raw errors; never dispatch illegal descendants to engines.
3. Lock principal/run identities, inspect the owner-scoped transport key and allocate the next cognitive attempt transactionally. Equal key/content/configuration returns the original submission/job; changed content/configuration is a conflict. A rejected or failed transaction consumes no cognitive attempt.
4. In one transaction append the snapshot, initial job and required work records. A deferred database check prevents committing a submission without its durable audit intent. Commit before acknowledging acceptance. A disconnect does not own or cancel that intent.
5. Bound per-principal and total pending work. The repository requires explicit limits; its total-admission lock coordinates concurrent accepts. Operational overload is a recoverable admission condition, never a chess fault or a reason to drop accepted branches.
6. Pin the first completed original-config audit under submission serialization. An operational `RECOVERY` job preserves that configuration. Analytic `REPROCESS` work records a supersedes link and may use a new manifest, but cannot establish a replacement original baseline.
7. Lock the run for help/resolution changes. A duplicate help command cannot generate another assistance event. Verify the repair evidence and append resolution before releasing receipt data.

Ordinary application roles must not own tables, inherit `pg_database_owner` or receive schema-alteration privileges. Evidence updates are rejected; ordinary evidence deletion is rejected. Database-owner deletion is an explicit maintenance escape hatch for authorized erasure/retention, not a learner operation. The API service remains trusted and must apply owner filters on reads; row-level security is not implemented or claimed. Least-privilege deployment grants and an authorized purge/restore procedure still require implementation and testing.

## Chess state and history

The legal primitive remains cozy-chess 0.3.4. The wrapper owns counters/history that exceed that primitive's representation. It retains exact halfmove/fullmove counters, separately adapts the primitive's bounded counters, and returns complete FEN state without silently capping the stored input.

Repetition identity includes piece placement, side to move, castling rights and an en-passant target only when an en-passant capture is actually legal. Ordered preceding moves must reproduce the declared root and exact counters. Full/partial history is explicit. A partial history may prove a repetition from observed occurrences, but its absence cannot establish no earlier repetition. Keep model-specific context windows separate from rules history.

Checkmate takes precedence over the 75-move boundary. Stalemate, supported proven-dead material cases, fivefold repetition and 75 moves are automatic terminal facts. Threefold repetition and 50 moves are claim opportunities. The grading default is `OPTIMAL_CLAIM`: a verified available claim is a drawing alternative under an exercise's authored goal; do not auto-end every claimable line or supply a pre-commit hint. The current wrapper flags claims available in the current position. The objective adapter must also evaluate claims available by a specified legal intended move under the authored optimal-claim policy; current flags alone do not implement that full action policy. An exercise requiring the learner to explicitly enter a draw claim needs a versioned capture-action extension before it can be enabled; V2 currently declares only `OPTIMAL_CLAIM`. Unsupported dead-position/fortress predicates remain `NOT_ASSESSED`; the material recognizer is not a complete theorem prover.

Strict captures can remain geometrically/legally wrong. Their raw inputs, first corruption and descendants are evidence; neither a plausible later piece arrangement nor a client `strictlyLegal` flag rehabilitates that branch. After a terminal position there is no legal game continuation for audit dispatch. Promotion identity remains explicit.

PGN preflight bounds bytes and variation nesting, then checks parsed line/node limits. This is resource control around the selected parser, not a replacement parser or representative throughput/fuzzing evidence. Import parsing must run in a bounded, supervised execution path with timeout/cancellation ownership when that feature is implemented.

## Worker and assessment protocol

Jobs use a durable PostgreSQL queue initially. Each claim/reclaim advances a lease token; heartbeat, work results and final audit publication must match current job, unit, submission, input digest, manifest and lease. An expired worker cannot extend its old epoch or publish results after a new owner takes over. Cancelled jobs are terminal. At-least-once computation and duplicate delivery are expected; accepted audit effects are fenced and unique.

The initial retry policy permits two operational executions by default, with an explicit configured bound of 1–3; this is independent of learner attempts. An exhausted lease becomes an operational failure. A separately queued recovery keeps the submission and original manifest. Parent jobs own work units; per-unit leasing is not needed to obtain the current multiple-worker/multiple-job behavior.

The coordinator must produce a versioned coverage plan for legal entered nodes, required omitted replies, applicable rubric ideas and any human-policy requirements. The preserved repository reserves required coverage-plan/rubric units so node scores alone cannot be called a complete audit. Those reserved units are not proof that the planner/rubric implementation exists. If the plan exceeds its explicit work budget, return partial/unknown and preserve the submission; do not silently narrow coverage. Cache only compatible facts keyed by exact relevant history, artifacts/settings, perspective and achieved search quality.

Objective scores retain CP versus mate, declared perspective, lower/upper/exact bounds and achieved work. UCI mate distance in moves is not automatically an exact ply distance. Human policy is separately labeled full versus top-k, has unique legal moves and bounded mass, and preserves rating/history/model context. The draft human request port carries ordered model FENs, available-history length, original rating scale/time-control and self/opponent ratings, model hash and preprocessing version. Rules history and model windows differ; verify actual padding/window/perspective against the selected artifact, with no fixed cross-platform rating conversion. Raw policy is distinct from searched/sampled output. Missing human inference remains unavailable; human-dependent assessment cannot silently be certified without it.

Objective position packets and assessment packets are distinct: objective COMPLETE needs a score; rubric/human work needs typed assessment evidence rather than invented centipawns. The SQL foundation validates a minimal assessment object; the future typed boundary must enforce the full V2 packet and bind actual immutable unit input/configuration to that packet.

Rubrics are authored/versioned required ideas and verified alternatives, with nonnegative bounded base credit and separate bonus policy. Draft version 2 reserves source/rights, training side, goal, claim policy, item points, required defense slots, alternative partial-credit allocations, bonus items, verification digests, applicability and transposition policy. The exact authored AND/OR credit semantics are in [grading](GRADING_AND_TELEMETRY.md); its bounds validator is not an implemented scoring engine. History-sensitive transpositions are not equivalent merely because pieces occupy the same squares. Partial/unsupported requirements are unknown, not failures. Representative tactical, quiet, defensive, conversion and endgame fixtures remain required before enabling grading; the research catalog stays intact.

Select a pinned native Stockfish UCI adapter and a separately pinned Maia reference/runtime artifact through T-008/T-009. Prefer the official reference inference path for semantic comparison before optimizing/converting it. Record code, engine/network and weights/export rights separately. No new artifact is cleared, downloaded or inference-tested by these specification decisions. Language formatting remains optional, constrained to verified stage-permitted facts with deterministic templates as the default fallback.

## Resolution and disclosure

| Outcome | Required durable evidence |
| --- | --- |
| `INITIAL_SUCCESS` | Originally sound completed baseline, current work verified sound, no authorized clue |
| `INITIAL_ASSISTED_SUCCESS` | Originally sound baseline plus authorized assistance; current work verified sound or fully repaired by challenges |
| `UNASSISTED_CORRECTION` | Originally flawed completed baseline; later immutable sound submission; no authorized clue |
| `ASSISTED_CORRECTION` | Originally flawed baseline plus authorized help; either a later sound submission or verified challenge coverage of every required fault in the current snapshot |
| `GIVEN_UP` | Explicit terminal request; no fabricated soundness, submission or completed audit |

The `INITIAL_*` outcome names retain original correctness, even if another commit raced the first audit. Resolution always references the latest committed submission; it cannot ignore newer work or use a sound analytic reprocess as cognitive repair. Report “resolved on the first attempt” only when the recorded first/final submission identities and verification actually support it. A sparring resolution covers every fault in the current snapshot's pinned complete operational audit and retains the original initial baseline separately.

Normal mode-permitted legal input assistance remains recorded by mode; it does not turn every Standard/Guided correction into post-submission assisted repair. Evaluation-bar practice is an explicitly assisted drill and cannot be a Strict OTB run. If a user changes that assistance choice, create a linked run rather than changing prior mode evidence.

An assistance authorization is conservatively counted once it can expose a clue; acknowledgement is separate. Network failure cannot prove that an authorized clue was unseen. A precommit give-up has null initial/final submission references and no invented attempt. A give-up during pending/failed auditing can preserve null initial/final assessment references. Solution authorization and give-up commit together. Later completed original evidence may be appended without rewriting what was known at give-up.

Receipt authorization checks the run owner, active identity, durable resolution and closed timed-block barrier. Self-check excludes faults, grades, alternatives and probabilities from the payload. The same policy applies to job progress, cached facts, source-game links, imports, language facts and alternate read endpoints. Draft V2 self-check/pinpoint/sparring/receipt DTOs are strict structural projections; they do not authorize release without controller checks. API capabilities do not expose raw audit tables. The preserved repository receipt lookup is internal evidence access, not an already implemented public receipt DTO/controller.

## Review finding disposition

| Finding | Corrected base / decision | Remaining implementation or evidence |
| --- | --- | --- |
| BCR-01 | Durable acceptance, guest credentials/ownership and atomic job intent specified; preserved repository/migrations exercise the path | Public authentication transport, endpoint guards and full account claiming |
| BCR-02 | Exact counters, explicit history, supported draw rules and claim default | Complete dead-position/tablebase predicates and exercise-specific engine evidence |
| BCR-03 | Separate assisted-first-success outcome and challenge repair evidence | Full review controller and actual verified sparring engine integration |
| BCR-04 | Pinned original-config completed baseline, unique audits, explicit reprocessing lineage | Version-aware progression projections and broader concurrency acceptance |
| BCR-05 | Restricted canonical wire protocol, shared corpus, transactional key/attempt ownership and draft forks | Complete boundary migration and additional adversarial/property cases |
| BCR-06 | PostgreSQL leases/fencing, immutable intent, explicit required coverage, bounded admission | Actual worker supervisor, coverage planner, engine process shutdown and measured load |
| BCR-07 | Authored rubric shape, independent human policy, artifact/assessment gates and no invented grades | Artifact selection/rights, calibrated detectors, real rubric/adapter fixtures |
| BCR-08 | Normalized metadata and source-game storage preserve result/variant/time control/clock alignment | Real Chess.com/Lichess adapters and provider-rate integration |
| BCR-09 | Root-only question justification rejected; continuation belongs to the committed candidate | Objective-specific exercise verification |
| BCR-10 | Full/top-k probability mass and unique-move semantics corrected | Upstream policy/history/rating parity and legal-move masking |
| BCR-11 | Explicit snapshot/history/work and PGN nesting/node/byte limits | Real parser fuzz/resource tests and supervised import timeouts |
| BCR-12 | Stable authorization/acknowledgement distinction and conservative assistance classification | Idempotent public help commands and interrupted-delivery acceptance |
| BCR-13 | Block barrier, immutable checkpoint inputs/assessments and exposure origin reserved | Block orchestration, checkpoint policy and progression queries |
| BCR-14 | Client-recorded versus server-verified sync provenance; erasure tombstones invalidate identity | Authorized full sync/export/physical erasure/backup retention and recovery |
| BCR-15 | Explicit DB readiness versus audit capability; checked migration/repository foundation | Deployed least-privilege roles, recovery/restore/rollback, model readiness and capacity evidence |

## Next implementer sequence

1. Read product decisions, this blueprint, contracts and task briefs. Preserve existing code and the historical review/evidence. T-002 and the core portion of T-007 are in progress, not accepted complete.
2. Re-run documentation checks, native contract/domain checks and the isolated `npm run test:postgres` fixture. Inspect the actual evidence and current migrations before modifying them. The fixture creates and removes its own PostgreSQL 18.6 database; it must never point at another project's database.
3. Complete missing server boundary/controller validation and least-privilege operation from these explicit ownership/transaction contracts. Add behavior checks before exposing any mutation/result routes. Do not make a new architecture from the existence of a few module names.
4. Implement the real worker/coverage planner and pinned objective/human adapters with terminal/partial/cancel/crash/reclaim tests, then actual rubric and challenge verification. Protocol fixtures are deliberately injected and do not establish chess evaluation correctness.
5. Demonstrate one complete core flow through preserved Attempt 1, independent repair or authorized assistance, resolution and a gated receipt before expanding the retained catalog. Preserve all wider training scope and later imports/progression extensions.

This handoff does not authorize commits, publication, deployment, external messages or scope expansion. Frontend, mobile and UI/UX decisions and acceptance are not part of the current correction pass.

## Final consistency review and remaining gates

The [decision register](specification/core-decisions.json) separates confirmed product behavior, selected draft engineering design, provisional settings and open gates. [ADR 0008](decisions/0008-core-evidence-and-durable-audits.md) captures this distinction. The [final core review](FINAL_CORE_REVIEW.md) records corrections and current verification.

The original six migrations and prior evidence remain unchanged; migrations 0007/0008 correct existing invariants forward. The database review preserves all first seven migration bytes. Full typed audit/review migration, public authorization/controller integration, real coverage planning/supervision, actual engine/model artifacts and rights, calibrated exercises/detectors, provider-import/sync/export/purge and deployed restore/capacity acceptance are still open. No such gate is closed by selecting a schema or passing injected protocol fixtures.
