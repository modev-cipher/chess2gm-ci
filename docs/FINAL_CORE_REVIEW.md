# Final core consistency review — 2026-10-25

This review covers core logic, architecture, database, contracts, decisions and task definitions. Existing implementation and approved full training scope are preserved. Frontend, mobile and UI/UX behavior/acceptance are excluded. This is scoped self-review, not independent assurance or a complete backend implementation.

A subsequent [database-focused review](DATABASE_DESIGN_REVIEW.md) adds migration 0008, integrity/concurrency/scaling corrections and current verification. Counts below describe this earlier core pass and are preserved as dated evidence.

## Corrections made

| Gap found | Correction and verification boundary |
| --- | --- |
| Drafts could change drill/context or use unsafe revision values | Repository now compares frozen run/position/mode/drill/root/history and active principal before saving; safe revisions are bounded. An isolated database regression reproduced the earlier acceptance and checks rejection. |
| Rubric work required a fake objective score | Objective and assessment work are distinct. PostgreSQL permits typed-boundary assessment objects without a score; specification packets require appropriate assessment coverage. Actual planner/grading implementation is pending. |
| Precommit give-up required an invented submission | Forward migration and V2 resolution/receipt contracts allow null submission/audit identities only for a no-attempt give-up. No cognitive attempt is created. |
| Resolution could certify older work or analytic reprocessing | Original correctness remains pinned; current work must use the latest submission's canonical original-config audit or complete challenge repair of its faults. Reprocess lineage remains separate; self-superseding audit links are rejected. |
| Canonical numeric expansion could exceed raw input limits | Both raw and canonical bytes are bounded. Native regression exercises compact integral-number spellings that expand during canonicalization. |
| Nonfinite grades, weak challenge provenance and omitted rubric allocations | V2 finite numeric bounds, immutable context/manifest, complete canonical challenge sources and explicit authored defense/alternative/bonus credit rules. Shape/bounds validation remains separate from chess scoring. |
| Sparring receipt omitted the current assessment | V2 receipt includes the latest canonical assessment plus separate verified challenge repair; it retains the original baseline and does not invent a new sound submission. |
| Stale proposal text, misleading task statuses and hidden defaults | Current approvals are distinguished from dated observations; all task statuses/dependencies are checked together. Thirty days is a guest fixture/example, not an approved public retention policy. |
| Documentation-only checks could imply broader readiness | Separate core-only native/Node-WASM/generated-contract checks and an isolated PostgreSQL fixture; no UI/device/engine/model/deployment claims. Historical evidence and the first six migrations remain preserved. |

## Design status and next implementer

[Product decisions](PRODUCT_DECISIONS.md) remains authoritative. [ADR 0008](decisions/0008-core-evidence-and-durable-audits.md), [blueprint](BACKEND_CORE_BLUEPRINT.md) and [decision register](specification/core-decisions.json) distinguish confirmed product behavior, selected draft engineering design, provisional settings and open implementation/evidence gates. V2 2.0.0 is a draft contract, not a released API. T-002/T-007 remain IN_PROGRESS; no training feature acceptance was promoted by this cleanup.

The next implementer has explicit contracts and task acceptance for full typed audit/review migration, public credential transport/authorization/controllers, real coverage planning and process supervision, exact engine/model runtime artifacts and rights, calibrated detectors/rubrics and usable source exercises. Import/sync/export/purge and deployed least-privilege/restore/capacity checks also remain open. The current API still exposes health/readiness only. Raw repository audit/receipt access is internal, not a public controller.

Public retention/backup periods, spending limits and acceptable artifact obligations remain owner policy gates before launch. None is silently decided by a test fixture. Complete dead-position/fortress reasoning, intended-move draw-claim evaluation and an explicit learner claim action remain scoped implementation/version gates, not asserted support.

## Verification evidence

Observed checks passed:

- `npm run verify:core`: core formatting/Clippy, 13 native behavior tests, generated-contract drift, contract-package typing, three Node-hosted release-WASM checks and documentation verification. The normal native run deliberately ignores four database tests; they were executed separately below.
- `npm run test:postgres -- --evidence-dir docs/execution/evidence/2026-10-25-final-core-review/final`: four explicit tests passed against its isolated PostgreSQL 18.6 instance with all seven migrations. The test instance was removed. These are fresh-database migration/repository checks, not a populated production upgrade, non-owner role or backup-restore rehearsal.
- `npm --prefix docs ci --ignore-scripts` and the final `npm --prefix docs run verify`: 25 preserved legacy fixtures, 10 complete legacy examples, 67 preserved reference hashes, and 23 V2 contract/task/decision checks passed. Relative-link/document counts and actual UTC check date remain in the generated [documentation results](verification/results.json).
- Original migration 0001–0006 hashes and the 17-case shared snapshot corpus match the preserved 2026-10-24 handoff. Scoped changed-source formatting checks passed.

The exact command outcomes, logs, source hashes and limits are recorded in [review evidence](execution/evidence/2026-10-25-final-core-review/evidence.json). The originally failing database cases and failing schema regressions are retained alongside corrected runs. Audit findings in protocol tests are injected fixture data, not engine/model output. Final schema/document checks were rerun after the last receipt correction; unchanged native/database code was not represented as engine or deployment acceptance.

## Source and review limits

The concurrent work-result correction rereads unit state after acquiring the parent-job lock, consistent with PostgreSQL's [Read Committed visibility](https://www.postgresql.org/docs/18/transaction-iso.html) and [row-lock behavior](https://www.postgresql.org/docs/18/explicit-locking.html). Those references do not prove all concurrent execution schedules were tested. Current-position and intended-move draw claims are distinct in the [FIDE Laws](https://handbook.fide.com/chapter/E012023); the present wrapper does not implement an explicit learner claim-action API. No new model/license clearance, detector accuracy, production load, backup restore or teaching-effectiveness evidence was obtained.
