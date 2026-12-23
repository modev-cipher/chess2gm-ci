# Milestone plan and PR-task index

Status: planning, 2026-11-14; revised 2026-11-16 after two reviews of the breakdown and the owner's decisions on the second (section 5). Documentation only. **Nothing here is authorized to start;** the owner authorizes work one work package at a time, and the next go-ahead needed is for T-025. This document orders the work, names the owner's gates and traces every requirement to the pull requests that deliver it. The rules for one pull request are in the [PR-task rules](slices/README.md). Work packages and their status are in the [task index](README.md). The build order it follows is in the [implementation plan](../../PLAN.md).

Sections 6 and 7 are generated from the PR-task files. If they disagree with a PR-task file, the file is right and this document is regenerated.

**Names.** "Milestone M1" to "milestone M13" are defined here. "Check M1" to "check M6" are validation checks in the [validation plan](../VALIDATION_PLAN.md). They are different things and are always written with the word in front.

## 1. Milestones

| Milestone | Outcome | Build step | Work packages | PR tasks | Exit: observed, not written | Closing tasks |
| --- | --- | --- | --- | --- | --- | --- |
| M1 | Evidence core and the contract step | A | T-002, T-025 | 22 | A guest starts a run, saves a draft and commits over HTTP; snapshot 2.1.0, run context, both new resolution outcomes, the outcome record, exposures, the current-version rule and the resolution writer are in the database with tests; check M6 (exemplar payloads) is recorded | T-002-09, T-025-01, T-025-11 |
| M2 | Capture client | A | T-003 to T-006 | 16 | A branching analysis is entered on the board in each assistance mode, in a browser, with Strict recording illegal entries silently and each mode drawing only its allowed visual assistance | T-006-03 |
| M3 | Audit pipeline | A | T-007 to T-011 | 25 | A committed submission is planned, evaluated by the pinned engine, checked by the first detectors and scored by the rubric, with recovery after a killed worker; capacity is measured | T-007-07, T-008-05, T-011-04 |
| M4 | Discovery loop — private milestone A | A | T-012, T-013 | 15 | The core loop runs in a browser: submission, blind check, self-check, help, repair or give-up, receipt last | T-013-07 |
| M5 | Quick items, item bank and activity log | B | T-026, T-031, T-036 (01, 02) | 16 | Prepared-truth items give immediate feedback through the same evidence chain and the same stage-safe projection; items are imported, verified and rights-checked; every activity is logged with its versions | T-026-07, T-031-07, T-036-02 |
| M6 | Games, benchmarks, progression and allocation | B | T-014, T-033, T-032, T-016, T-034, T-035, T-015 | 36 | Games are imported and measured; the optional benchmark runs behind its barrier, which also holds aggregates; progression, the dashboard and allocation read published outcomes only | T-034-03, T-035-03, T-015-04 |
| M7 | Daily practice — private milestone B | B | T-017, T-018 | 13 | A player calibrates, opens the training home, practises and reads a session summary, on web and in the packaged mobile app, with accessibility checks recorded | T-017-05, T-018-06 |
| M8 | Endgames — private milestone C | C | T-027, T-028 | 14 | An exact ending is played out against the tablebase, with stop-and-retry in practice and uninterrupted play in assessment | T-028-08 |
| M9 | Lessons, positional play and strategy — private milestone D | D | T-029 (content through T-031) | 5 | Lessons are routed by what the player knows; keyed judgement and move-choice items that passed verification count toward mastery | T-029-04 |
| M10 | Openings | E | T-030 | 6 | The player keeps a repertoire and is tested on recall of it; a sound move off the repertoire is not marked wrong | T-030-06 |
| M11 | Account, export and erasure | F | T-037 | 9 | A history survives a new device and an expired guest credential; export and erasure work for an account and for a guest | T-037-08 |
| M12 | Release readiness | Release gate | T-023, T-024 | 15 | The approved deployment is rehearsed (roles, limits, engine budget, restore, migrations, capacity); the composition suite, the six-skill floor audit, account and mobile acceptance pass; the owner has the release report | T-024-05 |
| M13 | After the first public release | After release | T-019 to T-022; T-016-07, T-036-03, T-036-04 | 20 | Specialized drills, voice, offline sync, coach workspace, item statistics, research opt-in. Each is reviewed against the released code before it starts | — |

212 PR tasks in 36 work packages: 192 before the first public release, 20 after it. By kind: 190 code, 15 evidence runs, 7 decision records. T-001 is complete and has no PR tasks.

A milestone is reached when its closing tasks are merged and its exit is observed and recorded in [progress](PROGRESS.md). Milestones M4, M7, M8 and M9 are private: the founder trains on them, and invited testers may. Nothing is opened to the public before milestone M12 and the owner's release decision.

## 2. Order of work

Milestones are in dependency order: no PR task depends on a task in a later milestone (checked). Within that order, one person works on one lane at a time, and these lanes are independent of each other:

| Lane | Tasks | May start when |
| --- | --- | --- |
| Evidence core | T-002-01 to T-002-05, with T-002-10 and T-002-11 before T-002-05, then T-025-02 to T-025-11 | Authorized |
| Contracts and parity | T-002-06, T-002-07, T-025-01, T-025-03 | Authorized; no dependency |
| Capture client | T-003, T-004, T-005, T-006 | T-003 has no dependency outside itself. T-004-02 follows T-003-03 and the parsers of T-002-07. Only T-005-04 (draft persistence) needs the evidence core: T-002-05 and T-002-08 |
| Audit pipeline | T-007, then T-008, T-010, T-011 | T-007-02 has no dependency; T-007-01 follows T-002-06; T-007-03 follows T-002-11; T-007-05 follows T-002-05 and T-007-08. T-007-04 and T-007-08 come before the first training loop. T-008-02 waits for the engine record T-008-01 |
| Game import | T-014 | T-014-01 has no dependency; T-014-02 follows T-002-03 |
| Item authoring | Content for milestones M5 and M9 | As soon as T-031-01 to T-031-03 are merged; it is the slowest input to the release and runs beside every later milestone |
| Account | T-037 | T-037-02 has no dependency; T-037-03 follows T-002-02, T-025-08 and the owner's choice in T-037-01 |
| Operations | T-023-02, T-023-04, T-023-05, T-023-08 | T-023-02 has no dependency. T-023-04 follows T-002-02, T-025-08 and T-037-09; T-023-05 follows T-002-05 and T-007-04; T-023-08 follows T-003-01 |

**Longest chain to the release report** (sizes S=1, M=2, L=3; a planning weight, not an estimate of time; computed from the PR-task files):

T-002-06 → T-007-01 → T-007-03 → T-010-01 → T-011-02 → T-011-03 → T-012-02 → T-012-03 → T-016-02 → T-016-06 → T-037-05 → T-037-06 → T-037-07 → T-037-09 → T-023-04 → T-023-10 → T-023-09 → T-024-05.

18 tasks, weight 42. Recomputed after the foundation review of 2026-11-19, which made T-037-09 larger and placed T-023-04 after it. Several chains tie or nearly tie. Work that is not on this chain does not shorten the path by being done early, except the decision records in section 3 and item authoring, which wait on a person and not on code.

**Work-package dependencies and PR-task dependencies.** The task index gates acceptance of a whole work package. A PR task may start when the tasks on its own "Depends on" line are merged, even if its work package's dependencies are not yet accepted. Every cross-package PR-task dependency lies inside the work package's dependencies in the index (checked by the documentation verifier).

## 3. What waits on the owner

A decision record is a PR that contains evidence and a recommendation and no behaviour. Tasks that depend on it do not start until the owner approves it.

