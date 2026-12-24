# Implementation plan

## Current phase: approved foundation implementation

The owner chose T-002 for the backend kickoff on 2026-11-19. The authenticated command routes merged through `bc81ca0`, the typed evidence contracts at `d034107`, and capture parity at `42720e8`. The worker packet contracts merged at `49a7add` and the sealed work plan gate at `555bee7`. The coverage planner merged at `c83a157`. The worker supervisor merged at `12b9b24`. Run-stage reconciliation merged at `a89bf2e`. The job routes merged at `77976dc`. Bounded audit recovery merged at `84bd7fc`. Admission and plan sizing evidence merged at `4cda7a6`. The owner approved the T-008-01 Stockfish server artifact on 2026-11-19. Human-policy availability merged at `b25ca5c`. The immutable review ledger merged at `eb5c6f4`. Normalized position keys merged at `fc73f55`. Authored rubric validation merged at `3c895c1`. Bounded PGN normalization merged at `c007834`. The approved Stockfish artifact pin merged at `87b49c2`. The UCI adapter merged at `628823a`. Objective score normalization merged at `97ac8ab`. The Stockfish objective worker merged at `19ad725`. Local Stockfish capacity evidence merged at `0dcb8b2`. Typed symbolic facts merged at `f8b3c65`. The detector framework merged at `c84d13d`. Strict board-update observations merged at `ab26502`. Omitted forcing-reply observations merged at `9b19bf9`. Final-tree candidate observations merged at `2592ac0`. Authored rubric scoring merged at `0d3e9b6`. Gated audit finalization merged at `87df2ce`. Durable import jobs merged at `7f6955d`. The six-skill contract gate merged at `a2470c6`. Version 2.1 capture validation merged at `967aba9`. Versioned exercise metadata merged at `2126c2e`. Frozen run context merged at `3d94df7`. Versioned submission storage merged at `25a8c88`. Policy closure and expiry merged at `3b0f7f8`. Outcome records and settings versions merged at `9004739`. The transactional resolution writer merged at `9c920b4`. Rubric outcome recording merged at `e2b4362`. The staged review controller merged at `1ac2fc6`. Blind-check commands merged at `61209fb`. T-025-09 records the boards released to each player. The 2026-11-25 review corrections harden forced-mate completion, blind-check capacity, worker recovery and database guards. [Execution progress](docs/execution/PROGRESS.md) records validation for each slice.

The owner's confirmed product decisions are recorded. The document-only verifier compiles schemas and replays synthetic fixtures. This is not application completion or proof of training effectiveness. [Open questions](docs/OPEN_QUESTIONS.md) names the remaining technical choices.

The owner approved one repository with web, mobile, API and shared-package boundaries. Mobile is an application target in addition to responsive browser support; client release ordering is open. The owner subsequently approved the Rust Axum/Tokio/SQLx/PostgreSQL backend. The [independent hybrid/frontend review](docs/HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) records the direction subsequently approved on 2026-10-21. The runtime/core/parser/hybrid choices are selected for implementation; applicable acceptance and release gates remain. Complete relevant S-06/S-07 proofs before runtime lock, then apply the selected adapters throughout the existing tasks; a browser-only path cannot silently close mobile acceptance.

## Execution waves

1. **Technical walkthrough and foundation:** T-001–T-007 establish the runtime, contracts, durable attempt history, board input, tree editing, assistance policies and safe worker supervisor.
2. **First complete training flow:** T-008–T-013 add verified objective/human adapters, a grounded detector/rubric slice, self-check/retries, progressive help and receipt gating. Demonstrate one position from first submission through independent repair and retained baseline before expanding catalog breadth.
3. **Personalization and usable daily practice:** T-014–T-018 add import/mining, mode-separated telemetry, guest calibration/home, session summary and responsive/accessibility validation.
4. **Extended practice:** T-019–T-020 add specialized drills, grounded endgame rules and optional voice without silently changing the mixed core workbench.
5. **Accounts and coach extension:** T-021–T-022 add optional sync/identity and authorized coach homework/review. Billing is a separate product decision, not assumed by these tasks. On 2026-11-14 the owner moved sign-in, history claim, export and erasure into T-037, before the first public release; T-021 keeps cross-device sync.
6. **Deployment and acceptance:** T-023–T-024 supply runtime/device/source-rights/recovery/composition evidence before release. Run acceptance throughout, not only after all code is written.

