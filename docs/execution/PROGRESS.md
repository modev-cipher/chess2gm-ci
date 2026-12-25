# Execution progress

## Current state

T-002 is in progress. The authenticated command routes merged through `bc81ca0`, Rust evidence validation at `d034107`, and capture and digest parity at `42720e8`. The worker packet contracts merged at `49a7add` and the sealed plan gate at `555bee7`. The coverage planner merged at `c83a157`. The worker supervisor merged at `12b9b24`. Run-stage reconciliation merged at `a89bf2e`. The job routes merged at `77976dc`. Bounded audit recovery merged at `84bd7fc`. Admission and plan sizing evidence merged at `4cda7a6`. The owner approved the T-008-01 Stockfish server artifact on 2026-11-19. Human-policy availability merged at `b25ca5c`. The immutable review ledger merged at `eb5c6f4`. Normalized position keys merged at `fc73f55`. Authored rubric validation merged at `3c895c1`. Bounded PGN normalization merged at `c007834`. The approved Stockfish artifact pin merged at `87b49c2`. The UCI adapter merged at `628823a`. Objective score normalization merged at `97ac8ab`. The Stockfish objective worker merged at `19ad725`. Local Stockfish capacity evidence merged at `0dcb8b2`. Typed symbolic facts merged at `f8b3c65`. The detector framework merged at `c84d13d`. Strict board-update observations merged at `ab26502`. Omitted forcing-reply observations merged at `9b19bf9`. Final-tree candidate observations merged at `2592ac0`. Authored rubric scoring merged at `0d3e9b6`. Gated audit finalization merged at `87df2ce`. Durable import jobs merged at `7f6955d`. The six-skill contract gate merged at `a2470c6`. Version 2.1 capture validation merged at `967aba9`. Versioned exercise metadata merged at `2126c2e`. Frozen run context merged at `3d94df7`. Versioned submission storage merged at `25a8c88`. Policy closure and expiry merged at `3b0f7f8`. Outcome records and settings versions merged at `9004739`. The transactional resolution writer merged at `9c920b4`. Rubric outcome recording merged at `e2b4362`. The staged review controller merged at `1ac2fc6`. Blind-check commands merged at `61209fb`. T-025-09 records the boards released to each player. The 2026-11-25 review corrections harden forced-mate completion, blind-check capacity, worker recovery and database guards.

T-001 foundation checks passed for the web/API preview, generated foundation DTOs, native/browser-WASM legal primitives and Tauri scaffold. The [core/database handoff](../BACKEND_CORE_BLUEPRINT.md) records the partial T-002 and T-007 storage work.

[Documentation verification](../VERIFICATION_REPORT.md) records the checks actually executed. See the [task index](README.md) for current statuses and [open questions](../OPEN_QUESTIONS.md) for remaining decisions and evidence gates.

## 2026-10-20: Repository decision and backend comparison

The owner confirmed one repository and left the backend topology undecided. Architecture, technical candidates, ADR 0001 and operations distinguish this confirmation from the revised recommendation for separate web/API applications. Source checks corrected the equivalence of Next.js with serverless and overstated provider concurrency claims. No application task started; no package manager, runtime or provider was selected by this documentation update.

Verification: `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` exited 0. Observed 61 canonical documents, 570 relative links, 67 preserved reference hashes, 25 fixture cases and 10 complete schema examples. Application/provider/device/cost checks remain unrun.

## 2026-10-20: Multi-client approval and Rust/mobile research

The approved multi-client structure is now recorded separately from the investigated Rust/Tauri proposals. REQ-PLATFORM-01 maps actual mobile scope to the existing task owners. The stack review and evidence folder preserve the isolated research probe; no application task has started. Linux native replay passed 11 cases per library (shakmaty/cozy-chess); Android ARM64 target type-check passed. Contract generation/numeric checks exposed the need for explicit semantic and JSON wire rules. Browser/WASM, app linking/packaging/devices, Stockfish/Maia, full PGN parsing, detector accuracy and production load/recovery remain unrun.

Documentation verification after this update: `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` exited 0; 62 documents, 595 relative links, 67 preserved reference hashes, 25 documentation cases, 10 complete examples and 28 requirements matched between product inventory and traceability.

## 2026-10-20: Independent hybrid/frontend assessment and backend approval

Recorded the owner's approval of Axum/Tokio/SQLx/PostgreSQL and validation safeguards; chess2gm has no assumed txtCast infrastructure or policy. The independent review assesses cozy-chess coverage and limitations, permissive PGN candidates, server-default mobile audits, optional desktop engines, offline tradeoffs, AI Studio's actual documented runtime, React/Vite/Tailwind and dated stable pins. Remaining proposals stay open in OQ-11 and the existing runtime/core/contract gates. No application task started and no Git/application workspace was created.

The preserved isolated release probe passed start/Kiwipete perft counts, pins/checkers/rays/SAN-UCI/hash assertions and selected esca PGN cases. The locked dependency check compiled Axum 0.8.9, Tokio 1.54.0 and SQLx 0.9.0 on installed Rust 1.98.0. A mistaken esca comment field in the initial probe was corrected from actual source before the successful run; this was research code, not an application defect. Commands, hashes, host/method and unrun targets are recorded in the evidence folder. No WASM/app/device/engine/model/battery/DB/load/AI Studio integration claim follows.

Documentation checks: `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` exited 0 with 63 documents, 67 preserved reference hashes, 25 fixtures and 10 complete schema examples. Current relative-link count is in verification/results.json. All 24 application tasks remain NOT_STARTED; canonical executable contracts and historical corpus were preserved.

## Evidence entry format

For each subsequent task record task ID, scope, input revision/source digest, changes, exact commands, fixture/device/provider context, results, unresolved concerns and next dependency. Statuses: NOT_STARTED, IN_PROGRESS, CHECKS_PASSED, ACCEPTANCE_COMPLETE, HELD_ON_NAMED_GATE. Do not label failed or unrun verification as passing.

## 2026-10-21: Approved foundation implementation started

Owner approved the reviewed architecture and authorized proceeding, with server compute scaled as users grow. T-001 is IN_PROGRESS. Establishing exact workspace/toolchain locks, web/API development startup, generated foundation contracts and a pure Rust native/browser-WASM core. Research inputs remain unchanged; no Git repository, deployment, publication or external messages are authorized. All unrun app/device/engine gates remain explicit.

## 2026-10-21: T-001 foundation checks passed

Created the approved npm/Cargo workspace and exact toolchain locks, Axum liveness/SQLx PostgreSQL readiness, a React/Vite responsive workspace preview, framework-free cozy replay with optional esca import, generated Rust/JSON Schema/TypeScript foundation DTOs and closed runtime parsers, a WASM worker and Tauri mobile scaffold. No Stockfish/Maia assets or fake audits are bundled. The full training contract baseline is preserved for T-002.

`npm run verify` passed formatting, three import-boundary checks (including an actual rejected Vite server import), generated-output drift, TypeScript, five Rust behavior tests, production web build and three Chromium tests. The browser exercises all 11 canonical chess cases through real release WASM. Separate explicit PostgreSQL readiness integration passed against a temporary PostgreSQL 18.6 container; that container was stopped/removed afterward. Linux and Android ARM64 Tauri shell checks passed; Clippy with warnings denied passed for API/contracts/domain. Actual device/app packaging/iOS, AI Studio container, immutable submission storage, audit jobs, engine/model integration and detector effectiveness remain unrun/unimplemented.

The first browser run exposed an API/Vite startup race and detached child-process cleanup issue; the dev supervisor now builds first, waits for API liveness, runs directly owned children and shuts them down. The final suite passed and left no API/Vite child processes. A first Tauri check exposed a missing icon, resolved with an original SVG and Tauri-generated platform assets. These fixes are included in the successful checks, not hidden by skipped tests.

[Foundation evidence](evidence/2026-10-21-foundation.json) records exact scope, source hashes, commands and unrun gates. Documentation verification passed with 64 canonical documents, 67 preserved reference hashes, 25 fixtures and 10 complete examples; the machine report records current relative links. T-001 is CHECKS_PASSED for this foundation, not full product/device acceptance. T-002 and all subsequent training tasks retain their pending acceptance criteria.

After successful checks, started the local preview at http://127.0.0.1:5173/ with the owned dev supervisor (exec session 24639); API liveness and the web entry both returned HTTP 200. The preview is intentionally left running for review. No test database container remains running.

## 2026-10-21: T-001 foundation review corrections

An owner-requested review found the following problems. Each was checked against the pinned cozy-chess 0.3.4 source, Stockfish `UCIEngine::move` and the tauri-cli identifier check:

- Replay accepted Chess960 king-captures-rook castling (`e1h1`) as legal standard UCI. This was reproduced by a failing test. Replay now requires the canonical `util::display_uci_move` round trip, and tests cover both colours, both sides and non-canonical spellings.
- `check:types` ran before the gitignored WASM output existed, so a clean tree could not pass verification. It now builds WASM first.
- The unknown-field replay test used an invalid root, so it passed regardless of `deny_unknown_fields`. It now uses a valid root. A mutation check confirmed it fails when the attribute is removed.
- The contract drift check rewrote committed files before comparing. It now generates into a temporary directory. A simulated drift failed and left the committed file unchanged.
- WASM replay errors now carry stable codes (`INVALID_REQUEST`, `INPUT_LIMIT`, `INVALID_ROOT`) through the worker. Clippy (`-D warnings`, all targets) is part of `npm run verify`.
- Scope correction: the earlier browser/WASM parity evidence ran through the Vite development worker. The production bundle does not yet include the worker, and Tauri production CSP/WASM loading remains unexercised.

Checks: from a tree with the generated WASM directory removed, format, boundaries, contract drift, types, Clippy, the Rust tests (7 passed, 1 PostgreSQL test ignored by design) and the production web build all passed. All 4 Chromium tests passed against the already-running local preview, using a temporary Playwright config with `reuseExistingServer` because the preview occupied the fixed ports. The owner then ran `npm run verify`: every step through the production web build passed, and `test:web` refused to start while the preview held port 5173, as configured. After the preview was stopped, the unmodified `npm run test:web` started its own API/Vite server and passed all 4 Chromium tests. The owner placed chess2gm under Torkiv (chess2gm.torkiv.com), so the Tauri identifier changed from `com.chess2gm.app` to `com.torkiv.chess2gm`. tauri-cli warns that an identifier ending in `.app` conflicts with macOS bundles. App identifiers are permanent store/install identity and should not follow later website domain changes.


## 2026-10-22: Proposed visual direction package (design only)

At the owner's request, a design package was added under `design/` for AI Studio and later app work. It contains the "Study at night" direction (`DESIGN_DIRECTION.md`), tokens and component CSS, typed React kit components, an interactive HTML prototype, reference screenshots, Cburnett piece SVGs (BSD-3 option, license note recorded for OQ-01), a packed single-file kit and AI Studio prompts. It is a proposal: owner-confirmed product rules still govern. Comfort and focus reasoning is design rationale, not a measured effect.

Checks: the kit components type-check with the repo's TypeScript (`tsc -p design/kit/tsconfig.json`). The kit demo built with Vite and rendered in headless Chromium at 1440×900 and 390×844 with no console errors. Destination-first input, the legal-mover menu, illegal-move rejection (Standard) and relaxed recording (Strict OTB) were exercised by scripted pointer input in the prototype. The prototype's move check is a labelled pseudo-legal approximation. The app must use the ChessDomain port. Text tokens were computed against WCAG AA in both themes. The demo position's lines were replayed through the project's WASM core with no illegal ply. The application workspace and `npm run verify` were not changed by this work.


## 2026-10-22: "The Lit Board" design prototype (design only)

At the owner's request, a new frontend direction was explored without using earlier visual specs. The result is an isolated static prototype in `prototype/` (see `prototype/README.md`). The `design/` package described in the entry above is not present on disk.

What it contains:
- Three bake-off studies.
- An interactive workbench covering Guided, Standard and Strict OTB input, the analysis tree, commit, audit, self-check, pinpoint, sparring and the receipt.
- Today, summary, progress, games import, drills, settings and first-run screens.

Legality uses vendored chess.js as a labelled stand-in for the ChessDomain port. Audits are scripted fixtures. Root-move scores were precomputed with local Stockfish 18. History is synthetic and labelled on screen. Cburnett licensing remains OQ-01.

Checks:
- `node prototype/scripts/validate-fixtures.mjs`: all fixture lines are legal.
- `node prototype/scripts/contrast.mjs`: 32/32 token pairs pass in both themes.
- In the browser, both the clean and flawed lifecycle paths were run at 1440×900 and 390×844, and layouts were checked at 1280×800, 1920×1080 and 834×1194.
- No horizontal overflow on any route at 390 px.
- A screen-reader pass and user testing were not done.

The application workspace and `npm run verify` were not changed. `.claude/launch.json` now points to the prototype server.

## 2026-10-24: Backend core readiness review

At the owner's request, reviewed the backend-related product/specification/runtime boundaries before continuing implementation. The [review](../BACKEND_CORE_READINESS_REVIEW.md) separates approved decisions, incomplete contracts, observed foundation behavior and later release gates. No training task was implemented or marked complete, and no production runtime/normative contract was changed. Corrected the persistence document's obsolete statement that server persistence could wait for account sync: accepted remote guest audits already require durable storage and scoped ownership under the approved policy.

`npm run verify` passed on the project-local Node 24.22.0/npm 11.19.1 and Rust 1.99.1: formatting, three boundary cases, generation drift, types, Clippy, seven Rust tests, production web build and all four Chromium tests. The normal database test was ignored there, then passed separately against a review-owned PostgreSQL 18.6 container that was removed. An initial fixture probe encountered the image's temporary initialization server; TCP readiness corrected the fixture race before the successful integration check. No existing external-project database/container was changed. Database evidence remains limited to readiness, not migrations/transactions/jobs.

Fourteen normative-contract observations and six actual release-WASM observations are saved under `evidence/2026-10-24-backend-core-*`. They reproduce, among other gaps, missing assisted-first-success/sparring evidence, replaceable original-audit selection, ambiguous audit identities and incomplete draw/history handling. A passing probe reproduces current behavior and does not establish feature acceptance. Re-run documentation checks after the saved review for current document/link/hash counts in `docs/verification/results.json`.

Next: resolve the named T-002 contract/storage decisions, then implement repositories and the T-007 durable worker protocol with actual failure/concurrency evidence. Exact model/artifact rights, authored grading/detector fixtures, supported-device behavior and production recovery/load remain open. No Git initialization, commit, deployment, publication or external messages occurred.

## 2026-10-24: Core corrections and scoped implementer handoff

The owner authorized correcting the review findings, then clarified that the remaining work should focus on core/logic/specification corrections and a next-implementer handoff. They explicitly requested preserving everything already implemented. No implementation was removed, no further backend feature expansion was continued after that clarification, and frontend/mobile/UI/UX were excluded from the remaining pass.

Preserved work: version-2 snapshot/contracts and canonical bytes, exact counter/history/draw handling, bounded PGN preflight, six PostgreSQL migrations, guest credential/ownership and repository foundations, atomic snapshot/job acceptance, original-audit pinning, worker fencing and regression checks. The HTTP router still exposes health/readiness only. The [blueprint](../BACKEND_CORE_BLUEPRINT.md), canonical persistence/contracts/state/grading documents and task statuses now distinguish concrete decisions, partial implementation, remaining external evidence and future acceptance. The earlier review/probe files remain historical evidence rather than being overwritten with new conclusions.

Final scoped checks: documentation installation/verification passed with the original 25 fixtures, 10 complete examples, all 67 preserved corpus hashes and 10 additional core contract tests. Current document/link totals are in `docs/verification/results.json`. Rust formatting, Clippy with warnings denied, 12 native behavior tests, generated-contract drift and contract-package type checking passed. The shared V2 corpus contains 17 accepted/rejected wire/graph/digest cases. Two database tests are ignored by the ordinary native suite and passed separately through `npm run test:postgres` against a disposable PostgreSQL 18.6 instance: readiness and the migration/repository transaction/ownership/lease/assisted-resolution/block-barrier fixture. Only the fixture's own database/container was removed; other project databases were untouched.

A new chess regression was observed failing before its correction (bare kings reported NONE), then passing with exact counters and automatic-draw handling. Intermediate formatting/static-check issues were corrected. A documentation check briefly ran before the newly linked blueprint file existed and failed that link check; the saved final baseline passed. Current browser/frontend/mobile checks were not run in this focused pass, and no current device/inference/production-load/rights claim follows from these checks. The partial application/worker/controller migration and external artifact/calibration/recovery gates remain for the implementer.

## Final core consistency review — 2026-10-25 (local work date)

The owner requested a thorough final cleanup while preserving existing implementation and excluding frontend/mobile/UI/UX. Corrected frozen draft context/safe revisions, frozen retry manifests, coverage-key length handling, canonical output bounds, no-attempt give-up, distinct objective/assessment work, reprocess lineage and latest-snapshot resolution. Draft V2 contracts now include finite grades, explicit authored defense/alternative/bonus bounds, canonical challenge provenance and consistent learner receipt projections. No new public training route, engine adapter or unrelated feature was added; nothing implemented was removed.

Aligned product/architecture/ADRs, persistence/worker/grading/disclosure specifications, remaining questions and task acceptance. Added ADR 0008, a machine-checked decision register and task status/dependency checks; T-024 explicitly requires operational release acceptance. T-002/T-007 remain IN_PROGRESS. Provisional 30-day fixture credentials were separated from unapproved public retention policy. Current selected designs and remaining typed controller/worker/artifact/rights/calibration/sync/operational gates are explicit in the [final review](../FINAL_CORE_REVIEW.md).

Observed `npm run verify:core` passing: core formatting/Clippy, 13 native tests, generated-contract drift, contract typing and three pure-core Node/WASM checks (17 shared capture cases, 11 replay cases and selected exact counter/draw/history scenarios). Four explicit database tests then passed with all seven migrations in a disposable PostgreSQL 18.6 instance, which was removed. The docs dependency install and verification passed; final schema/document verification includes 23 V2/status/decision checks, 25 legacy fixtures, 10 complete examples and 67 preserved source hashes. Schema checks were rerun after the final receipt correction. All first six migration hashes and the shared corpus match the prior handoff. [Dated logs and source hashes](evidence/2026-10-25-final-core-review/evidence.json) identify check scope; UTC dates may differ from the local work date.

