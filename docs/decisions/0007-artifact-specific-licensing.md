# ADR 0007: Artifact-specific licensing and provenance

**Status:** Open shipping gate.

## Context

The supplied research and drafts evolved across several iterations. [Product decisions](../PRODUCT_DECISIONS.md) identifies the confirmed owner behavior; [errata](../VALIDATION_ERRATA.md) records supersessions.

## Decision / proposal

Inspect renderer, artwork, engine, adapter, model weights and converted assets separately. Preserve exact source/notices. Worker separation alone is not an automatic proprietary-use clearance; no blanket MIT claim for Maia artifacts.

Also inspect the proposed Rust legal-chess and PGN parser artifacts. Observed shakmaty 0.30.2 and pgn-reader 0.29.1 declare GPL-3.0-or-later; a Rust/WASM wrapper does not remove that gate. Cozy-chess 0.3.4 declares MIT and is the selected implemented legal primitive; esca 0.4.0 is the selected optional PGN adapter. These choices do not clear the complete distributed ingestion stack, content, engines or models. See the [stack review](../STACK_FEASIBILITY_REVIEW.md) and OQ-08.

## Consequences and verification

Use the canonical contracts, state transitions and traceability rather than duplicating divergent rules here. Apply the relevant task acceptance checks; implementation and device/provider effectiveness remain unverified until observed. Any material change to confirmed behavior is an owner decision. Open evidence gates are tracked in [open questions](../OPEN_QUESTIONS.md).
