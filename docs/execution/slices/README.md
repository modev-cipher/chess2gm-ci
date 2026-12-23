# PR tasks: rules for every pull request

Status: planning, 2026-11-14; revised 2026-11-16 after two reviews of the breakdown and the owner's decisions on the second. **Nothing here is authorized to start.** The owner authorizes work one work package at a time. This folder breaks each work package in the [task index](../README.md) into PR tasks. The order, milestones and traceability are in the [milestone plan](../MILESTONES.md).

## 1. Three levels

| Level | Identifier | Meaning |
| --- | --- | --- |
| Milestone | M1 to M13 | A group of work packages that ends in something the founder can use or check |
| Work package | T-002 to T-037 | The existing task brief. It owns requirements, acceptance and status |
| PR task | T-025-03 | One pull request. One focused change that can be reviewed and merged alone |

"Milestone M1" to "milestone M13" are not the validation checks "check M1" to "check M6" of the [validation plan](../../VALIDATION_PLAN.md); each is always written with its word in front.

A work package is accepted when all its PR tasks that are not marked "after release" are merged and its brief's acceptance is observed. A PR task never widens its work package.

### Terms used in every task

| Term | Meaning |
| --- | --- |
| Deferred-review session | A row of `c2gm.training_blocks` (a timed block or a benchmark). While its `closed_at` is null it is a **barrier**: no solution-bearing payload and no progression figure about its runs leaves the server. "Open block" means the same thing |
| Practice session | A row of `c2gm.practice_sessions` (daily, calibration, ad hoc). It groups runs and can be resumed. It is never a barrier and defers nothing |
| Sealing an attempt | Storing a submission with its audit and outcome record. It does not resolve the run |
| Resolving a run | Inserting its one resolution. Whether a stored attempt resolves the run is decided from the run's stored context, never from the request |
| Published outcome | An outcome record whose run is resolved and is not in an open deferred-review session. Progression, the dashboard and allocation read published outcomes only. The record itself is stored, immutable, when the attempt is made; only the projections wait. A run that is not yet published is pending: it is in no rate, and it is counted as pending beside every figure. A run left idle past the limit is closed as abandoned and then published with its first attempt |
| Private item | An item with an owner (`items.owner_principal_id`): a mined personal position or a repertoire recall item. Its versions and positions belong to the same player, and export and erasure cover them. An item without an owner is shared |
| Prompt | The stored, public part of an exercise: the question and the options and reasons a player may choose. It holds nothing that says which is right. It is the only exercise content a client receives before it answers |
| Current version | The version of an item with the highest version number. An item is scored when its current version is `VALIDATED` and withdrawn when it is `DRAFT` |

## 2. How to execute one PR task

1. Check that every task on its "Depends on" line is merged. If not, stop. A task named anywhere else in the text is information only: nothing from it may be assumed to exist.
2. Read the PR task, the work package brief, and the documents the brief lists under "Read first".
3. Make only the change described. If the task cannot be done as written, stop and report what blocks it. Do not choose a different design.
4. Run the checks in section 7. Add the tests the task names.
5. Add one entry to [progress](../PROGRESS.md): task, revision, commands run, results, and what was not run.

A PR task of kind **decision record** produces a document with evidence and a recommendation. The owner approves it before any task that depends on it starts. A PR task of kind **evidence run** produces measurements under `docs/execution/evidence/` and changes no behaviour.

## 3. Where code goes

