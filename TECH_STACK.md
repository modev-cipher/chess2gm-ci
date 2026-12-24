# Approved stack and verification toolchains

The owner confirmed product behavior, the one-repository `apps/web` + `apps/mobile` + `apps/api` + `packages/*` structure, and subsequently **Rust Axum + Tokio + SQLx + PostgreSQL** with contract-validation safeguards. chess2gm is independent of txtCast infrastructure and product policy. The [hybrid/frontend review](docs/HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) records the researched direction approved on 2026-10-21. Foundation package/Cargo manifests and locks now exist; exact checks and remaining scope are in execution progress.

## Executable documentation toolchain

Exact documentation-only dependencies are TypeScript 5.7.3, Zod 3.24.4 and chess.js 1.4.0, locked in [docs/package-lock.json](docs/package-lock.json). They compile boundary specifications and replay synthetic chess fixtures. They do not scaffold or select the application framework.

## Approved direction and acceptance status

| Area | Planned approach | Acceptance before implementation lock |
| --- | --- | --- |
| Application layout | One repository with web, mobile, shared API and packages is confirmed | Actual client/runtime boundaries, supported targets and release sequencing |
| API | Rust Axum + Tokio + SQLx + PostgreSQL approved | Bounded CPU/I/O scheduling, durable jobs/recovery and actual database/migration/load acceptance |
| Web/mobile UI | React + TypeScript + Vite + Tailwind SPA approved; Tauri 2 first mobile implementation | Actual AI Studio/frontend build, browser/device/lifecycle tests and platform adapters |
| Shared domain | Pure Rust native/WASM foundation implemented with cozy-chess 0.3.4; esca 0.4.0 is optional for bulk PGN | Native/WASM parity, full parser coverage/bounds/license inventory; relaxed state and pedagogy remain our code |
| Runtime contracts | Generated Rust foundation DTOs and V2 capture validation implemented; remaining audit/review migration pending | Accepted/rejected fixture parity, cross-field validation, null/numeric/hash semantics and generated-output drift checks |
| Local persistence | Browser IndexedDB/Dexie-style adapter; native SQLite repository proposed for mobile | Transactions, quota/recovery, migration, suspension and immutable attempt tests on both clients |
| Cloud persistence | PostgreSQL + SQLx approved; provider open | Identity provider, authorized sync, migration/query metadata and chosen deployment |
| Objective engine | Server-native Stockfish approved by default for mobile/weak devices; optional desktop WASM; curated caches | Durable job contracts; exact artifacts/hashes, UCI smoke test, capacity, performance and rights |
| Human model | Preserve Maia-3 intent; server inference approved for default mobile path | OQ-11 plus adapter/history/WDL semantics, weight/export rights and actual resource measurements |
| UI state | Explicit statechart and normalized immutable submissions | State and recovery tests; XState/Zustand/Immer are candidates |
| Board | Renderer behind a narrow port | Owner licensing choice and actual fixed-board/mental-origin prototype |
| Language formatting | Optional server call over verified symbolic facts, local templates fallback | Provider/model choice, cost cap, privacy and leakage evaluation |
| Verification | Contract, chess fixture, detector, browser/native-device/accessibility and composition tests | Selected versions and executed evidence for each target; research-probe results are not application acceptance |

## Corrections from observed upstream evidence

The npm registry returned stockfish 18.0.0. It did not list maia3-js 0.1.4; available versions observed were 0.1.0 and 0.2.0. Do not install the nonexistent draft pin or silently claim a replacement was approved. Package metadata labels the JS adapter MIT; the official CSSLab Maia-3 Python repository declares AGPL-3.0. These are different artifacts. The inspected 5M model card did not state a license in its metadata. Model redistribution/use and the exact adapter must be resolved in S-02 before shipping. [Evidence ledger](docs/SOURCES.md).

Keep Stockfish and Maia adapters independent of UI. Cache objective analysis by complete position/history and evaluator settings; human predictions additionally depend on history, rating inputs and model/configuration. A UCI similarity or worker boundary does not by itself settle licensing. No speculative “compatible with all future Stockfish versions” guarantee is part of this specification.

## Stockfish server artifact

T-008-01 verified the official Stockfish 19 Linux x86-64 universal archive, executable and NNUE. The artifact and the provisional UCI options and limits are recorded in the [engine verification evidence](docs/execution/evidence/2026-11-19-engine/README.md). The owner approved the exact server artifact on 2026-11-19. Browser and mobile artifacts have separate requirements.

## Historical stable version seed observed on 2026-10-20

This table preserves the 2026-10-20 registry observation and proposal status, including the then-unrun statements in its cells. It is not a current installed-dependency inventory. Current manifests/locks and the dated implementation sections below record later execution; none establishes full production acceptance. Persist exact direct pins plus transitive lockfiles/toolchain versions when scaffolding is authorized; pin deployed image/binary digests as well. Recheck releases/security and run applicable checks before adopting updates. A stable release alone does not establish absence of vulnerabilities. The [registry snapshot](docs/references/hybrid-review-2026-10-20/registry.json) records versions, MSRVs, engines and peer ranges.

