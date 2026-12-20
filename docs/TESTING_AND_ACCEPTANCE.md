# Testing and acceptance

## Evidence boundaries

The [2026-10-24 core handoff](BACKEND_CORE_BLUEPRINT.md) adds version-2 contract checks and a shared snapshot corpus, native rules/canonicalization regressions and isolated PostgreSQL migration/repository checks. These checks establish their declared core scenarios, not a complete training backend, inference integration or deployment acceptance. `npm run test:postgres` owns its temporary PostgreSQL 18.6 instance and never reuses a caller's database URL. Current frontend/mobile/UI/UX checks are outside this pass.

The document verifier compiles normative schemas, validates full example payloads, checks links/source hashes and executes the 25 cases below. Chess legality is replayed with chess.js. Protocol audit findings are deliberately injected test evidence, not outputs from Stockfish/Maia or proof a pedagogical detector works. No original-book scenario is called validated without its full grounded position.

## Executable documentation fixtures

| ID | Input | Expected observation |
| --- | --- | --- |
| F-01: Legal branching-prefix replay | FEN `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`; moves `e2e4, e7e5, g1f3, b8c6` | `{"firstIllegalPly": null}` |
| F-02: Ghost origin after a previously moved knight | FEN `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`; moves `g1f3, b8c6, g1h3` | `{"firstIllegalPly": 3}` |
| F-03: Pinned rook exposes own king | FEN `k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1`; moves `e2f2` | `{"firstIllegalPly": 1}` |
| F-04: Blocked rook ray | FEN `4k3/8/8/8/8/8/7P/4K2R w - - 0 1`; moves `h1h4` | `{"firstIllegalPly": 1}` |
| F-05: Move fails to evade existing check | FEN `k3r3/8/8/8/8/8/8/4K2R w - - 0 1`; moves `h1h2` | `{"firstIllegalPly": 1}` |
| F-06: Castling moves king and rook | FEN `4k3/8/8/8/8/8/8/4K2R w K - 0 1`; moves `e1g1` | `{"firstIllegalPly": null, "pieceAt": {"g1": "wk", "f1": "wr", "h1": null}}` |
| F-07: En passant removes the captured pawn | FEN `4k3/3p4/8/4P3/8/8/8/4K3 b - - 0 1`; moves `d7d5, e5d6` | `{"firstIllegalPly": null, "pieceAt": {"d6": "wp", "d5": null}}` |
| F-08: Queen promotion identity | FEN `4k3/P7/8/8/8/8/8/4K3 w - - 0 1`; moves `a7a8q` | `{"firstIllegalPly": null, "pieceAt": {"a8": "wq"}}` |
| F-09: Underpromotion identity without a claim it is optimal | FEN `4k3/P7/8/8/8/8/8/4K3 w - - 0 1`; moves `a7a8n` | `{"firstIllegalPly": null, "pieceAt": {"a8": "wn"}}` |
| F-10: Legal terminal checkmate | FEN `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`; moves `f2f3, e7e5, g2g4, d8h4` | `{"firstIllegalPly": null, "checkmate": true}` |
| F-11: Legal terminal stalemate | FEN `7k/5Q2/6K1/8/8/8/8/8 b - - 0 1`; moves `none` | `{"firstIllegalPly": null, "stalemate": true}` |
| F-12: Mate and centipawn scores remain distinct | Contract case `mate-score`; complete constructor in verifier | `"Typed mate score accepted; invented cp field on mate rejected."` |
| F-13: Empty draft is valid before candidates | Contract case `empty-draft`; complete constructor in verifier | `"STANDARD draft with only root, no candidate or committed move is valid."` |
| F-14: Submitted tree requires a commitment | Contract case `missing-commit`; complete constructor in verifier | `"A submitted tree with null committed node is rejected."` |
| F-15: Tree graph excludes cycles | Contract case `cycle`; complete constructor in verifier | `"Adding the root as a descendant is rejected."` |
| F-16: Tree references must resolve | Contract case `dangling-child`; complete constructor in verifier | `"A missing child reference is rejected."` |
| F-17: All nodes share the submission mode | Contract case `mixed-modes`; complete constructor in verifier | `"A GUIDED node in a STRICT_OTB run is rejected."` |
| F-18: Mode-dependent illegal move recording | Contract case `assisted-illegal`; complete constructor in verifier | `"Ghost-origin branch rejected in Guided/Standard, accepted in Strict raw recording."` |
| F-19: Self-check payload contains no chess findings | Contract case `nonspoiling-selfcheck`; complete constructor in verifier | `"Generic view accepted; grade, breakdown, probabilities or checkpoint correctness fields rejected."` |
| F-20: Strict fast single-candidate submission is accepted | Contract case `strict-silent-commit`; complete constructor in verifier | `"The same submitted tree with one second elapsed is valid; Strict reminder policy disabled."` |
| F-21: Strict forbids destination-only input | Contract case `strict-explicit-origin`; complete constructor in verifier | `"Destination-only rejected; explicit origin/destination accepted."` |
| F-22: Attempt-1 snapshot cannot silently change | Contract case `baseline-integrity`; complete constructor in verifier | `"Modified snapshot fails its original digest even when later attempt exists."` |
| F-23: Independent repair preserves initial fault | Contract case `unassisted-correction`; complete constructor in verifier | `"First ghost-origin audit stays RETAINED_IMAGE_FAULT; final sound audit and UNASSISTED_CORRECTION are separate."` |
| F-24: Help cannot be relabeled unassisted | Contract case `assisted-correction`; complete constructor in verifier | `"Recorded pinpoint with ASSISTED_CORRECTION accepted; relabeling to UNASSISTED_CORRECTION rejected."` |
| F-25: Envelope, score bounds and receipt gates | Contract case `worker-identity-and-grade`; complete constructor in verifier | `"Malformed worker digest, over-ceiling grade and unresolved receipt rejected."` |