See the [task briefs](docs/execution/README.md) for concrete dependencies and observable outcomes. Research preparation remains reference material; no book/video ingestion application is scheduled. Do not promise dates or complete catalogs from task counts alone.

## Authorized start on 2026-10-21

The owner approved the reviewed architecture and authorized implementation. T-001 has foundation CHECKS_PASSED: locked workspace/toolchains, real web/API development startup, contract export/import boundaries, native/browser-WASM parity and Tauri mobile scaffold. Subsequent tasks retain their dependencies and acceptance gates; device/model/rights evidence is not inferred from workspace compilation. Server capacity can scale with users while tree auditing and evidence/disclosure remain correct.

The completed foundation checks are recorded in docs/execution/evidence/2026-10-21-foundation.json. T-002 is the next dependency: preserve the full canonical contracts while adding immutable attempt persistence and idempotent submission behavior. Durable audit scheduling follows in T-007; no fake grading endpoint is introduced by the foundation.

## Backend core review on 2026-10-24

The owner requested a deep review before backend implementation continued. The [backend readiness review](docs/BACKEND_CORE_READINESS_REVIEW.md) records reproduced contract/chess gaps and decision ownership. At that review's baseline, T-002 and subsequent training tasks were NOT_STARTED; preserved partial remediation and the current scope are recorded below. Contract/migration acceptance must cover guest ownership/durable acceptance, exact chess history/counters, assisted/sparring evidence, the original-audit link and canonical digest/idempotency semantics. T-007 acceptance additionally covers durable work units, coverage, lease fencing and recovery. Exercise/rubric and exact human-model artifact gates must close before claiming a complete graded training flow. The approved architecture and product invariants stand.

### Authorized remediation

The owner authorized correcting these gaps, emphasizing architecture/database/core logic as the base for later features. T-002 has partial implementation and remains IN_PROGRESS. The owner then clarified the current assignment: preserve everything already implemented, finish core/specification corrections and prepare a handoff for a separate implementer agent next time. Do not expand backend features in this pass. Frontend, mobile and UI/UX are outside this pass; existing work there is preserved. No implementation was removed after this clarification.

The [core/database blueprint and implementer handoff](docs/BACKEND_CORE_BLUEPRINT.md) defines version ownership, database invariants, audit/recovery semantics, review-finding dispositions and remaining implementation/acceptance work. Engine/model inference, rights clearance and actual runtime acceptance remain separate evidence gates. Historical review entries describe their dated baseline; they are not current claims that later core corrections do not exist.

## Final core consistency pass — 2026-10-25

The owner requested a thorough final review/cleanup of existing core work, with direct corrections and applicable verification. Preserve existing implementation, product decisions and historical evidence; do not build unrelated backend features or work on frontend/mobile/UI/UX. Review in this order: (1) authority and decision/task status; (2) contract/storage parity and edge cases; (3) ownership, immutable baselines, resolution and worker transitions; (4) canonical specification/ADR/task alignment and explicit remaining gates; (5) focused regression, native/WASM-core, isolated PostgreSQL, generated-contract and documentation checks. New defects in preserved foundations are corrections within scope. Engine/model/rights/calibration and deployment evidence must remain clearly pending where unavailable, not labeled resolved by documentation.

### Final consistency pass disposition

The authorized core cleanup/handoff is complete: existing foundations were corrected, canonical specs/ADRs/decisions/tasks aligned, and applicable core/native/Node-WASM/isolated PostgreSQL/generated-contract/document checks passed. [Final core review](docs/FINAL_CORE_REVIEW.md) and [evidence](docs/execution/evidence/2026-10-25-final-core-review/evidence.json) record exact scope and open gates. No feature task was promoted to acceptance complete; T-002/T-007 retain partial status. The next implementer continues the selected design and verifies remaining implementation, artifact/rights/calibration and operational gates. Frontend/mobile/UI/UX remain outside this pass.

## Database design follow-up — 2026-10-25

Review the actual schema for product fit, justified complexity, integrity, growth and safe added columns while preserving existing implementation. Correct only existing foundation defects and record future schema work for the next implementer. The [database review/evolution contract](docs/DATABASE_DESIGN_REVIEW.md) owns findings, migration 0008, lock/role/index rationale, remaining scaling constraints and named feature gates. T-002/T-007 remain partial; no new public feature or frontend/mobile/UI/UX work is authorized by this follow-up.

