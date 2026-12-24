# Database design review and evolution contract

Reviewed 2026-10-25 against the approved product, all eight forward migrations, the repository, V2 contracts and task acceptance. This is a core/database review; existing implementation and decisions are preserved. No new public backend feature or frontend/mobile/UI behavior is implemented here.

The subsequent [core execution review](CORE_EXECUTION_REVIEW.md) defines application-command deduplication/preconditions, per-unit work identity and review sequencing over this schema. Its additional command-receipt/typed-unit/controller requirements are future implementation work; the eight migrations and database evidence below remain unchanged.

## Verdict

Keep PostgreSQL and the current relational model. The separation between an editable draft, immutable cognitive submissions, operational audit jobs, original assessments, assistance and verified resolution fits this product. Combining those into a mutable “attempt” row would lose evidence the product explicitly needs. Versioned JSON is appropriate for bounded trees, rubrics and evaluator packets; ownership and workflow identities belong in relational columns.

The current 27 tables are a foundation, not the complete product database. Several tables reserve contracts for features that do not run yet. Do not mistake those reservations for completed account, import, session, checkpoint or sync logic. Conversely, there is no requirement to create every future table before implementing the first complete training flow.

This review corrects actual integrity/concurrency defects and removes avoidable per-node network overhead. The design has a practical growth path, but production throughput has **not** been measured. Global admission serialization, per-job work serialization and repeated work-count checks are explicit remaining performance constraints. “Can add workers” does not prove that database coordination scales without limit.

## Evidence relationships

The diagram shows the central relationships, omitting credential/import/sync details and many foreign keys. A submission can have several operational/reprocessing jobs and assessments, but exactly one pinned original completed assessment. A run can resolve without a submission only through precommit give-up.

```mermaid
erDiagram
  PRINCIPAL ||--o{ RUN : owns
  POSITION ||--o{ RUN : anchors
  POSITION ||--o{ EXERCISE_VERSION : defines
  EXERCISE_VERSION o|--o{ RUN : freezes
  TRAINING_BLOCK o|--o{ RUN : groups
  RUN ||--o{ DRAFT : edits
  RUN ||--o{ SUBMISSION : commits
  SUBMISSION ||--|{ AUDIT_JOB : schedules
  AUDIT_JOB ||--o{ WORK_UNIT : plans
  AUDIT_JOB ||--o| AUDIT : publishes
  SUBMISSION ||--o| AUDIT_BASELINE : pins
  RUN ||--o{ HELP_COMMAND : authorizes
  AUDIT ||--o{ CHALLENGE : grounds
  CHALLENGE ||--o{ CHALLENGE_ATTEMPT : records
  CHALLENGE ||--o| CHALLENGE_VERIFICATION : accepts
  RUN ||--o| RESOLUTION : concludes
```

## Corrections to existing foundations

All original migrations 0001–0007 remain unchanged. [Migration 0008](../apps/api/migrations/0008_database_design_guards.sql) corrects the existing design forward.

| Finding | Disposition |
| --- | --- |
| `drafts.conflict_of` could point to a different run; a direct update could move draft identity | Composite same-run foreign key and frozen draft identity/conflict origin. Repository ownership checks remain necessary. |
| An already COMPLETE/TERMINAL work result could be changed through direct UPDATE during its valid lease | Database guard now preserves accepted completion. PARTIAL/FAILED work can still be retried under an active epoch. New units must enter PENDING. |
| A planner insert could observe a live job, wait for its lock, then enter the now-terminal job | Recheck terminal state after acquiring the parent-job lock. A regression observes the real lock wait before releasing concurrent finalization. |
| Exhausted-job cleanup used an unbounded blocking UPDATE before the skip-locked claim | Cleanup now locks a maximum of 64 expired exhausted rows with `SKIP LOCKED`. This is an internal bounded maintenance batch, not a throughput promise or product default. |
| Audit publication acquired job then submission, opposite the audit trigger | Publication now acquires submission then job. Future writers must use the same order; retry/reconciliation responsibility still belongs to the caller. |
| A timed block could reopen, change its identity/budget or gain runs after closing | Frozen identity/budget, monotonic close barrier, and creation checks serialized on the block row. Durable start/deadline/orchestration remain T-019 work. |
| Submission acceptance made two database round trips per legal node while holding the admission lock | One bounded set-based insert creates the same units and invokes the existing guards. This reduces network round trips; it does not eliminate row-trigger/count work or benchmark the database. |
| Missing indexes for existing submission/job, expired-lease, draft-resume and private-position lookups | Four targeted B-tree indexes. Existing primary/unique leading prefixes remain in use; no blanket JSON indexes or speculative index per column. |

