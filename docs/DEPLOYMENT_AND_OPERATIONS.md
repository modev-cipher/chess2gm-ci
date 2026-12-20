# Deployment and operations

## Deployment choice

The one-repository web/mobile/API layout and Rust Axum/Tokio/SQLx/PostgreSQL backend are approved. chess2gm independently owns its infrastructure and queues; no txtCast deployment assumptions apply. Provider/public origin and measured process capacity remain open; the implementation runtime direction is approved. A same-origin public application/API can be served through a reverse proxy even when the applications are separate. Repository count does not determine deployment count or failure isolation. Evaluate API duration/streaming limits, model asset sizes, worker URLs, cross-origin isolation, login behavior and cost before choosing a host. No research ingestion service or preemptive engine microservice fleet is required. The approved hybrid policy requires bounded backend engine/model capacity; see the [review](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md).

Start with one modular API and bounded import processing; add bounded engine/inference workers for the approved hybrid audit path under the same product's operational ownership; additional replicas or queue infrastructure need a demonstrated requirement. For imports that are accepted as restart-resilient background jobs, persist job identity/status before acknowledging acceptance and decouple processing from polling/SSE connections. Define cancellation, deduplication, bounded retries, restart recovery and provider cooldown ownership. A process-local queue cannot coordinate multiple processes sharing the same external provider quota/egress. PostgreSQL audit intent/work units, leases and cooldown storage are selected and partially implemented. The coverage planner and supervisor are exercised with PostgreSQL fixtures. Production engine integration and provider-import processing remain separate acceptance work.

Local capture during an API outage depends on available UI/rules and durable local data, plus entry without a live server response. Under the approved hybrid policy, uncached full audits and novel sparring wait for connectivity unless optional local engines cover them; The owner approved that offline review behavior on 2026-10-21. Two applications alone do not establish offline availability. Validate this degraded flow explicitly. No always-on/serverless cost comparison has been measured.

## Configuration inventory

Version public feature/mode/rubric settings separately from secrets. Server secrets include identity/session configuration, database access and optional language-provider credentials. Model/engine manifests include exact versions, hashes, source/notices and download URLs. Separate development/test/production databases and credentials. Do not store production secrets in source, browser code, logs or docs.

## Release gates

Require application type/lint/boundary checks, contract/fixture/detector tests, learner-flow and authorization E2E checks, supported-device evidence, migration rehearsal, backup/restore test and third-party asset notices. Verify COOP/COEP/CORP/CORS behavior on actual deployment; third-party assets can break isolation. Test single-thread/no-human-policy and offline fallbacks. An empty test suite cannot satisfy a task gate.

## Observe and recover

Track asset load/initialization time, audit queue/search time, worker failure/retry, cancellation/stale results, API errors and sync backlog. Include evaluator configuration and assistance mode but minimize personal content. Alert on meaningful failures and budget violations, not routine learner mistakes. Rate-limit external imports and language calls and expose retryable versus permanent failures.

Roll back application and manifests together with schema compatibility. Keep old immutable evidence readable across migrations. Recompute derived telemetry without overwriting raw submissions. Database restore rehearsals verify submissions, audits, assistance links and resolutions, not just row counts. Document who can restore, rollback or revoke credentials before launch.

## Performance measurements

The historical targets (roughly 60fps interactions, 250ms tap response, 600ms desktop/1500ms mobile for small tree audits, 180MB worker heap) are provisional budgets. Measure cold/warm loads, node count, depth/time budget, model variant, browser/hardware and p50/p95. Actual iOS hardware is needed for Safari memory/lifecycle conclusions; emulation of viewport size is insufficient. Record memory instrumentation availability rather than calling an unsupported API. See [testing](TESTING_AND_ACCEPTANCE.md).

For the approved hybrid audit path, measure engine process count × engine threads, hash memory per process, warm inference sessions, queued tree sizes, cancellation/recovery and p50/p95 cold/warm end-to-end audits. Separate HTTP request limits from durable job lifetime. Bound anonymous calibration workloads without requiring signup; enforce authenticated job ownership where identity exists. Cache hit rate depends on actual user branches/history/rating settings. Server cost and battery benefits are unmeasured; replace historical local-worker latency/memory budgets with measurements appropriate to the selected path.