## Application acceptance required during implementation

1. **Input and modes:** Both tap/drag behave consistently in Guided/Standard; Strict accepts illegal imagined moves with no legality clue, auto menu, checkpoint correction or pre-commit intervention. Test special moves, empty origin, already captured piece, ambiguous identity, root capture, promotion and branch edits. Verify keyboard/touch cancellation and neutral feedback.

2. **State and disclosure:** No fault location, detailed grade, alternative, policy probability or solution appears in self-check payload/UI/accessibility announcements. Test retries, early independent repair, explicit help, pinpointing, wrong assisted moves, stronger hints, give-up, skip, correct-first-attempt and timed-block delay. An unresolved receipt request fails. Baseline history survives refresh/cancellation/transport retry.

3. **Engine and detector truth:** Independently replay claimed legal nodes before dispatch; test mate/stalemate/draw and invalid roots. Run real pinned objective/human adapters and verify perspective, history, cancellation, stale messages, partial/time-budget results and model unavailability. Each enabled detector needs positive, negative and boundary FEN/PGN fixtures, source evidence and valid alternatives. Do not infer detector correctness from schema tests.

4. **Language safety:** Test explicit SAN/UCI, promotion, annotations, unicode/spacing variants, numeric evaluations and semantic clues. Revalidate fallback templates. Demonstrate bounded supported behavior and failure fallback; no universal zero-hallucination/leakage claim.

5. **Persistence and access:** Race duplicate commits across tabs, replay idempotent sync batches, preserve individual per-record rejection, restore interrupted drafts and migrations, reject cross-user/coach access, export and delete complete history with stated retention.

6. **Composition:** Reuse the same capture/audit/history contracts across calibration, daily training, personal-game review and later homework. Test failure/fallback behavior across boundaries rather than treating a schema match as zero-regression proof.

7. **Browser/device/performance:** Reference 390×844 portrait plus smaller screens, dynamic browser chrome, text zoom, keyboard/focus, screen readers, reduced motion and muted controls. Real supported devices verify board/tree operation, cross-origin isolation, worker capability fallback, asset caching, cold/warm latency, whole-tab memory and battery. Viewport emulation does not establish real iOS memory behavior.

## Performance budgets and reporting