Red regressions reproduced malformed draft acceptance, fake-score-only rubric work, nonfinite/broken evidence paths and canonical output expansion before correction. Documentation briefly failed while a newly linked report file was being created; it was corrected before final verification. No current UI/device, real engine/model, production upgrade/load, non-owner role, restore, detector-accuracy, rights-clearance or teaching-effectiveness acceptance is claimed. This completes the authorized correction/handoff pass, not the full backend or retained product tasks.

## Database design/evolution review — 2026-10-25

Reviewed the complete effective PostgreSQL schema and repository against product evidence, actual queries, future feature needs and safe evolution. The [database review](../DATABASE_DESIGN_REVIEW.md) retains the relational/versioned-JSON architecture, explains justified complexity, and names current global-admission, per-job serialization and repeated-count scaling constraints. No measured production capacity is inferred. Added explicit future schema/acceptance requirements for sealed plans/recovery, review opportunities/requests, sessions, checkpoints, changed provider observations, stable-principal account claims, sync, erasure and service roles. Updated the decision register and relevant task briefs without promoting acceptance status.

Preserved all first seven migrations and added 0008 for same-run/frozen draft identity, immutable completed work, terminal-plan rechecks after a lock wait, bounded skip-locked exhaustion cleanup, consistent publication lock order, monotonic block closure/membership and four targeted access-path indexes. Submission acceptance now inserts its bounded work-unit set in one database statement instead of two round trips per node. This corrects existing foundations; no public feature endpoint, engine, account/import/sync service or frontend/mobile/UI/UX work was added or removed.

Three regressions were observed failing before correction. Ten explicit PostgreSQL tests passed in the review-owned 18.6 instance, including six new integrity/concurrency/evolution checks. The small populated SQLx 0007→0008 upgrade preserved exact snapshot bytes/digest, drafts/forks and idempotent replay; a rolled-back nullable-column addition worked. The fixture removed its own instance and upgrade database; unrelated containers were untouched. The upgrade test initially failed compilation on unchecked dynamic SQL and was corrected to use literal fixture database statements. This is retained intermediate evidence, not a passing baseline.

`npm run verify:core` passed formatting, Clippy with denied warnings, 13 native tests, generated-contract parity/types, three Node-hosted release-WASM checks and document/specification validation with 23 contract/task/decision checks. Separate final documentation/formatting results and preserved original hashes are recorded in [dated evidence](evidence/2026-10-25-database-design/evidence.json). Production throughput, online populated upgrades, deployed non-owner/hardened-function roles, restore/purge and complete feature-schema acceptance remain unrun/open. T-002/T-007 remain IN_PROGRESS.

## 2026-10-25: Prototype Today demo and Hall-only pieces (design only)

At the owner's request, two changes were made inside `prototype/` (see `prototype/README.md`):

- **Today demo.** The preview of the next session position was replaced by an autonomous demo. It plays three scripted analyses on curated positions that never appear in a session: Réti–Tartakower (Guided, checkpoint, sound first time), Légal's mate pattern (Strict OTB, self-check, fixed unaided) and Lasker–Thomas (Standard, pinpoint, live board to mate). Upcoming session positions are now veiled on Today until they have been played. The demo pauses on hover, focus, off-screen and hidden tabs, and starts paused under reduced motion.
- **Pieces.** The original Hall set drawn for chess2gm is now the only piece set. The Cburnett SVGs and every reference to them were removed from the prototype. This resolves the piece-artwork part of OQ-01. The renderer and the distribution asset inventory remain open under OQ-01.

Checks:
- `node prototype/scripts/validate-fixtures.mjs`: all fixture and demo lines are legal. The Lasker live play ends in mate, and no demo reuses a session position. Demo evaluations were checked once with local Stockfish 18 at depth 18.
- `node prototype/scripts/contrast.mjs`: 32/32 token pairs pass.
- The demo was screenshotted through its full loop at 1440×900 with Playwright Chromium, and at 1280×800 (light), 834×1194 and 390×844 (dark), with no console errors and no horizontal overflow.
- Reduced motion (starts paused, then plays on request), hover pause and stopping the loop on leaving Today were checked by script.

The application workspace and `npm run verify` were not changed.

## 2026-10-25: Prototype workbench panel and Today film (design only)

The owner said the Today demo read as generic and the workbench could confuse players. Two changes were made inside `prototype/` (see `prototype/README.md`):

- **Workbench.** The three-column layout was replaced by the board plus one panel.
  - The panel holds a task card that always says what the board shows and what to do next ("Find White's best move", or "In your head · After 10.Bg5+ · Black to move").
  - Below it come "Your lines", with an explicit "Play this" choice, and a verdict grid that names the side ("White winning" … "Unclear").
  - A footer holds the single Submit action.
  - Guided arrows are numbered. The opponent's previous move uses a neutral highlight, shown only at the start position and explained above the board.
- **Today film.** The demo is now the workbench in miniature, built from the same panel components and driven by a cursor. Pieces are dragged and stay put, and the cursor works the checkpoint, verdict, "Play this" and Submit, then the self-check, pinpoint and live board. The player's thoughts appear as subtitles. The three curated scenarios are unchanged in substance, and each reveals its source only in the result.

Checks:
- `node prototype/scripts/validate-fixtures.mjs`: all lines legal, Lasker live play ends in mate, and no demo reuses a session position.
- `node prototype/scripts/contrast.mjs`: 32/32 token pairs pass.
- Playwright Chromium screenshots, with no console errors and no horizontal overflow:
  - All three films end to end at 1440×900.
  - 1280×800 light, 834×1194 and 390×844 light.
  - The workbench in Guided, Standard (the full Saavedra self-check, pinpoint and sparring flow, desktop and phone) and Strict OTB.
- Reduced motion (the film starts paused, then plays with jumps instead of glides) was checked by script.

No usability testing with players was done. The application workspace and `npm run verify` were not changed.

## 2026-10-25: Core execution review after database design

The owner requested the next logical deep review. The [service contract](../CORE_EXECUTION_REVIEW.md) covers command concurrency/replay, worker root-to-target input and sealed coverage, original/current assessment and challenge/disclosure ordering. Draft V2 schemas now bind source/unit identities and reject contradictory help/resolution/receipt evidence. Six new grouped regressions were observed failing before correction. No runtime source, migration or existing legacy capture fixture changed; no new training endpoint/worker or frontend/mobile/UI/UX work was added. T-002/T-007 remain IN_PROGRESS and later task statuses/dependencies are unchanged.

`npm --prefix docs ci --ignore-scripts`, `npm run verify:core`, final documentation validation and focused formatting passed. The core composite includes 13 native tests, three Node-hosted release-WASM checks, generated-contract parity/types and 31 schema/task/decision checks. Ten PostgreSQL tests remain ignored by the ordinary native command; their earlier explicit results are retained, not represented as rerun here. All eight migration hashes, repository/API source, V1 contracts and the shared V2 capture corpus match the pre-review baseline. Exact final counts/logs and unchanged-source provenance are in [dated evidence](evidence/2026-10-25-core-execution-review/evidence.json). Runtime stale-command handling, draft-save deduplication, durable review events, full typed Rust migration, sealed plans, authentic adapters/calibrated grading and deployed operational acceptance remain open task gates.

## 2026-10-25: Product logic and training intelligence review

The owner requested product/training review rather than another architecture/backend pass, and required questions for ambiguous behavior. Nine policy choices were asked and confirmed, including balanced/overridable recommendations, task-relevant blockers, own-decision mining across supported time controls, accepted difficulty recommendations, question-matched proof, named-side verdicts, expiry handling and distinct clock behavior. [Product decisions](../PRODUCT_DECISIONS.md) records those answers; the [training review](../TRAINING_INTELLIGENCE_REVIEW.md) records evidence, corrections, all mode/journey boundaries and the learning-validation plan.

Canonical journeys, grading, catalog, import/assessment semantics and relevant task acceptance are corrected. Training algorithms, typed task/observation/mining/telemetry contracts, real detector accuracy and effects on unfamiliar chess performance/retention/engagement remain unimplemented or unvalidated. Existing research, migrations, runtime and prototype are preserved. `npm --prefix docs ci --ignore-scripts` and documentation/schema validation passed with 33 contract/task/decision checks. Two added shape checks cover one-ply and negative-question capture across the three assistance modes; a synthetic legal pin counterexample and exact statistical-model enumeration have narrowly stated scope. The latter corrects the extraction's asserted exact decimal under its own assumptions; it is not a validated training statistic. Final documentation/preservation/format verification is recorded separately in [dated evidence](evidence/2026-10-25-training-intelligence-review/evidence.json). Task statuses and dependencies remain unchanged; native/WASM/database and real learning/device suites were not rerun for these documentation/test-only edits.

## 2026-10-25: Prototype UX validation, eye comfort and learning research (design only)

At the owner's request, the prototype was validated for consistency, eye comfort and fit with learning research. The full record is in [prototype/UX_VALIDATION.md](../../prototype/UX_VALIDATION.md).

- **Automated audit.** Playwright Chromium covered 13 states, both themes, at 1440×900 and 390×844. It found:
  - 6 contrast failures in highlighted move tokens;
  - 42 kinds of text below 12 px;
  - 46 keyboard stops for the Progress dots;
  - targets below 24 px;
  - token drift: 23 font sizes and 17 radii.

  All of these were fixed. The final audit reports no contrast failures, no text below 12 px, no targets below 24 px, no page errors and no horizontal overflow.
- **Tokens.**
  - Text now uses a 9-step type scale.
  - Radii use four tokens.
  - There is one uppercase-label style.
  - Dark-theme primary text dropped from 15.9:1 to 14.5:1. `scripts/contrast.mjs` now also checks a comfort ceiling of 15:1 or below (33/33 pass).
- **Prototype additions, as proposals pending an owner decision.**
  - An optional "How sure are you?" on the confirm sheet, based on hypercorrection and calibration research. It is stored with that attempt and reflected on the receipt.
  - Eye-break reminders between positions after 20 minutes, following the AAO's 20-20-20 advice. They never interrupt a calculation, and can be switched off in Settings → Comfort.
- **Research.** Primary or authoritative sources were checked on retrieval practice, hypercorrection, the assistance dilemma, expertise reversal, interleaving, spacing, motivation, chess expertise (de Groot, Einstellung, working memory, deliberate practice), display polarity, dark-theme conventions and eye strain.
  - Several claims in the earlier `researches/` reports were not found in primary sources and are flagged there as not to be repeated.
  - No learning, comfort or cognitive effect of chess2gm is claimed.

`node prototype/scripts/validate-fixtures.mjs` and `node prototype/scripts/contrast.mjs` pass. The application workspace and `npm run verify` were not changed.

## 2026-10-26: Learning-loop policies recorded and prototyped

The owner approved the [prototype learning review](../../prototype/LEARNING_REVIEW.md) recommendations with clarifications, and answered four follow-up questions:

- goals weight daily selection, stated as the reason and overridable;
- online ratings are fetched, while FIDE ratings and titles are self-reported;
- an excluded drill mode asks before starting;
- maintenance covers must-know positions plus positions the player keeps.

**Canonical documents.**

- [Product decisions](../PRODUCT_DECISIONS.md) now carries a 2026-10-26 section, and also records the 2026-10-25 prototype learning features.
- The decision register gained D-12.
- These documents were aligned:
  - journeys;
  - grading/telemetry (retention, transfer, maintenance and skill-estimate rows; required-variation credit; sample sizes);
  - requirements (REQ-GOAL-01, REQ-TELEM-02, REQ-REVIEW-01, REQ-MODE-04) and traceability;
  - open questions (OQ-13 provisional parameters, OQ-14 rating fetch; OQ-01 piece-set wording corrected to Hall, Club and Book);
  - sources;
  - the training review;
  - UX presentation rules;
  - briefs T-011, T-015, T-016, T-017 and T-019.

**Prototype (design only).**

- Optional goals with a Progress goal card and Today's reason line.
- A provisional Glicko-1 style estimate per mode, with a 95% band.
- A suggested-only difficulty setting.
- Retention, transfer and long-term review measures, with long-term review at 60 and 120 days.
- Must-know positions and a receipt "Keep for long-term review" control.
- Required-side-line rubric credit.
- Counts instead of percentages below 5 positions.
- One-click drills with a mode chip.

Quiet, equal and failed-combination fixture positions are not authored yet.

**Checks run.**

- `npm --prefix docs run verify`: 33/33.
- `node prototype/scripts/validate-fixtures.mjs`: all legal.
- `node prototype/scripts/contrast.mjs`: 0 failures.
- Playwright audit of 96 prototype states: one known false positive (a label-wrapped number input; its accessible name was confirmed).
- Scripted flows for goals, drills and the keep control.

The application workspace and `npm run verify` were not changed. No learning, rating or cognitive effect is claimed.

Follow-up owner decisions, same day: title goals list all official FIDE titles (CM, FM, IM, GM, WCM, WFM, WIM, WGM; IM, GM, WIM and WGM show that norms are also required), and a drill's mode chip applies to that drill only without changing the default mode. Both are reflected in the prototype and the decision, journey, design and task docs.

## 2026-10-26: Prototype "Lit Board" v2 redesign (branch `design/trace`)

**Prototype (design only).** Owner-approved concept: each mode sets how much the screen holds and how much stays in the player's head.

- Lit Board tokens (dark base, light theme), walnut board, Hanken Grotesk and DM Mono.
- Workbench rebuilt as three columns locked to the board size: Lines rails | candidate tabs, board, line strip and verdict | side card.
  - Guided: last four moves drawn as fading arrows, every move written in the rails, checkpoint verified now.
  - Standard: last move drawn, moves written only for the current line, anchor assessed after submit.
  - Strict OTB: no arrows, tree shape only, coordinate entry readout, line hidden. "Show line" is allowed and recorded as separate append-only evidence (`run.peeks`, shown in the evidence ledger).
- Today rebuilt: face-down sheets, mode tiles with a "Ready" step-up flag, weekly tree glyphs, three gain stats, and a focus drawn from the most frequent recent fault.
- History fixture gained synthetic tree-shape and fault fields from a separate generator, so existing values are unchanged.
- `--line-2` raised to meet 3:1 for UI borders. `contrast.mjs` now reads dark as the base and drops the Trace board-vs-desk ceiling.

- Progress rebuilt around four questions plus the goal, with no bar charts:
  - Your goal: full width, start → now → goal on a trail. No forecast is drawn past "now", and a short prompt appears when no goal is set.
  - How you calculate: weekly average trees and three tree stats.
  - What you miss less: top recurring receipt faults, last 20 positions against the 20 before.
  - What sticks: stamped reviews, plus retention, transfer and long-term counts.
  - You, in numbers: first try held, provisional level, "Sure" calibration and weekly volume.
  - Small-sample rules are unchanged.

Drills, Games, Settings and Summary only inherit the new tokens; they have not been redesigned yet.

**Checks run.**

- `node prototype/scripts/validate-fixtures.mjs`: all legal.
- `node prototype/scripts/contrast.mjs`: 0 failures.
- Manual browser pass at 1440×900 and 375×812, dark and light: Standard, Guided and Strict input; branching; peek; submit to resolved to receipt. No console errors.
- The Playwright state audit was not re-run.

No learning or cognitive effect is claimed.

## 2026-10-26: Weekly streak and consistency (prototype, design only)

The owner approved a weekly streak and asked to keep **consistency** (showing up) separate from **learning progress** (calculation and decisions improving). Recorded in [product decisions](../PRODUCT_DECISIONS.md), REQ-CONSIST-01, [user journeys](../USER_JOURNEYS.md) and the [design rules](../DESIGN_SYSTEM_AND_UX.md).

