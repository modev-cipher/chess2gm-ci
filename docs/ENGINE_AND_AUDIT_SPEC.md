# Engine and audit specification

The [core blueprint](BACKEND_CORE_BLUEPRINT.md) fixes the history/counter, original-audit, durable worker and assessment boundaries. Its decisions supersede older candidate-only wording here. Preserved core code/migrations are partial implementation; actual engine/inference/coverage-planner acceptance remains pending.

Web and mobile share evaluator contracts, not an assumed identical runtime. The [hybrid review](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) recommends lightweight local capture/rules with server-native Stockfish/Maia auditing by default for mobile and weak devices, compatible precomputed facts, and optional desktop-local workers. The owner approved this policy on 2026-10-21. No Stockfish/Maia application adapter is verified; the foundation legal replay and mobile shell checks do not establish engine integration. Keep artifacts, histories, perspectives, resource limits, cancellation and rights explicit.

## Input and legality

Accept only a submitted tree with a validated root, mode, connected prefix-tree structure, position identity and immutable submission ID. Validate legal chess independently of UI-supplied legality flags before dispatch. No engine accepts an invalid imagined position. At the first corruption, record its ply and reason; all descendants are ineligible for engine evaluation even if their piece arrangement later looks legal. Root/mate/stalemate/automatic-draw cases are distinct from invalid positions.

The relaxed capture record retains origin, destination and optional user-specified piece/promotion. A move from an empty square can be recorded without inventing a legal piece; its shadow occupancy becomes uncertain when no unambiguous prior piece identity exists. Preserve the raw event and first fault, not a fabricated valid FEN. No silhouette, rejection or legal-mover menu reveals that uncertainty in Strict.

## Objective adapter

Expose pending, ready, partial, terminal, cancelled and failed results. Correlate job/submission IDs and input hashes. Normalize centipawns/WDL to a declared perspective and store mate distance as a distinct score variant; do not convert mate into a magic centipawn constant. Preserve search depth/nodes/time, engine hash, MultiPV count and completion reason. An engine-limited candidate set is not proof all sound alternatives were enumerated.

Bound work by a measured time/node budget, prioritize relevant branching points and allow partial results. No production feature relies on an invented `go qsearch` output. A shallow/deep score difference may be an engineered volatility heuristic, not proof a node is tactically settled. Keep canonical thresholds centralized, unit-tagged and versioned.

## Human-policy adapter

Input includes legal position, available preceding positions/moves, self/opponent rating context, model hash and inference settings. Missing history remains explicit. Validate actual adapter ordering, padding, perspective and candidate-WDL semantics in S-02; do not assume draft property names match upstream. Human policy identifies plausible choices and rare resources, not correctness. A 2200 reference is a configurable comparison, not a universal master-calibration fact. Sampling/search must not be confused with raw policy output.

## Symbolic evidence and grading

Compute board deltas, attacks/defenses, vacated/occupied rays, pins, legal replies, terminal states and supported motif evidence. Separate observed facts from inferred behavioral labels. Each rule result contains rule version, applicability, evidence node IDs, confidence/status and limitations. Unsupported history/positions yield NOT_ASSESSED, not false certainty. The [pedagogical catalog](PEDAGOGICAL_RULES_CATALOG.md) preserves proposed detectors; [source index](RULE_SOURCE_INDEX.md) routes the full corpus.

Rubrics are authored/versioned graphs of required ideas and defensive branches; they are not inferred solely from an engine's first PV. Store acceptable alternatives and verification evidence. Exact formulas/weights are proposed until fixture-calibrated. [Grading and telemetry](GRADING_AND_TELEMETRY.md) defines limits and baseline preservation.

## Truth sources for six-skill planning — 2026-11-13

The [exercise model](EXERCISE_MODEL.md) names truth sources beyond the authored rubric. They are planning requirements; no adapter is implemented or verified.

- **Tablebase.** Positions with seven pieces or fewer have an exact win, draw or loss. Report that result and keep a win the fifty-move rule would void distinct from a plain win. Six- and seven-piece tables are too large for a client; a server probe is the practical path, and its source, licence, availability and latency are open gates. The first public release hosts tables for five pieces at most; a position beyond the hosted set is NOT_ASSESSED. The licence of the probing code is a separate question from the licence of the tables, and table files are verified against published checksums before use. A tablebase result is exact for the position given, including side to move, castling and en-passant rights; it is not a general rule.
- **Prepared solution.** A tactics item ships only when an engine, at a stated depth and configuration, finds one move clearly better than the next. Record engine, depth, the margin and the alternatives examined. An item with two good moves is excluded or converted to an accept-set. The margin is a provisional, versioned parameter, not a centipawn rule from any source.
- **Accept-set.** Each member and each tempting non-member is checked by engine, and the set is scored only under the agreement rule of the [exercise model](EXERCISE_MODEL.md): author, engine and one independent reading agree. The same rule governs a keyed answer. An engine-limited candidate list is not proof that every sound move was found; the set states its review scope.
- **Repertoire.** The player's chosen moves are the truth for recall. A different move the engine rates as equal is recorded as sound and off repertoire.
- **Play-out opponent.** A tablebase opponent chooses among moves that keep its best result; how it breaks ties is undecided. An engine opponent needs a stated level and configuration. Replies must be fast, which the durable-job audit path was not designed for; the interactive path is an open engineering gate.