| Area | Path | Rule |
| --- | --- | --- |
| HTTP handlers | `apps/api/src/http/<area>.rs` | Parse, authenticate, call one storage or service function, map the result. No SQL here |
| Persistence | `apps/api/src/storage.rs` and `apps/api/src/storage/<area>.rs` | `storage.rs` stays as it is. A new area is a new file declared from `storage.rs` with one `pub mod` line |
| Audit work | `apps/api/src/audit/` | Planner, supervisor and the evaluator port |
| Engines | `apps/api/src/engine/` | Process adapters. Nothing here is called inside a database transaction |
| Grading | `apps/api/src/grading/` | Server only. Keys, rubrics and explanations never enter a client bundle |
| Review | `apps/api/src/review/` | The controller that decides stages, and the learner projections |
| Migrations | `apps/api/migrations/NNNN_<name>.sql` | Forward only. Take the next free number when the PR is opened; the PR that merges second renumbers |
| Chess rules | `packages/chess-domain/src/` | Pure. No I/O, no clock, no randomness. Builds for native and WASM |
| Wire types | `packages/contracts/rust/` | Rust is the source. `packages/contracts/src/generated.ts` is generated; `src/index.ts` holds hand-written Zod parsers |
| Web features | `apps/web/src/features/<area>/` | Screens and their state. Pure reducers in `*.state.ts` with unit tests |
| Web platform ports | `apps/web/src/platform/` | The API port, the local draft repository, preferences and feedback ports, and their adapters |
| Mobile | `apps/mobile/` | Shell and native adapters only. Web code never imports a Tauri module |
| Content and settings | `content/items/`, `content/lessons/`, `content/settings/` | Reviewed text files, loaded by the `items` and `settings` commands. Never edited in the database by hand |
| Executable specification | `docs/specification/` | Zod schemas and fixtures. It stays authoritative until a Rust type passes the same corpus |

## 4. What no PR task may change

- The bytes of migrations `0001` to `0008`, or of any migration that has merged. Change a guard with a new migration.
- The canonical bytes or digest of any stored snapshot. The digest prefix `chess2gm.snapshot.v2\n` stays.
- The accepted and rejected set of schema-version `2.0.0` snapshots. A new kind of response uses `2.1.0`. One narrow exception was approved on 2026-11-19 ([foundation review](../evidence/2026-11-19-foundation-review/correction-plan.md), R02): the server's history replay compares positions in canonical FEN, which writes an en-passant square only when a legal en-passant capture exists. A `2.0.0` snapshot whose root differs from the position reached through its history only by such a square is therefore accepted. No snapshot accepted before is rejected. Stored bytes, digests and the replay of an accepted submission are unchanged. Declared legality fields of `2.0.0` snapshots are never a reason to refuse them; strict matching applies from `2.1.0`.
- The nine drill values, the three assistance modes, and the resolution outcomes that already exist.
- The version-1 specification in `docs/specification/contracts.ts`, its fixtures, and the files under `docs/references/`.
- The public signatures in `apps/api/src/storage.rs`, unless the task says so.
- Pinned dependency versions. A task adds a dependency only when it names it, with an exact pin recorded in [the stack](../../../TECH_STACK.md).
- The `prototype/`, `books/`, `researches/` and extractor folders. They are references.
- The import-boundary checks in `tests/boundaries.test.mjs` and `scripts/import-boundaries.mjs`.

## 5. Product invariants

These come from the [product decisions](../../PRODUCT_DECISIONS.md). A change that breaks one is wrong even if its tests pass.

- Mode is on every node and submission, and is fixed for a run. A mode change starts a linked run.
- Guided and Standard validate legality identically for tap and drag. Strict records what was entered, shows no legality hint and has no intervention before commit.
- The first submission and its audit are immutable. Retries, help and resolution are separate, append-only records.
- No solution-bearing payload leaves the server before its allowed stage. The stage is read from stored records, never from the request.
- Chess legality and evaluation come from deterministic code, a verified engine or a tablebase. Never from a language model, and never from a client flag.
- An item that cannot be assessed is NOT_ASSESSED. It is never scored as zero and never as a pass.
- No screen or payload states why a player made a move, and none claims a learning, rating or cognitive effect.

## 6. Conventions

### HTTP

