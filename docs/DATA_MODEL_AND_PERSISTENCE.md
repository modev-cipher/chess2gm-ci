# Data model and persistence

The current correction pass concerns core/database logic only. [BACKEND_CORE_BLUEPRINT.md](BACKEND_CORE_BLUEPRINT.md) specifies the concrete table groups, transaction boundaries, mutation/erasure policy and implementer handoff. Existing migrations/repository work is preserved; full runtime/controller acceptance remains incomplete.

Both web and mobile clients use the shared API for cloud records. The browser's IndexedDB adapter is not automatically a mobile persistence implementation. App-private SQLite behind a Rust repository is a candidate under the approved Tauri-first direction; transactions, migrations, app suspension/process-kill recovery and identical attempt/sync contracts require target-specific checks. Runtime direction is approved; local-storage implementation and target acceptance remain [open](OPEN_QUESTIONS.md).

The [database design review and evolution contract](DATABASE_DESIGN_REVIEW.md) is the detailed schema handoff: actual integrity corrections, current 27-table scope, query/index rationale, lock/role contracts, safe added columns and explicit missing feature schema. Current tables are partial foundations; this document's record inventory does not assert every listed entity is implemented.

## Ownership and records

Local-first storage supports guest practice. A repository adapter owns transactions independently of the UI; Dexie/IndexedDB is the proposed implementation. Account sync remains optional. Under the approved server-audit policy, an accepted remote submission and its audit intent require durable server persistence and scoped guest/account ownership before durable acceptance is acknowledged; this cannot wait for account sync. Local capture remains available independently of remote acceptance. The draft [V2 contracts](specification/backend-core.ts) define new core boundary records; the [V1 contracts](specification/contracts.ts) remain legacy evidence. Storage records additionally carry timestamps, schema versions and integrity metadata. The [historical core review](BACKEND_CORE_READINESS_REVIEW.md) records the original gaps; the blueprint and [decision register](specification/core-decisions.json) record selected designs and remaining implementation/evidence gates.

| Record | Identity / uniqueness | Mutation policy |
| --- | --- | --- |
| Position | positionId + source/provenance + complete root FEN/history | Version content if corrected |
| Session / position run | sessionId / runId, positionId, assistance mode, drill, status | Mutable lifecycle; mode frozen per run |
| Draft | draftId, runId, baseSubmissionId, revision | Mutable; optimistic revision check |
| Submission | submissionId, runId, attemptIndex, idempotencyKey, snapshot digest | Append-only; unique (runId, attemptIndex), unique owner-scoped idempotency key |
| Audit / original baseline | auditId, jobId, submissionId, manifest, purpose, sequence | Append-only; first COMPLETE original-config operational audit is pinned once; analytic reprocessing cannot replace it |
| Checkpoint | checkpointId, runId, nodeId, declared mental delta, mode, verification visibility | Input and later assessment are separate append-only records |
| Assistance command / acknowledgement | eventId, runId, optional submissionId, tier, authorizedAt; separate acknowledgement | Append authorization before returning a clue; missing acknowledgement does not prove the clue was unseen |
| Resolution / challenge evidence | runId, initialSubmissionId, pinned initialAuditId, final evidence, outcome | One canonical resolution; sound assisted first attempts and verified sparring repair need no rewrite of the original snapshot |
| Receipt | runId, resolutionId, initial/final evidence references | Available only after resolution |
| Import / source game | importId, platform, gameId, content digest | Deduplicate equal observations; changed provider content appends a retained revision when refresh support is implemented |
| Telemetry projection | user/device + mode + drill + versions + window | Rebuildable from immutable records |
| Coach workspace | organization, membership, assignment, assignee and submission links | Authorized writes; audited relationship changes |

## Local transactions and recovery

Persist draft revisions on meaningful input with an ordered write queue. A successful commit atomically stores the submission snapshot, hash, attempt index and pending audit request before entering self-check. Treat serialization/quota errors visibly: keep the in-memory draft and offer export/retry; never claim it was saved. Model assets use a separate cache budget/version/hash manifest and may be evicted without deleting training evidence.

