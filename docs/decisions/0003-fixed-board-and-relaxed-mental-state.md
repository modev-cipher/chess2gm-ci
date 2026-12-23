# ADR 0003: Fixed board and relaxed mental state

**Status:** Confirmed.

## Context

The supplied research and drafts evolved across several iterations. [Product decisions](../PRODUCT_DECISIONS.md) identifies the confirmed owner behavior; [errata](../VALIDATION_ERRATA.md) records supersessions.

## Decision / proposal

Root sprites stay fixed during mental analysis. Guided/Standard validate both modalities; Strict records raw coordinate moves silently. Illegal imagined descendants cannot be engine positions.

## Consequences and verification

Use the canonical contracts, state transitions and traceability rather than duplicating divergent rules here. Apply the relevant task acceptance checks; implementation and device/provider effectiveness remain unverified until observed. Any material change to confirmed behavior is an owner decision. Open evidence gates are tracked in [open questions](../OPEN_QUESTIONS.md).