- Paths start with `/api/`. Bodies are JSON with closed objects: an unknown field is an error.
- The acting principal comes from the credential (section 8, E-03). No handler reads an owner from the body, the path or a query.
- A record that is missing and a record that belongs to another player return the same `404`.
- Every state-changing request carries a `commandKey` (1 to 128 characters). The same key with the same content returns the first result. The same key with different content returns `409`.
- Errors use one envelope: `{"error":{"code":"UPPER_SNAKE","retryable":true}}`. Status codes: `400` malformed, `401` no valid credential, `404` missing or foreign, `409` stale or idempotency conflict, `413` too large, `422` valid shape but rejected by a rule, `429` rate limit, `503` admission or dependency unavailable. No message contains a secret, a SQL fragment or another player's identifier.
- Every input has a stated bound: bytes, items, depth, and time for CPU work. CPU work over a few milliseconds runs in the blocking pool behind a semaphore, as `accept_submission` does today.

### Database

- A migration ends with `REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;` and `REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;`.
- A column added to an immutable table is nullable. Rows written before it exist are never updated to fill it.
- A new table of evidence gets the `immutable_evidence` trigger. Projections are separate tables that can be dropped and rebuilt.
- Several existing checks have generated names. A migration that replaces one finds it with `pg_get_constraintdef` in a `DO` block and fails loudly if it finds none or more than one.
- Lock order: principal, deferred-review session (block), run, submission, job, work unit. Never the reverse. A transaction that finishes an audit, ends a job or classifies a run takes the run lock before any submission or job lock. A job's end reaches its run only through the run-stage hook, in the transaction that ends the job, never by a direct state update; this includes a job whose lease is exhausted (foundation review of 2026-11-19, R03; review of PR #2).
- No transaction stays open across an engine call, a provider call or a wait for the player.
- Every migration PR runs the populated-upgrade test: apply the earlier migrations, insert rows, apply the new one, and check the old rows are unchanged and still readable.
- Once T-023-02 (service roles) is merged, every later migration grants its new tables and functions to the roles that use them and updates the grant matrix. Before that, migrations grant nothing.
- Once T-037-06 (export) is merged, every later table is classified in the export registry (owned, shared or mixed) in the PR that creates it; the registry is also the erasure list.

### Rust

- No `unwrap` or `expect` on a request path. Errors map to `StorageError` or an area error with a stable code.
- Time comes from the database (`clock_timestamp()`) for anything stored as evidence. Client clocks are stored as client-reported and never order events.
- Identifiers are generated on the server unless the task says the client supplies them.

### Web

- No new runtime dependency unless the task names it.
- A feature talks to the server through the API port in `apps/web/src/platform/api.ts`. Tests and previews use the fixture adapter. T-002-08 owns the port: a task that adds a server call extends the interface and both adapters and has T-002-08 among its dependencies. A task that adds a screen has T-003-01 (the shell and route table) among its dependencies.
- Client state never holds an audit, key, solution or explanation before the server has released it. A screen renders only what a stage-safe response contains.
- Text supplied by a player is rendered as text. No `dangerouslySetInnerHTML`.
- Every interactive control is reachable by keyboard and has an accessible name. No sound or haptic depends on whether a Strict input was correct.

### Shared seams

These exist so that later packages change one place, not many. A task that needs one has the owning task among its dependencies.

