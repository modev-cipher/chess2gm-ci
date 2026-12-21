# ADR 0001: Composable capabilities and runtime boundaries

**Status:** Architecture direction approved on 2026-10-21; feature, artifact, operational and device acceptance remains open.

## Context and decision

[Product decisions](../PRODUCT_DECISIONS.md) controls behavior. Five composable capabilities communicate through versioned validated contracts in one repository containing web, mobile, API and shared packages. The owner approved Axum/Tokio/SQLx/PostgreSQL, a pure Rust legal/domain core with cozy-chess and an esca PGN adapter, generated contracts with semantic validation, React/Vite and Tauri-first implementation. This supersedes the proposal status recorded in the dated reviews; it does not establish runtime acceptance.

The approved hybrid direction uses server-default auditing for mobile/weak devices, optional desktop-local evaluation, offline capture and connectivity for uncached review. Capacity scales without dropping required coverage or changing evidence/disclosure rules. This independent product assumes no txtCast infrastructure. See [runtime boundaries](../../ARCHITECTURE.md#runtime-boundaries) and [core evidence/storage decision](0008-core-evidence-and-durable-audits.md).

## Consequences and verification

Enforce import/runtime and mutable-data ownership boundaries in checks. Exact artifacts, provider/origin, process capacity and supported targets require their applicable gates. Complete contract migration must preserve semantic parity, not merely generate types. Independent applications alone do not prove failure isolation or lower cost. Actual foundation evidence and incomplete tasks remain in [progress](../execution/PROGRESS.md); material product changes require the owner.