The approved mobile application target additionally requires S-06 native/WASM/contract parity and S-07 actual device audit/storage/lifecycle checks. Under the approved server-offload policy, remote-audit recovery and lightweight capture are core acceptance; embedding engines is optional rather than a mandatory mobile gate. Measure actual WASM size and per-intent latency rather than assuming <1 ms or a tiny artifact. The new [hybrid review](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) adds scoped native perft/parser and dependency-compilation evidence, not browser/device/server-engine proof. The [stack review](STACK_FEASIBILITY_REVIEW.md) records a successful isolated Linux library probe and Android-target type-check, which do not satisfy mobile application acceptance. Preserve the complete existing mode/disclosure/Attempt-1 fixtures during any Rust contract migration.

Historical budgets (60fps, about 250ms input response, small-tree audit about 600ms desktop/1500ms mobile and 180MB worker heap) remain unmeasured hypotheses. Record hardware/OS/browser, tree/node count, artifact/model/settings, warm/cold conditions, available instrumentation and p50/p95. Frame pacing needs frame-timing evidence; long-task observations alone do not prove every frame meets 16.6ms. Failure produces a measured fallback decision, not a weakened claim.

## Historical scenarios

The supplied 25 book/game scenario descriptions remain recoverable in [the correction draft](references/history/correction-draft.txt). They include incomplete positions and inconsistent rays/moves. Recover full legal FEN/PGN and source/rights evidence before adopting any as an application golden fixture; synthetic fixtures here are clearly identified as replacements for document verification, not authenticated reproductions of those games.

## Final core verification scope on 2026-10-25

`npm run verify:core` checks core Rust formatting/lints/tests, generated-contract drift and contract-package typing, builds the pure domain WASM artifact and executes it in Node, then runs documentation/schema/task/decision consistency checks. WASM checks reuse all 17 shared capture cases, the 11 legal replay cases and selected exact-counter/draw/history regressions. This is a pure-core harness, not browser or device acceptance. `npm run test:postgres -- --evidence-dir PATH` separately tests only its own isolated PostgreSQL 18.6 instance and records a redacted log without overwriting historical evidence.

New regressions cover frozen draft/run context and safe revisions, precommit give-up, assessment work without fake scores, reprocess lineage, finite grades, current-snapshot repair and canonical output expansion bounds. Injected audit fixtures test protocol/storage behavior only. All 24 task briefs now have machine-checked status/dependency parity and an acyclic acceptance graph. The decision register keeps draft designs/proposals/open evidence separate. Exact outcomes and unrun gates are recorded in the [final core review](FINAL_CORE_REVIEW.md).

## Core execution follow-up

The [service contract](CORE_EXECUTION_REVIEW.md) assigns runtime cases for stale/repeated commands, lost responses, same-time ordering, root-to-target input, sealed work requirements and challenge/disclosure races. Its executable regressions cover draft schema behavior only. Record actual HTTP/controller/supervisor evidence separately when those features are implemented; never promote these schema results to runtime acceptance. Current source/log hashes and unchanged database/runtime provenance are in the [review evidence](execution/evidence/2026-10-25-core-execution-review/evidence.json).

## Learning-effect validation — planned 2026-11-13, revised 2026-11-14

Software acceptance in this document shows that the product behaves as specified. It does not show that training works. The [validation plan](VALIDATION_PLAN.md) defines the separate checks and experiments for that, staged for a solo founder; none has been run, and none is a release gate. Two of its checks are software checks and belong to task acceptance: every scored item's key passes its automated verification, and the twelve exemplar exercises validate against the schemas.

## Product/training-intelligence follow-up

The [training review](TRAINING_INTELLIGENCE_REVIEW.md) adds a cross-journey evidence/eligibility/assessment matrix and explicit learning-validation plan, incorporating nine owner-confirmed product choices. New contract checks verify that existing V2 capture accepts a one-ply NEXT_MOVE and a QUESTION NO line without a replacement in each assistance mode. These are capture-shape checks: the synthetic question line is not asserted to refute its tested move or prove the answer correct. A separate legal pin counterexample and exact enumeration of a historical statistical model establish only those scoped corrections. No new pedagogical evaluator, personalized selector, clock controller or learning experiment is implemented. The [dated evidence](execution/evidence/2026-10-25-training-intelligence-review/evidence.json) records actual checks and preserved source hashes.