Database follow-up disposition: scoped corrections and review are complete with native/WASM/contract/document checks and ten isolated PostgreSQL checks passed, including a small populated upgrade/additive-column fixture. See [dated evidence](docs/execution/evidence/2026-10-25-database-design/evidence.json). Production load, online upgrades, service roles and retained feature implementation gates remain open.

## Core execution follow-up — 2026-10-25

The next logical review covers the application layer over the database: commands/concurrency, audit plan/input truth, assessment completeness and staged review. The [service contract and findings](docs/CORE_EXECUTION_REVIEW.md) select stale-command/replay and recovery rules, correct the draft V2 worker/disclosure contracts and assign runtime acceptance to T-002/T-007/T-008–T-013. Preserve all runtime/migration work and legacy evidence. This pass adds no backend feature or frontend/mobile/UI/UX changes. Review verification is recorded separately from the earlier database checks; implementation task statuses remain unchanged.

Core execution review disposition: scoped review/contract corrections complete; six regression groups were reproduced before correction, and the expanded 31-check contract/task/decision suite plus native/WASM/generated/document validation passed. Runtime/database source hashes are unchanged and earlier isolated database evidence remains scoped to that source. The next implementation dependency is T-002's typed/replay-safe command boundary and T-007's sealed input/worker lifecycle, with genuine adapter/grading/controller acceptance still open.

## Product logic and training intelligence review — 2026-10-25

Review daily selection/personalization, own-game mining, pedagogy/faults/grading/coaching, calibration/progression and mode/journey composition. The owner requested explicit questions for product ambiguities. Nine choices were asked and confirmed in this conversation; record them in PRODUCT_DECISIONS and the [training review](docs/TRAINING_INTELLIGENCE_REVIEW.md). Correct confirmed contradictions and unsupported inferences without implementing backend/frontend/mobile features or altering research. Preserve pending task statuses; distinguish selected behavior, proposed algorithms and real learning/detector/engagement validation. Relevant task acceptance and the contract-meaning gaps are updated directly.

Training review disposition: review and authorized documentation corrections complete, with all nine raised product choices answered. Documentation/contract verification and scoped legal/model demonstrations passed; source preservation is recorded in the review evidence. Task/observation/mining/telemetry boundary implementation and empirical detector/learning/engagement validation remain explicitly open, not resolved by owner policy or schema checks.

## Six-skill re-plan — 2026-11-14

Planning only. The owner confirmed the six-skill decisions on 2026-11-13 and 2026-11-14 ([product decisions](docs/PRODUCT_DECISIONS.md)). Tasks T-025 to T-036 are defined and **not authorized to start**. No application code or executable contract was changed by this re-plan. The changes each task owns are in the [contract and data change list](docs/CONTRACT_AND_DATA_CHANGES.md).

### Principles for a solo founder

- **Ship the smallest thing that is correct.** Each new task has a first version that serves one skill well before it serves six.
- **Additive changes only.** Nothing built in waves 1 and 2 is rewritten; the capture, the modes and the audit path stand.
- **Truth sources that check themselves come first:** tablebases, engine-verified single solutions, the player's own repertoire and games. Authored judgement comes after, and ships unscored when its key is not verified.
- **Measurement from the first release, research later.** The activity log, baselines and benchmarks cost little and cannot be added to past data afterwards. Experiments wait for players and are opt-in.
- **No study gates a release.** An unvalidated measure launches in the cautious state given in the [validation plan](docs/VALIDATION_PLAN.md), section 6.

### Recommended build order

This is an order of construction. **The first public release contains all six skills** (owner, 2026-11-14), so it follows steps E and F. Step F needs only T-002, T-016 and T-036, so it can be built beside steps C to E. Each skill must meet the release floor in the [curriculum](docs/CURRICULUM.md), section 7.