| Task | Decision | Blocks | Open question or gate |
| --- | --- | --- | --- |
| T-008-01 | The exact engine build the server runs, its hashes and its licence obligations | T-008-02 onward: every engine-backed feature | Engine provenance gate |
| T-009-01 | Human-move model: artifact, rights, meaning of its output, and whether server inference ships (spike S-02) | T-009-03, which starts only on "ship server inference". The release path does not depend on it | Human-model provenance gate |
| T-027-01 | Tablebase files, probing code, licences and hosting | T-027-02 onward; milestone M8 | Tablebase licence |
| T-031-05 | Whether the candidate CC0 puzzle set is fit to supply tactics and benchmark items, and by what selection rule | Import of that set. No other PR task waits on it; without it tactics and benchmark items come from founder-authored and engine-verified content | Source fitness |
| T-037-01 | Identity implementation | T-037-03 onward | OQ-04, gate G-05 |
| T-023-01 | Hosting, origins, database service, spending ceilings, retention values. It needs the measurements of T-007-07 and T-008-05 first | T-023-03 and, through it, T-023-06 and T-023-09 | OQ-03, gate G-05 |
| T-018-05 | Whether IndexedDB inside the WebView is durable enough on phones, or a SQLite adapter is added behind the same port | The device run T-018-06 | OQ-09 |

Also the owner's: the go-ahead to start each work package; the optional language formatter (T-013-06, open question OQ-05; the loop ships without it); the consent wording for research opt-in (T-036-03, open question OQ-19, after release); the release decision after T-024-05. Keyed judgement items are scored only when their key passes the agreement rule of T-031-03; until then they ship unscored, which needs no decision.

## 4. Evidence runs

These PR tasks measure something and change no behaviour. Their results are recorded under `docs/execution/evidence/` and decide a later step.

| Task | Measures | Decides |
| --- | --- | --- |
| T-002-09 | The command boundary end to end against PostgreSQL: start, draft, commit, replay | Acceptance of T-002 |
| T-007-07 | Admission and audit-plan size | Queue and plan limits; input to T-023-01 |
| T-008-05 | Remote audit latency and capacity (spike S-01) | Engine budgets; input to T-023-01 and T-023-09 |
| T-018-03 | Performance of a long analysis tree against its budget | Acceptance of REQ-UX-04 |
| T-018-06 | The packaged mobile app on devices (spike S-07) | Mobile acceptance T-024-04 |
| T-023-06 | Restore, and erasures reapplied after restore | Release gate; input to T-024-03 |
| T-023-09 | Capacity and recovery on the chosen host | Release gate |
| T-024-02 | Each skill against the release floor | Release gate; a failing skill blocks the release |
| T-024-04 | The loop on supported phones | Release gate |
| T-024-05 | Everything above, in one report | The owner's release decision |
| T-024-06 | Each migration of the release under load on populated data | Release gate |
| T-026-07 | Feedback latency and entry speed of quick items | Acceptance of T-026 |
| T-028-07 | Play-out budgets and reply time | Acceptance of T-028 |
| T-031-07 | Agreement per truth source (check M1); release theme list | Which themes are scored at release; input to T-024-02 |
| T-033-06 | Stability of game measures on a public archive (check M3) | Which measures the dashboard may show |

## 5. Validation of this breakdown

What was checked, on 2026-11-14, by reading and by script. Nothing was built or run beyond the documentation checks.

| Check | Result |
| --- | --- |
| Every work package except T-001 has PR tasks; every PR-task identifier is unique and belongs to its package | Pass |
| Every dependency names an existing PR task; no cycle | Pass |
| No PR task depends on a task in a later milestone | Pass |
| Every cross-package dependency lies inside the package's dependencies in the task index | Pass after the corrections to the index listed below |
| Every requirement in the [traceability table](../REQUIREMENTS_TRACEABILITY.md) is delivered by at least one PR task | Pass. REQ-INGEST-01 is research reference only and has no task, by design |
| Every package a requirement names in the traceability table has a PR task tagged with it | Pass after tagging; the table's task column was widened where a PR task in another package also delivers the requirement |
| Each code task names its files, tests, a done condition and a prohibition | Pass |
| The plan against migrations 0001 to 0008 and `apps/api/src/storage.rs` | Four new findings, F-11 to F-14, in the [change list](../CONTRACT_AND_DATA_CHANGES.md), section 3, each with an owning PR task |

**Index corrections** (work-package dependencies that the PR tasks showed were missing):

| Work package | Added | Because |
| --- | --- | --- |
| T-011 | T-025 | T-011-04 writes the outcome record of T-025-08 |
| T-015 | T-031, T-033 | Personal positions bind verified tasks (T-031-02) and start from computed game facts (T-033-01) |
| T-026 | T-007 | Inline grading completes a sealed audit plan (T-007-02) |
| T-027 | T-031, T-033 | Tablebase items go through the item bank (T-031-02); the exact endgame game measure lands in T-027-06 on top of T-033-02 |
| T-029 | T-031, T-035 | Lessons are items (T-031-01) and are routed by allocation (T-035-02) |
| T-030 | T-016 | Recall scheduling reads the review projection (T-016-04) |
| T-034 | T-036 | The dashboard shows time from the activity log (T-036-01) |

**Ownership moved** so that no PR needs a later one to be valid: the pool-exclusion guard of DC-06 lands with the item bank (T-031-04) and benchmark forms stay in T-032-02; the item statistics projection DC-13 moves to T-016-07, after release; the exact endgame measure moves from T-033 to T-027-06, because T-033 is built before the tablebase adapter; the game-import screen is T-017-04; the web API port is owned by T-002-08 and the shell task no longer creates one; the sign-up offer after calibration is T-037-08.

### Review of 2026-11-16

A review of the first revision found seven defects. All seven were confirmed against the product decisions and migrations 0001 to 0008, and were corrected. An audit of every PR task for dependencies that were used but not declared followed.

| Finding | Correction | PR tasks |
| --- | --- | --- |
| Ghost pieces were drawn in every mode | Visual assistance is a field of the assistance policy with one value per mode; Strict shows registration confirmation only (F-19) | T-004-05, T-004-04, T-006-01 |
| A practice play-out's first sealed attempt resolved the run, so no retry could be stored | Sealing an attempt and resolving a run are separate; practice resolves at success or at the retry limit (F-15) | T-026-02, T-026-03, T-028-03, T-028-04 |
| Progression figures could show a benchmark result before the session closed | Projections read published outcomes only; closing a session publishes them; the capture test polls the progression read (F-16) | T-016-01, T-032-04, T-032-05, T-034-02 |
| "Open block or session" also held back feedback in ordinary practice sessions | Only a deferred-review session is a barrier; the terms are defined in the PR-task rules and tested | T-026-03, T-012-04, T-017-01 |
| Lesson examples were outside benchmark isolation and exposure tracking | Lesson positions are stored by key and guarded against the benchmark pool in both directions; serving a lesson records example exposures (F-17) | T-025-09, T-029-05, T-029-02 |
| A draft version did not withdraw the earlier validated version | New runs start only on an item's current version, by a database trigger (F-18) | T-025-10, T-031-06, T-032-02, T-035-02 |
| Three declared prerequisites omitted work they consume | Added, with every other omission the audit found | T-025-02, T-025-06, T-023-06 |

**Dependency audit.** Each check was run by script over all PR-task files, and the hits were read and resolved by hand.