- The streak is on by default at 3 days a week; Settings → Training sets 1–7 days or Off.
- Targets are logged per week, so a change applies from the current week and never rewrites earlier weeks. "Reset" keeps that history.
- Today: a quiet header chip shows the week's days, days done against the target, and weeks in a row. A one-time introduction explains it, and the chip opens a small panel with Escape support.
- Progress: a Consistency section (weeks in a row, longest streak, reviews waiting, 8 weeks of training days with each week's own target) sits apart from a "Learning progress" section. "Positions this week" left the learning numbers; "misses fixed on your own" replaced it.
- Sample history now uses a realistic training-day pattern (rest days, one quiet week, the current week under way). Dates move by a few days; outcomes are unchanged.

**Checks run.**

- `npm --prefix docs run verify`: 33/33.
- `node prototype/scripts/validate-fixtures.mjs`: all legal.
- `node prototype/scripts/contrast.mjs`: 0 failures.
- Browser pass:
  - The intro appears once and is dismissed.
  - The chip toggles; Escape closes it and returns focus.
  - Target 3 → 5 changed only the current week (past weeks stayed /3 and the streak stayed at 2). Off hid the chip and kept history. Re-enabling restored the streak.
  - Desktop and phone width, dark and light. No console errors.

No effect on retention, return rate or learning is claimed.

### Weekly streak: end-to-end verification and fixes (same day)

I played real positions in the browser and checked the session results, the training-day set, the Today chip and Progress after each step. Starting point: this week 2 of 3, streak 2, longest 3.

| Case | Expected | Observed |
|---|---|---|
| Moves played, then left via the logo (abandoned) | Not a training day | Not counted ✓ |
| "Leave position" (skipped) | Not a training day | Not counted ✓ |
| Attempt submitted, still in self-check | Not finished | Not counted ✓ |
| Same position finished with "Show the solution" (Standard) | Today counts | 3 of 3, streak 2 → 3; Standard first exposures 39 → 40 ✓ |
| Second finish the same day (Strict OTB) | Day counted once | Still 3 of 3; Strict first exposures 2 → 3 ✓ |
| Third finish the same day (Guided, sound first try, a scheduled review) | Day counted once; review kept out of first exposures | Still 3 of 3; Guided first exposures unchanged; reviews waiting 5 → 4 ✓ |
| Progress after the session | This week done, chain extended | "3 weeks in a row", this week ✓ ✓ |

**Fixed.**

- **Resume bug in `app.js` (pre-existing).** `#/session` without `?p=` parsed as position 0, so after a skip, "Resume · position 2" reopened position 1 in an empty skipped state. It now keeps the session's current position.
- **Streak visuals simplified** after owner feedback that the weekday letters and the grid were hard to read.
  - Today's chip shows one slot per target day (for example "●●○ 2 of 3 days · 2 weeks"), with a three-step explainer.
  - Progress shows one tile per week, filled toward its own target, ✓ when done, and linked as a chain when weeks run in a row.

**Known prototype limit.** The session store is in memory, so a page reload drops today's finished positions, as it does for all session results. Production persists attempts server-side.

## Progress refinement rollout — 2026-10-26

The owner approved specimen F (`prototype/studies/v2/progress-f.html`) and asked for the rollout. `js/screens/progress.js` and the Progress block of `css/screens.css` now follow it, using the real data functions instead of sample numbers.

- **Summary card.**
  - **Goal pane.** It adapts to the goal type: online (platform tag, weekly rating line), FIDE or title (self-reported tag) and training (chess2gm tag, weekly held share). It shows the distance left, the start → goal bar, and the existing goal-weighting reason with a Change link. With no goal, it offers to set one.
  - **Three tiles.** Estimated level (`skillSeries`, 95% range bar), moves deep (weekly trees) and solved first try (count, share, difficulty change).
  - **Status chips.**
    - Level: from the z-score between the earlier and the current estimate.
    - First try: from Wilson intervals of the two halves.
    - "Too early" below 10 positions.
  - **Next step.** The top recurring fault from receipts (last 20 against the 20 before) leads to an existing drill:

    | Fault | Drill |
    |---|---|
    | Stopping too early | Find the win |
    | Missing their best reply | Resource hunt |
    | Only one first move | 3 · 6 · 9 |
    | Right line, wrong verdict | Prove your answer |

    Opening it preselects that drill on Drills. **This mapping is a proposed choice, not a confirmed product decision.**
  - **Difficulty suggestion.** The existing suggestion (use harder or easier positions, or not now) still appears here when it applies.
- **Detail sections.**
  - **How you calculate.** The first week's typical tree against this week's, first moves and side lines with trend lines, and a week-by-week table behind a toggle. It shows an empty state below 5 positions.
  - **What to work on.** Three patterns with before/recent counts. Each shows an example board from the position library where one shows the fault (labelled "Example position"), or the slip glyph otherwise.
  - **Where you stand.** chess2gm's level history with its range; the goal's own history in a separate, source-tagged card.
  - **What sticks.** Retention and transfer squares; the reviews-waiting count.
  - **Held, by how sure you felt.** Calibration bars with a short verdict.
  - **Consistency.** Weekly bars, still kept apart from learning.
- **Fixture.** `PROFILE` ratings gained a synthetic `weekly` series for the rating-history chart.
- **Drills.** `drills.js` now exports `DRILLS` and `DRILL_KEY`.
- **Checks.**
  - Fixture lines legal.
  - Contrast: 0 failures.
  - Docs verify: 33/33.
  - Browser, at 1440px and 375px in dark and light: no console errors and no horizontal scroll. Checked with no goal, an online goal and a training goal, in all three modes; Strict OTB's small sample shows "Too early" states. Tooltips stay in the viewport. "Open drill" lands on Drills with the drill preselected.

## 2026-10-26: Design review and v3 "Still Board" study (prototype, design only)

A full review of the v2 prototype is in [prototype/DESIGN_REVIEW_V3.md](../../prototype/DESIGN_REVIEW_V3.md): 18 findings with evidence, a journey check, and eye-comfort and learning reasoning. The owner then answered five questions; they are recorded in [product decisions](../PRODUCT_DECISIONS.md) ("Diagnosis, verdict summary and session clock"), including system diagnosis as a core product principle.

The v3 study lives in `prototype/studies/v3/` and leaves the app and v2 screens unchanged:

- Two-zone workbench (board and one notebook) on the real board, tree and fixture auditor, covering analysis in all three modes through self-check, pinpoint, hint, retries, receipt and a between-positions screen.
- Text-size figurines, a White-to-Black verdict balance with words, Standard's transient trace, a hidden-by-default clock, timed blocks that hold feedback until the block ends, and a neutral verdict summary on the Guided/Standard confirm sheet.
- Today with one Start and no pre-session focus label; Progress with three learning questions, a difficulty ladder that keeps the 95% range, recurring patterns from verified receipts, and consistency kept apart.

**Checks run.**

- Scripted Chromium flows at 1440×900 and 390×844, dark and light. No page errors and no horizontal scroll.
- v3 text contrast and size scan (first state of each v3 page): no failures.
- `node prototype/scripts/validate-fixtures.mjs`: all legal.
- `node prototype/scripts/contrast.mjs`: 0 failures.
- `npm --prefix docs run verify`: 33/33.

Not done: screen-reader, forced-colors and player testing. Sparring, checkpoints, Games, Settings and Summary were not rebuilt. No learning, comfort or cognitive effect is claimed.

Open owner question: whether tree depth and width stay descriptive on Progress or are reported only for lines that held.

### Follow-up round: Trace merge, Progress summary, Drills (same day)

The owner asked for three changes; the designs were proposed and approved before building.

- **Trace drawings in the workbench.** The notebook now opens with a map of the player's own tree (first moves and lines, current move filled). The receipt files each attempt as a sheet laid on the one before, with coach tabs where help was asked and a stamp on the sheet that held. Attempt 1 is drawn as kept, never redrawn.
- **One-glance Progress summary.** A goal pane (the share of the way to the goal with its source, or the level on the ladder when no goal is set), a one-line headline, three indicators with counts and a status that says "Likely" only when ranges separate, and the system's next focus with a drill link. The detailed cards follow unchanged. Tree size is not part of the summary.
- **Drills.** `studies/v3/drills.html` lists every format. Up to two "picked for you" drills come from recurring patterns in verified receipts, with their counts. Each drill starts in one click; a mode chip changes the mode for that drill only, and the evaluation-bar drill asks for a mode when the default is Strict OTB. The session runs each format with `?drill=`: a stated objective (Find the win, Resource hunt, Clean conversion); Next move judged on the move alone; a yes/no question answered with its proving line (Saavedra after 5…Rd4: "Does 6.c8=Q win?"); notes at 3, 6 and 9 minutes of active thinking that are never submissions; an engine reading that marks the run as assisted; timed blocks; and the mixed plan. The design proposals among these are listed in the review.

**Checks run.** The full Saavedra flow, phone, timed and eye-break flows were rerun, plus scripted flows for the question, 3·6·9, evaluation-bar and Next move drills at 1440×900 and 390×844. No page errors; scroll width 390 at 390. A phone bug found during these runs was fixed: moving a piece scrolled the page away from the board once the notebook grew taller than the screen. The v3 contrast and size scan now also covers Drills and four drill sessions, with no failures. `validate-fixtures.mjs`: all legal. `contrast.mjs`: 0 failures. Docs verify: 33/33.

### Notebook declutter and tree-rail preview (same day)

On owner feedback, the v3 workbench gets candidate tabs with `+ New line` above the board, a verdict that can go on any move but opens fully only where it matters, a self-check card that folds to a banner after the first edit (the full checklist one click away), and footer icons for Note and Delete. A vertical tree rail is available for review with `?rail=left|right`. It is drawn only in the space beside the board and does not change the board size (measured at 1440×900 and 1280×800). It is not adopted until the owner decides. Flows rerun at desktop and phone sizes with no page errors and no sideways scroll; one phone overflow from the new footer was fixed.

The owner approved the rail; it is now the default on the right, between the board and the notebook. It is drawn from about 1150 px wide up and never shrinks the board (checked at 1440, 1366, 1280 and 1180 px). Narrower windows and phones keep the map in the notebook. A footer overflow at 1180 px was fixed with a container query on the notebook.

### Still Board applied to the prototype (same day)

The owner approved the v3 design and asked for it in the prototype directly. `prototype/today.html`, `session.html`, `drills.html` and `progress.html` are now the v3 screens (`js/pages/`, `js/ui/`, `css/app.css`), and `index.html` forwards the old hash links. Games, Settings, Summary and the first run keep their Lit Board layouts inside the v3 app bar, because v3 did not redesign them. One settings store serves every page. The session regained what the confirmed specification requires and the study had left out: sparring after the pinpoint, checkpoints by mode (Guided verified, Standard anchored and reported in the receipt, none in Strict OTB), "Try as first move", and material at the start. It also gained the coach note with "Why?", glossary terms and `?dev` controls. The Lit Board app remains at `prototype/lit-board.html`.

**Checks run.**

- Every page (including the forwarded hash links and the archive) loads at 1440×900 and 390×844 with no script errors, no failed requests and no sideways scroll.
- Scripted flows, all without errors:
  - the Saavedra path through self-check, pinpoint, hint and retry;
  - a new path through an anchor, pinpoint, the live board with the stalemate demo, c8=R and Kb3, the receipt with coach note and "Why?", then Summary;
  - a Guided checkpoint (verified), no checkpoint in Strict OTB, and "Try as first move";
  - timed block, eye break, and the question, 3·6·9, evaluation-bar and Next move drills;
  - the phone flows.
- Text contrast and size scan of every page's first state, both themes, both widths. Its one failure was in the hosted Settings board preview: the coordinates measured 4.43:1 in dark and 3.86:1 in light. They were lightened (`css/screens.css`) and now pass.
- Fixtures: all legal. `contrast.mjs`: 0 failures. Docs verify: 33/33.

Not done: a v3 version of the start-dialog film, and v3 layouts for Games, Settings, Summary and first run.

## Six-skill planning and re-plan — 2026-11-13 and 2026-11-14

Documentation only. No application code, schema or executable contract changed.

- 2026-11-13: six-skill scope, grading, self-check, instruction, dashboard and diagnosis decisions recorded; curriculum, exercise model, measurement and validation documents drafted; source audit and catalog corrections made.
- 2026-11-14: the owner decided the eight open points. Recorded in [product decisions](../PRODUCT_DECISIONS.md) and [ADR 0009](../decisions/0009-six-skill-exercise-model.md). The [validation plan](../VALIDATION_PLAN.md) was rewritten for a solo founder: research experiments are opt-in, between-group experiments are deferred, and no study gates a release.
- Re-plan: tasks T-025 to T-036 added as NOT_STARTED; six existing briefs amended; the [contract and data change list](../CONTRACT_AND_DATA_CHANGES.md) written; the build order added to the [implementation plan](../../PLAN.md).

- First-release scope: the owner decided that the first public release covers all six skills, each with meaningful educational value. Recorded as the release floor in the [curriculum](../CURRICULUM.md), section 7; T-024 now depends on the six-skill tasks.
- The owner approved the six-skill release scope and the release floor, and confirmed that specialised drills, including clocked decision blocks, follow the first public release. OQ-18 is closed.

Checked: research sources for feedback timing and keyed assessment at abstract level ([evidence register](../EVIDENCE_REGISTER.md)); the licence statement of one public data source. Not done: any payload built against the schemas, any prototype trial, any study. The new tasks are not authorized to start.

## Design review of the six-skill plan — 2026-11-14

Documentation only. No application code, schema or executable contract changed.

- Scope: the six-skill plan (T-025 to T-036, the change list, exercise model, measurement, validation plan, build order) read against migrations 0001 to 0008, the storage layer and the version-2 specification, for logic defects, abuse paths and rework risk.
- Found and corrected in the documents: ten points where the plan met a rule the foundation already enforces, each now with a selected direction ([change list](../CONTRACT_AND_DATA_CHANGES.md), section 3); one outcome record per attempt as the only input of progression, dashboard and allocation; a new resolution outcome for one-shot items; enforceable "unseen" and benchmark exclusion; four dependency corrections (T-017, T-030, and the acceptance scope of T-032 and T-033); measurement, play-out and blind self-check rules; a design-level security register.
- Raised for the owner: OQ-20, durable identity at the first public release. Decided the same day: a minimal optional account with history claim, export and erasure ships before the release. Task T-037 added as NOT_STARTED; T-021 keeps cross-device sync and now depends on it; T-024 depends on it; recorded as D-16 in the decision register.
- Not done: nothing was run beyond the documentation checks. The selected directions are untested until T-025 builds the exemplar payloads. No task was started.

## PR-level breakdown of the whole project — 2026-11-14

Documentation only. No application code, migration or executable contract changed. Nothing was committed.

- Added: [PR-task rules](slices/README.md), 36 PR-task files (T-002 to T-037, 200 PR tasks: 178 code, 15 evidence runs, 7 decision records; 180 before release, 20 after) and the [milestone plan](MILESTONES.md) with thirteen milestones, owner gates, a PR-task index in dependency order and a requirement-to-PR matrix.
- Read against the code: `apps/api/src/storage.rs`, `apps/api/src/lib.rs`, migrations 0001 to 0008 including their guard functions, `crates/contracts`, `crates/chess-domain`, the web foundation and the root scripts. Four findings recorded as F-11 to F-14 in the [change list](../CONTRACT_AND_DATA_CHANGES.md).
- Changed in existing documents: seven work-package dependencies in the [task index](README.md) and the matching briefs; a PR-task pointer in every brief from T-002 to T-037; amendments to the T-016, T-027, T-031 and T-033 briefs; owners of DC-06 and DC-13 and the wording of CC-15 in the change list; the Tasks column of the [traceability table](../REQUIREMENTS_TRACEABILITY.md); the document registry; the [implementation plan](../../PLAN.md).
- Verifier: a new test in `docs/verification/consistency.test.cjs` checks the PR-task graph, its fit inside the work-package graph, requirement coverage and presence in the milestone plan.
- Checked by script: no dependency points to a later milestone; the longest chain to the release report is seventeen PR tasks.
- Ran: `npm --prefix docs run verify` (Node 24.15.0). Result: PASS, 132 documents, 1551 relative links, 67 preserved reference hashes, 25 fixtures, 10 schema examples; 34 of 34 tests passed. A deliberately wrong cross-package dependency made the new test fail, and it passed again when reverted. The application checks (`npm run verify`, Rust, PostgreSQL) were not run: no application file changed.
- Not done: no PR task was started; no selection in the PR-task rules (E-01 to E-15) has been exercised by code; task sizes are relative and are not time estimates; milestone M13 tasks need review against the released code.

## Review fixes and dependency audit of the PR-level breakdown — 2026-11-16

Documentation only. No application code or migration changed. In the executable specification, `AssistancePolicy` gained `visualAssistance`, with three assertions in `docs/verification/verify.cjs`.

- Corrected the seven findings of the review of revision `9771661` (change list F-15 to F-20; [milestone plan](MILESTONES.md), section 5).
- Audited all PR tasks by script and by reading: shared files, shared seams, routes, tables and functions, screens and server calls, and task references. 111 dependencies added to existing tasks; twelve work-package dependencies added to the [task index](README.md) and the briefs.
- New PR tasks: T-004-05, T-016-08, T-017-07, T-023-10, T-024-06, T-025-10, T-025-11, T-029-05. T-023-07 is not used. Now 207 PR tasks (185 code, 15 evidence runs, 7 decision records; 187 before release, 20 after).
- Verifier: a task named in another task's text must be a dependency of it or follow it.
- Ran: `npm --prefix docs run verify` (Node 24.15.0). Result: PASS, 132 documents, 1558 relative links, 67 preserved reference hashes, 25 fixtures, 10 schema examples; 34 of 34 tests passed. A planted reference to a non-dependency made the new rule fail, and it passed again when reverted. The application checks were not run: no application file changed.
- Not done: no PR task was started. The audit scripts are not part of the repository; only the reference rule was added to the verifier. Task sizes remain relative.

## Detailed report of the review of PR #1 — 2026-11-16

The owner requested a full report of the review of PR head 1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1 against base 668fb7566fe9c0448dede541c0752828d2bd70fc.

- Added the [detailed report and evidence](evidence/2026-11-16-pr-1-review/report.md): eleven P2 planning findings with pinned source locations, triggering paths, consequences, proposed corrections and acceptance checks. The report distinguishes source traces and isolated logical counterexamples from unrun application behavior.
- Saved a reproducible source/graph/counterexample script, its JSON observations and documentation command logs. The graph traversal found three missing producer prerequisites; the proposed additional edges are acyclic. The projection and legal lesson-line counterexamples reproduce the information gaps described in the report.
- Registered the report for document/link verification and linked it from PLAN.md. No finding was corrected, and no product decision, task dependency, task status, application code or migration was changed.
- Ran: npm --prefix docs ci --ignore-scripts; the report's reproduce.cjs; npm --prefix docs run verify. Documentation verification passed: 133 registered documents, 67 preserved reference hashes, 25 fixtures, 10 schema examples and 34 of 34 tests. Observed report-preparation toolchain: Node v24.15.0, npm 12.0.2.
- Not run: root application verification, Rust, PostgreSQL, real engine/provider calls, mobile builds or device tests. No independent subagent review, commit, publication or deployment was performed.

## Corrections after the review of PR #1 — 2026-11-16

Documentation only. No application code or migration changed.

- Checked the eleven findings of the [report](evidence/2026-11-16-pr-1-review/report.md) against the task files at 1e7f7e8, the exercise model, the telemetry definitions and migrations 0001 to 0008. All eleven are valid. Each was corrected in the PR-task files; the [disposition](evidence/2026-11-16-pr-1-review/disposition.md) lists the corrected tasks and the tests that close each one. This entry replaces "no finding was corrected" in the entry above.
- Looked for the same kinds of defect in every PR task and corrected six more: publication of a staged run's outcome before resolution, admission of a repertoire key, two undeclared dependencies (T-016-02 on T-012-03, T-027-05 on T-026-01), a member withdrawn during a benchmark session, and sign-in completion not bound to the browser.
- One task is new: T-037-09. Six dependencies were added to existing tasks; T-027 now depends on T-026 in the task index. 208 PR tasks: 188 before release, 20 after. The longest chain to the release report is 18 tasks, weight 40.
- Change list: findings F-21 to F-28, contract changes CC-18 to CC-20, data changes DC-23 to DC-26, amendments to F-16, F-17, DC-14, DC-18 and DC-20, and four selections the owner may reverse. PR-task rules: three terms, four seams, selections E-21 to E-28. Second-review amendments in twelve briefs.
- Ran: `npm --prefix docs run verify` (Node 24.15.0). Result: PASS, 134 documents, 1616 relative links, 67 preserved reference hashes, 25 fixtures, 10 schema examples; 34 of 34 tests passed.
- Not done: no PR task was started. The corrections were not reviewed independently. The report's `reproduce.cjs` and `observations.json` describe 1e7f7e8 and were not regenerated. The application checks were not run: no application file changed.

## Owner decisions on the second review — 2026-11-16

Documentation only. No application code or migration changed.

- Recorded the owner's four decisions in the product decisions and built each into the plan. Two were approved as selected, with refinements: a later engine-verified class is not ruled out (T-031-03); a set-aside guest history has its own erasure route and is never linked to the account (T-037-09).
- Exposure, revised: every board the server releases to a player's client to be drawn is recorded, through one function (T-025-09), in review views, receipts, immediate feedback, play-outs, challenge attempts, repertoire entry and lessons. A hidden or merely stored position is not. Checked against the held-out rule of the measurement specification, form issuing, and a member met after its session opened (served as a repeat, outside the figures).
- First-attempt figures, approved on conditions: storage at the attempt, publication at resolution, a new resolution outcome for runs the server closes after an idle limit (T-025-07, and the new task T-012-08), and pending and abandoned counts beside every figure (T-016, T-034). Checked against the resolution table and guard of migrations 0001 and 0007 and the telemetry definitions.
- 209 PR tasks: 189 before release, 20 after. Eight dependencies were added to existing tasks. The longest chain is unchanged: 18 tasks, weight 40.
- Ran: `npm --prefix docs run verify` (Node 24.15.0). Result: PASS, 134 documents, 67 preserved reference hashes, 25 fixtures, 10 schema examples; 34 of 34 tests passed.
- Not done: no PR task was started. No independent review. "Displayed" is tested by release to the client, because the server cannot observe a screen; a line drawn and removed before submitting is not recorded. The application checks were not run: no application file changed.

## T-002-01 HTTP foundation — 2026-11-19

Implemented locally on base `f113947`. The API has a shared JSON error format, a 2,300,000-byte body limit and a 15-second deadline. The health routes retain their response format. Startup validates the admission settings and creates the optional repository from the configured pool. See the [T-002 slice brief](slices/T-002.md#t-002-01--http-foundation-errors-limits-and-module-layout).

- `cargo test --locked -p chess2gm-api --test health` exposed the missing JSON error responses before implementation. `cargo test --locked -p chess2gm-api` passed after implementation.
- `npm run verify` passed with Node 24.22.0, npm 11.19.1 and Rust 1.99.1. The first run reached the browser suite, where the host's port 5173 was occupied. A rerun in a private loopback network namespace passed all six Chromium tests and the preceding checks.
- `npm run test:postgres` passed all ten tests on disposable PostgreSQL 18.6, including readiness. The fixture database was removed.
- `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` passed. The documentation verifier passed all 34 contract and consistency tests.

T-002 remains `IN_PROGRESS`. Guest access, command persistence and shared contract migration remain later slices. Device, engine, provider and production acceptance remain open.

## T-002-02 Guest credential transport — 2026-11-19

Implemented on base `599b859`. `POST /api/guests` issues an HTTP-only cookie or a bearer credential, and `GET /api/session` derives the principal from the supplied credential. Cookie writes require one allowed origin. Secure cookies require an HTTPS origin. The insecure cookie opt-in requires a loopback development bind and accepts only loopback origins. The 30-day fixture default is separate from the public retention policy.

- The first bearer API integration test returned `404` on the base and passed after the routes were wired. `npm run test:postgres` passed all 15 tests on disposable PostgreSQL 18.6, including both transports, origin checks, and expiry, revocation and erasure.
- `npm run verify` passed, including six Chromium tests in a private loopback network namespace. A separate live process smoke test issued both credential types and confirmed neither appeared in the captured API logs.
- Production TLS ingress, guest creation throttling and public retention remain gates for later tasks. The tests used disposable databases and fixture credentials.

## T-002-03 Run start and command receipts — 2026-11-19

Implemented on base `4be7869`. `POST /api/runs` binds the authenticated principal, position, mode and optional validated exercise. Migration `0009` stores the run and its immutable command receipt in the same transaction. An identical replay returns the recorded result. Reusing a key for changed content returns a conflict. The repeat-exposure check reads through `principal_scope`.

- The first concurrent HTTP test returned `404` on the base. `npm run test:postgres` passed all 18 tests after implementation. It covered replay, concurrent acceptance, ownership, mode rules, the populated 0008 upgrade, and rollback when the receipt insert fails.
- `npm run verify` passed, including six Chromium tests in a private loopback network namespace. `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` passed separately.
- Drafts, submission acceptance, engine execution and production acceptance remain separate gates.

## T-002-04 Draft save and load — 2026-11-19

Implemented on base `fdd75cf`. The authenticated draft route saves an update or conflict fork with its command receipt in one transaction. Reload returns the latest snapshot and other drafts involved in a conflict. A replay returns its original revision and draft ID, including after resolution.

- The first HTTP draft test returned `404` on the base. `npm run test:postgres` passed all 20 tests after implementation. It covered reload, canonical snapshot replay, distinct forks, ownership, resolution, bounds, and the difference between assisted and Strict legality.
- `npm run verify` passed, including six Chromium tests in a private loopback network namespace. `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` passed separately.
- Public submission acceptance, engine execution and production acceptance remain open.

## T-002-10 Canonical FEN and derived legality — 2026-11-19

Implemented on base `538d473`. History replay compares canonical FEN with an en passant square only when a legal capture exists. Derived root facts retain the stored spelling. Each subsequent node inherits the result of replay along its own branch, including the first corruption ply. A move of the opponent's piece maps to `ILLEGAL_GEOMETRY`. `GHOST_ORIGIN` represents an empty square, consistent with the empty-origin condition in RULE-VSSP-01.

- The native history regression reproduced `INVALID_REQUEST` for an equivalent root spelling on the base and passed after canonicalization. `npm run test:core-wasm` passed five tests, including the shared native classification cases and matching legal facts on the accepted V2 snapshot corpus. The existing acceptance and digest fixtures were preserved.
- `npm run verify` passed, including six Chromium tests. `npm run test:postgres` passed all 20 tests on disposable PostgreSQL 18.6. The separate documentation verifier passed all 34 contract and consistency tests.
- T-002-11 owns submission persistence of these facts. Detector accuracy, engine and device acceptance remain open.

## T-002-11 Submission legality and replay — 2026-11-19

Implemented on base `5801558`. Migration `0010` adds immutable, versioned legality facts. New submissions store the facts and audit intent in the acceptance transaction. V2 snapshots, canonical bytes and digests retain the client's declared evidence. Audit work is queued from the derived legal positions.

- The populated upgrade fixture reproduced semantic validation of an accepted synthetic legacy replay on the base. Both concurrent replays returned the prior acceptance after implementation. The old submission has no new facts row, and a draft written before upgrade still commits.
- The PostgreSQL regression covers both en passant spellings, false declared FEN, Strict illegal nodes, immutable facts, changed-content conflicts, and rejected replays for expired and erased principals.
- `npm run test:postgres` passed 21 tests. `npm run verify` passed, including six Chromium tests in a private loopback namespace. The documentation verifier passed 34 contract and consistency tests.
- The public submission route, worker engine execution and production acceptance remain open.

## T-002-05 Replay-safe commit route — 2026-11-19

Implemented on base `e2c1125`. The commit route accepts a new attempt when its expected predecessor matches the latest attempt under the run lock. An accepted replay returns its original submission and job before semantic validation or a stale-predecessor check. The server selects the configured evaluator for Attempt 1 and keeps that manifest for later attempts. The response contains acceptance metadata only.

- The first commit test returned `404` on the base. The integration cases cover simultaneous first commits, stale commands, draft preservation, replay through resolution, authorization, full admission and missing evaluator configuration. New HTTP submission fixtures use separate databases so their queued jobs cannot affect the existing worker tests.
- `npm run test:postgres` passed 24 tests. `npm run verify` passed, including six Chromium tests. The documentation verifier passed 34 contract and consistency tests.
- Typed evidence contracts, capture parity, the web adapter and full T-002 acceptance remain separate slices. Engine execution and production acceptance remain open.

## T-002-06 Typed evidence contracts — 2026-11-19

Implemented on base `bc81ca0`. Rust validates the draft V2 audit, scoring, assistance, challenge and resolution evidence with the same cross-record checks as the executable specification. A challenge retains one verification per attempted reply. Challenge resolution requires a successful verification by the resolution time and coverage of every fault on the current baseline.

- The original Zod schema rejected a failed reply followed by a verified repair. The approved multi-verification shape accepts that case and rejects duplicate attempts and late repairs.
- Rust and Zod agreed on all 36 shared evidence cases. `npm run verify` passed, including generated contract checks and six Chromium tests. The documentation verifier passed 36 tests.
- Worker packets and runtime stage authorization are later slices.

## T-002-07 Capture and digest parity — 2026-11-19

Implemented on base `d034107`. The TypeScript validator enforces V2 snapshot structure and graph rules. The raw JSON boundary detects duplicate and reserved keys before parsing and computes the same canonical SHA-256 with Web Crypto. Rust, WASM and TypeScript now run the same capture cases in the application verifier.

- All three runtimes agreed on 21 shared cases, including equivalent integer spellings, UTF-8 key ordering, mixed modes and illegal entries recorded in Strict mode. All three accepted the exact raw byte limit and rejected raw and canonical overflow. Existing digest expectations were preserved.
- `npm run verify` passed, including the Node-hosted WASM suite and six Chromium tests. The documentation verifier passed all 36 tests.
- The web API adapter, worker execution and production acceptance remain separate slices.

## T-007-01 Worker packet contracts — 2026-11-19

Implemented on base `42720e8`. Rust validates the V2 objective request, human-policy request, objective result and assessment result. Objective result acceptance compares all correlation fields, including the immutable unit digest and lease token. Work descriptors use the restricted canonical JSON rules with the `chess2gm.work.v2` digest prefix.

- Rust and Zod agreed on all 29 worker cases, including stale tokens, mismatched units, changed digests, missing terminal evidence and scores in the assessment lane.
- `npm run verify` passed, including the capture, WASM and Chromium suites. The separate documentation verifier passed 37 tests.
- Sealing, durable lease authorization and engine execution remain separate slices.

## T-007-02 Sealed work plans — 2026-11-19

Implemented on base `49a7add`. Migration `0011` binds the plan digest, seal time and required-unit count under the live job lease. A complete audit requires the seal and full required coverage. Required units cannot be added after the seal. The eligibility column uses a separate default so the populated upgrade leaves prior jobs ineligible for sealing without rewriting them.

- The regression showed that covered work could publish a complete audit without a sealed plan on the base. The new database gate rejected that path, expired leases, duplicate seals and sealed plans with pending required coverage.
- `npm run test:postgres` passed 25 tests, including the populated upgrade and the legacy job's partial result. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests.
- The coverage planner, worker supervision and engine execution remain separate slices.

## T-007-03 Coverage planner — 2026-11-19

Implemented on base `555bee7`. Submission acceptance reserves one `COVERAGE_PLAN` unit. The planner checks retained facts against deterministic replay and prepares objective units for legal entered positions and applicable authored replies. It binds unit input to full rules history, path, target FEN and evaluator settings. Rubric work binds the required work digests, and human-policy work requires an explicit assessment scope.

- Five planner tests passed, including an omitted authored reply, transpositions with distinct histories, Strict corruption, structural-only practice, and 4,096 legal history plies followed by a captured move. The maximum-history fixture was generated with chess.js and replayed independently by Rust.
- `npm run test:postgres` passed 25 tests, including the exact reserved descriptor and derived dispatch coverage. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests.
- The worker supervisor owns plan execution and job transitions. The production rubric and evaluator adapters remain separate slices.

## T-007-04 Worker supervisor — 2026-11-19

Implemented on base `c83a157`. The supervisor expands the planning reservation and seals the work in one transaction. A reclaimed job checks the seal and resumes stored work. Evaluator calls use typed packets and a cooperative stop signal while holding no database connection. Lost leases fence writes and publication. The finishing transaction takes the run, submission and job locks in order, and retries once on a rollback with SQLSTATE `40P01` or `40001` while the lease is live.

- Before migration 0012, the new concurrency test failed because finishing did not wait on an existing learner run lock. After the migration, both lock orders committed successfully. An injected first `40P01` caused one retry and left one audit.
- `npm run test:postgres` passed 35 tests, including ten supervisor tests for publication, cancellation after a newer commit, worker loss, reclaim, heartbeat and shutdown, lease exhaustion, invalid responses and structural-only assessment.
- `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests.
- The running API uses an unavailable evaluator and assessor until the production adapters are integrated. The publication tests use fixture evidence against disposable PostgreSQL 18.6.

## T-007-08 Run-stage reconciliation — 2026-11-19

Implemented on base `12b9b24`. Finalization and exhausted-lease cleanup apply the run-stage hook in the transaction that ends the job. Exhaustion cleanup takes the run, submission and job locks in order. The startup and periodic passes repair old ended jobs that still leave an unresolved run in auditing. Only an ended job of the latest submission can advance its run to `RECOVERABLE_ERROR`, and the transition requires that the latest submission has neither a baseline nor live work.

- Before migration 0013, the new regression observed `claim_job` fail an exhausted job itself. After migration, the claimant left the job running until the supervised cleanup ended it.
- `npm run test:postgres` passed 40 tests, including a populated upgrade from migration 0012, both concurrent sweeps, lock skipping, an older job ending, a late failure after give-up, and an injected serialization error in the stage hook. A deferred trigger verified that partial audit publication and the stage update committed together.
- `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests. Audit evaluation used fixtures.

## T-007-05 Job polling and cancellation — 2026-11-19

Implemented on base `a89bf2e`. Authenticated polling reads scoped operational state from the job progress projection with a fixed 1,000 ms poll delay. Cancellation takes the run lock before changing the job and calls the run-stage hook in the same transaction.

- Regressions failed before the routes existed. After implementation, all six operational states, linked-principal reads, indistinguishable 404 responses for missing and foreign jobs, and both cancellation/publication lock orders passed. A completed audit and its baseline survived cancellation. A pending latest job became recoverable with its submission retained.
- `npm run test:postgres` passed 42 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests. No engine ran in these fixtures.

## T-007-06 Bounded audit recovery — 2026-11-19

Implemented on base `77976dc`. A recovery command queues work for the existing submission with its frozen evaluator and input digest, subject to the original admission limits and a per-submission recovery limit. The run and submission locks serialize eligibility and the partial unique index enforces one live operational job. A latest unresolved run can re-enter auditing when recovery is queued. Older submissions keep the newer run stage.

- Before the route existed, both recovery regressions failed. The completed slice verified live-job and baseline conflicts, a concurrent command winner, replay of the winning receipt after completion, configured-default limits, receipt rollback, and database rejection of duplicate live jobs and changed evaluator manifests. A successful recovery published the original submission's first baseline.
- `npm run test:postgres` passed 44 tests, including the existing populated upgrade. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests. Completion was exercised with PostgreSQL fixture evidence.

## T-007-07 Admission and plan-size measurement — 2026-11-19

Measured the application at `84bd7fc` with in-process authenticated HTTP commands, disposable PostgreSQL 18.6 and one fixture worker. Both runs completed all nine cells. The retained run reset counters between admission and planning and confirmed the requested sealed-plan size in every cell. [Evidence and method](evidence/2026-11-19-admission/README.md).

- At 32 clients, acceptance p95 was 161 ms, 173 ms and 1,227 ms for 10, 1,000 and 16,000 units respectively. The largest cell's advisory-lock statement took up to 1,080 ms.
- At 16,000 units, sealing took 25.7–29.6 s. Across those cells, 15,999 work-bound count calls took 20.4–22.3 s. The results are recorded as an open performance issue for capacity work in [operations](../DEPLOYMENT_AND_OPERATIONS.md).
- `npm run test:postgres` passed 44 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests. Measurements used debug code and fixture evaluation on one laptop, with production and engine-backed latency still open.

## T-009-02 Human-policy availability — 2026-11-19

Implemented on base `4cda7a6` while the Stockfish artifact decision remained pending. Required human-policy work uses the contract request with separate rules history, ordered model context and original rating inputs. The shipped adapter reports `CAPABILITY_UNAVAILABLE`. A required unavailable comparison leaves a partial audit with no baseline. An optional comparison remains explicitly null and leaves the rest of the assessment complete.

- The two fixture regressions failed before the port was wired. After implementation, `npm run test:postgres` passed 45 tests, including required and optional comparison cases. Unit tests preserved nullable ratings and kept a top-k fixture at partial coverage with its original probability mass.
- `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests. No model ran and no golden inference equivalence or artifact rights were established.

## T-012-01 Review events and blind-revision lineage — 2026-11-19

Implemented on base `b25ca5c`. Migration 0015 adds an immutable review ledger with database-assigned ordering under the run lock. It admits `BLIND_CHECK` as a run stage and gives Attempt 2 an optional link to its own immutable Attempt 1. An event cannot be appended after a resolution, including if the stored stage still appears open.

- Before migration, the populated-upgrade test failed at the missing blind-revision field. After migration, the stored Attempt 1 bytes and digest were unchanged. PostgreSQL fixtures verified the four typed event kinds at identical timestamps, unique blind events, same-run references, immutable rows, and rejection after resolution.
- `npm run test:postgres` passed 48 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests.
- The review controller, commands and projections remain separate slices. No learner-facing review endpoint was added here.

## T-025-03 Normalized position key — 2026-11-19

Implemented on base `eb5c6f4`. Native and WASM position keys reuse the legal position identity. They retain piece placement, turn and castling rights. They retain en passant only when a capture is legal, and omit the two FEN counters.

- The new native test initially failed at the missing entry point. Native and Node-hosted WASM then passed the same ten cases, including a pinned en-passant capturer, a legal capture, invalid roots, and differing move counters. Different move orders that reach the same board also gave the same key on each target.
- `npm run test:postgres` passed 48 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 37 tests.
- Position-key persistence and the exercise/exposure policies remain separate slices.

## T-011-01 Authored rubric validation — 2026-11-19

Implemented on base `fc73f55`. The Rust rubric boundary validates the required item and defense slots, independent bonus allocations, authored assessment scope and question proof bindings. The server parser replays all authored alternatives from the supplied root using deterministic chess rules. It produces typed validation errors without scoring a submission.

- Rust and the executable Zod specification with chess.js agreed on all 20 shared fixtures. They covered zero recognition allocation, omitted defaults, duplicate slot or capability identifiers, excess credit, missing bindings, proof under the wrong candidate and illegal authored lines.
- `npm run test:postgres` passed 48 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- These checks prove schema and chess legality for the corpus. Scoring, source verification and assessment completeness remain separate implementation work.

## T-014-01 Bounded PGN normalization — 2026-11-19

Implemented on base `3c895c1`. The normalizer accepts one standard game, ignores variations, enforces byte, ply and caller step budgets, and replays the main line through the chess rules. It preserves setup FEN, result, player side, ratings, per-ply clocks and source identity. Missing metadata remains nullable. Content digests are derived from the normalized record.

- Five native tests covered synthetic Chess.com and Lichess dialects, clocks and missing data, setup, standard castling, variant and malformed-game refusals, unrecognized source links and resource limits.
- `npm run test:postgres` passed 48 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- No provider was contacted. Import jobs, retained refresh and provider rate handling remain separate slices.

## T-008-01 Approved Stockfish server artifact — 2026-11-19

Originally verified on base `4cda7a6` and integrated with main at `c007834`. The owner approved the official Stockfish 19 Linux x86-64 universal release for the server. The [artifact record](evidence/2026-11-19-engine/artifact.json) records the archive, executable and NNUE digests, evaluator configuration identity and corresponding-source procedure.

- The official release archive checksum matched. The extracted executable returned `uciok` and `readyok`. Its exported NNUE matched the independent upstream NNUE download.
- The API reported `unavailable` with a missing binary and `verified` with the pinned files. Liveness stayed HTTP 200. Immutable manifest registration was checked against disposable PostgreSQL.
- The integrated revision passed 49 PostgreSQL tests, the application verifier with six Chromium tests, and 38 separate documentation tests.
- The application UCI adapter, engine-backed audit work and client distribution remain separate tasks.

## T-008-02 Bounded Stockfish UCI adapter — 2026-11-19

Implemented on base `87b49c2`. The adapter starts approved Stockfish children on demand up to the configured pool size. It performs both protocol handshakes, applies pinned options, sends complete recorded history followed by the captured path, and bounds searches with the manifest limits and a hard deadline. It retains raw score, bound and the search fields from that score's line. Cancellation sends stop, retains achieved information, and retires the child. Failed children are quit or killed and reaped before replacement.

- Six tests ran against the approved Stockfish 19 executable and verified NNUE. They covered handshake, mate-in-two, a quiet position with history, cancellation and retained progress, forced child death, a stalled-engine timeout and reaping. The mate fixture accepted each of the three forcing first moves found by independent chess.js enumeration.
- Unit tests covered the exact history command, the 64 KiB line limit and primary-score correlation. `npm run test:postgres` passed 49 tests and excluded the separate real-engine suite. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- Serial real-engine tests exercise the adapter directly. Score normalization, durable objective evaluation and production latency remain separate slices.

## T-008-03 Objective score normalization — 2026-11-19

Implemented on base `628823a`. Deterministic replay resolves terminal positions before the worker needs a search. The prepared position carries canonical FEN and draw facts. Raw centipawns and their bounds are expressed from the root side. Mate records retain winning colour and convert the signed UCI distance to plies. Results stay partial when the search stops or ends before reaching either configured limit.

- Four Rust tests exercised five recorded Stockfish 19 excerpts, both colours, both bound directions, signed mate distances, under-budget results, mismatched targets, terminal precedence and a claimable draw. Each normalized packet passed the worker correlation validator.
- Six real-engine process tests passed again. `npm run test:postgres` passed 49 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- The cache and the production audit-worker integration are separate slices.

## T-008-04 Stockfish objective worker and cache — 2026-11-19

Implemented on base `97ac8ab`. The running API registers the verified Stockfish manifest and uses it for new submissions by default. The evaluator rechecks the unit digest and replays the full history and path before search. Accepted objective results retain draw facts. The cache stores completed scores without job or lease identities and binds the exact ordered history, canonical target and manifest. It stores scores in White perspective and restores the requesting run's root perspective when read.

- The real HTTP and PostgreSQL test committed a Strict snapshot through the running API. Its two legal nodes received completed Stockfish results, the illegal branch created no unit, and the structural-only audit stayed partial.
- A second real-engine database test proved a hit for the same full history across different root splits and a miss for a different history reaching the same FEN. It also checked digest and target refusals and excluded an under-budget result from the cache.
- A quiet engine test timed out during a concurrent validation run. The UCI code now gives readiness a separate deadline. Six serial real-engine tests and both real-engine PostgreSQL tests passed on the revised code. The ordinary PostgreSQL suite passed 49 tests, the application verifier passed with six Chromium tests, and the separate documentation verifier passed 38 tests.
- Production latency and assessment scoring remain separate slices.

## T-008-05 Local Stockfish capacity — 2026-11-19

Measured the application at `19ad725` with the approved Stockfish 19 manifest and disposable PostgreSQL 18.6. Each of the six cells used four concurrent submissions per cold and warm phase. All 48 jobs and 3,200 objective units finished. [Measurements and method](evidence/2026-11-19-audit-capacity/README.md).

- Four warm processes gave end-to-end p95 of 2.18 s, 7.56 s and 27.36 s for 10, 40 and 150 nodes. The four-process cold combined RSS peak reached 1,480 MiB. The data also records queue delay, engine-reported search time and process CPU.
- The smallest four-process p95 exceeded the provisional mobile budget before transport or device work. S-01 records a 50,000-node and 250 ms candidate for latency and score-agreement testing before a manifest change.
- `npm run test:postgres` passed 49 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests. Production release-build and device acceptance remain open.

## T-010-01 Symbolic facts — 2026-11-19

Implemented on base `0dcb8b2`. The fact builder reads submitted capture, the retained plan and recorded work. Deterministic replay supplies the legal FEN, corruption and last legal board anchor. Legal moves carry capture, check and promotion attributes. Objective results must match the planned input digest and immutable identities. Missing and partial results remain `UNKNOWN`. Equal-history groups retain the full ordered path.

- All five planner fixtures matched independent golden projections. Two additional tests covered equal-history grouping, under-budget and mismatched evidence, draft refusal, en passant, standard castling, checking promotion and preservation of a declared `UNCLEAR` verdict.
- `npm run test:postgres` passed 49 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- Detector observations, grading and detector accuracy remain separate work.

## T-010-02 Detector framework — 2026-11-19

Implemented on base `f8b3c65`. The registry records rule identity, family, version and source identifiers. Evaluation distinguishes observations, nonapplicability and unassessed evidence. A bounded blocking pool isolates panics and deadline overruns. A timed-out operation retains its permit until it exits. When findings share an authored blocking slot, the first registered rule in ID order claims the slot and later observations remain nonblocking.

- Two registry tests exercised assisted-mode exclusion, missing evidence, invalid evidence, a panic, a timeout and suppression of duplicate blocking. A manifest test verified that detector versions change the evaluator digest and an empty registry preserves the existing artifact digest.
- `npm run test:postgres` passed 49 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- The execution tests use synthetic rules. The board-update, forcing-reply and candidate families have their own slices.

## T-010-03 Strict board-update observations — 2026-11-19

Implemented on base `c84d13d`. Three versioned rules report a vacated origin, an earlier capture at an attempted pawn target, or a changed square on a sliding ray. The rules use legal board transitions from the recorded line, stop at each branch's first illegal move and leave scoring to the authored assessment. Assisted captures are inapplicable. Missing board-change evidence keeps the rule unassessed.

- Three Rust tests passed across 21 fixtures with independently replayed legal prefixes, plus assisted-mode and mixed-coverage checks. Each rule has three positive, three negative and one boundary fixture.
- `npm run test:postgres` passed 49 tests. `npm run verify` passed, including six Chromium tests. The separate documentation verifier passed 38 tests.
- The catalogue records predicate scope and limits. Detector accuracy remains unmeasured.

## T-010-04 Omitted forcing-reply observation — 2026-11-19

Implemented on base `ab26502`. The detector reads only authored `REQUIRED_REPLY` work. It identifies an omitted check, capture or narrowly verified quiet threat whose objective comparison crosses the configured margin. It attaches the observation to the parent node and records the margin in the evaluator manifest.

- Eleven fixture paths were independently replayed with chess.js. The Rust planner test covered omitted checks, captures, and quiet threats, a different recorded continuation, unchanged and exact-margin scores, a slower mate for the same side, a one-ply task, an already recorded reply, missing work, inconclusive bounds and a pinned attacker.
- The manifest test confirmed that changing the margin changes the evaluator digest. Runtime activation and production calibration remain separate from these fixture checks.
- `npm run verify` passed, including six Chromium tests. The disposable PostgreSQL suite passed 49 tests and the documentation verifier passed 38.

## T-010-05 Final-tree candidate observations — 2026-11-19

Implemented on base `9b19bf9`. The candidate rules count recorded first-ply nodes, test the committed legal move against the first move of every root-item alternative, and report missing assessed required items by their authored slot IDs. Optional alternatives can establish membership. A one-candidate tree is descriptive, and a Strict illegal attempt remains recorded without satisfying an authored move.

- The Rust planner and registry test exercised nine cases. Chess.js independently replayed the captured and authored paths, including the expected Strict illegal move. Controls covered deeper nodes, an alternative first move, a legally recorded uncommitted required candidate, bonus-only and later moves, absent rubrics and unassessed criteria.
- The source-index backlog remains intact. Runtime assessment activation and measured detector accuracy remain open.
- `npm run verify` passed, including six Chromium tests. The disposable PostgreSQL suite passed 49 tests and the documentation verifier passed 38.

## T-011-02 Authored rubric scoring — 2026-11-19

Implemented on base `2592ac0`. The scorer matches exact ordered legal paths with verified responses, shares objective evidence only across retained equal-history groups, and uses the maximum verified alternative credit per slot. Recognition and each required defense have separate allocations. A recorded first move earns zero justification points. Explicit shorter alternatives can earn authored partial credit, and bonus points stay outside the base total and required denominator.

- The shared corpus passed 28 Rust planner and scorer cases. The executable specification accepted every grade matched by the Rust results. The fixtures exercise both required defenses, partially verified and deferred alternatives, bonuses, unknown evidence, pending source rights, Strict corruption, and exact-history controls.
- An unresolved authored or objective slot withholds the grade. The assessor still needs to bind scoring to complete audit publication.
- `npm run verify` passed, including six Chromium tests. The disposable PostgreSQL suite passed 49 tests and the documentation verifier passed 39.

## T-011-03 Gated audit finalization — 2026-11-20

Implemented on base `0d3e9b6`. The assessor binds a validated rubric to the submitted position, drill, side, sealed work and evaluator manifest. It persists assessed slots and rule observations, uses stable fault IDs, and records each blocking slot once. An unresolved required check withholds the grade. The rubric work packet, audit and run-stage update commit in one lease-fenced transaction.

- Eleven fixture scenarios ran through the PostgreSQL supervisor. They covered sound and distinct flawed attempts, missing objective work and authored replies, an unavailable required capability, unregistered and mode-suppressed rules, absent rubrics and the YES/NO proof boundary.
- Three approved Stockfish and PostgreSQL tests passed. The authored Strict HTTP case published a grade after verifying the legal continuation, skipped the illegal branch and returned progress without grade or fault details.
- The evaluator descriptor records the rubric assessment version. Existing engine-only jobs retain objective evaluation. The forcing-reply detector requires an explicit margin, and no production margin was selected.
- `npm run verify` passed, including six Chromium tests. The disposable PostgreSQL suite passed 50 tests and the documentation verifier passed 39.

## T-014-02 Durable public-game import jobs — 2026-11-20

Implemented on base `87df2ce`. The authenticated import commands scope job creation, polling and cancellation to the principal. A lease fences each page. Game records, typed counts and the cursor commit together. Exact-content duplicates are counted, and a changed observation for an existing provider identity is refused until revision support. Each queued job retains its configured game limit.

- Six disposable PostgreSQL integration tests exercised concurrent command replay, conflicting active imports, cross-principal access, accepted and refused pages, cancellation with a late result, reclaim after worker interruption, the game limit and upgrade with retained cursors. The fixture source is the only adapter exercised here.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 56 tests and the documentation verifier passed 39.

## T-025-01 Six-skill contracts and exemplar gate — 2026-11-20

Implemented on base `7f6955d`. The owner chose one `PLAY_OUT` drill, with the goal in the public prompt for each exercise. The supplemental version 2.1 specification binds the definition, prompt, frozen run context, response union, outcome and draft supporting views. Existing version 2.0 schema declarations remain readable.

- `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` passed. Check M6 accepted all twelve synthetic exemplar payloads and their independently replayed chess paths. It rejected 28 boundary variants, including a key in a public prompt, legacy snapshots with new fields, unbound marks, invalid resolution evidence and premature disclosure in an assessment reply.
- The fork with an expected reply and its one-move variant keep the decision and justification separate. The strategy and Lucena examples share the drill with their own goals. The existing documentation suite passed 39 tests.
- This slice changes documentation and executable schemas. Runtime capture, storage, engine verification of exemplar keys and device behaviour remain separate.

## T-025-02 Version 2.1 snapshot validation — 2026-11-20

Implemented on base `a2470c6`. The typed response union accepts trees, root-only closed answers and linear move sequences. Capture validation retains the optional reason fields and distinguishes absent keys from explicitly null keys in version 2.0. Native Rust and WASM check all four declared legality fields against replay for version 2.1.

- All 21 original corpus entries were preserved. The 29 additional entries cover all twelve exemplars, Strict illegal capture and forged legality fields, closed-answer and sequence boundaries, the text bound and explicit null fields sent to version 2.0. The canonical digest prefix is unchanged.
- Native Rust, TypeScript and release and browser WASM matched the shared fixture verdicts for their scopes. The storage regression retained the version 2.0 write gate pending T-025-06.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 56 tests and the documentation verifier passed 39.

## T-025-04 Exercise identities and metadata — 2026-11-20

Implemented on base `967aba9`. Private and shared items keep a stable identity across versions. New typed exercise drafts store their prompt apart from the truth document and require a normalized position key with matching ownership. Older rubric rows remain readable without metadata. Validated wrapped rubric documents use the existing assessment path.

- Four new PostgreSQL tests used all twelve exemplars and all six truth-source types. They checked prompt round trips, ownership, incomplete metadata, missing and inconsistent keys, benchmark ownership, a concurrent skill change and upgrade of populated legacy rows. The supervisor's wrapped-rubric case also passed.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 60 tests and the documentation verifier passed 39. Run context and truth-source admission are separate slices.

## T-025-05 Frozen run context and start view — 2026-11-20

Implemented on base `2126c2e`. New runs freeze the purpose, effective review policy and mastery eligibility. The public response carries position, context and prompt through one typed projection. Options and reasons have stable ordering per run. Legacy receipts replay their stored responses, and new runs on legacy rubric versions receive a null prompt.

- Three new PostgreSQL tests covered all five answer kinds, draft and validated eligibility, rejection of client-supplied policy and server-only purpose, immutable context, prompt privacy, deterministic ordering and populated legacy upgrade. The earlier upgrade test still compares every pre-existing run field and also checks that the added fields are null.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 63 tests and the documentation verifier passed 39. This slice freezes policy and exposes the start prompt. Policy behaviour and version 2.1 database acceptance have separate tasks.

## T-025-06 Versioned submission storage — 2026-11-20

Implemented on base `3d94df7`. The migration replaces the two legacy checks with one check covering versions 2.0 and 2.1 and the existing run, mode and lifecycle binding. The API checks the exercise answer kind for version 2.1 and compares every declared legality field with server replay before writing draft or submission evidence.

- Two new PostgreSQL tests stored version 2.0 and all three version 2.1 response shapes, verified rejection of mismatched or unauthored responses, preserved a draft after a forged FEN, and replayed accepted submissions after resolution. The populated upgrade preserved existing canonical bytes, digests and legality rows. Legacy writes do not query the new metadata columns.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 65 tests and the documentation verifier passed 39.

## T-025-07 Policy closure and expiry — 2026-11-20

Implemented on base `25a8c88`. The resolution guard accepts closed without correction when the original and current canonical assessments are flawed under an eligible, unassisted review policy. It accepts closed unassessed with optional partial audit evidence, and abandonment after a submitted attempt with no live work or open block.

- Four PostgreSQL tests exercised the new outcomes, including sound and assisted refusals, a staged-policy refusal, expiry before a submission, live and blocked expiry, and a populated upgrade preserving precommit give-up. Existing storage and review regressions also passed.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 69 tests and the documentation verifier passed 39. Application resolution commands remain a separate slice.

## T-025-08 Outcome records and settings versions — 2026-11-20

Implemented on base `3b0f7f8`. Each submission can retain one immutable decision and justification outcome with the frozen run context, evaluator and settings versions. The writer derives ownership from the stored submission. The database guards the context, operational audit and distinct fault-family evidence.

- Four new PostgreSQL tests covered atomic storage with a graded audit, duplicate and immutable records, missing and mismatched context, unassessed evidence and settings version selection. The initial settings version records provisional justification fractions of 1.0 and 0.5. Calibration parameters for later measures remain unset.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 73 tests and the documentation verifier passed 39. Job and resolution hooks will produce the records in T-011-04.

## T-025-11 Transactional resolution writer — 2026-11-20

Implemented on base `9004739`. One typed writer inserts the guarded resolution and marks the run resolved in the caller's transaction. The caller selects the outcome and verification evidence. Database refusals map to typed storage errors.

- The PostgreSQL writer test covered initial success, precommit give-up and all three added outcomes. It verified rollback on refused evidence and one revision change despite duplicate requests. The source check found one resolution insert in application code.
- `npm run verify` passed, including six Chromium tests. The PostgreSQL suite passed 74 tests and the documentation verifier passed 39.

## T-011-04 Immutable rubric outcomes — 2026-11-20

Implemented on base `9c920b4`. The job-ending and resolution transactions write one outcome per eligible rubric submission. A completed baseline supplies the decision, justification and fault families. An authored partial first move records `PARTIAL` independently of justification. The justification thresholds remain provisional.

- `npm run test:postgres` passed 77 tests. The fixtures cover different decision and justification levels, equal levels with different fault families, recovery success and exhaustion, give-up before and during auditing, expired leases, reprocessing lineage, and reconciliation of missing outcomes.
- `npm run test:postgres -- --with-engine` passed both approved Stockfish 19 tests. The authored run produced a `FULL` decision and a `FULL` justification tied to its pinned baseline. Job polling remained operational.
- `npm run verify` passed, including six Chromium tests. `npm --prefix docs run verify` passed 39 checks. The learner review and receipt routes are tracked under T-012.

## T-012-02 Staged review controller — 2026-11-20

Implemented on base `e2b4362`. The job-ending transaction classifies staged runs after recording any settled rubric outcome. Classification reads the first and latest canonical audits, the blind-check ledger and durable help authorizations. It preserves the unanswered blind-check stage, offers self-check once per applicable submission, and resolves a sound latest attempt with its original assessment retained.

- `npm run test:postgres` passed 80 tests. The cases cover early success, unassisted and assisted repairs, sound-to-flawed revisions, equal timestamps, late original audits, lease exhaustion and reconciliation. Two database connections raced audit completion and revision in both lock orders. Immediate and deferred runs stayed outside the staged controller.
- Both approved Stockfish 19 PostgreSQL integration tests passed. The authored run resolved as `INITIAL_SUCCESS`, and both resolution references point to its pinned baseline. `npm run verify` passed, including six Chromium tests, and the documentation verifier passed 39 checks. Blind-check HTTP commands follow in T-012-03.

## T-012-03 Blind-check confirmation and revision — 2026-11-20

Implemented on base `1ac2fc6`. A staged deep-analysis first commit appends a blind-check offer and reserves a revision slot. Confirmation and a blind revision record the answer transactionally. The original operational audit stays available to finish or recover.

- `npm run test:postgres` passed 82 tests. HTTP tests compared the polling, cancellation and recovery response bytes while the original audit was running, completed sound, completed flawed and failed. They also verified reserved capacity across players, command replay, original audit protection and recovery after answering. The new fixtures close and drop their disposable databases after each case to fit the PostgreSQL test container's memory budget.
- Both approved Stockfish 19 PostgreSQL integrations passed. `npm run verify` passed, including six Chromium tests, and the documentation verifier passed 39 checks. The blind-check read and its browser integration follow in T-012-04 and T-012-07.

## T-025-09 Board exposure records — 2026-11-20

Implemented on base `61209fb`. Run starts record their normalized board key. The shared exposure writer records the legal prefixes of released lines. Guided submits use server-derived board evidence. For keyless legacy runs, run-start provenance uses the position identifier and unseen checks require a key.

- `npm run test:postgres` passed 85 tests. Coverage includes idempotent run starts, separate position records with the same key, linked principals, lesson boards, illegal line suffixes, database constraints and mode-specific recording. The populated upgrade reconstructs a historical release from its matching start receipt and leaves a held board outside exposure history.
- Both approved Stockfish 19 integrations passed. `npm run verify` passed, including six Chromium tests. The documentation verifier passed 40 checks, including the Rust and specification fixture for mode-dependent line visibility.

## Review corrections — 2026-11-25

Implemented on base `522e71c` after a code review with a second-opinion pass. Each finding was reproduced or traced in the source before it was changed.

- An exact mate proven before the search budget runs out is `COMPLETE` and may be cached. A bounded or stopped mate and an early centipawn result stay `PARTIAL`. Previously a position with a forced mate could never reach a complete audit, because Stockfish reaches its maximum depth far below the budget (the recorded Stockfish 19 mate-in-two transcript stops at depth 245 after 10,447 nodes and 5 ms).
- A blind-check reservation holds capacity for at most `CHESS2GM_BLIND_CHECK_RESERVATION_MINUTES` (default 30) after the first attempt. Jobs and reservations of an erased or expired player no longer count. A partial index keeps the count off a scan of all runs.
- `claim_job` skips jobs of inactive players, and the maintenance pass cancels their queued or lease-expired jobs so none stay pending forever. Migration 0026 also requires live operational audit work (not reprocessing) to end before an unassessed policy closure, keeps a resolved run resolved, requires a complete graded audit for an assessed outcome and binds each run exposure to the run's owner.
- Maintenance sweeps continue past a failing item and then report the first error; a connection or pool failure still ends the sweep at once. A transient heartbeat error no longer abandons a job while its lease is still valid; renewal retries sooner after an error, and a stalled heartbeat stops the work when the lease ends. The import worker requests at most 50 games per page and keeps running after a database error. A reused client submission identifier returns `409` instead of a retryable `503`.
- A second-opinion review of the corrections found the queued jobs left by inactive players, the reprocessing exclusion, the heartbeat deadline and a capacity test that could not detect a counted reservation; each was confirmed and corrected. Its forced-draw concern did not reproduce: drawn endgames used the whole node budget in local Stockfish 18 probes.
- `npm run test:postgres` passed 89 tests, including new checks for lapsed blind-check capacity of an expired player (mutation-checked), cancellation of an inactive player's jobs, a reused submission identifier, sweep isolation (it fails against the previous abort-on-first-error loop), the claim filter, live-work closure, the resolved-run freeze and an assessed outcome without an audit. `npm run lint:rust` and `npm run test:rust` (70 tests) passed, with table tests for proven, bounded, stopped and early-centipawn searches. The `npm run verify` steps passed, including six Chromium tests; with the build directory on temporary storage, the browser tests ran as a separate step. The documentation verifier passed 40 checks. The JavaScript checks ran on Node 24.15.0 and npm 12.0.2 because the pinned Node 24.22.0 is not installed on this host. The Stockfish 19 integrations were not run because the approved binary was not available on this host; the engine cache test now expects the proven mate to be complete and cached.

## T-036-01 & T-036-02 Activity log and settings versioning — 2026-11-25

Implemented on base `5ef6adf`. Added immutable `c2gm.activity_events` (`UNIQUE(run_id)`, closed enums, zero free-text or JSON columns) wired into `insert_resolution`, checked-in `content/settings/current.json` (seeding `foundation-provisional-3`), `reason` on `c2gm.settings_versions`, typed `SettingsSpec` CLI (`show`, `diff`, `apply --reason`), and a DB-OID-scoped 2 s TTL settings cache that bypasses active write transactions.

- Five PostgreSQL tests in `apps/api/tests/activity.rs` and unit tests in `settings` and `activity` covered the closed non-text/non-JSON schema, all eight current `ResolutionOutcome` paths plus `CHALLENGES`/`SUBMISSION` attribution, duration caps, replays, unresolved exclusions, the compiled `settings` binary, cache TTL/xact bypass, outcome version retention, and the `<0030` populated upgrade.

## T-026-01 to T-026-05 Keyed inline acceptance, disclosure and validation — 2026-11-25

Implemented deterministic key grading (`PREPARED_SOLUTION`, `ACCEPT_SET`, `KEYED_ANSWER` in `apps/api/src/grading/key.rs`), added `DECISION_NOT_FULL` / `JUSTIFICATION_NOT_FULL` fault codes and templates, widened `c2gm.work_units` (`KEY_GRADE`), added `c2gm.complete_inline_audit` and response-time columns on `c2gm.outcome_records` (`0031_inline_audit_and_response_time.sql`), implemented `store_inline_attempt`, `resolve_single_attempt`, `Repository::submit_route`, `Repository::accept_immediate`, response/reason/NFC-free-text bounds, `immediateRatePerMinute` (`429`), `409 PLAY_OUT_ROUTE_REQUIRED`, and `ImmediateReviewView` with disclosure gating and `REVIEW` board exposures.

- Verified with `CARGO_TARGET_DIR=/tmp/chess2gm-target` (`DEBUG=0`, `CARGO_INCREMENTAL=0`): `cargo fmt --all -- --check`, `npm run lint:rust`, `npm run test:rust` (84 passed across workspace crates), `npm run check:contracts`, `npm run test:contracts` (3 passed), `tsc -p packages/contracts/tsconfig.json --noEmit`, `prettier --check packages/contracts/src/index.ts`, `node --test tests/boundaries.test.mjs` (3 passed), `npm --prefix docs run verify` (40 passed), and `python3 scripts/test-postgres.py` (110 PostgreSQL tests passed, 0 failed; `real_stockfish_` skipped without `CHESS2GM_ENGINE_PATH`), including `commands::version_21` exemplar assertions updated for inline `200`/`409` routing and 3 new tests in `apps/api/tests/immediate.rs`.
- Web UI (`T-026-06`), phone latency measurement (`T-026-07`), `build:wasm`/Chromium checks, mobile crates, `T-036-03`/`04` (owner-gated calibration settings), and Stockfish 19 `--with-engine` runs remain unexecuted in this change set.

## Remaining unblocked backend packages (`T-037`, Polar Billing, `T-031`, `T-033`, `T-016`, `T-032`, `T-034`, `T-035`, `T-015`, `T-028`, `T-029`, `T-030`) — 2026-11-25

Implemented all remaining unblocked backend modules (`apps/api/migrations/0032` through `0042`), HTTP routes, contracts, and integration suites:

- **Accounts, auth, export, and erasure (`T-037`, `0032`) & Polar billing (`0033`):** Magic link & Google OIDC challenges with fail-closed IP throttling, guest-claim/set-aside/sign-out-restore encrypted handoffs, entitlement computation & daily quota guards (`402 PAYMENT_REQUIRED`), Standard Webhooks verification, Polar checkout/portal/webhooks/refund/grace handling, complete owned-table registry parity, data export withholding unresolved truth, and FK-ordered transactional erasure. Reordered `AuthContext` before `Repository` in `http/account.rs` and `http/billing.rs` so unauthenticated calls return `401 UNAUTHORIZED` cleanly even without DB state.
- **Items & admission gates (`T-031`, `0034`):** Multi-reading independent verification, key verification transcripts, single `grading::admit::admit` validation gate, bidirectional pool isolation guards (`BENCHMARK` vs `TRAINING`), and `items` CLI subcommands (`validate`, `import`, `verify`, `admit`, `reverify`, `report`).
- **Game measures, baselines, progression, benchmarks, reliable change, and allocation (`T-033`, `T-016`, `T-032`, `T-034`, `T-035`, `0035`–`0038`):** Bounded ply/player/global game analysis budgets with audit priority, phase/clock/conversion measures, time-control baselines (`configVersion` separation), evidence/mastery/review-schedule/goals/kept projections, PRO-gated fixed/shuffled benchmark forms & barriered results, reliable-change rate/rating verdict math (`PRO` tier required for `improvementBasis`), bounded simplex allocation, and `POST /api/plans` + `override`.
- **Personal mining, play-out opponent, lessons, and repertoire (`T-015`, `T-028`, `T-029`, `T-030`, `0039`–`0042`):** Game-based personal candidate mining & suitability admission with post-resolution `sourceGame` disclosure (`GET /api/personal`), server-owned `PLAY_OUT` loop (`EngineBandedOpponent`, practice vs assessment ending rules, advisorily locked hourly/daily move budget `429`, `OwnLine` exposures, and `MoveSequence` sealing), theme lessons & curriculum importer (`items lessons import`) excluded from mastery while recommending lessons on weak non-lesson `FIRST_EXPOSURE` evidence, and user repertoire CRUD, bounded `spawn_blocking` PGN import, `OWN_LINE` proposals, `REPERTOIRE_OWNER` recall (`NOT_YET` `"Not your repertoire move."` + async-lock-free off-repertoire `RecallSoundness`), and `depthBeforeDeparture` computed exclusively from the caller's own active repertoire.
- **Verification after final code edits (`CARGO_TARGET_DIR=/tmp/chess2gm-target`):**
  - `npm run format:check`, `npm run check:boundaries` (3/3), `npm run check:contracts`, `env -u CARGO_TARGET_DIR npm run build:wasm` (with `target/` removed afterward for disk space), `tsc -p apps/web/tsconfig.json`, `tsc -p packages/contracts/tsconfig.json`, `npm run test:contracts` (3/3), `npm run lint:rust` (`cargo clippy --locked --workspace --exclude chess2gm-mobile --all-targets --features chess2gm-domain/pgn -- -D warnings`, 0 warnings), `npm run test:rust` (104 non-ignored tests passed across `chess2gm-api` 76, `chess2gm-contracts` 7, `chess2gm-domain` 21), `node --test scripts/test-core-wasm.mjs` (7/7), `npm --workspace @chess2gm/web run build`, and `npm --prefix docs run verify` (135 docs, 1670 relative links, 40/40 checks) all passed.
  - Disposable PostgreSQL 18.6 suite (`python3 scripts/test-postgres.py` under 768 MiB container memory): 102 PostgreSQL tests passed across the first 30 test suites through `storage.rs` (`real_stockfish_` skipped without `CHESS2GM_ENGINE_PATH`); `supervisor` hit EOF/`PoolTimedOut` at test #7 (`exhaustion_sweep_ends_later_jobs_after_one_item_fails`) inside the shared container (6 passed, 18 failed). Running `supervisor` standalone against a fresh disposable PostgreSQL 18.6 container passed all 24/24 tests (`126` PostgreSQL tests total).
  - Unrun / owner-gated scope: `npm run test:web` Playwright browser check (skipped in the final run because `scripts/dev.mjs` writes build artifacts under `/` where free disk was 2.3 GiB), Stockfish `--with-engine` runs (no binary on host), Syzygy tablebases (`T-027-01`), Maia/human weights (`T-009`), `OQ-05` LLM formatter (`T-013-06`), `T-031-05/07` CC0 curation/release floor report, `T-036-03/04` calibration copy, and frontend/mobile UI implementations (`apps/web`, `apps/mobile`).

## Archive, Practice Sessions, Live Public Importers & Web Foundation (`T-017-01`, `T-017-05` API, `T-017-07`, `T-014-03`–`T-014-06`, `T-004-01`, `T-003-01`, `T-003-02`) — 2026-12-11

Implemented on branch `feat/unblocked-slices` (base `92de91d`) via sequential multi-account worker delegation with independent second-account read-only verification per batch:

- **Archive & Practice Sessions (`T-017-07`, `T-017-01`, `T-017-05` summary API):** Added migration `apps/api/migrations/0044_practice_sessions.sql` (`c2gm.practice_sessions`, nullable `session_id`/`session_ordinal` with same-owner composite FK, partial unique index, and frozen `guard_run`), closed `ArchiveEntryView`/`ArchiveListView` contracts, `GET /api/archive` (keyset pagination over `(resolved_at, run_id)`, `c2gm.principal_scope`, open-block exclusion, zero findings), `POST/GET /api/sessions`, `POST /api/sessions/{id}/next`, `POST /api/sessions/{id}/end`, `GET /api/sessions/{id}/summary` (omits findings for unresolved/open-block runs), export/erasure registry parity, and `apps/api/tests/practice_and_archive.rs`.
- **Live Public Game Importers (`T-014-03`–`T-014-06`):** Added migration `apps/api/migrations/0045_game_revisions.sql` (immutable `c2gm.source_game_revisions`, `c2gm.import_watermarks`, `import_jobs.available_at`), allow-listed HTTPS `ProviderHttpClient` (`lichess.org` and `api.chess.com`, redirects disabled, 2 MiB streaming cap, per-provider semaphore, shared `c2gm.provider_cooldowns` on `429`/`503`), `LichessSource`, `ChessComSource`, `LiveGameSource`, worker cooldown requeue/watermark/revision support, `main.rs` import worker wiring (`CHESS2GM_IMPORT_WORKERS`), export/erasure parity, recorded stub fixtures, and `apps/api/tests/import_providers.rs`.
- **Legal-Move Domain/WASM & Web App Shell / Fixed-Root Board (`T-004-01`, `T-003-01`, `T-003-02`):** Added `legal_moves`/`apply_move` and JSON/WASM wrappers (`legalMovesJson`, `applyMoveJson`, `classifyIllegalJson`, `deriveLegalityJson`) in `packages/chess-domain` + contracts + `apps/web/src/domain.worker.ts` + `packages/chess-domain/tests/legal.rs` + `scripts/test-core-wasm.mjs`; built the History-API app shell & Tailwind `@theme` tokens (`apps/web/src/app/`, `features/shell/`, moved foundation preview to `/dev/foundation`); copied the 38 original SVG piece/board assets to `apps/web/public/{pieces,boards}/` with `apps/web/public/ASSETS.md`; implemented memoized fixed-root `Board.tsx` (`hall`/`club`/`book` sets, `wood`/`ebony` themes, non-mutating overlay layer); updated `tests/browser/foundation.spec.ts` and added `shell.spec.ts` and `board.spec.ts`.
- **Verification observed:** `npm run generate:contracts`, `npm run check:contracts`, `npm run test:contracts` (5/5), `npm run format:check`, `npm run check:boundaries` (3/3), `npm run lint:rust` (0 warnings), `cargo test --locked -p chess2gm-domain --features pgn` (25/25), `cargo test --locked -p chess2gm-contracts` (8/8), `cargo check --locked -p chess2gm-domain --target wasm32-unknown-unknown --features wasm`, `tsc -p packages/contracts/tsconfig.json --noEmit`, and disposable PostgreSQL 18.6 integration suites (`import_jobs` 6/6, `import_providers` 7/7, `accounts` 5/5 including full `c2gm` table registry parity, `practice_and_archive` 3/3 = 21/21).
- **Unrun / open gates on this host:** `wasm-bindgen-cli 0.2.129` is not installed on this host, so `npm run build:wasm`, `scripts/test-core-wasm.mjs`, `tsc -p apps/web/tsconfig.json` (which imports the generated WASM binding), and `npm run test:web` Playwright browser tests (`foundation.spec.ts`, `shell.spec.ts`, `board.spec.ts`) remain unexecuted here; live Lichess/Chess.com network smoke tests, Stockfish `--with-engine`, Syzygy tablebases (`T-027`), and pre-existing macOS `/var` vs `/private/var` symlink test in `apps/api/src/engine/manifest.rs:226` remain open.

## Owner scope deferral: curriculum content authoring — 2026-12-11

The owner explicitly deferred curriculum content authoring and the full six-skill release-floor content build (`content/`, `T-031-05`, `T-031-07`, and `T-024-02` content population) to a later phase:

- Retain only the existing minimal sample/fixture items and lessons needed to build, wire, and verify product flows and automated tests.
- Do not spend implementation or worker cycles authoring or curating study content during the current engineering phase.
- Engineering execution focuses on completing the remaining unblocked software batches (capture/input/tree/policy UI, web API/local draft persistence, review/session/feature UI, and operational/security hardening). This defers content work without lowering the pre-launch release floor before any public launch.

## Capture UI, Tree/Session/Policy & Ops/Security Hardening (Batches 4–6: `T-003-03`, `T-003-04`, `T-004-02`–`05`, `T-005-01`–`04`, `T-006-01`–`03`, `T-002-08`, `T-023-02`, `T-023-05`, `T-023-10`) — 2026-12-11

Implemented on branch `feat/unblocked-slices` via sequential multi-account worker delegation with independent second-account read-only verification per batch:

- **Batch 4 — Board Input, Preferences/Feedback, Mental State & Assisted/Strict Entry (`T-003-03`, `T-003-04`, `T-004-02`–`T-004-05`):** Added `apps/web/src/features/board/input.state.ts`, `apps/web/src/platform/{preferences,feedback}.ts`, `apps/web/src/features/settings/SettingsPage.tsx`, `apps/web/src/features/capture/{visual.policy.ts,mental.state.ts,MentalBoard.tsx,entry.assisted.ts,entry.strict.ts,EntryLayer.tsx,Promotion.tsx,Disambiguation.tsx,domainClient.ts,CapturePreviewPage.tsx}`, `tests/web-capture.test.mjs`, and Playwright specs (`board-input`, `settings`, `entry-assisted`, `entry-strict`).
- **Batch 5 — Assistance Policy Matrix, Checkpoints API/UI, Platform Adapters & Tree/Session Workbench (`T-006-01`, `T-006-02`, `T-006-03`, `T-002-08`, `T-005-01`–`T-005-04`):**
  - Added `packages/contracts/rust/policy.rs`, shared fixture `packages/contracts/fixtures/assistance-policy.json`, generated TS exports + `ASSISTANCE_POLICY` / `getAssistancePolicy`, cross-runtime parity check in `docs/verification/backend-core.test.cjs`, and boundary enforcement confirming zero direct mode-string comparisons under `apps/web/src/features/`.
  - Added `POST /api/runs/{runId}/checkpoints` (`apps/api/src/{http,storage}/checkpoints.rs`, `apps/api/tests/checkpoints.rs`) via `with_receipt` with Guided-only `passed` disclosure, neutral `{"checkpointId","recorded":true}` (no `passed` key) in Standard/Strict, input-only storage on corrupted Strict lines, and `409 RUN_ALREADY_RESOLVED` on resolved runs.
  - Added `apps/web/src/platform/{api.ts,api.fixture.ts,local.ts,local.idb.ts}` (Zod-validated cookie-session `HttpApiAdapter`, canonicalized `FixtureApiAdapter`, zero-dependency native IndexedDB `LocalRepository` with typed `STORAGE_UNAVAILABLE`/`QUOTA_EXCEEDED` surfacing).
  - Added pure variation-tree reducer `apps/web/src/features/capture/tree.state.ts` (`TREE_LIMITS`, typed refusals without truncation, duplicate-child switch, committed-branch prune clearing), `TreeNavigator.tsx`, `EvalPicker.tsx`, `Checkpoint.tsx`, `apps/web/src/features/session/{session.state.ts,ModeChip.tsx,CommitBar.tsx,SessionScreen.tsx}` (idempotent draft-save `commandKey` and commit `idempotencyKey` reuse, device-storage error banner, operational-only `202` received view, read-only mode chip with linked-run confirmation, policy-driven pre-commit reminder never shown in Strict), wired `/session/:runId` in `AppShell.tsx`, and added `tests/web-tree-session.test.mjs` (`test:web:unit`) plus Playwright specs (`platform`, `tree`, `commit`, `mode`).
- **Batch 6 — Unified Daily Engine Budget, Non-Owner DB Roles & Redacted Observability (`T-023-10`, `T-023-02`, `T-023-05`):**
  - Added migration `apps/api/migrations/0046_engine_budget.sql` (`c2gm.engine_budget`, `audit_jobs.last_error`, `c2gm.defer_job_for_budget`, updated `c2gm.job_progress`), `settings.limits.engineUnitsPerDay`, atomic single-statement UTC-day `apps/api/src/budget.rs` (registered `Shared`/`Never`/`Never` in `export/registry.rs`), wired into all four engine call sites (`engine/objective.rs`, `games/analysis.rs`, `storage/playout.rs` returning `429 ENGINE_BUDGET_EXHAUSTED` + `Retry-After`, and `grading/verify.rs` outside the write tx), plus `apps/api/tests/budget.rs`.
  - Added migration `apps/api/migrations/0047_service_roles.sql` (idempotent `NOLOGIN NOINHERIT` roles `c2gm_fn_owner`, `c2gm_api`, `c2gm_worker`, `c2gm_maintenance`; `PUBLIC` lockdown; pinned `SET search_path = pg_catalog, c2gm, pg_temp` on every routine in `c2gm`; `SECURITY DEFINER OWNER TO c2gm_fn_owner` on workflow mutation routines and non-`immutable_evidence` triggers; `immutable_evidence()` retained `SECURITY INVOKER`; explicit per-table grants with zero `GRANT ALL` and fail-closed on new tables), grant matrix in `docs/DATABASE_DESIGN_REVIEW.md`, `--verify-roles` in `scripts/test-postgres.py`, and `apps/api/tests/roles.rs`. Also restored the `OLD.state = 'RESOLVED' AND NEW.state <> 'RESOLVED'` guard in `0044_practice_sessions.sql` and pre-`0044` rolling-upgrade compatibility in `apps/api/src/storage/commands.rs`.
  - Added `apps/api/src/observe/{mod,log,metrics}.rs` (allowlisted bounded `<= 1024`-byte JSON-line request/job logs, HMAC-SHA256 `principalHash`, location-only panic hook with zero payload, Prometheus `/metrics` strictly on a separate non-public listener `CHESS2GM_METRICS_BIND` with zero new Cargo dependencies), updated `main.rs`, `TECH_STACK.md`, and added `apps/api/tests/observability.rs`.
- **Verification observed (2026-12-11):**
  - `npm run format:check`: PASS.
  - `npm run check:boundaries`: PASS (4/4, including zero direct mode-string comparisons under `apps/web/src/features/`).
  - `npm run check:contracts`: PASS; `npm run test:contracts`: PASS (7/7).
  - `npm run test:web:unit`: PASS (15/15 across `tests/web-capture.test.mjs` and `tests/web-tree-session.test.mjs`).
  - `npm run lint:rust`: PASS (0 warnings across all targets).
  - `cargo test --locked -p chess2gm-contracts` (11/11), `cargo test --locked -p chess2gm-api --lib checkpoints` (4/4), `cargo test --locked -p chess2gm-api --lib observe` (6/6), `cargo test --locked -p chess2gm-api --test observability` (3/3 non-ignored unit tests): PASS.
  - `npm --prefix docs run verify`: PASS (135 docs, 1670 relative links, Check M6, 41/41 tests).
  - `tsc -p packages/contracts/tsconfig.json --noEmit` & `tsc -p apps/web/tsconfig.json --noEmit`: 0 errors outside the expected missing gitignored `packages/chess-domain/generated/chess_domain` module.
  - Full repository `npm run test:postgres` (disposable PostgreSQL 18.6): **169/169 passed, 0 failed** across all 46 integration test binaries (including `budget` 6/6, `roles` 3/3, `observability` 1/1, `checkpoints` 2/2, `accounts` 5/5, `commands` 23/23, `database_design` 7/7, `endpoint_stress` 3/3, `practice_and_archive` 3/3, `import_providers` 7/7, `import_jobs` 6/6, `resolutions` 6/6, `supervisor` 24/24, `wiring_and_maintenance` 3/3).
- **Unrun / remaining open gates:** `wasm-bindgen-cli 0.2.129` is not installed on this host, so `npm run build:wasm`, `scripts/test-core-wasm.mjs`, `npm run build:web`, and `npm run test:web` Playwright specs remain unexecuted here; live Stockfish 19 `--with-engine`, Syzygy tablebases (`T-027`), Maia human model (`T-009`), `OQ-05` LLM formatter, remaining web review/progress/games/lessons/mobile UI screens, hosting/deploy/production load runs (`T-023-01/03/06/09`), deferred curriculum content authoring (`content/`, `T-031-05/07`, `T-024-02`), and pre-existing macOS `/var` vs `/private/var` symlink test `apps/api/src/engine/manifest.rs:226` remain open.

## Research-Backed UX/QA Integration, Workbench Polish & Web Batches A–B (`T-012-07`, `T-013-07`, `T-017-03`–`06`, `T-034-03`) — 2026-12-11

Implemented on branch `feat/web-review-and-home` (base `01fff27`):

- **Step 1 — Spec alignment:** Updated [PRODUCT_DECISIONS.md](../PRODUCT_DECISIONS.md), [OPEN_QUESTIONS.md](../OPEN_QUESTIONS.md) (OQ-07/OQ-21), and [DESIGN_SYSTEM_AND_UX.md](../DESIGN_SYSTEM_AND_UX.md).
- **Step 2 — Workbench polish:** Added 2-ply Guided arrows, 600ms Standard trace plus the SAN Mental-Cursor Pill via `AppliedMove.san`, Strict notation masking, square-anchored Promotion, Microscope candidate folding, keyboard shortcuts, Dark Study slate tokens (`#14171C`/`#1C2028`/`#E2E6EC`), Text-First Audio OFF default, and a mobile sticky 1:1 board.
- **Batch A — Staged Review, Help, Sparring & Receipts (`T-012-07`, `T-013-07`):** Implemented location-free Stage 1/2 Blind & Self-Check, 4-pip 450ms hold-to-reveal Hint Ladder, warm ochre Pinpoint divergence + `/ack`, 60%-dimmed Sparring / `"Test My Idea"`, 5-band 20-Second Analysis Receipt, Immediate Review, and 3–4 ply History Scrubber.
- **Batch B — Home, Games Import, Archive, Summary, Settings & Progress (`T-017-03`–`06`, `T-034-03`):** Added thin read-only `GET /api/home` (zero migrations), Today/Home (Quick Review + Daily Cap 12 + overflow reserve, Deep Workbench, Consistency), Games Import (Chess.com + Lichess, Sync Health, Bullet/short-abort filter, neutral personal queue), Archive, Session Summary, Ownership/Polar Settings, and Progress Dashboard (Real Games → Benchmarks → Training Practice + Provisional RD).
- **Verification observed:** `wasm-bindgen-cli 0.2.129` was installed locally; real WASM build, production Vite build, and all 50 Playwright Chromium tests passed locally (exact final PostgreSQL test count to be verified after updating `home_route_returns_resumable_session_and_isolates_principals`).

## PR #51 Still-Board UI Reconciliation & Hardening (`feat/reconcile-pr51`) — 2026-12-18

Reconciled the Still-Board / Cohesion UI and backend practice/seeding/SAN commits from PR #51 onto `origin/main` (`9d752b0`), preserving all `origin/main` backend hardening and closing all confirmed P0/P1/P2 findings across 3 waves:

- **Wave 1 — Backend, Domain, Contracts & Seeding:** Scoped `read_run`/`list_open_runs` via `c2gm.principal_scope` (`apps/api/tests/practice.rs`); enforced `with_entitled_receipt` and `current_exercise_versions` (`VALIDATED`) in `start_plan_slot_run`; depth-bucketed MultiPV parsing + stderr capture in `apps/api/src/engine/verification.rs`; added `apps/api/migrations/0048_key_verifications_scope.sql` + fail-closed `items seed`/`verify` (`apps/api/tests/seed.rs`); reconciled `PinpointView.faultIds` alongside `breakdownFaultId`/`breakdownFaultIds`; filtered `ASSISTED_EVAL_BAR` under `STRICT_OTB` in `/api/practice/queue`; omitted `Retry-After`/`retryAfterMs` on terminal `jobs.rs` states; added `notation.rs` (`sanLineJson`) in `packages/chess-domain`; hardened `scripts/local.mjs` and added `$CARGO_HOME/bin` fallback in `scripts/build-wasm.mjs`. Retained the 12 owned curated items (`content/items/...`) for local/E2E verification while keeping full six-skill curriculum authoring deferred.
- **Waves 2–3 — Still-Board UI, Security, Privacy & Screens:** Unified `data-theme="light"` with external `apps/web/public/theme-init.js` (zero inline scripts); lazy-loaded legacy `style.css` exclusively inside `AppShell` (`?fixture=1`, `?shell=legacy`, `/dev/*`) so Still-Board routes load zero legacy CSS; fixed WASM wire schemas in `lib/domainClient.ts` (`{ fen, uci }`, `{ corruption }`, `AppliedMove`) and terminal `retryAfterMs` in `api/schemas.ts`; derived `visualPolicy.ts` and `SettingsArt.tsx` purely from `@chess2gm/contracts`; added principal-scoped `localStore.ts` + IDB wipe + cross-tab `BroadcastChannel`; enforced click-to-POST magic-link completion and `https:`-only external redirects in `AuthComplete.tsx`/`SignInSheet.tsx`/`Plan.tsx`/`Settings.tsx`; wired `StillBoardSessionScreen.tsx` (Strict OTB masking, 4-pip 450ms hold-to-reveal, `breakdownFaultIds` + `res.repaired` sparring resolution, multi-item benchmark advance, unrelated queue guard, `notationStyle`, `WebFeedbackAdapter`, 20-min eye breaks), `Today.tsx`, `Drills.tsx` (hiding unimplemented/content-gated drills including standalone `PLAY_OUT`, which remains available from Receipt), `Games.tsx` (Bullet/short-abort filter with `totalPlies`, `WAITING_FOR_BUDGET`, Resync), `Progress.tsx` (dynamic `TreeSvg`, Six-Skill profile with Provisional indicator), `Repertoire.tsx`, `Settings.tsx` (storage-unavailable notice, live Polar billing portal link), and `ArchiveScreen`.
- **Intentional surface deferrals (recorded for follow-up):** Still-Board `Today`/`Settings` currently adopts the leaner PR #51 daily surface; `GET /api/home` Quick Review vs Deep Workbench split, Daily Review Cap UI, Vacation Freeze toggle, Plan Override controls, and Hide Streaks/Ratings toggles remain available in the backend and legacy `AppShell` and are tracked for a follow-up UI slice rather than omitted accidentally.
- **Verification observed (2026-12-18):** `npm run format:check`, `node scripts/check-color-literals.mjs`, `npm run check:boundaries` (4/4), `npm run check:contracts`, `npm run test:contracts`, `npm run check:types`, `npm run test:web:unit` (44/44 including `tests/web-reconcile-security.test.mjs`), `npm run lint:rust` (0 warnings), `npm run test:rust`, `npm run test:core-wasm`, `npm run build:web`, `npm run test:web` (52/52 Playwright Chromium), `npm run test:postgres` (disposable Postgres 18.6), `npm run test:e2e:live` (real Still-Board UI <-> `chess2gm-api` <-> Postgres 18.6), and `npm --prefix docs run verify` (135 docs, 41/41 tests) all passed.
- **Explicitly unrun gates on this host:** Real Stockfish 19 `--with-engine` `items seed content/items` run (no `stockfish` binary installed on host), Tauri WebKit CSP/Blob-download desktop/mobile smoke check, and dedicated Playwright specs for Auth magic-link / Repertoire PGN / Benchmark multi-item / Play-Out flows (covered by Rust/unit tests and live E2E core loop).

## Still-Board UX/UI Craft Overhaul (`feat/ai-studio-ui-overhaul`) — 2026-12-18

Integrated the 5-wave Still-Board UX/UI overhaul (`apps/web/src/**`, `apps/web/public/theme-init.js`) cleanly onto `main` (`671438d`), keeping the real Rust/WASM `domain.worker.ts`, `vite.config.ts`, `apps/api/`, and contracts untouched:

- **Wave 1 — Dual-Theme Ergonomic Ladders & Shell:** Calibrated 4-step Dark Study warm-slate (`#0f1217 → #222836`, `#dfd9ce` ink, `#8f96a3` muted ink `>=4.5:1`, `#6d7688` opaque `>=3:1` control borders vs. translucent `--hairline` static dividers) and Light Study archival-paper (`#e6e3dc → #fffefb`) ladders in `tokens.css`; added canonical `primitives.css` (tactile Clock-Plunger CTAs, pointer-only `.ui-kbd`, `.ui-tabs`, recessed chess-weave `.co-slot`); upgraded `AppBar.tsx` (60px top bar + mobile thumb bottom bar unmounted on active session/landing routes) and raised the two-column workbench breakpoint to `>=1024px`.
- **Wave 2a — Workbench Ergonomics:** Added `useWorkbenchShortcuts.ts` + `ShortcutSheet.tsx` (`←/→/Home/End/Esc`, `Z` Calm Zen Mode with Zen-only Focus Dim, `F` Flip resetting per run, `[`/`]` & `1–9` candidate switching without hijacking `Tab`, leaf-only `Backspace` + 5s `Undo ⌘Z` strip invalidated on commit/run change and masked in Strict OTB, `⌘↵` Commit, `?` modal), Strict-OTB-safe `treeMicroscope.ts` candidate folding, `450ms` SVG radial `HoldToRevealButton.tsx` (hold-only `H` ignoring `e.repeat` and cancelling on `blur`/`visibilitychange`), and `<=46dvh` sticky mobile board.
- **Wave 2b — 5-Band Receipt, Divergence Diff & OTB Material:** Added `receiptModel.ts` + upgraded `ReceiptPanel.tsx` (5-band receipt, synchronized two-track Attempt-1 vs. Critical-Line Divergence Diff with ochre divergence marker and `←/→/Esc` scrubbing, post-resolution personal-game provenance header) and `materialState.ts` + `MaterialStrip.tsx` (root-locked monochrome captured pieces + net material before Commit, live only on Receipt/Sparring/Play-Out); fixed narrow-mobile `Flip` clipping and Strict OTB candidate-tab masking.
- **Wave 3 — IA Cleanup & Adult-Serious Controls:** Refactored `Drills.tsx` into a 5-tab study hub (`Focus Drills`, `Lessons`, `Openings`, `Benchmarks`, `Kept`) synced to `?tab=` with keyboard navigation; upgraded `Today.tsx` with `Deep Workbench` vs. `Quick Review` + Daily Review Cap with non-punitive reserve (`studyPrefs.ts`); aligned `Settings.tsx` (`32px` H1) and wired 4 persisted controls (`dailyReviewCap`, Vacation/Pause via real `PUT /api/goals/weekly-target`, `hideStreaks`, `hideRatings` propagating across `AppBar`, `Today`, `Games`, and `Progress`).
- **Wave 4 — Visual Cohesion & Native Archive/Summary:** Rebuilt `ArchiveScreen.tsx` and `SessionSummaryScreen.tsx` natively in Still-Board (removing legacy `style.css` from `/archive` and `/sessions/*`); harmonized `Progress.tsx`, `Games.tsx`, `Landing.tsx`, and guided first-run empty states; wired all 5 new pure unit test suites into `npm run test:web:unit` (75/75).
- **Local integration hardening:** Added in-memory fallback + `c2gm:prefs-change` detail sync in `localStore.ts` for throwing `localStorage`; preserved `await import("./style.css")` on `/dev/*` routes in `main.tsx`; froze elapsed `Think time` on Stage 5 `RECEIPT` and `IMMEDIATE_REVIEW`; tightened Dark Mode contrast tokens to pass `>=4.5:1` AA inks and `>=3:1` WCAG 1.4.11 interactive borders on all 4 surface steps.
- **Remaining post-merge follow-up gates:** Dedicated Playwright specs for the newly added/rebuilt surfaces (`Drills` 5-tab `?tab=` sync, native `Archive`/`SessionSummary`, 2-track `ReceiptPanel` scrubbing, `ShortcutSheet`, `Settings` Pause/Hide toggles, `1024px`/`390px` sticky mobile layouts), Stockfish 19 `--with-engine` `items seed`, and a Tauri WebKit CSP/Blob smoke check.

## One wall of lights, and motion — 2026-12-22

Fifth design pass, after the owner asked for the whole of torkiv.com's language rather than its horizon, and for every transition to be checked. Findings are in the [design review](../HORIZON_DESIGN_REVIEW.md); the rules are in the [design rules](../DESIGN_SYSTEM_AND_UX.md). No API, contract, migration or grading change.

- **New:** `lib/light.ts` and `components/LightField.tsx` (the wall), `components/Lights.tsx` and `lightGlyphs.ts` (the 8×8 display), `lib/transition.ts`, `lib/usePresence.ts` and `components/Presence.tsx` (motion), `lib/pieceIdentity.ts` (gliding pieces), `lib/quietCells.ts` (dots keep away from words), `components/LitHeading.tsx`, `styles/light.css`, `styles/motion.css`, `public/boot.css`. `styles/horizon.css` is gone.
- **Behaviour changes:** one confirmation before a commit instead of two, with the single-candidate reminder inside it and none in Strict OTB; Back returns to the same scroll position; signed-in players no longer see the signed-out page while loading.
- **New tests:** `motion.spec.ts` (a press during a change, Back, motion off, no signed-out flash, the phone's navigation, piece identity) `pieceIdentity.test.mjs` and `quietCells.test.mjs`.
- **Test edits:** the demo and live tests follow the single confirmation; two tests wait for an opening animation before measuring or holding.
- **Verification observed:** `format:check`, `check:contrast` (42 checks), `check:notices`, `check:boundaries`, `test:contracts`, colour literals, `tsc -p apps/web`, `test:web:unit` (113/113), `build:web` for the web app (no demo data in the output), all 103 Chromium tests, docs verification, and `test:e2e:live` against the real server with its scripted stand-in engine. One older-shell test (`platform.spec.ts`, HTTP contracts) failed once in a full run under load, then passed 18 repeats and the next full run.
- **Not run:** Rust lint and tests, PostgreSQL tests, the Tauri shell, other browsers, and any session with real players.

## Less theme, boards for positions, and demo data — 2026-12-22

Third design pass after the owner found the theme overfitted, the horizon badly executed and the test account empty. Findings are in the [design review](../HORIZON_DESIGN_REVIEW.md). No API, contract, migration or grading change.

- **Horizon:** rebuilt after torkiv.com as a full-width background (`components/Horizon.tsx`, `styles/horizon.css`) on the landing page, Today and Session complete only; every other arc outside the logo is gone.
- **New:** `BoardRow` in `components/PageParts.tsx`; `src/dev/demo.ts`, `src/dev/demoPositions.ts` and `lib/demoMode.ts` (demo data for local builds only); `features/drills/openingNames.ts`.
- **Fixed:** Continue on Today resumes a Pro session instead of replacing it. Opening an old receipt during an unfinished session no longer logs it as the current position or replaces the session.
- **New tests:** `demo.spec.ts` (every screen filled without a server call, resume, first hint, off by default) and `demoPositions.test.mjs`.
- **Verification observed:** `format:check`, `check:contrast` (42 checks), `check:notices`, `check:boundaries`, `test:contracts`, `tsc -p apps/web`, `test:web:unit` (105/105), `build:web` (no demo data in the output), all 97 Chromium tests, docs verification, and `test:e2e:live` against the real server with its scripted stand-in engine.
- **Not run:** Rust lint and tests, PostgreSQL tests, the Tauri shell, other browsers, and any session with real players.

## Shared controls and shorter screens — 2026-12-22

Second design pass after the owner found the controls generic and the screens too wordy. Findings, the control table and the logo decision are in the [design review](../HORIZON_DESIGN_REVIEW.md). No API, contract, migration or grading change.

- **New:** `components/Controls.tsx`, `styles/controls.css`, `lib/playerHandle.ts` (usernames and pasted profile links).
- **Behaviour changes:** Today, Games and Session complete open on a full-width horizon with one dock; assistance mode sits beside Start; Pro picks a session length on the horizon; Quick Review no longer offers a warm-up when nothing is due; the weekly goal's "Off" option is gone because the pause switch does the same thing; the goal form opens on request.
- **New tests:** `controls.spec.ts` (new account, pasted link, Pro length, mode picker by keyboard), `components.spec.ts` (20 screens at six widths), `playerHandle.test.mjs`; `layout.spec.ts` also covers 768px.
- **Verification observed:** `format:check`, `check:contrast` (42 checks), `check:notices`, `check:boundaries`, `test:contracts`, `tsc -p apps/web`, `test:web:unit` (93/93), `build:web`, `test:web` (93/93 Chromium), docs verification, and `test:e2e:live` against the real server with its scripted stand-in engine.
- **Not run:** Rust lint and tests, PostgreSQL tests, the Tauri shell, other browsers, and any session with real players.

## Horizon design review and rebuild — 2026-12-22

Reviewed every Still Board screen and rebuilt the visual design around one arc, two colour meanings and Torkiv's typefaces. Findings, rulings and research are in the [design review](../HORIZON_DESIGN_REVIEW.md); the lasting rules are in the [design rules](../DESIGN_SYSTEM_AND_UX.md). No API, contract, migration or grading change.

- **New:** `components/Horizon.tsx` and `styles/horizon.css` (every arc), `screens/LandingHorizon.tsx` (the playable landing line), `features/settings/HomeBoardPicker.tsx` and `homeBoards.ts` (four board presets in Start, Settings and the landing page).
- **Behaviour changes:** the theme follows the device until the player chooses one; "Import games to start" opens Games; saved opening moves display as `Nf3`; Archive failures explain themselves without error codes.
- **Verification observed:** `format:check`, `check:contrast` (42 checks), `check:notices`, `check:boundaries`, `test:contracts`, `tsc -p apps/web`, `test:web:unit` (90/90), `build:web`, `test:web` (70/70 Chromium), docs verification (41/41). All 15 captured routes measured without sideways scrolling at 320 px. All four board presets survive a reload.
- **Test edits:** expected wording followed the copy changes. The root-piece identity test in `board-input.spec.ts` now waits for 32 pieces before its snapshot; it had sometimes read the page before the board rendered. Its assertion is unchanged. A new test checks that the sign-in sheet uses the shared buttons and fits 320 px.
- **Not run:** Rust lint and tests, PostgreSQL tests, live end-to-end tests, the Tauri shell, other browsers, and any session with real players.

## 2026-12-23: One layout frame for every page, and a readable Progress

The owner reported that every page except Settings was badly laid out, and asked for an easier, more rewarding Progress. All pages now use one frame: a board beside its choices, or a wide column beside a narrow one. Shared pieces are `Panel`, `ListRow`, `Scene`, `TableBoard`, `ModeChoice`, `ModeMenu`, `Meter` and `ProgressHero`; the parts they replace were removed. The duplicate repertoire editor was folded into Drills. No contract, API or product rule changed. Reasons and findings are in the [design review](../HORIZON_DESIGN_REVIEW.md#sixth-pass-one-frame-for-every-page-2026-12-23).

## 2026-12-23: Fixes after an independent review

Findings and changes are listed at the end of the [design review](../HORIZON_DESIGN_REVIEW.md). Also changed: a second press on "Next position" is ignored while the next one starts, the last result seen is forgotten at sign-out, workbench shortcuts rest on the summary and loading screens, and the app starts without waiting when a browser cannot report its fonts.

- **Found on the way:** Back after a link to a part of a page did not return. Such links are now ordinary visits, without the browser's glide, which could push the page after Back had placed it. Two older-shell tests failed now and then, on `main` too, because that shell replaces its board when the draft answer arrives; the tests now wait for it. The new workbench shows no board until it is ready.
- **New tests:** a reload and an address with a part, leaving a screen early, an old receipt beside a new session, the likely range on Progress, sign-out, and the licence texts behind the About links.

## 2026-12-23: Fixes after the pull request review

- **Returning to a page:** a swipe back now restores the scroll position; slow content no longer leaves the player at the top; and a screen change that is still settling can no longer scroll the next one. The last two were found while checking the review.
- **Controls:** a tip closes where it stands; the commit confirmation closes on a press elsewhere and hands focus back; `@name` is accepted; the phone menu lists each page once.
- **Board and Progress:** a dragged piece no longer stops the next move from gliding; a rating no longer shows its final figure before counting.
- **Lights and theme:** the lights return after the device takes the graphics away, and follow a swipe back; a theme chosen by hand also colours the browser's bar.
- **Verification observed:** the same checks as below without Rust, all 121 Chromium tests, and `test:e2e:live`. Each new browser test failed on the old code. Returning to a page passed 120 repeats. The lights were checked by hand on a real graphics chip, because the automated browser has none.

## 2026-12-23: Checks before review of the design passes

Run on the whole change: `format:check`, `check:contrast`, `check:notices`, `check:boundaries`, `check:contracts`, `check:types`, `test:contracts` (8), `test:web:unit` (124), `test:rust` (206), `build:web` (no demo data in the output), all 113 Chromium tests, docs verification, and `test:e2e:live` with its scripted stand-in engine. In a first run beside the Rust build, two browser tests failed. One was a real fault in returning to the scroll position, fixed in the next section; the other is the older-shell draft retry, which passed eight repeats and the next full run. PostgreSQL tests, the Tauri shell, other browsers and real players were not covered.

## 2026-12-23: The landing page gets a character of its own

The owner likes the landing page but found it too close to torkiv.com. The family look stays. The logo's knight now stands on the landing horizon and jumps the board when the line goes past what the player saw, and the dots behind every screen stand on the pale squares of a chessboard. The reduced-motion rules now cancel delays as well as durations. No contract, API or product rule changed. Reasons and limits are in the [design review](../HORIZON_DESIGN_REVIEW.md#seventh-pass-a-character-of-its-own-2026-12-23).

## 2026-12-23: Mixed practice that surprises

Free practice served the easiest unseen position first. It now follows the varied-practice rule in [PRODUCT_DECISIONS.md](../PRODUCT_DECISIONS.md). Migration `0050_surprise_mix.sql` adds `mix_items` (what mixed practice may serve), `practice_levels`, `practice_bags` and `practice_servings`; `apps/api/src/practice_mix/` holds the rules without database access.

- **Order.** Each player gets a stored, shuffled set of 20: 11 own level, 3 easier, 2 harder, 4 sound move. The shares sit in versioned settings under `practiceMix`. A missing kind falls back to the nearest one, and the reason is stored.
- **Level.** The player picks easy, medium or hard in Settings; it never changes by itself.
- **Hiding.** Every mixed position starts as `NEXT_MOVE` with immediate review and one move to play. Kind, level and theme are not sent. A linked retry or mode switch keeps that form. An export leaves out a set still in use.
- **Not in this change.** PRO session plans still send skill and level and put reviews first. Missed easy positions do not raise their share yet. No position is marked `NO_TACTIC`, and the importer cannot mark one, so sound-move turns fall back to own level for now.
- **Measured** on a disposable PostgreSQL 18.6 through the HTTP routes, with a temporary script: 200 players with 40 positions each got the exact shares in every set, with no fallback and never one theme three times in a row. With 48,000 positions the 95th percentile was 21 ms or less for a player with up to 100,000 seen positions, 40 ms with the whole own level seen, 159 ms with 40 positions left and 215 ms with none left.
- **Found by the simulation.** Filling a set place by place left own level for the last place 69 % of the time. The database clock stepped back during a run and broke an order based on time, so servings and levels are ordered by a counter.

## 2026-12-24: Pro session plans use the surprise mix

Pro plans put due reviews first, then the easiest unseen positions, and told the browser the skill, level and reason of each one. They now use the same shuffled sets as free practice. Migration `0051_plan_mix.sql`; the shared serving code is `apps/api/src/practice_mix/serve.rs`.

- **Slots.** A stored slot is a due review, a fixed position (trees, questions, deep analysis, and focused plans the player asks for), or a mix slot that holds only a skill. A mix slot picks its position when it starts, so an unstarted plan uses no turn of the set and shares no promised position with free practice. Starting it again gives the same position.
- **Order.** Reviews take at most half of a plan unless new positions run out. All slots are shuffled. Question and tree positions keep their share by an even random draw.
- **Skill and surprise.** On an own-level turn the wanted skill comes first and the level may move. On an easier, harder or sound-move turn the surprise comes first and the skill may change.
- **Hiding.** Plans, session views and exports list unanswered positions by number only. A started review is reported as practice until it is answered. The reasons and shares stay on the server; the older home screen no longer lists them.
- **Missed easy positions.** When a set is made, the last 20 graded easier positions at the current level count. With at least 10, a miss share of 35 % adds one easier turn; a second needs 50 % and a third 65 %. The turns go away again at 45 %, 30 % and 15 %. The level never changes. Changing the level starts the count again; saving the same level does not. Limits sit in the settings under `practiceMix`.
- **Nothing left.** When a mix slot finds no content, or a position was withdrawn, the session goes on with the next one. Plans stored before this change still start.
- **Measured** with a temporary script on a disposable PostgreSQL 18.6: 200 Pro players each started 45 plan positions with free practice running at the same time. Every plan was full and no player got a position twice. With 48,000 positions, a plan of 20 took 58 ms (153 ms with 90 % seen, 1.7 s with only 40 positions left) and starting a position 18 to 42 ms, as medians.
- **Not in this change.** Positions with more than one move, sound-move grading and marking `NO_TACTIC` on import.
- **Checks on the final code:** `test:rust` (217), `test:postgres` (206), all 129 Chromium tests, `test:e2e:live`, lint, format, contracts, types and docs. The database suite first stopped twice in `storage.rs`, straight after a rebuild, on a 60-second lease left by an earlier test; the next runs with the same built tests passed.

## 2026-12-24: Sound-move answers and lines of more than one move

Two answer types now exist beside the earlier ones. Migration `0052_line_and_sound_answers.sql`; the rules are pure functions in `apps/api/src/grading/win_chance.rs`, named `win-chance-1` and stored with every check.

- **Sound moves (`SOUND_MOVES`).** For positions with nothing special in them. A move that gives up at most 5 points of win chance is right, up to 12 points is partly right. The engine check alone admits it, through its own route `ENGINE_TOLERANCE`; a hand-made `ACCEPT_SET` still needs a second reading. The item is marked `NO_TACTIC` from its answer type, so sound-move turns of the mix now have something to serve.
- **What counts as nothing special.** A level position, not in check, at least ten men, at least three right moves with two different pieces, at least three wrong moves, no capture, check or promotion among the best three, and no threat by the opponent, tested by letting the opponent move first.
- **Lines (`PREPARED_LINE`).** One to eight player moves, stored in one form for every length. Each move and each reply is checked by its own search from the start position, so repetition is seen. A second good move before the last step rejects the line. A move that also wins, but much less, is stored as tempting.
- **Not playable yet.** Lines are imported and checked but not admitted, and a run on one is refused, until the server can play the replies. The "a better move exists" message comes with that change. An admission is not tried, because a refused one would leave a draft that blocks the item later.
- **Checks belong to a rule set.** `key_verifications.policy` is part of the uniqueness rule, so changed limits force a new check.
- **Limits measured** on 67 random positions from real games, depth 16 against 21: 1 of 335 right moves became wrong and 0 of 418 wrong moves became right. In the 22 that met the first version of the quiet rules, 0 of 210 right moves became wrong.
- **Rules tried on real searches** at depth 18: 69 of 70 mined puzzles of one to three moves passed, and the other was refused because the player is losing. 10 of the 67 random positions passed as sound-move positions. When a stored answer is checked again, every limit gives way by 2 points, so a tiny change of score does not withdraw a good position.
- **A test that failed on slow runs.** `review_regressions.rs` left a job open with a 60 second lease, and `storage.rs` picked it up in the shared test database when a run was slow. It now finishes that job. With the lease expired on purpose, the old version fails and the new one passes.

## 2026-12-24: The server plays stored lines

The server now plays stored `PREPARED_LINE` exercises move by move and serves plain one-move exercises through the same route, so the route never reveals which kind a run holds.

- **Routes.** `POST /api/runs/{runId}/moves` accepts `{commandKey, sequence, uci, elapsedMs}` and returns `RunMoveView` (`CONTINUE`, `TRY_AGAIN`, or `DONE` with `review`). `GET /api/runs/{runId}/moves` returns `CONTINUE` or `TRY_AGAIN` from stored rows (`nextSequence: 1` and no moves for an untouched run of either kind), or `RUN_ALREADY_RESOLVED`. `POST /api/runs/{runId}/submissions` rejects `PREPARED_LINE` runs with `MOVE_ROUTE_REQUIRED`.
- **Contracts.** `packages/contracts/rust/views.rs` adds `RunMoveView` and an optional `line` field on `ImmediateReviewView` (`solution` and `played`), with size and UCI validation and full solution-line exposure tracking in `shown_boards()`. Old `ImmediateReviewView` payloads stay valid and unchanged.
- **Line grading and sealing.** `LineGrader` (`line-play-1`) reuses `grading::key::{assessed_result, unassessed_result}`. `seal_line` writes a `MOVE_SEQUENCE` snapshot (`drill: NEXT_MOVE`, `elapsed_ms: 0`) for the legal chain plus a legal final move, supporting empty move lists (for example an illegal first move in strict mode or a tempting move followed by give-up). A line whose version is not validated ends at the next move as `NOT_ASSESSED` with an empty solution. A line that was started before its puzzle was withdrawn finishes on the version it started with, like every other exercise (F-18).
- **Lifecycle.** `create_run_in_session` now starts `PREPARED_LINE` runs when immediate, `NEXT_MOVE`, and `PRACTICE` or `REVIEW`. `give_up` seals a `PREPARED_LINE` run with `line_moves` and no submission as `NOT_YET` before recording `GIVEN_UP`. `review/abandon.rs` sweeps runs with `line_moves` and no submission, counting `max(line_moves.recorded_at)` as activity. `try_build_immediate_review_in_tx` and `play_move` share `build_line_immediate_review_view` so the final `DONE` reply and later `GET /api/runs/{runId}/review` match.
- **Limits.** A line counts once toward the daily limit, at its first move, and can always be finished. The move route counts directly and does not skip the limit when a command key was already used for an earlier submission.
- **Checked** with 15 PostgreSQL tests in `line_play.rs`, and with 576 played runs over HTTP on 144 puzzles mined from real games, where a player made right, tempting, wrong and illegal moves and every answer was compared with separately written rules. The tests found that the table rule on `c2gm.resolutions` still refused an abandoned line without a submission; migration `0053_line_play.sql` now allows it.
- **Review fixes.** Saving a draft no longer shows whether a run is a line, an abandoned line counts as abandoned and not also as skipped, and the receipt of a line shows its solution and the moves that were played.