| Step | Outcome | Tasks |
| --- | --- | --- |
| **A. Core loop** | One position from first submission through blind self-check, repair and receipt, with decision and justification recorded apart | Existing waves 1 and 2 (T-002 to T-013), with the amendments to T-011 and T-012; T-025 beside T-002 |
| **B. Tactics and calculation, measured** | Quick items with immediate feedback beside deep analysis; game import and baseline; optional benchmark; a dashboard that reports real games, benchmarks and training apart | T-026, T-031, T-036 (log and versions), T-014, T-033, T-032, T-016, T-034, T-035, T-015, T-017, T-018 |
| **C. Endgames** | Exact endings played out against a tablebase, with stop-and-retry in practice and uninterrupted play in benchmarks | T-027, T-028 |
| **D. Positional play and strategy** | Move-choice and keyed judgement items that count toward mastery; lessons routed by what the player knows | Content through T-031; T-029 |
| **E. Openings** | The player's repertoire and recall of it | T-030 |
| **F. Account** | An optional account that keeps a player's history beyond one device and one guest credential, with export and erasure (owner, 2026-11-14) | T-037 |
| **After the first public release** | Specialized drills including clocked decision blocks (owner, 2026-11-14); voice; cross-device sync; coach workspace | T-019 to T-022 |

T-023 and T-024 gate the first public release, and T-024 now covers all six skills against the release floor. Steps A to D each end in a private milestone: the founder trains on that step's skills, and invited testers may too. Nothing is announced or opened to the public before step E.

Why this order: steps A and B reuse what is already designed and need the least authored content. Step C has exact truth and can be generated. Step D depends on authored keys, the slowest and least reliable content for one person to produce. Step E depends on each player's own choices and adds the least to diagnosis.

Authoring for step D does not wait for step D. It needs only the item format and key verification of T-031, so it starts as soon as those exist and runs beside steps B and C. This is the main way to shorten the path to a six-skill release.

Keeping each skill meaningful with one author: launch each skill with a short list of themes that fully meet the floor, and widen the list after release. The floor is not lowered and an unverified key is never scored to fill a gap.

### Content, with one author

| Source | Skills | Rights | Effort |
| --- | --- | --- | --- |
| The player's own games | All | The player's own | Automated |
| Tablebase-generated endings | Endgames | Depends on the tables used; checked in T-027 | Automated, plus a curated list of theoretical positions |
| A public puzzle set under CC0 | Tactics; candidate benchmark items | Licence statement checked; fitness checked in T-031 | Automated selection, sampled by hand |
| Items the founder authors | Calculation rubrics; positional play; strategy; lessons for every skill | The founder's own | Manual; the limiting resource, and now on the path to the first release |
| Positions from books | Any | Not shipped without clearance | Blocked on rights |

### Validation inside the plan

- From the first release: game baseline, optional benchmark baseline, re-tests on unseen positions, game measures, the activity log, versioned settings. Owned by T-032, T-033 and T-036.
- Without players: key verification for every scored item (T-031), the exemplar payload check (T-025), stability of game measures on a public archive (T-033).
- With players, opt-in: small experiments inside each player, beginning with immediate against end-of-block feedback.
- Deferred: experiments that compare groups of players.

### Not on the path to a first release

Research opt-in and random assignment; six- and seven-piece tablebases; separate per-skill estimates; selection driven by judged situation types; a second human reviewer; any between-group experiment. Each has a place in a task or in the validation plan and none is required to ship.

### Next decision

No planning question about release scope remains open. The owner approved the six-skill scope and the release floor on 2026-11-14. What remains is the owner's go-ahead to start T-025. The one decision that the design review below raised (OQ-20) was made the same day; until the go-ahead the next implementation dependency stays as recorded above: T-002 and T-007.

## Design review of the six-skill plan — 2026-11-14

Planning only. The owner asked for a review of the technical and logical side of the plan, for defects, security weaknesses and anything that would force later rework. The plan was read against the built foundation: migrations 0001 to 0008, the storage layer and the version-2 specification. No application code, schema or executable contract was changed.

### What was wrong, and what was done