Three new regressions were observed failing before correction: cross-run conflict references, rewriting complete work and blocking exhausted-job cleanup. The other scenarios add positive/invariant coverage; they are not represented as observed red/green reproductions. [Tests](../apps/api/tests/database_design.rs) use synthetic chess evidence.

## Complexity: what is justified and what to avoid

| Area | Selected design and reason |
| --- | --- |
| One database, modular API, independently scalable workers | Durable intent and evidence share transactions. A broker, distributed transaction, sharding layer or separate telemetry service is unnecessary for the current scope. |
| Explicit evidence tables | Separate submissions, audits, help authorizations/acknowledgements and resolutions preserve Attempt 1 and distinguish delivery uncertainty from unassisted learning. This is domain evidence, not a requirement to event-source the whole application. |
| SQL constraints and a small transaction API | Keys, ownership relationships, immutability, lease fencing and race-sensitive acceptance belong at the storage boundary. Chess legality, rubric execution, engine processes, coaching and HTTP disclosure belong in typed Rust modules. Do not reproduce those engines in PL/pgSQL. |
| Text identities and constrained text states | Existing bounded opaque IDs work for local/server interoperability. No UUID/key rewrite is justified. Expand state checks with a migration and compatibility tests; do not invent an unrestricted status string to avoid a decision. |
| JSONB plus canonical snapshot bytes | JSONB provides structured content, canonical bytes establish protocol identity, and a database check ties the two together. The bytes preserve the canonical submitted content, not original whitespace or numeric spelling. The deliberate duplicate representation costs storage/WAL; measure it before changing the identity protocol. |
| Rubric, tree and evaluator JSON | Keep bounded, typed, versioned documents together while they are read as units. Promote fields used for ownership, foreign keys, sorting, filtering or independent lifecycle into relational columns. Do not normalize each move/tree node into a row without an actual query requirement. |
| Rebuildable progress summaries | Initial error rates derive from pinned original assessments; repair/help remain separate dimensions. Add projections/materialization for measured read needs, with a version/rebuild owner. Never update original grades to serve a dashboard. |
| Future features | Add tables/columns at the task that needs them with explicit invariants. Do not add a generic EAV attributes table, unrestricted metadata bag or universal event framework to anticipate all features. |

Historical migrations replace several functions as corrections accumulated. Review the **effective final definition**, rather than applying each historical definition as a simultaneous rule. Keep migration history intact. Consolidating or baselining it requires a separate ownership/deployment decision after checking every environment; this pass does not delete history.

## Ownership, lifecycle and source of truth

- A principal is the stable owner of existing evidence. A payload principal ID never grants access. Authentication and every repository operation must reject expired/erased identities. No RLS isolation is implemented or claimed; application-scoped queries and deployed role tests remain essential.
- A position includes root FEN **and** rule history/provenance. Same piece placement is insufficient identity for repetition/draw evaluation or a universal cache. Private source positions retain their owner. `position_sources` currently represents one primary personal origin per position record; it is not a global many-source position catalog.
- An exercise version freezes the authored rubric and position; a manifest freezes evaluator identity/settings. `VALIDATED` requires retained verification evidence, not merely a non-null arbitrary hash. Draft corrections/publishing append a new exercise version. The nullable `runs.exercise_version_id` supports ungraded capture/protocol fixtures; a production grade must bind a verified exercise/rubric before the run starts. No missing rubric may silently become an engine-PV grade.
- `runs.state` is a controller projection. Resolution rows, pinned baselines, accepted work and immutable evidence are authoritative. Controllers must commit projection changes with their evidence; a stale state label cannot authorize help or a receipt.
- Network idempotency is owner scoped. Cognitive attempt numbering is run scoped. Draft conflicts fork within the same run. Mode/context/evaluator changes start separately linked runs or analytic reprocessing as specified, never rewrite earlier attempts.
- Operational recovery retains submission identity and the frozen evaluator. Only one active operational planner should own a submission; T-007 must enforce recovery admission under the submission lock, bound recovery count and prohibit creating competing recovery jobs while INITIAL/RECOVERY work is live. The existing one-INITIAL index does **not** enforce this complete policy.
- `COMPLETE` protocol fixtures establish coverage bookkeeping only. Before public success/receipt, typed server validation must verify the full packet, authentic evaluator input, sealed coverage, assessment scope and rubric. SQL object checks and echoed hashes cannot prove chess truth.
- Server-owned timestamps and monotonically ordered evidence govern disclosure/classification. Do not accept client-supplied authorization/resolution times as server fact. A help acknowledgement is optional delivery evidence; absence never proves that help was unseen.

