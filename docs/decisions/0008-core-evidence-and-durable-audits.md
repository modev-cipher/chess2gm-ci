# ADR 0008: Core evidence and durable audits

**Status:** Engineering design selected as a draft on 2026-10-25; partial foundation tested; complete feature and release acceptance open.

## Context

The approved product requires immutable first-attempt evidence, independent repair before clues, and receipt release after resolution. Server-default audits must survive client disconnects. The owner authorized correction of existing foundations and specification handoff, while preserving implementation and excluding frontend/mobile/UI/UX work.

## Decision

Use the application-owned PostgreSQL schema for active principal/run ownership, draft compare-and-swap/forks, immutable submissions and atomic durable job intent. Freeze position/mode/drill/root/history and the evaluator across cognitive retries. Transport retries reuse identity. Canonical V2 bytes and digest have a restricted, cross-runtime tested protocol; V1 evidence stays unchanged. V2 is a draft, not a released API.

A job owns required work units and a fenced lease epoch. Objective position work and rubric/human assessment carry different evidence. Required coverage, not merely node scores, gates completion. Reclaim/cancel rejects stale publications; operational recovery preserves configuration. Analytic reprocessing appends lineage and never replaces a submission's original completed operational baseline.

Resolution retains original correctness and verifies the latest committed work. Challenge repair covers that current snapshot's canonical faults, while preserving Attempt 1 separately. Precommit give-up creates no submission. Help authorization counts conservatively before delivery acknowledgement; solution authorization commits with give-up. All learner reads use owner/stage/block-safe projections.

## Consequences and gates

The [core blueprint](../BACKEND_CORE_BLUEPRINT.md) and executable contracts specify details. The [decision register](../specification/core-decisions.json) distinguishes selected designs from implementation and external-evidence gates. Thirty days is only a guest credential fixture/example, not an approved retention policy. Public retention/backup periods, spending limits and acceptable artifact obligations remain owner policy gates before launch.

Existing migration/repository/rules/specification checks establish only their actual scenarios. Typed audit/review boundary migration, public identity/controllers, real workers/adapters, calibrated grading and deployed least-privilege/restore/capacity remain open. An asserted hash is not verified artifact contents; injected audit fixtures are not engine findings. These decisions neither reduce the full training scope nor require an extra broker/service fleet without evidence.
