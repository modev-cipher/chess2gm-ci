# ADR 0005: Immutable first attempt and local-first storage

**Status:** Attempt preservation confirmed; PostgreSQL durable server ownership selected and partially implemented; complete sync and local-adapter acceptance pending.

## Context

The supplied research and drafts evolved across several iterations. [Product decisions](../PRODUCT_DECISIONS.md) identifies the confirmed owner behavior; [errata](../VALIDATION_ERRATA.md) records supersessions.

## Decision / proposal

Append submissions/audits/assistance/resolution separately. Independent repair does not erase baseline faults. Local capture remains available, while remote acceptance requires an active guest/account principal and atomic PostgreSQL snapshot/job persistence before acknowledgement. Optional account sync is separate from required durable remote-audit ownership. Draft conflicts fork; immutable records retain original identities/digests. The [core blueprint](../BACKEND_CORE_BLUEPRINT.md) specifies original audit pinning, latest-snapshot repair, precommit give-up and privileged erasure exceptions. Local-storage, sync and deployed access/restore checks remain pending.

## Consequences and verification

Use the canonical contracts, state transitions and traceability rather than duplicating divergent rules here. Apply the relevant task acceptance checks; implementation and device/provider effectiveness remain unverified until observed. Any material change to confirmed behavior is an owner decision. Open evidence gates are tracked in [open questions](../OPEN_QUESTIONS.md).