| Finding | Disposition |
| --- | --- |
| Ten points where the plan met a rule the foundation already enforces: a required audit job on every submission, the resolution outcome set, the stored snapshot version, submission-keyed attempts, the nine-value drill field, block membership, missing item identity, immutable rows that cannot be backfilled, block orchestration assigned to a post-release task, and one rubric per exercise | Recorded with a selected direction for each in the [change list](docs/CONTRACT_AND_DATA_CHANGES.md), section 3. T-025 confirms them with the exemplar payload check before anything is built |
| Progression, the dashboard and allocation are built before play-out, keyed judgement and repertoire exist, and had no stated contract with them | One outcome record per attempt is the only thing they read. A later truth source adds a grader and changes nothing downstream |
| The contract check in T-025 needed shapes that the list assigned to later tasks | T-025 drafts every shape; the owning task implements the behaviour |
| A wrong answer on a one-shot item had no truthful outcome and would have been stored as a give-up | A new outcome, closed without correction (CC-15) |
| "Unseen" and "never used in training" were stated but could not be enforced | Normalized position key, exposure record written on display, pool exclusion by position (DC-15, DC-16, DC-06) |
| Dependencies: opening departure in game measures needed the repertoire from a later step; opening recall needed an engine for "sound, off repertoire"; the training home used benchmarks and allocation without depending on them; six-skill benchmark forms were demanded of a task that could not supply them | T-030 now depends on T-008 and T-033; T-017 on T-032 and T-035; the departure measure arrives with T-030; six-skill forms are checked in T-024 |
| Measurement: an engine upgrade would have appeared as a change in the player; a baseline could silently cover part of its period; nothing fetched games after the baseline; benchmark exhaustion and abandoned tests were undefined | Rules added to [measurement](docs/MEASUREMENT_AND_PROGRESS.md) and to T-032 and T-033 |
| Play-out: no rule for who holds the position, repeated requests, the fifty-move rule, repetition, or the end of retries | Rules added to the [exercise model](docs/EXERCISE_MODEL.md), T-027 and T-028 |
| Blind self-check: a revision could have cancelled the audit that initial fault rates depend on | Rules added to the [state machines](docs/STATE_MACHINES.md) and T-012 |
| Security: the six-skill features opened new abuse paths, chiefly free guest identities spending engine budget and collecting the benchmark bank | A design-level register with an owning task per control in [security](docs/SECURITY_PRIVACY_AND_RIGHTS.md) |

### What needed the owner

One decision, OQ-20: the first public release measures progress over months, but accounts, export and erasure were scheduled after it, and a guest credential cannot outlive its device or 90 days. **Decided 2026-11-14:** a minimal optional account (sign-in, claim of the guest history, export, erasure) ships before the release as T-037, step F of the build order; cross-device sync stays in T-021 after it. T-025 and the private milestones are unaffected.

### What this review does not establish

It is a review of documents against a schema and a specification. Nothing was run beyond the documentation checks. The selected directions are untested until T-025 builds the exemplar payloads. Capacity, engine cost, tablebase licences, reply latency and every provisional parameter remain the open gates they were. The review found no reason to change the approved product decisions, the stack or the build order.

## PR-level breakdown — 2026-11-14

Planning only. No application code, migration or executable contract changed, and no task was started.

Each work package from T-002 to T-037 is now broken into PR tasks: one focused pull request each, with its dependencies, files, edge cases, tests, a done condition and what it must not change. There are 200 PR tasks in 36 work packages: 180 before the first public release and 20 after it.

| Document | Holds |
| --- | --- |
| [PR-task rules](docs/execution/slices/README.md) | How to execute one PR; where code goes; what no PR may change; conventions; the definition of done; fifteen engineering selections (E-01 to E-15) made so that an implementer need not choose a design |
| [PR tasks](docs/execution/slices/) | One file per work package |
| [Milestone plan](docs/execution/MILESTONES.md) | Thirteen milestones with observable exits; lanes that can run side by side; the longest chain to the release; the seven decision records that wait on the owner; the evidence runs; every PR task in dependency order; requirement to PR tasks |

The milestones follow the build order above: milestones M1 to M4 are step A, M5 to M7 step B, M8 step C, M9 step D, M10 step E, M11 step F, M12 the release gates (T-023, T-024), M13 the work after release.

Writing the tasks against migrations 0001 to 0008 and the storage layer changed the plan in three ways:

- **Four more points where the plan met the foundation** (F-11 to F-14 in the [change list](docs/CONTRACT_AND_DATA_CHANGES.md), section 3): the resolution guard matches outcomes by name pattern; an ungradable one-shot item had no ending; a recorded fault must name a snapshot node; an inline audit must still pass the job, lease and coverage guards. Each has a selected direction and an owning PR task.
- **Seven work-package dependencies were missing** and are now in the [task index](docs/execution/README.md): T-011 on T-025; T-015 on T-031 and T-033; T-026 on T-007; T-027 on T-031 and T-033; T-029 on T-031 and T-035; T-030 on T-016; T-034 on T-036.
- **Three pieces of work moved** so that no pull request needs a later one to be valid: the pool and position guard to T-031; the item statistics projection to T-016, after release; the exact endgame game measure to T-027.