## Transaction and role contract

Use short transactions around storage only. Parse/replay input before opening the write transaction; run engine/network work outside it. No transaction may remain open while waiting for the learner or a provider.

| Operation | Locks/atomic boundary |
| --- | --- |
| Accept submission | Principal → run → global admission advisory lock; append submission, INITIAL job and required unit reservations; advance run projection; commit before acknowledgement. Same principal serializes owner-scoped idempotency/admission. |
| Save draft | Principal → run → draft; compare revision and fork stale edits. |
| Add run to block | Block row locked while checking the close barrier; run ownership/position/exercise foreign keys still apply. Future multi-record block controllers must lock block before its member runs. |
| Claim/heartbeat/cancel | Job row; claims and exhaustion cleanup skip locked candidates. Cancellation is operational evidence, not a cognitive attempt or chess failure. |
| Record work | Job → work unit; reread unit after job lock. Complete units remain immutable even if other units retry. |
| Finish audit | Submission → job; validate required units, append audit and pin canonical baseline atomically, then close job. No caller may pre-lock the job and later invoke publication requiring submission. |
| Help/resolution | Lock block first when part of a block transaction, then run; preserve current submission/baseline, assistance and resolution references. A solution authorization and give-up commit together. |
| Erasure | Lock principal first, revoke/mark identity, then perform dependency-aware maintenance in resumable batches under the approved retention policy. Block/run locks follow the same ordering as normal writers. |

This is a partial order across relevant resources, not a requirement to lock every resource for every action. A work writer does not later acquire run/submission locks. Review new cross-module transactions for reverse edges. Handle deadlock/serialization failure by bounded retry of the whole safe transaction, and reconcile ambiguous commits using the original idempotency key. The current repository does not implement a general automatic transaction retry helper.

Ordinary API/worker roles must not own tables, inherit database-owner privileges, disable triggers or perform maintenance erasure. Current protocol functions are **SECURITY INVOKER**. Granting only EXECUTE will not let them perform their underlying writes; granting broad table UPDATE also permits bypassing the function entry point. This is an explicit T-023/G-06 gap, not an already-secured deployment.

Selected implementation approach: separately owned, narrowly privileged worker mutation functions with a fixed trusted search path (`pg_catalog,c2gm,pg_temp`), qualified object names, no untrusted schema CREATE rights, no PUBLIC execution and explicit service grants; use a non-login function owner and dedicated migration/maintenance credentials. Review every parameter/trust boundary before converting functions to SECURITY DEFINER. Trusted API repository writes still require scoped application authorization. This review does not deploy that role/function arrangement or claim protection from a compromised all-tenant API credential.

## Service role grant matrix

Migration `0047_service_roles.sql` creates four cluster roles idempotently as `NOLOGIN NOINHERIT`, revokes all `PUBLIC` privileges on schema `c2gm` and its tables, views, sequences and routines, omits `ALTER DEFAULT PRIVILEGES` so any table added by a future migration fails closed until explicitly granted, pins `SET search_path = pg_catalog, c2gm, pg_temp` on every routine in `c2gm`, and leaves `immutable_evidence()` as `SECURITY INVOKER` so `pg_has_role(current_user, 'pg_database_owner', 'USAGE')` always evaluates the caller.

