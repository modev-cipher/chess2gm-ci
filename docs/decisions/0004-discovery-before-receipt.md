# ADR 0004: Discovery before detailed receipt

**Status:** Confirmed.

## Context

The supplied research and drafts evolved across several iterations. [Product decisions](../PRODUCT_DECISIONS.md) identifies the confirmed owner behavior; [errata](../VALIDATION_ERRATA.md) records supersessions.

## Decision / proposal

After a flawed commit provide unassisted self-check and retry/early exit, then requested/needed pinpointing and sparring, then the full receipt. Learner payloads enforce the disclosure boundary.

Amended 2026-11-13: in deep analysis a blind self-check follows every first submission, before any verdict and whether or not a flaw exists. The first submission remains the immutable Attempt 1 and a revision is a new snapshot. If a flaw remains, the sequence above continues unchanged. The step does not apply to fluency or clocked items. The executable contracts do not yet contain it.

## Consequences and verification

Use the canonical contracts, state transitions and traceability rather than duplicating divergent rules here. Apply the relevant task acceptance checks; implementation and device/provider effectiveness remain unverified until observed. Any material change to confirmed behavior is an owner decision. Open evidence gates are tracked in [open questions](../OPEN_QUESTIONS.md).