The documentation verifier now checks the PR-task graph: unique identifiers, resolvable dependencies, no cycle, every cross-package dependency inside the index, every requirement delivered by a tagged PR task.

Not established: the size of any task in practice, any estimate of time, and the engineering selections, each of which is first tested by the task that uses it. The next step is unchanged: the owner's go-ahead to start T-025, whose first PR tasks are T-025-01 and T-025-03, beside T-002-01 and T-002-06.

## Review of the PR-level breakdown — 2026-11-16

Planning only. No application code or migration changed. One constant in the executable specification gained a field (`visualAssistance` in `AssistancePolicy`).

A review of the breakdown found seven defects; all were confirmed and corrected, and every PR task was then audited for dependencies it used without declaring. There are now 207 PR tasks: 187 before the first public release and 20 after it. The details are in the [milestone plan](docs/execution/MILESTONES.md), section 5, and the [change list](docs/CONTRACT_AND_DATA_CHANGES.md), findings F-15 to F-20.

- Visual assistance follows the mode (T-004-05). Sealing an attempt and resolving a run are separate (T-026-02, T-028-04). Progression reads published outcomes only, so a benchmark result cannot show in an aggregate before its session closes (T-016-01, T-032-05). Only a deferred-review session is a barrier. Lesson positions are guarded against the benchmark pool and counted as shown (T-029-05). A later item version replaces or withdraws the earlier one (T-025-10).
- 111 dependencies were added to existing tasks, twelve work-package dependencies to the task index, and seven tasks were split out or added. The migration rehearsal moved to T-024-06.
- The longest chain to the release report is now 19 PR tasks and is computed from the task files.

The next step is unchanged: the owner's go-ahead to start T-025.

## Detailed report for PR #1 — 2026-11-16

The owner requested a full report of the review of PR head 1e7f7e8. The [report and reproducible evidence](docs/execution/evidence/2026-11-16-pr-1-review/report.md) record eleven P2 planning findings, their source evidence, consequences, proposed corrections and acceptance checks. Findings remain open; no implementation task, product decision, dependency or task status was changed.

## Second review of the PR-level breakdown — 2026-11-16

All eleven findings of the report above were confirmed and corrected in the plan. The [disposition](docs/execution/evidence/2026-11-16-pr-1-review/disposition.md) gives, for each, the corrected tasks and the test that closes it. This paragraph replaces "findings remain open" above.

- Contracts: the outcome record carries fault families (T-025-08); a public prompt and one run start view (T-025-05); an answer kind for a move with its reply; an owner on items (T-025-04).
- Behaviour: a run's outcomes reach progression when the run is resolved, in rows keyed by exposure and difficulty (T-016-01); a benchmark run is created when its item is served (T-032-04); recall can start from a new repertoire (T-030-03); a declined guest history is kept apart (T-037-09, new); every board of a lesson line is guarded and counted as shown (T-029-05); one function admits a scored version (T-031-03).
- Six dependencies were added to existing tasks and one work-package dependency (T-027 on T-026) to the task index. There are now 208 PR tasks: 188 before the first public release and 20 after it. The longest chain to the release report is 18 PR tasks, weight 40.
- Four corrections chose between two workable designs; the owner decided them on 2026-11-16 (next section).

The next step is unchanged: the owner's go-ahead to start T-025.

## Owner decisions on the second review — 2026-11-16

The owner decided the four open choices; they are recorded in the [product decisions](docs/PRODUCT_DECISIONS.md).

- Mined positions with several sound moves stay unscored; engine-verified scoring is not ruled out once validated. No change to the plan.
- A declined guest history stays separate, is deleted only on the player's explicit request, and is never linked to the account (T-037-09).
- Revised: every board the product displays to a player counts as shown, including boards inside solution, review and play-out lines; a hidden or merely stored position does not. One function records a board when the server releases it to be drawn (T-025-09), every learner view states its boards (T-012-04), and a benchmark result uses first-exposure members only (T-032-05).
- First-attempt figures: the attempt is stored at once and never changed; a pending run is in no rate; a run idle past a limit is closed as abandoned and counted with its first attempt (T-012-08, new); both counts stand beside every figure.

There are now 209 PR tasks: 189 before the first public release and 20 after it. The longest chain to the release report is unchanged at 18 PR tasks, weight 40. The next step is unchanged: the owner's go-ahead to start T-025.