| Check | Result |
| --- | --- |
| A file that two tasks create or change has one task that all the others depend on | Pass after corrections: the API port is owned by T-002-08; the review projection and route by T-012-04 |
| A task that uses a shared seam (settings, receipts and scope, outcome record, resolution writer, exposure, current version, inline attempt, published outcomes, activity, sessions) depends on the task that owns it | Pass after corrections |
| A route, table, function or type named by two tasks has one task that all the others depend on | Pass |
| A task that adds a screen depends on the shell (T-003-01); one that calls the server depends on the API port (T-002-08) | Pass after corrections |
| A task named in another task's text is on its "Depends on" line, or follows it | Pass; the three remaining mentions point forward and are information only |
| No dependency cycle among PR tasks or among work packages; no task depends on a later milestone | Pass |

In total, 111 dependencies were added to tasks that already existed, and none was removed.

**Tasks added or moved.** T-004-05 (visual assistance), T-025-10 (current version), T-025-11 (resolution writer), T-029-05 (lesson positions), T-016-08 (positions the player keeps), T-017-07 (archive read route) and T-023-10 (total engine budget) are new, each split out so that one pull request has one concern. The migration rehearsal moved from T-023-07 to T-024-06, because it has to run after every migration exists; T-023-07 is not used.

**Index corrections of this review:**

| Work package | Added | Because |
| --- | --- | --- |
| T-018 | T-034 | The responsive matrix of T-018-01 covers the dashboard screen |
| T-019 | T-027 | Endgame anchor detectors are checked against the tablebase |
| T-021 | T-023 | Sync batches fall under the request limits of T-023-04 |
| T-022 | T-029 | An assignment can name a lesson |
| T-023 | T-028, T-037 | The engine budget covers play-out replies; the restore rehearsal reapplies erasures |
| T-026 | T-012 | The immediate review view joins the stage-safe projection of T-012-04 |
| T-029 | T-036 | A lesson view writes an activity event |
| T-030 | T-031 | Recall items are admitted through the item bank and its pool guard |
| T-032 | T-016 | Closing a session publishes outcomes; the capture test reads progression |
| T-033 | T-025 | Analysis budgets are versioned settings |
| T-036 | T-003 | The research consent screen, after release, is part of settings |
| T-037 | T-017 | Account screens extend the home screen and the calibration end screen |

### Second review of 2026-11-16

A review of the revised breakdown (commit `1e7f7e8`) reported eleven findings, each a contradiction or a missing contract in the plan and none a defect in running code. All eleven were confirmed against the task files, the exercise model, the telemetry definitions and migrations 0001 to 0008, and were corrected. The [report](evidence/2026-11-16-pr-1-review/report.md) is kept as written.

| Finding | Correction | PR tasks |
| --- | --- | --- |
| R01. Private exercise content was outside export and erasure | An item has an optional owner; the registry classifies every table; erasure deletes private verification records, versions, items and positions in that order (F-21) | T-025-04, T-037-06, T-037-07 |
| R02. Boards inside a lesson's lines were outside benchmark isolation and exposure | Every board of the worked and contrasting lines is a lesson position (F-17) | T-029-01, T-029-05, T-029-02, T-029-04 |
| R03. The outcome record could not feed fault-family rates | It carries a status per fault family, supplied by every grader; a fault-family projection reads it (F-22) | T-025-01, T-025-08, T-010-02, T-011-03, T-011-04, T-026-01, T-028-03, T-016-02 |
| R04. Flat evidence counts lost first exposure and difficulty | Evidence rows are keyed by exposure and difficulty band and count the first submission of each run (F-24) | T-016-01, T-016-03 |
| R05. The client had no public description of the question and choices | A stored prompt, apart from the key, and one run start view for every route (F-23) | T-025-01, T-025-04, T-025-05, T-026-04, T-026-06, T-031-01 |
| R06. One-ply entry could not give the key reply of exemplar 1 | Answer kind "move and reply": one line of one or two moves (F-23) | T-025-01, T-026-01, T-026-06 |
| R07. Repertoire recall could never start | Recall also selects positions never practised; the schedule starts with the first outcome (F-27) | T-030-03, T-016-04 |
| R08. Declining to attach a guest history left two credentials and no usable route | A named pending state with three choices; keeping the history apart parks the guest credential (F-25) | T-037-03, T-037-04, T-037-09, T-037-08 |
| R09. A benchmark recorded every item as shown when the session opened | The session row reserves the form; a run is created when its item is served (F-26) | T-032-03, T-032-04, T-032-05 |
| R10. Mining promised a scored accept-set that the admission rule refuses | One admit function by truth-source type; a mined accept-set stays unscored (F-28) | T-031-03, T-015-03 |
| R11. Three tasks used work they did not depend on | Added | T-011-02, T-028-07, T-037-07 |

**Found while correcting, same kinds of defect.**

| Finding | Correction | PR tasks |
| --- | --- | --- |
| A staged run's first outcome changed a progression row named by skill and theme while the run was still in its self-check | A run's outcomes are published when it is resolved; before that it changes only the unresolved count (F-24) | T-016-01, T-016-02, T-016-06 |
| Repertoire recall needed a validated version, and the admission rule had no case for it | The admit function admits a repertoire version on the player's own stored move, for a private item only (F-28) | T-031-03, T-030-03 |
| The resolution metrics read blind-check events without depending on the task that writes them | Dependency added | T-016-02 |
| The tablebase keying task is tested with the key grader and did not depend on it | Dependency added; T-027 now depends on T-026 in the index | T-027-05 |
| With runs created when served, a member withdrawn during a session cannot start | The `next` command answers "form retired" and the session closes as abandoned | T-032-04 |
| Signing a browser into another account could have led its guest history into that account | Sign-in completion is bound to the browser that began it | T-037-03 |

One task is new, T-037-09 (keeping a guest history apart), split out so that sign-in stays one concern. Six dependencies were added to existing tasks and none was removed. The audit of named artifacts was repeated over prose as well as identifiers: each type, table, function, file and named part (facts, registry, opponent, grader, schedule, prompt) was traced to the task that produces it.

**Why the checks stayed green.** The verifier proves that references resolve, that the graph is acyclic and that requirements are tagged. It cannot prove that a schema carries the information a later task needs, or that prose naming an artifact implies its producer. Those were found by reading, and are now stated in the task text and its tests.

### Owner decisions of 2026-11-16

The second review left four choices to the owner. Each was decided and is recorded in the [product decisions](../PRODUCT_DECISIONS.md); how each is built is in the [change list](../CONTRACT_AND_DATA_CHANGES.md), section 6.

| Question | Decision | Effect on the plan | PR tasks |
| --- | --- | --- | --- |
| A mined position with several sound moves | Approved: unscored. Scoring on engine verification alone is not ruled out once validated | No change to the rule; the later option is stated | T-031-03, T-015-03 |
| A declined guest history | Approved: kept separate, deleted only on explicit request, identities never mixed | An erasure route for the set-aside guest; tests that neither identity reads the other | T-037-09, T-037-08 |
| What counts as shown | Revised: every position actually displayed, including boards inside solution lines; not a hidden or merely stored one | A board is an exposure when the server releases it to the client to be drawn. One function records it; every learner view states its boards. A benchmark result uses first-exposure members only | T-025-09, T-012-04, T-012-06, T-026-02, T-026-03, T-013-02, T-028-02, T-030-01, T-030-02, T-029-02, T-032-04, T-032-05 |
| First-attempt figures | Approved on conditions: preserved at once; no bias from pending or abandoned runs; counts shown | Storage at the attempt, publication at resolution; a run idle past a limit is closed as abandoned and counted with its first attempt; pending and abandoned counts beside every figure | T-025-07, T-012-08, T-016-01, T-016-02, T-016-03, T-016-06, T-034-02, T-034-03 |