Items graded against a prepared solution, accept-set, tablebase result or repertoire can be assessed without a search job, consistent with the approved use of compatible prepared facts. They still leave the same evidence as any other submission: a stored submission, an audit and a pinned baseline, produced inside the acceptance transaction by a deterministic key grader ([change list](CONTRACT_AND_DATA_CHANGES.md), F-01). Their disclosure follows the effective review policy frozen on the run.

## Cancellation and failures

Cancellation ends current work and rejects later results with the same cancelled job ID. A fresh job references the same immutable submission. Retry a failed worker once in a supported fallback; expose an operational error if it still fails. Never turn missing analysis into a chess mistake. Evaluation caches are content-addressed by relevant history/configuration; different repetition context or human history cannot reuse an incompatible result.

## Approved remote-audit direction; implementation pending T-007

Audit an immutable submission, not merely its root FEN. Plan bounded work across legal branches, relevant omitted replies and new retry/sparring positions; preserve the explicit assisted evaluation-bar drill's during-entry path. Compatible cached facts reduce work without bypassing disclosure. Cache history, settings, achieved search quality and evaluator/model/rule versions deliberately. A prepared root cannot cover arbitrary user variations.

For the approved server-audit path, persist accepted jobs independently of polling/SSE connections, deduplicate transport retries, cap admission and per-job work, recover via leases/retry policy, and retain Attempt-1 evidence before processing. Detailed faults stay server-side during unassisted self-check. The HTTP service orchestrates bounded engine/inference workers; it does not run synchronous search on Tokio scheduler threads. Local drafts/submissions survive network failure, and analysis unavailability never becomes a grading fault. Full offline review needs compatible cached results or optional local engines under the already approved offline policy.

## Rules, worker kinds and exact adapter acceptance

The wrapper retains exact FEN counters and ordered rules history; model-specific windows are separate. Repetition identity uses only legally available en-passant rights. Automatic draws and claim opportunities differ. Under the selected `OPTIMAL_CLAIM` policy, the objective adapter must check both a current-position claim and a claim by a specified legal intended move, as distinguished in the [FIDE Laws, articles 9.2–9.6](https://handbook.fide.com/chapter/E012023). Current wrapper flags cover current-position opportunities only. An explicit learner claim action needs a versioned capture extension and must not be silently assumed supported. Unsupported dead-position/fortress predicates stay unassessed.

Objective work returns score/terminal/search evidence; rubric/coverage/human work returns assessment evidence without inventing centipawns. Bind exact immutable unit inputs and achieved work, not just echoed correlation IDs. A manifest hash field must be verified against its real descriptor/artifact bytes in the eventual adapter. Human requests preserve original rating scale/time-control, ordered available model history, missingness, preprocessing version and raw-policy semantics. No fixed cross-platform rating conversion, search-distribution substitution or synthetic probability is permitted without explicit versioned evidence.

Actual UCI tests must settle perspective, mate units/bounds, terminal precedence, intended-claim actions, compatible cache identity, shutdown/reclaim and limits. Actual human tests must settle model window/padding/perspective, rating support, legal masking/full-vs-top-k mass, CPU/runtime/export equivalence and rights. These are open T-008/T-009 gates, not conclusions from type/schema checks.

The [core execution contract](CORE_EXECUTION_REVIEW.md) defines sealed coverage/dependencies and distinct snapshot versus work-input digests. Objective/human requests retain captured root history, root FEN and a bounded root-to-target move path. Independently replay to the requested FEN without discarding history to fit a model window. Actual descriptor hashes, packet kinds, achieved evidence and live durable leases must be checked against stored unit input; the correlation helper alone does not do this. Required NOT_ASSESSED rules or required unavailable human evidence prevent a sound COMPLETE assessment, even when a generic protocol packet is shape-valid. Planner, supervisor and authentic adapters remain unimplemented gates.

The [product/training review](TRAINING_INTELLIGENCE_REVIEW.md) controls pedagogical interpretation. Determine task applicability and verifiable observation before assigning a blocker or authored credit effect. Audit faults are task-relevant blockers; other supported process observations remain separate. Normalize comparisons to the training side while keeping declared verdicts White-relative under the owner's confirmation. Do not infer fear/fixation from a model prior, short line or backward move; do not treat a slower sound mate or a non-required abandoned alternative as an automatic failure. In QUESTION, evaluate the authored answer/proof, including a NO refutation of the tested candidate, rather than judging that candidate as an endorsed game choice. Full typed task/observation binding remains pending.