| Role | Purpose | Schema / DDL | Table & view privileges | Routine execution (`SECURITY DEFINER` owned by `c2gm_fn_owner`) |
| --- | --- | --- | --- | --- |
| `c2gm_fn_owner` | Non-login owner for hardened mutation routines and guard triggers | `USAGE` only; never owns tables; never in `pg_database_owner` | Minimal `SELECT`/`INSERT`/`UPDATE` on workflow tables and guard-locked targets (`audits`, `audit_baselines`, `audit_jobs`, `work_units`, `runs`, identity/rate-limit tables); `DELETE` only on `rate_limit_buckets`; zero `DELETE` on immutable evidence | Owns workflow mutation functions and guard triggers (`claim_job`, `heartbeat_job`, `defer_job_for_budget`, `record_work`, `seal_plan`, `finish_audit`, `cancel_job`, `end_exhausted_job`, `cancel_inactive_jobs`, `complete_inline_audit`, `promote_guest`, `claim_guest`, `consume_rate_limit`, non-`immutable_evidence` triggers); `USAGE` on `audits_sequence_seq` |
| `c2gm_api` | Least-privilege HTTP API role | `USAGE` only; zero `CREATE` | `SELECT` on reference/view/read tables; `INSERT` on append-only evidence; `UPDATE` only on mutable API state (`principals`, `accounts`, `credentials`, `sessions`, `runs`, `drafts`, `import_jobs`, `engine_budget`, billing/progression/playout/benchmark/practice/repertoire tables); `DELETE` only on `sign_in_challenges`, `email_magic_tokens`, `sign_in_throttle`, `review_schedule`; zero `UPDATE`/`DELETE` on immutable evidence | `EXECUTE` on `complete_inline_audit`, `promote_guest`, `claim_guest`, `consume_rate_limit`, `cancel_job`, plus pure read/check helpers (`principal_scope`, `valid_identity_array`) |
| `c2gm_worker` | Least-privilege background audit, import and game-analysis worker role | `USAGE` only; zero `CREATE` | `SELECT` on worker/reference/view tables; `INSERT` on `work_units`, `source_games`, `source_game_revisions`, `position_sources`, `positions`, `exercise_versions`, `key_verifications`, `resolutions`, `review_events`, `outcome_records`, `activity_events`, `challenge_verifications`, `recall_soundness`, `benchmark_results`, `game_move_evals`; `UPDATE` only on mutable worker/projection tables (`runs`, `items`, `import_jobs`, `import_watermarks`, `provider_cooldowns`, `objective_cache`, `engine_budget`, `game_analysis_jobs`, `game_measures`, progression tables); zero `DELETE` on any table; zero `UPDATE` on immutable evidence | `EXECUTE` on `claim_job`, `heartbeat_job`, `defer_job_for_budget`, `record_work`, `seal_plan`, `finish_audit`, `end_exhausted_job`, `cancel_inactive_jobs`, plus `principal_scope` and `valid_identity_array` |
| `c2gm_maintenance` | Erasure, abandonment and retention maintenance role | `USAGE` only; zero `CREATE` | Explicit `SELECT`/`INSERT`/`UPDATE`/`DELETE` enumerated across maintenance/erasure operational tables and `SELECT` on static reference/lesson/benchmark definition tables (never `GRANT ALL`; physical `DELETE` on immutable evidence remains gated by `immutable_evidence()` requiring `pg_database_owner`) | `EXECUTE` on `cancel_job`, `principal_scope` and `valid_identity_array` |

All trigger functions remain ungranted (`EXECUTE` revoked from `PUBLIC` and never granted to service roles). Any new migration creating a table, sequence, or routine in `c2gm` must add explicit grants for the intended role(s) and re-pin `search_path`.

## Query and scaling plan

| Query/workload | Current useful index / next action |
| --- | --- |
| Owner practice history | `runs_owner_created(principal_id, created_at)`; future keyset cursor `(created_at,run_id)` and matching index when the history query is implemented. Avoid deep OFFSET pagination. |
| Latest attempt / attempt history | Unique `(run_id,attempt_index)`; fetch snapshot bytes only when needed. |
| Idempotent acceptance | Unique `(principal_id,idempotency_key)` plus INITIAL job index. |
| Job/submission join and owner pending count | `audit_jobs_submission`; filter live states and reuse submission owner indexes. Measure the join/count as owner history grows. |
| Queue scheduling | Existing partial `job_admission(available_at,created_at)` plus `jobs_expired_lease(lease_until,job_id)` for RUNNING cleanup. Claim ordering also uses job ID as a deterministic tie-breaker; no claim of a sort-free production plan. |
| Coverage and baseline checks | Unique `(job_id,coverage_key)`, unique `(submission_id,audit_id)`, audit submission/sequence index and baseline PK. |
| Draft resume | `drafts_run_updated(run_id,updated_at DESC,draft_id)`; authenticate by joining the run. |
| Owned position export/erasure | Partial `positions_owner`; other erasure joins use existing leading ownership keys. |
| JSON search, exercise catalogs, checkpoints and coach queries | Add narrowly justified expression/join indexes with the actual feature query. No current GIN index is justified by storing JSON alone. Inventory remaining referencing-FK access paths before implementing large purge/parent maintenance. |