Checked before finalizing. Exposure: against the held-out rule of the [measurement specification](../MEASUREMENT_AND_PROGRESS.md), which is unchanged for start positions and lesson boards and is now extended per player; against form issuing, which already refuses a form with an exposed member; and for a member met after its session opened, which is served as a repeat and left out of the figures. Abandonment: against the resolution table and guard of migrations 0001 and 0007, where an abandoned run has a first submission and no final audit, like a give-up after a commit; and against the telemetry definitions, which count the first attempt once and report unresolved runs.

One task is new, T-012-08 (closing abandoned runs). Eight dependencies were added to existing tasks, seven of them on the exposure task.

**Not established by this document.** That each task is the right size in practice; any estimate of time; that the engineering selections E-01 to E-28 in the [PR-task rules](slices/README.md) survive implementation (each is tested by the first task that uses it); licences, capacity, cost and device behaviour, which the decision records and evidence runs above exist to settle. The tasks of milestone M13 are sized for planning and must be reviewed against the released code.

### Foundation review of 2026-11-19

A review of `f26a9f0` and its validation found two defects in the foundation and six gaps in the PR tasks. The [correction plan](evidence/2026-11-19-foundation-review/correction-plan.md) states each one and the reviewer's revisions. The owner approved the plan and these PR-task changes on 2026-11-19. The approval does not cover the change list, the specification, code or migrations.

| Finding | Correction | PR tasks |
| --- | --- | --- |
| R01 Accepted legality fields can contradict the replay | Shared derivation; server facts stored beside every submission; strict matching from `2.1.0`; replay of an accepted submission before validation | T-002-10, T-002-11, T-002-05, T-004-01, T-004-02, T-004-04, T-007-03, T-025-02, T-025-06 |
| R02 Ineffective en-passant square breaks history replay | Canonical FEN in replay; narrow `2.0.0` exception in the [PR-task rules](slices/README.md), section 4 | T-002-10 |
| R03 Finalization and a revision can deadlock | Run lock first in `finish_audit`; whole-transaction retry; run-stage hook and ended-job reconciliation in T-007; every job end, an exhausted lease included, calls the hook in its own transaction, and the hook's steps are added, never replaced | T-007-04, T-007-08, T-007-06, T-011-04, T-012-02, T-032-04 |
| R04 Job routes and admission depend on the audit during the blind check | Reserved admission for the blind revision; fixed job, cancel and recover responses; Attempt 1's job never cancelled by the learner; job endings only through the classifier | T-007-05, T-012-02, T-012-03, T-012-04, T-012-07 |
| R05 A wrong legal reply blocks the repair | One verification per attempt; receipt read carries the repair | T-002-06, T-013-03, T-013-07 |
| R06 Set-aside guest history lost at credential expiry | Retention hold on the history; a scoped, expiring parked credential replaces the guest secret; a fresh guest credential on sign-out; both handoffs can be repeated after a lost response | T-037-02, T-037-08, T-037-09, T-023-04 |
| R07 Estimates and allocation ignore justification | Separate justification estimate and deep-analysis need | T-016-03, T-035-01 |
| R08 Benchmark complete without enough assessed evidence | Per-skill assessed share; bounded recovery started with the failure; result written only when every member's outcome is final; `NOT_ASSESSED` only when no assessment can arrive | T-011-04, T-032-04, T-032-05 |
| Give-up while the first audit runs (owner's decision of 2026-11-19) | The first-attempt assessment stays pending; a late baseline is counted once in every first-attempt figure, a late failure is `NOT_ASSESSED`; a run is unresolved from its first accepted submission, and a give-up before any submission is never pending | T-011-04, T-012-05, T-016-01, T-016-03 |

Three tasks are new: T-002-10, T-002-11 and T-007-08. Fifteen dependencies were added to existing tasks and none was removed; the last two, and the R04, R06 and R08 refinements, came from the review of PR #2. Its second review, at `41d4fb7`, added no dependency; it made T-007-08 and T-011-04 larger and changed T-012-02, T-016-01, T-016-02, T-032-04, T-037-08 and T-037-09. R03 and R04 stay prerequisites of the first training loop whatever their severity.

## 6. PR tasks by milestone

Listed in an order that respects every dependency. S, M, L are relative sizes.

### Milestone M1: Evidence core and the contract step

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-002-01](slices/T-002.md) | HTTP foundation: errors, limits and module layout | — | code | S |
| [T-002-02](slices/T-002.md) | Guest credential transport and the principal extractor | T-002-01 | code | M |
| [T-002-03](slices/T-002.md) | Command receipts and the start-run command | T-002-02 | code | M |
| [T-002-04](slices/T-002.md) | Draft save and load with command deduplication | T-002-03 | code | M |
| [T-002-10](slices/T-002.md) | Canonical FEN and derived legality facts | — | code | M |
| [T-002-11](slices/T-002.md) | Legality facts stored at acceptance, after the replay check | T-002-10 | code | M |
| [T-002-05](slices/T-002.md) | Commit endpoint with the expected previous submission | T-002-03, T-002-11 | code | M |
| [T-002-06](slices/T-002.md) | Typed audit, assistance, challenge and resolution contracts in Rust | — | code | L |
| [T-002-07](slices/T-002.md) | Capture parity across native, WASM and TypeScript | — | code | M |
| [T-002-08](slices/T-002.md) | Web API port, guest bootstrap and local draft repository | T-002-04, T-002-07, T-002-05 | code | M |
| [T-002-09](slices/T-002.md) | Acceptance run for the command boundary | T-002-05, T-002-06, T-002-08 | evidence run | S |
| [T-025-01](slices/T-025.md) | Six-skill shapes in the executable specification, with the twelve exemplars | — | code | L |
| [T-025-03](slices/T-025.md) | Normalized position key | — | code | S |
| [T-025-04](slices/T-025.md) | Items, exercise metadata and the position key in the database | T-025-01, T-025-03, T-002-03 | code | M |
| [T-025-05](slices/T-025.md) | Run context on the run | T-025-04, T-002-03 | code | M |
| [T-025-07](slices/T-025.md) | Resolution outcomes for items that close at one submission | T-025-01, T-025-05 | code | M |
| [T-025-08](slices/T-025.md) | Settings versions and the outcome record | T-025-05, T-025-07 | code | M |
| [T-025-11](slices/T-025.md) | Resolution writer | T-025-07 | code | S |
| [T-025-09](slices/T-025.md) | Exposure records: every board shown to a player | T-025-05, T-002-05 | code | M |
| [T-025-10](slices/T-025.md) | Current exercise version and withdrawal | T-025-05 | code | S |
| [T-025-02](slices/T-025.md) | Snapshot schema 2.1.0 in the Rust contracts | T-025-01, T-002-07, T-002-10 | code | M |
| [T-025-06](slices/T-025.md) | Accept schema 2.1.0 in stored submissions | T-025-02, T-025-04, T-002-11 | code | S |