| Seam | Rule | Owner |
| --- | --- | --- |
| Player scope | Every read that decides what a player sees next (exposure, baselines, benchmark history, evidence, activity) selects principals through `c2gm.principal_scope(principal)`. Until T-037-05 it returns the principal itself. A task that adds such a read includes one test with the helper `link_principals_for_test`: data written by one principal is visible when reading as the other | T-002-03 |
| Settings version | Code reads provisional learning parameters through `settings::current()` and stores the version identifier it returned. None is a constant in feature code. Operational bounds that are not learning parameters (import, recovery and queue limits) are environment values in the configuration inventory | T-025-08 |
| Outcome record | `record_outcome` is the only writer of `c2gm.outcome_records` | T-025-08 |
| Resolution writer | `insert_resolution` is the only writer of `c2gm.resolutions`, and sets the run to `RESOLVED` | T-025-11 |
| Exposure | `c2gm.exposures` records every board the server releases to a player's client to be drawn: a run's start, a lesson, a solution or review line, a play-out, an entered line the board draws. A route that releases a board calls `record_shown` in the same transaction; each learner view states its boards in `shown_boards()`. A hidden or merely stored position is never recorded. `is_unseen` is the only test of "unseen" | T-025-09; T-012-04 for learner views |
| Current version | New runs start only on an item's current version; selectors read `c2gm.current_exercise_versions` | T-025-10 |
| Inline attempt | `store_inline_attempt` seals a keyed attempt and never resolves; the caller resolves by the run's stored context | T-026-02 |
| Published outcomes | Projections change only through `progression::on_first_attempt`, `on_resolution`, `publish_block` and `on_late_outcome`, and are rebuilt from `c2gm.published_outcomes`. No projection or read route reads `outcome_records` or an audit directly; fault detail comes from the outcome record's `fault_families` | T-016-01 |
| Run start view | `commands::run_start_view` builds everything a client receives to answer a run, on every route that hands one out. The prompt is the only exercise content in it | T-025-05 |
| Admission | `admit` is the only code that inserts a `VALIDATED` exercise version; the evidence it needs depends on the truth-source type alone | T-031-03 |
| Ownership of exercise content | `items.owner_principal_id` decides whether an item, its versions and their verification records are private; a trigger keeps a version's position under the same owner | T-025-04 |
| Activity | Anything a player does that takes time is recorded through `activity::record`. Features do not write the activity table directly | T-036-01 |
| Stage-safe projection | One projection builds every learner view from stored evidence; a new view is added to its tagged union | T-012-04 |
| Visual assistance | What is drawn over the board comes from `overlayPolicy(mode)`; no component compares mode strings | T-004-05 |

## 7. Definition of done

A PR task is done when all of these hold.

- The change matches the task, and nothing outside it changed.
- `npm run verify` passes. If the task touches the database, `npm run test:postgres` passes. If it touches documents or the specification, `npm --prefix docs run verify` passes.
- The tests the task names exist and fail without the change.
- Generated files were regenerated with `npm run generate:contracts`, and `npm run check:contracts` passes.
- Error, cancellation and retry paths named in the task are tested, not only the success path.
- No secret, credential or personal data appears in logs, fixtures or test output.
- New commands are documented in the root `README.md`.
- The progress entry states what was observed and what was not run. A device, engine, provider or rights gate that was not exercised is named as open.

The PR description states: the PR task identifier; what changed; how it was verified, with commands and results; what was not verified; and any follow-up it leaves.

## 8. Engineering selections

These were selected while writing the breakdown so that an implementer does not have to choose. They are engineering directions inside approved decisions. None is a product decision, and the owner can change any of them. Each is confirmed or corrected in the PR task named.