## Capacity ownership confirmed on 2026-10-21

The owner will add server compute as usage grows. Size worker capacity from active audit load, queue age, tree work, achieved search quality and cache behavior rather than assuming a fixed capacity ceiling from registered-user count alone. Keep HTTP admission separate from durable processing, coordinate leases across workers and reject stale/duplicate completions. Scale without changing the rubric, omitting required branches or converting delay into a chess fault. The API exposes authenticated submission, progress, cancellation and recovery commands. The [core blueprint](BACKEND_CORE_BLUEPRINT.md) describes the persistence and lease foundations. Production capacity is still open.

## Local admission measurement

T-007-07 measured 1, 8 and 32 concurrent clients against disposable PostgreSQL 18.6 with a debug API build and a fixture evaluator. With 32 clients, submission acceptance p95 was 161 ms for 10 units, 173 ms for 1,000 units and 1,227 ms for 16,000 units. At 16,000 units the advisory-lock statement took up to 1,080 ms. Sealing those plans took 25.7–29.6 s across the three cells, including 20.4–22.3 s in 15,999 per-row work-bound count calls. The [benchmark evidence](execution/evidence/2026-11-19-admission/README.md) describes the input shapes, timing boundaries and host.

**Open performance issue.** The 16,000-unit fixture took 46.4–51.1 s from worker startup through audit publication. The provisional interaction and small-tree budgets cover other end-to-end paths. Treat the measured admission and planning bottlenecks as open in T-008-05 and T-023 capacity work, with production release-build and engine-path measurements still required.

## Local Stockfish capacity measurement

T-008-05 completed 48 four-way concurrent objective audit submissions with the approved Stockfish 19 artifact. At four processes, warm end-to-end p95 was 2.18 s for 10 nodes, 7.56 s for 40 nodes and 27.36 s for 150 nodes. At one process, the corresponding observations were 7.57 s, 28.16 s and 99.82 s. The four-process cold RSS peak reached 1,480 MiB for the API benchmark process and its engine children, outside the PostgreSQL container. The local run used a debug build on an i7-12700H host. [Full data and method](execution/evidence/2026-11-19-audit-capacity/README.md)

The smallest four-process p95 exceeded the provisional 1.5-second mobile small-tree budget before transport or device work. The proposed follow-up compares 50,000 nodes and 250 ms for latency and objective evidence quality before a manifest change.

## Core acceptance and policy gates

The explicit isolated PostgreSQL fixture tests migration/repository behavior as its own database owner; it does not prove deployed least-privilege grants, RLS, backup restoration, zero-downtime upgrades or capacity. Keep the original migrations immutable and add forward migrations for corrections. Test deployment roles that cannot own/alter tables, cross-principal reads/writes, authorized purge/export, restored evidence links, credential revocation and recovery from failed work before public operation.

Public guest/data/log/backup retention periods, spending caps and acceptable artifact obligations are owner policy gates, not defaults inferred from examples. G-05/G-06 in the [decision register](specification/core-decisions.json) remain open. Exact manifests must be checked against actual engine/network/model bytes and normalized settings; an asserted immutable hash alone does not verify the artifact. `npm run verify:core` excludes UI/mobile checks; `npm run test:postgres` separately owns and destroys only its test instance.

## Database evolution and service roles

Follow the [database evolution/locking contract](DATABASE_DESIGN_REVIEW.md). Current protocol functions use SECURITY INVOKER, so EXECUTE-only grants do not yet provide a usable least-privilege worker boundary. Harden and test the selected separately owned function boundary before deployment; granting broad UPDATE is not equivalent. Rehearse populated online/additive changes, immutable-record compatibility, pool/lock/admission behavior, active-work cancellation during erasure, tombstone replay after restore and shared-record retention. The small populated 0007→0008 fixture is evidence for that upgrade only, not production online migration/restore or capacity acceptance.