### Milestone M2: Capture client

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-003-01](slices/T-003.md) | App shell, route table and design tokens | — | code | M |
| [T-003-02](slices/T-003.md) | Board renderer behind a port, with the original piece sets | T-003-01 | code | M |
| [T-003-03](slices/T-003.md) | Pointer, touch and keyboard input with cancel paths | T-003-02 | code | M |
| [T-003-04](slices/T-003.md) | Sound and haptic preferences | T-003-03 | code | S |
| [T-004-01](slices/T-004.md) | Legal-move queries in the chess domain | T-002-10 | code | M |
| [T-004-02](slices/T-004.md) | Mental branch state over a fixed root | T-004-01, T-003-03, T-002-07 | code | M |
| [T-004-05](slices/T-004.md) | Visual assistance per mode | T-004-02 | code | S |
| [T-004-03](slices/T-004.md) | Assisted entry: Guided and Standard | T-004-02, T-004-05 | code | M |
| [T-004-04](slices/T-004.md) | Strict entry: explicit coordinates, relaxed recording | T-004-02, T-004-05 | code | M |
| [T-005-01](slices/T-005.md) | Tree operations: explore, fork, prune, switch | T-004-02 | code | M |
| [T-005-02](slices/T-005.md) | Tree navigator | T-005-01 | code | M |
| [T-005-03](slices/T-005.md) | Declared leaf evaluations and backup tags | T-005-01 | code | S |
| [T-005-04](slices/T-005.md) | Candidates, committed candidate and the commit flow | T-005-01, T-002-05, T-002-08 | code | M |
| [T-006-01](slices/T-006.md) | Assistance policy matrix from the contracts | T-005-04, T-004-05 | code | S |
| [T-006-02](slices/T-006.md) | Checkpoints: declare, store, verify in Guided only | T-006-01 | code | M |
| [T-006-03](slices/T-006.md) | Mode fixed per run, linked-run restart, pre-commit reminder | T-006-01 | code | S |

### Milestone M3: Audit pipeline

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-007-01](slices/T-007.md) | Worker packet contracts in Rust | T-002-06 | code | M |
| [T-007-02](slices/T-007.md) | Sealed work plan | — | code | M |
| [T-007-03](slices/T-007.md) | Coverage planner | T-007-01, T-007-02, T-002-11 | code | L |
| [T-007-04](slices/T-007.md) | Worker supervisor with an evaluator port | T-007-03 | code | L |
| [T-007-08](slices/T-007.md) | Run-stage hook for ended jobs, and reconciliation | T-007-04 | code | L |
| [T-007-05](slices/T-007.md) | Progress and cancel routes | T-002-05, T-007-08 | code | S |
| [T-007-06](slices/T-007.md) | Recovery jobs and the recoverable-error state | T-007-04, T-007-05 | code | M |
| [T-007-07](slices/T-007.md) | Admission and plan-size measurement | T-007-04 | evidence run | S |
| [T-008-01](slices/T-008.md) | Engine artifact manifest and verification | — | decision record | S |
| [T-008-02](slices/T-008.md) | UCI process adapter | T-008-01 | code | L |
| [T-008-03](slices/T-008.md) | Score normalization, terminal precedence and partial results | T-008-02, T-007-01 | code | M |
| [T-008-04](slices/T-008.md) | Objective evaluator behind the port, with a position cache | T-008-03, T-007-04 | code | M |
| [T-008-05](slices/T-008.md) | Remote audit latency and capacity (spike S-01) | T-008-04, T-007-07 | evidence run | S |
| [T-009-01](slices/T-009.md) | Decision record: model artifact, rights and semantics (spike S-02) | — | decision record | M |
| [T-009-02](slices/T-009.md) | Human-policy request contract and port, with explicit unavailability | T-007-01, T-007-04 | code | M |
| [T-009-03](slices/T-009.md) | Inference adapter and golden fixtures (gated) | T-009-01, T-009-02 | code | L |
| [T-010-01](slices/T-010.md) | Symbolic facts from a snapshot and its objective results | T-007-03, T-008-03 | code | M |
| [T-010-02](slices/T-010.md) | Detector framework | T-010-01, T-002-05 | code | M |
| [T-010-03](slices/T-010.md) | Board-update detectors | T-010-02 | code | M |
| [T-010-04](slices/T-010.md) | Forcing-reply detectors | T-010-02 | code | M |
| [T-010-05](slices/T-010.md) | Candidate detectors | T-010-02 | code | M |
| [T-011-01](slices/T-011.md) | Rubric types and validation in Rust | T-002-06 | code | M |
| [T-011-02](slices/T-011.md) | Scoring engine | T-011-01, T-010-01 | code | L |
| [T-011-03](slices/T-011.md) | Completeness gate and audit finalization | T-011-02, T-010-02, T-009-02, T-007-04 | code | M |
| [T-011-04](slices/T-011.md) | Outcome record for rubric items: decision beside justification | T-011-03, T-025-08, T-007-06, T-025-11 | code | M |

### Milestone M4: Discovery loop — private milestone A

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-012-01](slices/T-012.md) | Review events, blind-check link and the blind-check state | T-002-05 | code | M |
| [T-012-02](slices/T-012.md) | Review controller: classify a run from stored evidence | T-012-01, T-011-03, T-025-11, T-007-08 | code | L |
| [T-012-03](slices/T-012.md) | Blind self-check commands | T-012-02, T-025-05, T-007-05, T-007-06 | code | M |
| [T-012-04](slices/T-012.md) | Stage-safe learner projections and the review read | T-012-02, T-012-03, T-025-09 | code | L |
| [T-012-05](slices/T-012.md) | Give-up and solution authorization | T-012-02, T-012-04 | code | M |
| [T-012-06](slices/T-012.md) | Receipt route behind resolution and barrier | T-012-04 | code | S |
| [T-012-07](slices/T-012.md) | Review screens: blind check, self-check, receipt | T-012-03, T-012-04, T-012-05, T-012-06, T-006-03, T-007-05, T-007-06, T-002-08 | code | L |
| [T-012-08](slices/T-012.md) | Closing runs the player abandoned | T-012-02, T-025-08, T-025-11 | code | S |
| [T-013-01](slices/T-013.md) | Help request and pinpoint authorization | T-012-04 | code | M |
| [T-013-02](slices/T-013.md) | Challenges and move entry | T-013-01, T-025-08, T-025-09 | code | M |
| [T-013-03](slices/T-013.md) | Challenge verification and resolution through challenges | T-013-02, T-008-04, T-012-06 | code | L |
| [T-013-04](slices/T-013.md) | Geometric hint tier | T-013-01 | code | S |
| [T-013-05](slices/T-013.md) | Local feedback templates from verified facts | T-013-01 | code | M |
| [T-013-06](slices/T-013.md) | Optional language formatter port (gated) | T-013-05 | code | M |
| [T-013-07](slices/T-013.md) | Sparring screen | T-013-02, T-013-03, T-013-04, T-013-05, T-012-07 | code | M |

### Milestone M5: Quick items, item bank and activity log

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-031-01](slices/T-031.md) | Item file format and importer | T-025-04, T-025-10 | code | M |
| [T-031-04](slices/T-031.md) | One pool for life, and no shared position between pools | T-031-01 | code | S |
| [T-031-02](slices/T-031.md) | Verification records and the engine verification job | T-031-01, T-008-04, T-025-08 | code | L |
| [T-031-03](slices/T-031.md) | Agreement rule and scoring eligibility | T-031-02 | code | M |
| [T-026-01](slices/T-026.md) | Key grader | T-025-02, T-025-04 | code | M |
| [T-026-02](slices/T-026.md) | Inline acceptance for immediate items | T-026-01, T-025-06, T-025-07, T-025-08, T-002-05, T-007-02, T-025-11, T-025-09 | code | L |
| [T-026-03](slices/T-026.md) | Immediate review view and its disclosure rule | T-026-02, T-012-04 | code | M |
| [T-026-04](slices/T-026.md) | Reason choice, closed answers and the free-text reason | T-026-02 | code | M |
| [T-026-06](slices/T-026.md) | Quick-item screen | T-026-03, T-026-04, T-006-01 | code | L |
| [T-036-01](slices/T-036.md) | Activity log | T-025-08, T-025-09, T-025-11 | code | M |
| [T-031-07](slices/T-031.md) | Release theme list and the agreement report (check M1) | T-031-03 | evidence run | S |
| [T-036-02](slices/T-036.md) | Changing a setting creates a version | T-025-08 | code | S |
| [T-026-05](slices/T-026.md) | Response-time bounds and per-player rate | T-026-02, T-025-09 | code | S |
| [T-026-07](slices/T-026.md) | Latency and entry-speed measurement | T-026-05, T-026-06 | evidence run | S |
| [T-031-05](slices/T-031.md) | Decision record: fitness of the public puzzle set | T-031-02 | decision record | M |
| [T-031-06](slices/T-031.md) | Re-verification after an engine change, and withdrawal | T-031-03, T-025-10 | code | M |

