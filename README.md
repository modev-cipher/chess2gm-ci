# chess2gm — GM Calculation Workbench

Train calculation and practical decisions across tactics, quiet improvement, defense, conversion and exact endgames. Record imagined branches on a fixed root board, commit the analysis, investigate mistakes and see a detailed receipt after resolution. Objective chess evaluation and human move plausibility remain separate signals.

**Status (2026-10-21):** The owner approved the independent multi-client architecture and implementation has started. The foundation includes a React/Vite web preview, an Axum API with separate liveness/PostgreSQL readiness, a native/browser-WASM legal core, generated foundation contracts and a Tauri mobile scaffold. Analysis capture, immutable attempt persistence, durable audit jobs, engines and the learning loop are subsequent tasks; the preview does not simulate grades or engine results. Mobile compilation is separate from actual Android/iOS device acceptance.

Read [Product decisions](docs/PRODUCT_DECISIONS.md), [the execution plan](PLAN.md) and [current progress](docs/execution/PROGRESS.md). The [documentation index](docs/README.md) routes the full specification. chess2gm is independent of txtCast infrastructure and policies. Books/research/extractions are preserved design inputs, not shipped ingestion features or licensed application content.

**Core update (2026-10-24):** The [core/database blueprint](docs/BACKEND_CORE_BLUEPRINT.md) records corrected version-2 contracts, history/draw semantics, immutable evidence, transactional submission/job acceptance and worker fencing. Partial Rust/repository/migration work is preserved; T-002/T-007 acceptance and the training loop are incomplete. The current correction pass focuses on core logic/specifications and leaves further feature implementation to the next implementer. No database deployment or new public training endpoint is claimed.

**Database review (2026-10-25):** [Design and evolution contract](docs/DATABASE_DESIGN_REVIEW.md) covers integrity corrections, justified complexity, scaling limits, added columns and future schema gates. Eight migrations preserve the original history; no production throughput or full product-database completion is claimed.

**Core execution review (2026-10-25):** [Service contract and validation](docs/CORE_EXECUTION_REVIEW.md) follows the database review with command concurrency/retry rules, per-unit worker input identity, challenge timing and consistent stage projections. Corrections apply to the draft specification; full typed service/controllers and authentic assessment remain implementation gates.

**Training-intelligence review (2026-10-25):** [Product logic and validation](docs/TRAINING_INTELLIGENCE_REVIEW.md) aligns daily selection, own-game mining, fault/credit meaning, coaching, calibration and adaptation. Nine owner-confirmed training choices are recorded separately from unvalidated algorithms and learning effects. Existing implementation and research are preserved.

## Run the foundation

Use Node **24.22.0** (see `.nvmrc`, bundled npm **11.19.1**). Rust **1.99.1** and the WASM target are declared in [rust-toolchain.toml](rust-toolchain.toml). Install the matching WASM binding CLI once:

```sh
nvm install
npm ci --ignore-scripts
cargo install wasm-bindgen-cli --version 0.2.129 --locked
npm run dev
```

`npm run dev` generates contracts, builds WASM/API, starts the API at `127.0.0.1:3001`, then serves the web app at `http://127.0.0.1:5173`. It owns and shuts down its API/Vite child processes. The combined command uses these fixed local ports; standalone `npm run dev:api` supports `CHESS2GM_BIND`. `WASM_BINDGEN` can specify an exact 0.2.129 executable. A project-local installation at `.local-tools/wasm-bindgen/bin/wasm-bindgen` is also detected.

### Train locally with real content

```sh
npm run local
```

`npm run local` needs Docker and the pinned Stockfish 19 at `.local-tools/stockfish-19/stockfish-linux-x86-64-universal` (see the engine record below). It starts a PostgreSQL 18.6 container (`chess2gm-local-pg` on `127.0.0.1:55432`, data in the `chess2gm-local-pgdata` volume), builds contracts, WASM and the API, applies migrations and settings, then seeds `content/items` and `content/lessons`. Each item is imported as a draft, verified with the hash-checked engine and admitted only through the admission gate; unchanged items are skipped on later runs. It then starts the API with the engine on `127.0.0.1:3001` and the web app at `http://127.0.0.1:5173`. The database password is generated once into `.local-tools/local-db.json` (gitignored) and passed only through the environment. Ctrl+C stops the API and web app; `npm run local:stop` stops the database and `npm run local:reset` deletes it, its volume and its password. Sign-in delivery, payments, platform game fetchers and other external services stay off.