| Component | Exact version seed | Compatibility / status |
| --- | --- | --- |
| Rust toolchain | 1.99.1 | Current stable channel observation; research checks used installed 1.98.0, not this proposed toolchain |
| Axum | 0.8.9 | MSRV 1.80; selected backend family approved |
| Tokio | 1.54.0 | MSRV 1.85; enable multithread runtime explicitly and bound CPU work |
| SQLx | 0.9.0 | MSRV 1.94.0; explicit `postgres`, `runtime-tokio`, `tls-rustls`, `macros`, `migrate`; query metadata/DB gates remain |
| PostgreSQL | 18.6 | Current supported stable minor per upstream; 19 RC1 excluded as prerelease; no local DB integration run |
| Serde | 1.0.229 | Candidate DTO serialization dependency; closed-object/numeric policy explicit |
| cozy-chess | 0.3.4 | Legal core candidate, scoped native checks only |
| esca | 0.4.0 | Permissive PGN candidate, default features disabled, `pgn` enabled; broad corpus/bounds/WASM review pending |
| wasm-bindgen | 0.2.129 | Candidate Rust library/CLI exact versions must match; WASM build not run |
| Schemars / ts-rs | 1.2.3 / 12.0.1 | Candidate generation, not runtime semantic validation or approved source-of-truth migration |
| Node.js (frontend build tools) | 24.22.0 LTS | Official release index marks LTS; current host 22.23.2 also satisfies observed Vite engine range; no application runtime switch performed |
| React / React DOM | 19.3.1 / 19.3.1 | React DOM peer requires React ^19.3.1 |
| TypeScript | 7.0.2 | Current stable application candidate; existing docs remain on 5.7.3 |
| Vite / React plugin | 8.3.4 / 6.1.2 | Plugin peer Vite ^8; Node ^20.19 or >=22.12; inspect optional compiler plugin peers rather than enabling them implicitly |
| Tailwind / Vite plugin | 4.3.3 / 4.3.3 | Vite plugin accepts Vite 8; CSS support floors constrain mobile WebViews separately |
| Zod | 4.6.7 | Current application candidate only; docs' canonical Zod 3.24.4 schema semantics must survive any migration |

The isolated `cargo check --locked --features backend` checks dependency compilation for Axum/Tokio/SQLx on Rust 1.98.0; it does not prove PostgreSQL connectivity, query-macro/schema correctness, runtime load or the proposed Rust 1.99.1 toolchain. Frontend compatibility here is checked against published engines/peer ranges, not a built app or actual AI Studio container. Sources: [Rust stable manifest](https://static.rust-lang.org/dist/channel-rust-stable.toml), [Node release index](https://nodejs.org/dist/index.json), [PostgreSQL supported releases](https://www.postgresql.org/support/versioning/), [SQLx 0.9 runtime/TLS](https://docs.rs/sqlx/0.9.0/sqlx/), [React plugin metadata](https://registry.npmjs.org/@vitejs/plugin-react/6.1.2), [Tailwind plugin metadata](https://registry.npmjs.org/@tailwindcss/vite/4.3.3).

## Foundation implementation on 2026-10-21

The approved direction is now instantiated in package/Cargo manifests and locks. Installed/tested toolchains are Rust 1.99.1 and Node 24.22.0 with bundled npm 11.19.1 (correcting the proposed npm 11.20.0 tooling label). Tauri 2.12.5 / tauri-build 2.7.4 and CLI 2.12.4 were verified against registry metadata and checked together. Playwright 1.64.1 and Prettier 3.9.10 are development tools. The application uses Zod 3.24.4 for the foundation response parsers, retaining the canonical training baseline; the old Zod 4.6.7 seed remains a possible explicit migration rather than an implicit semantic change. Generated foundation health/replay DTOs do not constitute a full T-002 training-schema migration.

The older seed table records the prior research observation, not the latest execution result. The foundation now builds Rust/WASM and React/Vite, type-checks and exercises selected browser/core cases; PostgreSQL readiness is tested separately against PostgreSQL 18.6. Android ARM64 shell type-checking does not prove packaging, mobile behavior or iOS support. See [actual evidence](docs/execution/evidence/2026-10-21-foundation.json).

## Core correction status on 2026-10-25

V2 capture/canonical bytes and native/WASM core checks, the PostgreSQL repository/migration foundation and specification regressions are preserved. V2 remains a draft contract, with complete typed audit/review transport, public identity/controllers, real workers/adapters and calibrated grading still pending. [Core blueprint](docs/BACKEND_CORE_BLUEPRINT.md) and [decision register](docs/specification/core-decisions.json) govern these boundaries. Artifact labels/hashes are not proof of file contents or rights. The current review excludes frontend/mobile/UI/UX acceptance.

## Observability implementation on 2026-12-11

`T-023-05` structured, redacted JSON-line logging (keyed HMAC-SHA256 principal hashing, allowlisted request/job/panic fields, bounded line lengths) and the separate non-public Prometheus text metrics listener (`/metrics` via `metrics_router` on loopback by default) are implemented in `apps/api/src/observe/` using the existing exact-pinned workspace crates (`serde_json`, `ring`, `axum`, `tokio`, `time`, `getrandom`) with zero additional external dependencies (`Cargo.lock` unchanged).