### Milestone M6: Games, benchmarks, progression and allocation

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-014-01](slices/T-014.md) | Game normalization with bounds | — | code | M |
| [T-014-02](slices/T-014.md) | Import job lifecycle | T-002-03, T-014-01 | code | M |
| [T-014-03](slices/T-014.md) | Shared provider cooldown and rate handling | T-014-02 | code | S |
| [T-014-04](slices/T-014.md) | Lichess source | T-014-01, T-014-03 | code | M |
| [T-014-05](slices/T-014.md) | Chess.com source | T-014-01, T-014-03 | code | M |
| [T-014-06](slices/T-014.md) | Game revisions and incremental fetch | T-014-04, T-014-05 | code | M |
| [T-033-01](slices/T-033.md) | Game analysis jobs under a budget | T-008-04, T-014-02, T-025-08 | code | L |
| [T-015-01](slices/T-015.md) | Decision-turn candidates from computed facts | T-033-01, T-014-01 | code | M |
| [T-015-02](slices/T-015.md) | Personal positions with source link and deduplication | T-015-01, T-025-04, T-031-04, T-014-06 | code | M |
| [T-015-03](slices/T-015.md) | Suitability: bind a verified task or stay unassessed | T-015-02, T-031-02, T-031-03 | code | M |
| [T-015-04](slices/T-015.md) | Personal queue read | T-015-03 | code | S |
| [T-016-01](slices/T-016.md) | Evidence projection per skill, theme and depth | T-025-08, T-025-11 | code | L |
| [T-016-02](slices/T-016.md) | First-attempt and repair metrics per mode | T-016-01, T-012-02, T-025-11, T-012-03 | code | M |
| [T-016-03](slices/T-016.md) | Provisional difficulty-aware estimate | T-016-01 | code | M |
| [T-016-04](slices/T-016.md) | Review scheduling: retention, transfer and maintenance | T-016-01, T-025-09, T-025-10 | code | M |
| [T-016-05](slices/T-016.md) | Goals and weekly consistency | T-002-03 | code | M |
| [T-016-06](slices/T-016.md) | Progression read route | T-016-02, T-016-03, T-016-04, T-016-05 | code | M |
| [T-016-08](slices/T-016.md) | Positions the player keeps | T-016-04, T-012-07, T-025-10 | code | M |
| [T-035-01](slices/T-035.md) | Allocation engine | T-016-06, T-025-08 | code | M |
| [T-035-02](slices/T-035.md) | Session plan with reasons | T-035-01, T-016-04, T-025-10 | code | M |
| [T-032-01](slices/T-032.md) | Deferred-review session | T-025-05 | code | M |
| [T-032-02](slices/T-032.md) | Benchmark forms and membership | T-032-01, T-031-04, T-025-10 | code | M |
| [T-032-03](slices/T-032.md) | Issuing a form | T-032-02, T-025-09, T-025-08 | code | M |
| [T-035-03](slices/T-035.md) | Player override | T-035-02 | code | S |
| [T-032-04](slices/T-032.md) | Benchmark items behind the barrier | T-032-03, T-026-02, T-016-06, T-012-06, T-007-06, T-011-04 | code | M |
| [T-032-05](slices/T-032.md) | Close, abandonment and the benchmark baseline | T-032-04, T-016-01 | code | M |
| [T-032-06](slices/T-032.md) | Re-test eligibility, like conditions and labels | T-032-05 | code | S |
| [T-032-07](slices/T-032.md) | Benchmark screens | T-032-06, T-026-06 | code | M |
| [T-033-02](slices/T-033.md) | Measures per game | T-033-01 | code | L |
| [T-033-03](slices/T-033.md) | Game baseline by a fixed rule | T-033-02 | code | M |
| [T-033-05](slices/T-033.md) | Measures and baseline read routes | T-033-03 | code | S |
| [T-034-01](slices/T-034.md) | Reliable-change module | T-025-08 | code | M |
| [T-034-02](slices/T-034.md) | Progress summary route | T-034-01, T-016-06, T-032-06, T-033-05, T-036-01 | code | M |
| [T-034-03](slices/T-034.md) | Dashboard screen | T-034-02, T-003-01, T-002-08 | code | M |
| [T-033-04](slices/T-033.md) | Configuration versions and recomputation | T-033-03 | code | M |
| [T-033-06](slices/T-033.md) | Stability of the measures (check M3) | T-033-02 | evidence run | S |

### Milestone M7: Daily practice — private milestone B

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-017-01](slices/T-017.md) | Practice session parent and ordered membership | T-035-02, T-026-03, T-012-06 | code | M |
| [T-017-02](slices/T-017.md) | Calibration | T-017-01, T-016-03, T-032-03, T-026-06, T-012-07 | code | M |
| [T-017-03](slices/T-017.md) | Training home with reasons | T-017-01, T-035-03, T-016-06, T-003-01, T-002-08 | code | L |
| [T-017-07](slices/T-017.md) | Archive read route | T-012-06 | code | S |
| [T-017-04](slices/T-017.md) | Game import, personal queue and archive screens | T-015-04, T-014-02, T-017-01, T-017-07, T-002-08, T-003-01 | code | M |
| [T-017-05](slices/T-017.md) | Session summary and best-line replay | T-017-01, T-012-06, T-012-07 | code | M |
| [T-017-06](slices/T-017.md) | Goals, streak and the benchmark-baseline offer | T-017-02, T-016-05, T-032-07 | code | M |
| [T-018-01](slices/T-018.md) | Layouts at reference, small and zoomed viewports | T-017-03, T-026-06, T-012-07, T-034-03 | code | M |
| [T-018-02](slices/T-018.md) | Keyboard, screen reader and reduced motion | T-018-01 | code | M |
| [T-018-03](slices/T-018.md) | Long-tree performance budget | T-005-02 | evidence run | S |
| [T-018-04](slices/T-018.md) | Mobile shell: origin, credential, insets, haptics, lifecycle | T-002-08, T-003-04 | code | L |
| [T-018-05](slices/T-018.md) | Mobile local persistence: evidence and decision | T-018-04 | decision record | M |
| [T-018-06](slices/T-018.md) | Device evidence run (spike S-07) | T-018-01, T-018-05 | evidence run | M |