Seed content by hand with `items seed <items-dir> [--lessons <dir>] [--depth N] [--margin-cp N]` (`target/debug/items`, `DATABASE_URL` and `CHESS2GM_ENGINE_PATH` set). Without an engine it imports drafts only.

For UI-only iteration (including environments without Rust), `npm run dev:web` serves the existing committed generated contracts. The gitignored WASM output is built by `npm run build:wasm`; type checks and production web builds need it, so they require the Rust/WASM toolchain. An unavailable API is shown honestly; the UI does not need engines/models. Actual Google AI Studio container/import compatibility remains a separate check. `VITE_API_BASE_URL` is public configuration, never a place for credentials.

The server reads optional `DATABASE_URL` from its process environment. It does not load `.env` automatically. Without a database, liveness returns 200 and readiness returns 503. Supply your own local PostgreSQL 18.6 connection explicitly when testing readiness; [.env.example](.env.example) documents variable names. Never put this credential in a client bundle.

With a database, `CHESS2GM_AUDIT_WORKERS` sets the worker task count and defaults to one. Set it to zero to leave jobs queued. The supervisor reconciles ended jobs at startup and every `CHESS2GM_RECONCILE_SECONDS` seconds, which defaults to ten. A verified Stockfish installation enables objective work and authored rubric assessment. A complete grade requires a validated rubric bound to the capture and coverage of the sealed work and required capabilities and detectors. `CHESS2GM_RECOVERY_LIMIT` sets the number of recovery jobs allowed per submission and defaults to two.

The server verifies the pinned native Stockfish binary and sibling NNUE when `CHESS2GM_ENGINE_PATH` is set. Readiness reports verification through `X-Chess2GM-Audit-Engine`. The API continues to serve when an artifact is unavailable. See the [engine artifact record](docs/execution/evidence/2026-11-19-engine/README.md) for installation inputs and scope.

The evaluator manifest binds the rubric assessment version and enabled detectors. The optional `CHESS2GM_FORCING_REPLY_MARGIN_CP` sets a positive centipawn margin and enables the forcing-reply detector. Without it, an authored requirement for that detector remains unassessed. Existing engine-only manifests still support their original objective work.

Authenticated import jobs use `POST /api/imports`, `GET /api/imports/{importId}` and `POST /api/imports/{importId}/cancel`. `CHESS2GM_IMPORT_MAX_GAMES` defaults to 2,000 and is captured when a job is queued. The fixture worker exercises paging and resume in the disposable PostgreSQL suite. Public provider adapters are a later task.

The UCI pool reads `CHESS2GM_ENGINE_PROCESSES` when configured and defaults to one process. Run the separate real-engine tests with the approved files.

```sh
CHESS2GM_ENGINE_PATH=/absolute/path/to/stockfish-linux-x86-64-universal \
  cargo test --locked -p chess2gm-api real_stockfish_ -- --ignored --skip real_stockfish_postgres_ --test-threads=1
```

Run the Stockfish-backed storage checks against disposable PostgreSQL with the approved binary and NNUE.

```sh
CHESS2GM_ENGINE_PATH=/absolute/path/to/stockfish-linux-x86-64-universal \
  npm run test:postgres -- --with-engine
```

## Verify implementation

```sh
npm run verify
npm --prefix docs ci --ignore-scripts
npm --prefix docs run verify
```

`npm run test:contracts` runs the TypeScript capture validator and digest checks against the shared snapshot corpus. Native Rust and Node-hosted WASM use the same corpus in `npm run verify`.

The application checks cover formatting, negative import-boundary enforcement, generated-contract drift (compared in a temporary directory, never rewriting committed files), TypeScript after a fresh WASM build, Clippy with warnings denied, Rust/core fixtures, production web build and Chromium/WASM execution. Browser WASM runs through the Vite development worker; the production bundle does not yet include the worker. Replay accepts standard UCI only (`e1g1`, not king-captures-rook `e1h1`). Install Chromium if needed with `npm exec -- playwright install chromium`. PostgreSQL integration is deliberately explicit:

```sh
DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/chess2gm cargo test --locked -p chess2gm-api --test health -- --ignored
```