Admission currently holds one global advisory lock through row creation and commit. The batch insert reduces network overhead, but globally serializes accepts. Keep it as the simple correct starting mechanism. T-007/T-023 must measure lock wait, transaction p50/p95, pending work, tree sizes and owner/global count cost before multi-replica capacity acceptance. If this limits measured throughput, replace count-and-lock with transactional capacity reservations/counters, including release, crash reconciliation and bounded recovery. Do not remove the cap lock and accept an oversubscription race.

The per-unit budget guard counts existing units for each inserted row. This bounds accepted work correctly but can perform roughly quadratic counting work as a large plan grows. The current 4,096-node/65,536-unit maxima are input safeguards, not proven capacity settings. Before accepting large production plans, measure worst-case insertion and concurrent finalization. If needed, use a guarded job-level reserved-unit counter or a single validated plan operation with checked count; preserve terminal/fencing behavior and test reconciliation. Do not silently drop branches to fit capacity.

Each job serializes result writes/finalization through its parent row. Additional workers can process different jobs; unconstrained per-node concurrent writes to one job will contend. Batch verified result publication or adjust work granularity only after measuring the real engine path. Bound worker connection pools and total connections across replicas; transaction pooling requires a compatible driver/prepared-statement configuration and no reliance on session-local identity state. No pooler/provider is selected by this review.

Track relation/TOAST/index size, WAL volume, queue age, lock/deadlock wait, query/transaction latency, pool saturation, vacuum/bloat and recovery time. Mutable queue rows need vacuum as well as immutable-history storage planning. No partitioning, read replica, Redis or sharding is required now. Consider each only for measured retention/maintenance/read/write needs; partitioning must preserve global identity/uniqueness and erasure rules. Small fixtures are correctness evidence, not load tests.

## Adding columns and features safely

The schema supports ordinary forward SQL migrations. There is no frozen-column architecture. A column is appropriate for a stable field of an existing entity; a separate table is appropriate for multiple independent records or a different lifecycle. A new optional JSON field still requires a versioned contract and validation; JSON is not a bypass around schema evolution.

1. Preserve applied migration checksums. Add a new migration and document old/new application compatibility. Rehearse it against populated data, not only a clean database.
2. Add a nullable column or a compatible nonvolatile constant default first. Set bounded lock timeouts and retry a busy migration rather than waiting indefinitely. Even a fast metadata change needs a table lock. Avoid volatile per-row defaults during large-table addition.
3. Deploy explicit read projections that tolerate legacy NULL/missing fields and writers that populate the new field. Old app instances must continue to work during the agreed overlap. Unknown evidence is not zero/false.
4. For mutable tables, backfill bounded, restartable batches with an observable progress owner. For immutable submissions/audits/manifests and terminal jobs, ordinary UPDATE backfills are deliberately forbidden. Leave legacy columns null, add a versioned sidecar projection keyed to the original row, or append a separately identified corrected version. Do not disable immutability triggers merely to populate a new column.
5. Add/validate compatible constraints after inspecting old data. On a live large relation, separate online index creation from transactional migrations when required; PostgreSQL concurrent index creation cannot run inside the normal SQLx migration transaction. Check invalid-index cleanup and uniqueness races. The current fixture-oriented migration uses ordinary indexes and makes no online-upgrade claim.
6. Only tighten NOT NULL/remove compatibility fields after all writers/readers and data satisfy the new contract. Rollback normally restores a compatible app binary while keeping additive schema; destructive reversal is not a recovery strategy for immutable evidence.

The populated-upgrade test applies 0001–0007, creates real draft/fork/submission/job/work rows, applies 0008 using SQLx, repeats migration, checks exact preserved snapshot bytes/digest and idempotent replay, and adds a nullable test column inside a rolled-back transaction. It proves those small-fixture scenarios. It does not prove an online migration under production load or compatibility for arbitrary future changes.

## Explicit future schema work

These are selected technical directions/implementation gates within the retained product, not a request to build them during this review. Each task must add its migration and behavior checks before claiming the corresponding feature works.