| # | Selection | Confirmed in |
| --- | --- | --- |
| E-01 | Module layout of section 3 | T-002-01 |
| E-02 | HTTP conventions of section 6 | T-002-01 |
| E-03 | Credential transport. Web: an `HttpOnly`, `Secure`, `SameSite=Strict` cookie, plus an `Origin` check against an allow-list on every state-changing request. Mobile: a bearer token in the `Authorization` header, stored by the shell. The server accepts either and never both on one request | T-002-02 |
| E-04 | A `command_receipts` table gives every command other than a submission its idempotency. Submissions keep their existing key | T-002-03 |
| E-05 | Snapshot schema version `2.1.0`: the `2.0.0` fields, plus `response`, `reasonChoiceId` and `freeTextReason`. Every response keeps the `nodes` map: a tree as today, a closed answer with the root node only, a move sequence as one line of nodes. Faults can therefore always name a node | T-025-01 |
| E-06 | Resolution outcomes `CLOSED_WITHOUT_CORRECTION` and `CLOSED_NOT_ASSESSED`, with verification kind `REVIEW_POLICY`, and `ABANDONED` with verification kind `EXPIRY`. The resolution guard lists outcomes explicitly instead of matching name patterns | T-025-07 |
| E-07 | An immediate item completes its audit job inside the acceptance transaction through one database function, with a work unit of kind `KEY_GRADE` | T-026-02 |
| E-08 | An `items` table holds the stable identity and the pool. Skill, theme, depth, truth source, default policy, interaction and answer kind are columns of the exercise version. The normalized position key is a column of the position | T-025-04 |
| E-09 | The deferred-review session is the existing `training_blocks` table with a `kind` column. The existing barrier checks then apply to benchmarks unchanged | T-032-01 |
| E-10 | First sign-up promotes the guest principal to the account's primary principal. A guest history claimed later is linked for reading and its credential is revoked. No submission is reparented | T-037-02 |
| E-11 | Web state uses React reducers and context. Routing is a small route table over the History API. No state or router library | T-003-01 |
| E-12 | Local persistence on the web is IndexedDB through Dexie. The mobile shell uses the same adapter inside its WebView until T-018-05 shows whether a SQLite adapter is needed | T-002-08, T-018-05 |
| E-13 | Audit progress is polled. Server-sent events are added only if measured latency requires it | T-007-05 |
| E-14 | A tablebase-backed single-move item is keyed when it is authored: the importer probes the tables and stores the accept-set. The tables are probed at run time only in a play-out and in game measures | T-027-05 |
| E-15 | Benchmark items are graded on the server and their keys never ship. Training items follow the same path; no key is cached on a client | T-026-02 |
| E-16 | Storing a keyed attempt and resolving its run are two functions. An item with interaction `SINGLE` resolves at its first submission; a practice play-out resolves when the result is kept or the retry limit is reached | T-026-02, T-028-04 |
| E-17 | The barrier of a deferred-review session also covers aggregates: an outcome reaches the progression projections when its session closes, through a view and four entry points | T-016-01, T-032-05 |
| E-18 | A later version of an item replaces or withdraws the earlier one for new runs, by a database trigger on run creation. Stored runs and outcomes keep their version | T-025-10 |
| E-19 | Exposure has five sources: a run's start, a lesson, a review or solution line, a play-out, and an entered line the board draws. Positions shown by lessons are stored by key and can never be benchmark positions | T-025-09, T-029-05 |
| E-20 | Visual assistance is a field of the assistance policy with one value per mode: learning aids, transient trace, registration only | T-004-05, T-006-01 |
| E-21 | An item has an optional owner. Private items (mined positions, repertoire recall) are exported and erased with their versions, verification records and positions; the export registry classifies every table of the schema | T-025-04, T-037-06, T-037-07 |
| E-22 | The outcome record carries a bounded list of fault families with a status each. It is the only fault detail progression reads | T-025-01, T-025-08 |
| E-23 | A prompt is stored beside the truth-source document and is served to the client; the document refers to it by identifier. Answer kind `MOVE_AND_REPLY` captures a move and the expected reply | T-025-01, T-025-04, T-025-05 |
| E-24 | A run's outcomes reach the projections when the run is resolved. The evidence rows are keyed by exposure and difficulty band as well. A run idle past `settings.runAbandonAfterDays` is closed as `ABANDONED` by a scheduled sweep, and its first attempt is then counted | T-016-01, T-012-08 |
| E-25 | After sign-in on a device with a guest history, the player attaches it, keeps it apart or signs out. Keeping it apart parks the guest credential in a cookie the server does not authenticate from, and sign-out restores it | T-037-03, T-037-09 |
| E-26 | A benchmark session reserves its form in a session row and creates each run when the item is served | T-032-03, T-032-04 |
| E-27 | Every board of a lesson's worked and contrasting lines is a lesson position | T-029-05 |
| E-28 | A first recall of a repertoire position is selected from the repertoire itself; the schedule starts with its outcome. An accept-set built by a program is never scored without the agreement rule | T-030-03, T-031-03, T-015-03 |