This single health test checks actual `SELECT 1` readiness. The separate isolated core fixture below additionally exercises migrations, submission transactions, lease recovery and audit publication. Documentation verification uses its own TypeScript/Zod/chess.js toolchain and preserves the historical and corpus hashes.

For the preserved core/database foundation, `npm run test:postgres` creates its own disposable PostgreSQL 18.6 instance and exercises migrations, repository transactions, ownership, lease reclaim/cancellation, retained audit baselines, assisted resolution and the timed-block disclosure barrier. It does not use a supplied `DATABASE_URL` or apply migrations to another project's database. These fixtures inject audit evidence and do not run chess engines. See the [core handoff](docs/BACKEND_CORE_BLUEPRINT.md) for scope and remaining acceptance.

Run `cargo run --locked -p chess2gm-api --bin sweep -- runs` against `DATABASE_URL` (with optional `--limit N` or `CHESS2GM_SWEEP_BATCH`) to close runs idle beyond `settings.runAbandonAfterDays` in bounded batches.

Run `node scripts/bench-admission.mjs` to measure submission admission and fixture audit planning against disposable PostgreSQL. It writes `test-results/admission.json` by default and accepts an output path as its first argument.

With the approved engine and NNUE installed, run the Stockfish capacity matrix on Linux.

```sh
CHESS2GM_ENGINE_PATH=/absolute/path/to/stockfish-linux-x86-64-universal \
  node scripts/bench-admission.mjs --capacity
```

## Mobile foundation

[apps/mobile](apps/mobile/package.json) owns Tauri and [apps/web](apps/web/package.json) supplies its frontend build; [packages/chess-domain](packages/chess-domain/Cargo.toml) remains framework-free. `npm run build:mobile-ui` builds the shared UI. Native shell checks:

```sh
cargo check --locked -p chess2gm-mobile
rustup target add aarch64-linux-android
cargo check --locked -p chess2gm-mobile --target aarch64-linux-android
```

Android project initialization/build/device tests require the actual Android toolchain. iOS requires macOS/Xcode. No device support is inferred from a Rust target check. The shell has no filesystem/shell/engine plugin permissions. Production API origin/CSP, auth/deep links, native persistence, icons/signing and lifecycle acceptance must be completed before distribution. The included original rook icon is a foundation asset, not final branding.

## Product invariants

- Guided/Standard validate both tap and drag. Guided checkpoints are verified immediately; Standard self-anchors are assessed after submission.
- Strict records explicit origin/destination without legal hints, legality rejection or pre-commit reminders.
- Every training node/submission records mode. Guided and unassisted telemetry stay separate.
- First submission/audit and initial faults remain immutable. Cognitive retries and final resolution append evidence; network retries reuse identity.
- A staged deep-analysis run offers a blind check after its first commit. Confirm with `POST /api/runs/{runId}/blind-check` using a `commandKey` and `action` of `CONFIRM`, or commit a revision with `blindRevision: true`. The server reserves capacity for that revision. `CHESS2GM_MAX_PENDING_PER_PRINCIPAL` must be at least two. The reservation lapses after `CHESS2GM_BLIND_CHECK_RESERVATION_MINUTES` (default 30, at most 1,440) and never counts for an erased or expired player; a lapsed reservation does not block that player's revision.
- Flawed submission → unassisted self-check → retries/help → pinpointing/sparring if needed → receipt after resolution. No solution-bearing self-check payload.
- Mobile/weak-device auditing defaults to backend workers/caches; optional local engines do not become mandatory downloads. Server capacity scales with work/user growth while audit correctness remains fixed.

## Core-only final review

For the current core/logic correction scope, run `npm run verify:core` with the pinned Node/Rust/WASM prerequisites above, then `npm run test:postgres` for its separate disposable database fixture. The first command excludes frontend/mobile/UI/UX checks; it runs pure WASM in Node. The database fixture ignores caller database URLs and writes a redacted log to `test-results/core-postgres` by default; use `-- --evidence-dir PATH` for a dated evidence directory.

[Final core review](docs/FINAL_CORE_REVIEW.md), [blueprint](docs/BACKEND_CORE_BLUEPRINT.md) and [decision register](docs/specification/core-decisions.json) distinguish corrected foundations from pending implementation/engine/rights/calibration/operational gates. T-002/T-007 remain partial; the complete backend is not claimed ready or implemented.
