# ADR 0002: Objective and human analysis

**Status:** Product intent retained; adapter feasibility open.

## Context

The supplied research and drafts evolved across several iterations. [Product decisions](../PRODUCT_DECISIONS.md) identifies the confirmed owner behavior; [errata](../VALIDATION_ERRATA.md) records supersessions.

## Decision / proposal

Keep objective soundness and human plausibility distinct. Use API-owned bounded server workers by default under the approved hybrid policy; desktop-local workers are optional. Pin exact manifests and preserve explicit partial/unavailable states. Maia-3 adapter/version/weight rights, history/rating semantics and measured operating budgets require S-01/S-02 evidence. No real objective/human adapter is accepted by protocol fixtures. See the [core blueprint](../BACKEND_CORE_BLUEPRINT.md).

## Consequences and verification

Use the canonical contracts, state transitions and traceability rather than duplicating divergent rules here. Apply the relevant task acceptance checks; implementation and device/provider effectiveness remain unverified until observed. Any material change to confirmed behavior is an owner decision. Open evidence gates are tracked in [open questions](../OPEN_QUESTIONS.md).