### Milestone M8: Endgames — private milestone C

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-027-01](slices/T-027.md) | Decision record: tables, probing code, licences and hosting | — | decision record | M |
| [T-027-02](slices/T-027.md) | Table manifest and checksum-verified loader | T-027-01 | code | M |
| [T-027-03](slices/T-027.md) | Probe adapter with the fifty-move counter | T-027-02 | code | L |
| [T-028-01](slices/T-028.md) | Play-out working state and the start command | T-025-05, T-027-03 | code | M |
| [T-028-02](slices/T-028.md) | Move command with a stored reply | T-028-01, T-025-08, T-025-09 | code | L |
| [T-028-03](slices/T-028.md) | Ending rules and sealing as a submission | T-028-02, T-025-06, T-026-02 | code | L |
| [T-028-06](slices/T-028.md) | Engine opponent with value bands | T-028-03, T-008-04 | code | M |
| [T-028-07](slices/T-028.md) | Budgets and reply-time measurement | T-028-02, T-028-06 | evidence run | S |
| [T-028-04](slices/T-028.md) | Practice behaviour: stop, say so, retry | T-028-03, T-026-03 | code | M |
| [T-028-05](slices/T-028.md) | Assessment behaviour: uninterrupted | T-028-03, T-025-11 | code | S |
| [T-028-08](slices/T-028.md) | Play-out screen | T-028-04, T-028-05, T-004-03, T-002-08 | code | M |
| [T-027-04](slices/T-027.md) | Theoretical-position fixtures | T-027-03 | code | S |
| [T-027-05](slices/T-027.md) | Tablebase-keyed items in the importer | T-027-03, T-031-02, T-026-01 | code | M |
| [T-027-06](slices/T-027.md) | Exact endgame results in game measures | T-027-03, T-033-02 | code | S |

### Milestone M9: Lessons, positional play and strategy — private milestone D

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-029-01](slices/T-029.md) | Lesson record and file format | T-031-01 | code | M |
| [T-029-05](slices/T-029.md) | Lesson positions and benchmark isolation | T-029-01, T-031-04 | code | S |
| [T-029-02](slices/T-029.md) | Serving a lesson | T-029-01, T-026-03, T-025-09, T-036-01, T-016-01, T-029-05 | code | M |
| [T-029-03](slices/T-029.md) | Routing by what the player knows | T-029-02, T-016-06, T-035-02 | code | M |
| [T-029-04](slices/T-029.md) | Lesson screens | T-029-02, T-029-03, T-026-06 | code | M |

### Milestone M10: Openings

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-030-01](slices/T-030.md) | Repertoire lines | T-002-03, T-025-08, T-025-09 | code | M |
| [T-030-02](slices/T-030.md) | Bounded entry and proposals from games | T-030-01, T-014-01, T-025-09 | code | M |
| [T-030-03](slices/T-030.md) | Recall items graded against the repertoire | T-030-01, T-026-02, T-016-04, T-031-03, T-031-04 | code | M |
| [T-030-06](slices/T-030.md) | Repertoire and recall screens | T-030-02, T-030-03, T-026-06 | code | M |
| [T-030-04](slices/T-030.md) | Soundness of an off-repertoire move, checked later | T-030-03, T-008-04, T-033-01, T-012-06 | code | S |
| [T-030-05](slices/T-030.md) | Depth before departure in game measures | T-030-01, T-033-02 | code | S |

### Milestone M11: Account, export and erasure

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-037-01](slices/T-037.md) | Decision record: identity implementation | — | decision record | M |
| [T-037-02](slices/T-037.md) | Account, auth-subject and claim-link schema | — | code | M |
| [T-037-03](slices/T-037.md) | Sign-in, sessions and their protections | T-037-01, T-037-02, T-002-02, T-025-08 | code | L |
| [T-037-04](slices/T-037.md) | Claiming a guest history | T-037-03 | code | M |
| [T-037-05](slices/T-037.md) | Reading across claimed principals | T-037-04, T-025-09, T-016-06, T-036-01 | code | M |
| [T-037-06](slices/T-037.md) | Export archive | T-037-05 | code | L |
| [T-037-07](slices/T-037.md) | Erasure | T-037-05, T-037-06 | code | L |
| [T-037-09](slices/T-037.md) | Keeping a guest history apart after sign-in | T-037-03, T-037-04, T-037-07 | code | L |
| [T-037-08](slices/T-037.md) | Account screens and the guest notice | T-037-04, T-037-06, T-037-07, T-017-02, T-017-03, T-002-08, T-003-04, T-037-09 | code | M |

### Milestone M12: Release readiness

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-023-04](slices/T-023.md) | Abuse limits: guest creation and request rate | T-002-02, T-025-08, T-037-09 | code | M |
| [T-023-01](slices/T-023.md) | Decision record: hosting, origin, database and budgets | T-007-07, T-008-05 | decision record | M |
| [T-023-02](slices/T-023.md) | Database roles and function hardening | — | code | L |
| [T-023-03](slices/T-023.md) | Deployment configuration, secrets and security headers | T-023-01 | code | M |
| [T-023-05](slices/T-023.md) | Structured, redacted logs and metrics | T-002-05, T-007-04 | code | M |
| [T-023-06](slices/T-023.md) | Backup, restore and tombstones after restore | T-023-02, T-023-03, T-037-07 | evidence run | M |
| [T-023-08](slices/T-023.md) | Licence notices and asset manifest | T-003-01 | code | S |
| [T-023-10](slices/T-023.md) | Total engine budget across features | T-023-04, T-008-04, T-033-01, T-028-07, T-031-02 | code | M |
| [T-023-09](slices/T-023.md) | Capacity and recovery under load | T-023-03, T-023-04, T-008-05, T-023-10 | evidence run | M |
| [T-024-01](slices/T-024.md) | Core-loop composition suite | T-013-07, T-017-05, T-026-06, T-017-02 | code | M |
| [T-024-02](slices/T-024.md) | Six-skill release-floor audit | T-028-08, T-029-04, T-030-06, T-032-07, T-031-07 | evidence run | M |
| [T-024-03](slices/T-024.md) | Account, export and erasure across devices | T-037-08, T-023-06 | code | S |
| [T-024-04](slices/T-024.md) | Mobile acceptance on supported devices | T-018-06, T-024-01 | evidence run | M |
| [T-024-06](slices/T-024.md) | Online migration rehearsal on populated data | T-023-02, T-023-10, T-024-01, T-024-02, T-024-03 | evidence run | M |
| [T-024-05](slices/T-024.md) | Release evidence report and gate review | T-024-02, T-024-03, T-024-04, T-023-09, T-034-03, T-035-03, T-036-02, T-024-06, T-023-08, T-023-05 | evidence run | S |

### Milestone M13: After the first public release

| PR task | Title | Depends on | Kind | Size |
| --- | --- | --- | --- | --- |
| [T-016-07](slices/T-016.md) | Item statistics projection (gated) | T-016-01 | code | S |
| [T-019-01](slices/T-019.md) | Block clock on the deferred-review session | T-032-05 | code | M |
| [T-019-02](slices/T-019.md) | Question drill binding and grading | T-011-02 | code | M |
| [T-019-03](slices/T-019.md) | Objective drills: find the win, resource hunt, clean conversion | T-011-03, T-031-01 | code | M |
| [T-019-04](slices/T-019.md) | 3/6/9 checkpoint snapshots | T-006-02 | code | M |
| [T-019-05](slices/T-019.md) | Assisted evaluation-bar drill | T-008-04, T-013-01, T-012-07 | code | M |
| [T-019-06](slices/T-019.md) | One-click drill start with a mode chip | T-017-03, T-019-01, T-019-02, T-019-03, T-019-05, T-002-08 | code | S |
| [T-019-07](slices/T-019.md) | Endgame anchor rule families | T-010-02, T-027-03 | code | M |
| [T-020-01](slices/T-020.md) | Voice capability, permission and move parser | T-004-03, T-003-04 | code | M |
| [T-020-02](slices/T-020.md) | Confirmation of ambiguous speech, and Strict rules | T-020-01, T-004-04 | code | M |
| [T-021-01](slices/T-021.md) | Sync protocol and server acknowledgements | T-037-05, T-023-04 | code | L |
| [T-021-02](slices/T-021.md) | Client outbox and acknowledgement handling | T-021-01, T-002-08, T-006-03 | code | L |
| [T-021-03](slices/T-021.md) | Cross-device draft conflicts | T-021-02 | code | M |
| [T-021-04](slices/T-021.md) | Older clients, delayed commands and revocation | T-021-02 | code | M |
| [T-022-01](slices/T-022.md) | Organisation, membership and assignment schema | T-037-02 | code | M |
| [T-022-02](slices/T-022.md) | Assignment commands and learner visibility | T-022-01, T-035-02, T-029-01, T-002-08, T-017-03 | code | M |
| [T-022-03](slices/T-022.md) | Coach reads with disclosure rules | T-022-02, T-012-04, T-016-06, T-033-05, T-032-05 | code | M |
| [T-022-04](slices/T-022.md) | Coach workspace screens | T-022-03 | code | M |
| [T-036-03](slices/T-036.md) | Research consent record (gated) | T-036-01, T-003-04, T-002-08 | code | M |
| [T-036-04](slices/T-036.md) | Random assignment for opted-in players (gated) | T-036-03 | code | M |