| Capability / task | Required schema direction and acceptance |
| --- | --- |
| Real planner and recovery — T-007 | Persist a plan version/hash, sealing state and required-unit count under the job lock. Add required units before sealing; COMPLETE requires the sealed plan and full coverage. Align the SQL placeholder `RUBRIC` plan reservation with the draft `COVERAGE_PLAN` packet kind. Prevent competing active recovery jobs; record operational epochs/failures separately from cognitive attempts. Do not append a heartbeat row on every tick. |
| Actual grading — T-002/T-010/T-011 | Bind a validated exercise/rubric version and assessment scope to authentic evaluator evidence. Preserve unsupported/not-assessed outcomes. Keep the rubric as one typed authored version unless independent item queries require normalization. A COMPLETE job without a real assessment cannot authorize production success. |
| Discovery — T-012/T-013 | Persist self-check offers and help requests, including ordering/timestamps, separately from help authorization and optional acknowledgement. A small typed review-event/request record supplies this evidence; mutable run state alone does not prove an unassisted opportunity occurred. Implement stage-safe reads and atomic resolution projections. |
| Daily sessions — T-017 | Add a practice-session parent and optional same-owner `session_id` plus ordered membership on runs. Ad-hoc runs stay valid without a session. Keep timed blocks distinct from ordinary sessions; add durable block start/deadline and close/orchestration semantics in T-019. Do not infer session boundaries from calendar dates. |
| Checkpoints — T-019 | Bind declared input to retained snapshot/revision and actual node identity; verified assessments need authentic versioned evidence and timing, not only a boolean. Preserve Strict deferred disclosure and Guided immediate correction rules. |
| Personal-game refresh — T-014 | Current `source_games` stores an immutable first observation keyed by owner/provider/game. Same identity+digest is duplicate; changed provider content is a separate retained revision, never overwrite or discard it. Add a revision relation keyed by game/content hash and version position-source links before refresh support. Persist cursor/lease/recovery and provider cooldown behavior; table presence is insufficient. |
| Accounts/claim — T-021 | Preserve stable principal IDs. Add account/auth-subject identity and unique account↔principal claim links. First signup can attach the guest principal; an existing account can attach additional explicitly proven guest principals. Never reparent immutable run/submission foreign keys or coalesce two attempt chains. Resolve account access to claimed principal scopes transactionally; reject competing claims. Principal expiry/revocation and account erasure must cover all linked scopes. This is a selected future design, not implemented account auth. |
| Sync/export — T-021 | Whitelist record kinds and verify every `server_record_id` against its actual typed owner-scoped record before acknowledging; the current polymorphic ledger cannot enforce that with a generic FK. Preserve per-record checksum/idempotency and client-recorded versus server-verified provenance. Export a versioned, self-consistent archive. |
| Physical erasure/restore — T-021/T-023 | Revoke/mark identity first, cancel active work, then delete owned dependents in a tested order. Retain only the minimal tombstone/skeletal identity needed to prevent resurrection under the approved policy. Never delete shared positions/manifests still referenced by another owner. Retained private positions cannot be relabeled shared to avoid erasure. Restores must reapply tombstones before reopening access. |
| Progression/coach — T-016/T-022 | Rebuild versioned mode/drill/exposure-separated metrics from original evidence. Add organization/membership/assignment/access relationships when implementing the coach extension; a run owner field alone does not authorize coach access. |

No user-facing retention duration, backup period, spending budget, host/provider or content license is silently selected here. Those remain explicit owner/external gates in the [decision register](specification/core-decisions.json). The technical additions above do not alter the approved training scope.

## Verification and limits

Observed checks passed: 10 explicit PostgreSQL tests across all eight migrations (including six new database-design cases), 13 native core tests, three release-WASM checks, generated-contract/type/format/Clippy checks, and 23 contract/task/decision checks. Documentation validation retained all 67 reference hashes, 25 legacy fixtures and 10 complete examples. These counts describe their separate suites; the ordinary native run ignores the database tests, which were run explicitly.

See the [dated evidence](execution/evidence/2026-10-25-database-design/evidence.json) for commands, results and source hashes. Database checks use only a review-owned PostgreSQL 18.6 container and an additional test-created database inside it; both are removed. The SQLx provider is 0.9.0, Rust 1.99.1, Node 24.22.0/npm 11.19.1. No deployment, real engine/model, provider import, full account/sync/erasure or benchmark acceptance follows from these synthetic checks. T-002/T-007 remain IN_PROGRESS.

Version-matched mechanics checked against PostgreSQL documentation: [constraints and referencing indexes](https://www.postgresql.org/docs/18/ddl-constraints.html), [table/column evolution](https://www.postgresql.org/docs/18/ddl-alter.html), [row locking and deadlocks](https://www.postgresql.org/docs/18/explicit-locking.html), and [partial indexes](https://www.postgresql.org/docs/18/indexes-partial.html). These establish PostgreSQL behavior; the model and tradeoffs above are repository-specific engineering judgments.