On reopening restore the latest durable draft, committed submissions, elapsed clock and review state. An expired worker job is restarted against the same submission ID. The next attempt index is allocated transactionally, preventing duplicate attempts across tabs. Multi-tab conflict detection forks drafts instead of dropping edits based on node count or trusting client timestamps.

## Server schema and sync requirements

PostgreSQL tables correspond to these records and the blueprint. The preserved `c2gm` schema uses principal/run composite ownership keys, unique transport keys, unique run/attempt indexes and exact submission/audit/manifest references. Constraints/triggers protect immutable evidence, audit baselines, required coverage and lease fencing. Principal/run locks allocate attempts; snapshot plus durable audit intent commit atomically. JSON/graph/chess boundary validation still precedes inserts and cannot be replaced by JSONB storage. A migration preserves original snapshots, assistance and resolution references. Ordinary service roles must not own tables; maintenance erasure is an explicit privileged exception, not an ordinary update path.

Claiming anonymous work requires an authenticated session, explicit device claim and bounded validated batches. Derive the destination user from the session, never a payload userId. An idempotency ledger records each accepted client record and checksum. The response identifies accepted, duplicate and rejected IDs with reasons. Mark each record synced only after its own acknowledgement. Never mark an entire partial batch synced because one row inserted.

Completed submissions/audits are append-only. Concurrent mutable drafts use base revision plus a non-destructive conflict fork; do not silently choose a device's clock. Retry/backoff is bounded and respects cancellation. Offline queues survive reload; permanent errors allow export/recovery.

## Import behavior

Platform adapters normalize available public games and preserve missing rating, clocks, time control, setup FEN, variants and result metadata. Unsupported variants are explicitly rejected or skipped. Parse FEN/PGN as untrusted data with size, time and move limits. Deduplicate by platform game identity + ply + canonical position/source hash; move number alone is ambiguous between White/Black. Serialize/rate-limit upstream requests and honor documented backoff. Account handles do not prove ownership or permit access to private games.

## Export, erasure and retention

Export positions, raw submitted trees, audits, assistance and resolution history in a versioned archive. Account deletion revokes sessions, deletes owned cloud records according to the documented backup-retention schedule and requests local deletion; offline devices reconcile on reconnect. Explain retention and access limitations honestly. Public game data still requires privacy handling when linked to a person. See [security/privacy](SECURITY_PRIVACY_AND_RIGHTS.md).

## Resolution and lifetime precision

Resolution pins the first submission and original completed operational audit as known at resolution, plus the latest committed snapshot. A precommit give-up has null initial/final submission and audit references and creates no attempt. A pending-audit give-up may retain submissions with null audit references; later audits do not rewrite that resolution. Challenges verify the current snapshot's complete original-config audit, never stale faults or analytic reprocessing.

All drafts/submissions retain the run's fixed position, mode, drill, root/history and evaluator. Revisions/lease tokens stay within wire-safe integer bounds; attempts are explicitly capped at 1,024 as an operational input limit. Guest credential expiry, logical erasure markers and physical/backup erasure are different operations. The issuer accepts an explicit 1–90 day credential lifetime; 30 days is a test/example proposal, not an approved public retention policy. T-021/T-023 must implement and verify the chosen account/sync/export/purge/restore policy.

## Stable ownership through account claim

The selected design, built in T-037 before the first public release (owner, 2026-11-14), attaches authenticated account identities to explicitly proven stable principals. Existing account login can attach additional guest scopes through unique claim links. It never reparents immutable submissions or merges cognitive attempt chains. Claim transactions must reconcile guest principal expiry, revoke/replace old capability credentials and enforce one account per claimed principal. This is design selection, not an implemented account/login/claim service; public retention policy remains open.

## Six-skill changes planned on 2026-11-14

No schema change has been made. The [contract and data change list](CONTRACT_AND_DATA_CHANGES.md), section 5, names the additive data-model changes (exercise metadata and run context, key verification records, one outcome record per attempt, play-out working state, benchmark forms with a training-exclusion constraint, baselines, game measures, activity log, settings versions, research consent, repertoire, normalized position keys, exposure records, deferred-review sessions) and the task that owns each. Its section 3 lists the existing guards those changes widen by forward migration: the durable-intent check on acceptance, the resolution outcome set, the stored snapshot version, and block membership. Projections stay rebuildable and are not sources of truth.