## 7. Requirement to PR tasks

Every requirement, with the PR tasks tagged as delivering part of it. Acceptance wording is in the [traceability table](../REQUIREMENTS_TRACEABILITY.md). A requirement is met when the listed tasks before the release are merged and its observable acceptance is recorded.

| Requirement | PR tasks |
| --- | --- |
| REQ-CORE-01 | T-010-03, T-010-04, T-010-05, T-011-02, T-015-03, T-019-03 |
| REQ-UX-01 | T-003-01, T-003-02, T-003-03, T-003-04, T-018-02 |
| REQ-UX-02 | T-003-02, T-003-03, T-004-02, T-005-01, T-005-02, T-005-04 |
| REQ-UX-03 | T-004-03, T-004-04, T-004-05, T-006-01, T-006-03 |
| REQ-UX-04 | T-005-02, T-018-01, T-018-03, T-018-06 |
| REQ-UX-05 | T-017-01, T-017-02, T-017-03, T-017-04, T-017-07, T-037-08 |
| REQ-CHESS-01 | T-002-10, T-002-11, T-004-01, T-004-04, T-007-03, T-008-04 |
| REQ-CHESS-02 | T-006-02 |
| REQ-CHESS-03 | T-005-03, T-005-04, T-006-03 |
| REQ-AUDIT-01 | T-007-01, T-007-02, T-007-03, T-007-04, T-007-05, T-007-06, T-007-07, T-007-08, T-008-01, T-008-02, T-008-03, T-008-04, T-008-05, T-009-01, T-009-02, T-009-03 |
| REQ-AUDIT-02 | T-011-01, T-011-02, T-011-03, T-011-04 |
| REQ-AUDIT-03 | T-010-01, T-010-02, T-010-03, T-010-04, T-010-05, T-011-03, T-019-07 |
| REQ-COACH-01 | T-012-01, T-012-02, T-012-04, T-012-05, T-012-07, T-013-01, T-013-02, T-013-03, T-013-04, T-013-05, T-013-06, T-013-07 |
| REQ-RECEIPT-01 | T-012-04, T-012-06, T-012-07, T-013-03, T-013-07 |
| REQ-ATTEMPT-01 | T-002-02, T-002-03, T-002-04, T-002-05, T-002-09, T-002-10, T-002-11, T-007-08, T-012-02, T-012-05, T-012-08, T-013-03, T-016-02, T-025-11 |
| REQ-MODE-TRACE-01 | T-002-03, T-002-05, T-002-09, T-006-01, T-006-03, T-016-01 |
| REQ-IMPORT-01 | T-014-01, T-014-02, T-014-03, T-014-04, T-014-05, T-014-06, T-015-01, T-015-02, T-015-04, T-017-04 |
| REQ-COACH-02 | T-019-05 |
| REQ-MODE-01 | T-019-02 |
| REQ-MODE-02 | T-015-03, T-019-03 |
| REQ-MODE-03 | T-019-01, T-019-04 |
| REQ-VOICE-01 | T-020-01, T-020-02 |
| REQ-TELEM-01 | T-016-01, T-016-02, T-016-06, T-017-01, T-017-05 |
| REQ-B2B-01 | T-022-01, T-022-02, T-022-03, T-022-04 |
| REQ-SYNC-01 | T-021-01, T-021-02, T-021-03, T-021-04, T-023-06 |
| REQ-COMPOSE-01 | T-002-01, T-002-06, T-023-01, T-023-02, T-023-03, T-023-04, T-023-05, T-023-06, T-023-08, T-023-09, T-023-10, T-024-01, T-024-05, T-024-06 |
| REQ-PLATFORM-01 | T-002-02, T-002-06, T-002-07, T-002-08, T-007-04, T-008-05, T-009-03, T-018-04, T-018-05, T-018-06, T-021-02, T-021-04, T-023-09, T-024-04, T-024-05 |
| REQ-GOAL-01 | T-016-05, T-017-03, T-017-06 |
| REQ-CONSIST-01 | T-016-05, T-017-06 |
| REQ-TELEM-02 | T-016-03, T-016-06 |
| REQ-REVIEW-01 | T-016-04, T-016-06, T-016-08, T-017-05, T-025-09 |
| REQ-MODE-04 | T-019-06 |
| REQ-INGEST-01 | None. Research reference only; no shipped feature |
| REQ-SKILL-01 | T-024-02, T-025-01, T-025-04, T-025-05, T-025-10, T-030-01, T-030-02, T-030-06, T-031-01, T-031-07, T-035-01, T-035-02, T-035-03 |
| REQ-LESSON-01 | T-025-05, T-026-03, T-026-06, T-029-01, T-029-02, T-029-03, T-029-04, T-029-05 |
| REQ-GRADE-01 | T-011-04, T-016-07, T-025-01, T-025-02, T-025-06, T-025-07, T-025-08, T-025-10, T-026-01, T-026-02, T-026-03, T-026-05, T-026-07, T-027-03, T-027-05, T-028-03, T-030-03, T-030-04, T-031-01, T-031-02, T-031-03, T-031-06 |
| REQ-COACH-03 | T-012-01, T-012-03, T-012-07 |
| REQ-PLAYOUT-01 | T-027-01, T-027-02, T-027-03, T-027-04, T-028-01, T-028-02, T-028-03, T-028-04, T-028-05, T-028-06, T-028-07, T-028-08 |
| REQ-BENCH-01 | T-014-06, T-017-06, T-025-03, T-025-09, T-028-05, T-029-05, T-031-04, T-031-05, T-032-01, T-032-02, T-032-03, T-032-04, T-032-05, T-032-06, T-032-07, T-033-02, T-033-03, T-033-04, T-037-05 |
| REQ-DASH-01 | T-034-01, T-034-02, T-034-03 |
| REQ-DIAG-01 | T-015-01, T-027-06, T-030-05, T-033-01, T-033-02, T-033-05, T-033-06 |
| REQ-VALID-01 | T-025-08, T-036-01, T-036-02 |
| REQ-JUDGE-01 | T-026-01, T-026-04, T-026-06, T-031-03 |
| REQ-RESEARCH-01 | T-036-03, T-036-04 |
| REQ-ACCOUNT-01 | T-024-03, T-037-01, T-037-02, T-037-03, T-037-04, T-037-05, T-037-06, T-037-07, T-037-08, T-037-09 |
