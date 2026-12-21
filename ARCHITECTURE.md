# Architecture

For the core/database corrections reviewed on 2026-10-25, [BACKEND_CORE_BLUEPRINT.md](docs/BACKEND_CORE_BLUEPRINT.md) specifies concrete module ownership, versioned contracts, schema groups, transactions, original-audit preservation, assisted repair and fenced worker recovery. Existing partial implementation is preserved. The current pass completes core specifications/handoff, with further feature implementation assigned to a later implementer; frontend/mobile/UI/UX work is excluded from this pass.

**Status:** Product boundaries specified; the owner confirmed one repository with `apps/web`, `apps/mobile`, `apps/api` and `packages/*` on 2026-10-20. The owner approved the reviewed Rust/React-Vite/Tauri-first/hybrid direction on 2026-10-21. Foundation implementation has started; engine/device/full-training acceptance and deployment remain pending. See [open questions](docs/OPEN_QUESTIONS.md).

The [database design/evolution contract](docs/DATABASE_DESIGN_REVIEW.md) supplements the core blueprint with stable evidence ownership, effective constraints, transaction ordering, role gaps, bounded growth and future feature schema.

The subsequent [core execution contract](docs/CORE_EXECUTION_REVIEW.md) defines the application layer over those transactions: stale-command preconditions, repeated-command results, sealed assessment work, root-to-target history, distinct unit digests and current-snapshot disclosure. These are module boundaries within the approved API/worker system; runtime acceptance remains open.

## Five composable capabilities

| Capability | Owns | Public input/output | Does not own |
| --- | --- | --- | --- |
| Comp 1: analysis capture | Fixed visual root, mental branch state, input, drafts and mode policy | Position/mode → submitted tree | Engine truth, cloud identity |
| Comp 2: audit | Legal-ancestor gate, objective/human adapters, deterministic deltas, rule evidence and rubric | Submitted tree → internal audit | Learner-facing disclosure timing |
| Comp 3: discovery | Self-check, retries, delivered assistance, sparring and receipt gate | Review projection/events → learner view | Authoritative chess facts |
| Comp 4: personal positions | Public game normalization, import metadata and critical-position selection | Platform/handle → normalized games/positions | Ownership of third-party accounts |
| Comp 5: progression | Attempt-1 baseline, resolution dimensions, mode-specific aggregates and session summary | Immutable attempt/audit/resolution records → profile | Mutating a prior submission or audit |

Compose capture+audit for diagnostics, capture+audit+discovery+progression for daily practice, and personal positions plus the same loop for personal-game review. Later coach features reuse these contracts. An import/worker/UI change must satisfy public contract and composition checks; boundaries reduce coupling but do not guarantee zero regressions.

## Runtime boundaries

Confirmed topology: `apps/web` and an actual mobile application in `apps/mobile` use the shared HTTP service in `apps/api`, with reusable modules under `packages/*`, all in one repository. Responsive mobile-browser behavior alone does not satisfy the mobile-app target. The API stack is now approved as Rust Axum/Tokio/SQLx/PostgreSQL. The foundation uses npm workspaces, React/TypeScript/Vite/Tailwind and a Tauri 2 mobile shell. Process capacity, host, public origin and client release order remain operational/release decisions. This system is independent of txtCast; no shared infrastructure, queues or product assumptions apply.

The approved backend needs bounded CPU/I/O admission, durable job recovery and measured operating limits; Rust does not automatically guarantee latency, memory bounds or queue durability. The approved implementation direction uses a pure Rust domain with native/browser-WASM adapters, cozy-chess legal primitives and esca PGN behind an optional bulk-import feature. Tauri 2 is the first mobile implementation; real device evidence remains required. The [latest independent review](docs/HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) supersedes earlier candidate-only backend language and default client-engine recommendations; it records current registry pins, scoped probes and remaining gates. No cost/load advantage was measured.

Approved hybrid policy: normal calculation uses lightweight local capture/rules; mobile/mobile web and weak devices submit immutable trees to API-owned bounded Stockfish/Maia audit workers or compatible prepared caches. Desktop-local workers are optional, never a mandatory model download. The API orchestrates native engine/model adapters outside request scheduling; no separate fleet is required initially. Audit work may cover many branch positions and omitted replies, retries and sparring; the assisted evaluation-bar drill is an explicit during-entry exception. A server result remains behind the existing self-check/receipt projection boundary. Server modules also own authentication, authorized persistence, public game-import access and optional constrained language formatting. Guest calibration must remain available. Secrets never enter client bundles. Shared domain code must not import UI, browser globals, database adapters, framework internals or credentials. Legal chess and relaxed Strict recording remain separate. Sharing code does not make uploaded client scores authoritative. Offline capture with connectivity required for uncached review is approved. Durable job/storage contracts and lease fencing are selected and partially implemented; the full supervisor/typed transport remains T-007 work. No public tree-submission endpoint is implemented by the foundation.

Suggested future source areas are the three application entry points, shared training UI where the renderer permits it, pure domain/contracts, browser workers and platform-specific adapters. Cargo and JavaScript workspace builds retain explicit generation/version ownership under the selected Rust direction. A mobile shell must have a client-capable entry; web server rendering/actions cannot be assumed to run inside it. React + TypeScript + Vite + Tailwind SPA is now the approved training frontend, suited to AI Studio UI iteration and a Tauri client build. AI Studio documents React plus a Node server runtime, not an arbitrary Rust build host. Framework entry files delegate to modules; foundation application pins and transitive locks are now installed; T-002 must still preserve full canonical training-contract semantics. T-001/T-024 verify actual import/runtime boundaries.

## Data and disclosure flow

Capture draft → immutable submission → internal audit → review-stage projection → independent repair/help events → resolution → detailed receipt → mode-specific progression. Full audits are not the self-check UI payload. Attempt 1 is never replaced by a retry or recalculation. Analytic reprocessing adds a separately versioned audit.

Each worker job carries job/submission identity, input digest, cancellation token and evaluator configuration. Discard stale results after cancellation, mode change or run replacement. Legal terminal positions produce explicit terminal results; illegal imagined states never enter chess engines. Use the last legal ancestor for board-grounded diagnostics.

## Optional client engines and fallback

Multi-threaded WASM is conditional on actual cross-origin isolation and supported assets/headers. Test capability directly rather than assuming a user-agent or viewport proves RAM. Prefer a single-thread worker fallback; lazily load/terminate models under pressure. Model/WASM download, initialization, cold/warm inference, CPU, battery and whole-tab memory need separate measurements. Sequential execution alone does not release resident memory. No universal iOS memory ceiling is asserted.

Under the approved hybrid default, cached/installed UI and rules support offline capture, while uncached full audits and novel sparring need connectivity or optional local engines. The owner approved this offline limitation on 2026-10-21. Missing human policy results are unavailable; do not fabricate probabilities. Local deterministic question templates are the language-service fallback. Route and worker failures preserve submissions and do not lower grades.

Security, privacy, content rights and recovery are specified in [security and rights](docs/SECURITY_PRIVACY_AND_RIGHTS.md), [persistence](docs/DATA_MODEL_AND_PERSISTENCE.md), and [operations](docs/DEPLOYMENT_AND_OPERATIONS.md). These requirements apply to chess2gm's independently selected deployment.
