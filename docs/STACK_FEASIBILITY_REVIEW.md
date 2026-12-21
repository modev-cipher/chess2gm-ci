# Rust, shared domain and mobile feasibility review

**Supersession notice:** The owner's later 2026-10-20 message approves the Rust backend and requires complete product/infrastructure independence from txtCast. The [independent hybrid/frontend follow-up](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) replaces this review's default-client-engine recommendation and candidate-only backend status. Neighbor comparisons below are historical inspected context, not a reason to select chess2gm infrastructure or requirements. Earlier probes retain their limited scope.

Review date: 2026-10-20. Original review status: researched recommendation, not approval of a production stack. The owner approved one repository with `apps/web`, `apps/mobile`, `apps/api` and `packages/*`; Rust, the chess library, contract generation and mobile framework remain candidates.

## Assessment

| Proposal | Assessment | Material condition |
| --- | --- | --- |
| Axum + Tokio + SQLx + PostgreSQL API | Recommended candidate; fits the existing Rust conventions and shared-core direction | Bounded CPU work, durable imports/cooldowns, transactions and measured load behavior |
| Pure Rust domain built natively and for browser WASM | Recommended candidate | Legal and relaxed states remain separate; native/WASM behavioral and serialization parity still required |
| `shakmaty` as that core's legal chess adapter | Technically promising; not cleared for distribution | GPL-3.0-or-later; also applies to the related `pgn-reader` package |
| Rust/TypeScript contract generation | Feasible, with explicit validation ownership | Generated types/schema do not supply all semantic, authorization or persistence checks |
| Tauri 2 mobile | First candidate to prototype, not a verified Android/iOS solution | Device proof for interaction, Stockfish, Maia, persistence, suspension and distribution rights |

The workload still puts interactive objective/human engine computation on the learner's device as the planned approach. Server replay, import normalization and cloud persistence do not automatically imply server-side engine analysis for every submitted node. Moving audit compute to the cloud would be a separate architecture and cost decision.

## Local evidence and its limits

Read the actual manifests/locks and selected implementation files, not only neighboring READMEs:

- `txtCaster-backend/Cargo.toml` declares Axum/Tokio/SQLx/PostgreSQL. Its inspected lock resolves Axum 0.8.9, Tokio 1.53.1 and SQLx 0.8.6. However, the inspected gateway and worker entry points only print initialization messages; the queue module contains a documentation comment. This demonstrates a chosen convention/scaffold, not an operational import queue or a production load benchmark.
- `txtCaster-mobile/src-tauri/Cargo.lock` resolves Tauri 2.11.5, Tokio 1.53.1 and Wry 0.55.1. Its README describes the current Android LAN receiver/audio player and explicitly treats iOS and cloud account/sync work as later scope. The existing Rust/Kotlin bridge and dated HyperOS device evidence are useful integration experience, not chess2gm engine or iOS proof. “Tauri 2” should mean a compatible maintained 2.x selection, not blindly pinning 2.0.0.
- This review host has Rust/Cargo 1.98.0 and Android Rust targets. It is Linux, without an installed WASM target or an iOS/Xcode environment. Those gaps were recorded rather than installing toolchains or claiming platform builds.

The [evidence ledger](references/stack-review-2026-10-20/evidence.json) includes local source hashes and exact probe commands. Neighboring product policies, billing choices and operational guarantees are not imported into chess2gm.

## 1. Backend scheduling, persistence and imports

Tokio's multi-thread scheduler uses work stealing when configured with the relevant feature. It is an async I/O runtime, not a guarantee of bounded latency or memory under arbitrary CPU load. Synchronous PGN parsing or tree traversal inside an async handler still occupies an executor thread. Multiple such jobs can consume all executor threads. [Tokio runtime](https://docs.rs/tokio/latest/tokio/runtime/index.html).

Recommended execution boundaries:

1. Axum handles authenticated requests, admission limits, status and streaming.
2. Async HTTP/SQL work uses Tokio and bounded connection pools.
3. Material CPU work uses a bounded blocking/CPU executor. Limit admitted work before spawning; cap payload size, game count, tree nodes/depth, result size and queued bytes. Small bounded validations can remain inline where measurements justify it.
4. Cancellation is cooperative for started CPU work. Discard stale results using job/submission identity and digest. A timeout or an aborted async handle does not stop a started blocking closure. [Tokio 1.53.1 `spawn_blocking`](https://docs.rs/tokio/1.53.1/tokio/task/fn.spawn_blocking.html).

Node.js is not restricted to one CPU core for the entire service: its worker threads run CPU-intensive JavaScript in parallel. The concern about blocking an event loop is valid; the inference that Rust is the only scalable option is not. Prefer Rust here for the shared native core and existing ecosystem conventions, not an unmeasured Node-versus-Rust performance claim. [Node worker threads](https://nodejs.org/api/worker_threads.html).

PostgreSQL is a reasonable initial durable job store if selected; `SKIP LOCKED` supports competing queue consumers, but it does not serialize requests to an external provider. [PostgreSQL queue-like locking](https://www.postgresql.org/docs/current/sql-select.html).

An import accepted as durable work needs a job ID, persisted status/cursor, cancellation policy, bounded retries and recovery after a process restart. Use one controlled provider dispatcher initially, or explicit shared leases/cooldown state when multiple processes can issue requests under the same quota/egress. An in-memory Tokio channel/semaphore is neither durable nor cross-process coordination. Persist provider pause deadlines when recovery must retain them. Do not evade limits by rotating IPs.

Lichess asks callers to make one request at a time and wait a full minute after HTTP 429; it does not publish a universal fixed limit for every endpoint. Chess.com says parallel requests may be rate limited. These provider constraints remain regardless of backend language. [Lichess guidance](https://lichess.org/page/api-tips), [Chess.com guidance](https://support.chess.com/en/articles/9650547-what-is-the-pubapi-and-how-do-i-use-it).

SQLx is compatible with the proposed PostgreSQL ownership model. Compile-time query checking needs a matching database schema or prepared offline metadata; not every SQLx query API is statically checked. Database transactions/unique constraints must enforce idempotency and immutable attempt/audit identity. Keep imports and remote calls outside long-lived claim transactions. [SQLx 0.8.6 query checking](https://docs.rs/sqlx/0.8.6/sqlx/macro.query.html).

## 2. Shared Rust domain: three build targets, separate engine adapters

The proposed core is a pure library, independent of Axum, SQLx, Tokio, Tauri, DOM APIs and filesystem/network access:

| Caller | Execution | Boundary |
| --- | --- | --- |
| API | Native Rust library | Direct typed calls with bounded scheduling |
| Browser | Rust compiled to WASM in a worker | Thin `wasm-bindgen` adapter |
| Tauri mobile candidate | Native Rust library | Coarse Tauri command/channel adapter |

This shares source and rules, not one identical binary. All targets need conformance checks against the same versioned fixtures. Cargo and the JavaScript workspace remain separate build systems in the same repository; generated WASM/TypeScript artifacts need reproducible builds and stale-output checks. [Rust/JS Serde bridge](https://wasm-bindgen.github.io/wasm-bindgen/reference/arbitrary-data-with-serde.html).

Keep these concerns distinct:

- **Legal chess adapter:** FEN/SAN/UCI parsing, legal transitions and board geometry. Full PGN parsing is a separate parser responsibility, including headers, comments, variations, clocks, malformed input and bounded streaming.
- **Relaxed capture:** raw explicit origin/destination events, optional declared identity, uncertain shadow occupancy and first corruption. A strict legal-position object cannot be the only representation. An invalid imagined move must not cause rejection, legal hints or piece silhouettes in Strict OTB. Its descendants remain excluded from engine input even if their arrangement later appears legal.
- **Training semantics:** prefix-tree structure, mode policy, symbolic evidence, versioned rubric and stage-specific review projections. Rust does not make a proposed detector or endgame heuristic correct; grounded positive/negative cases remain required.
- **Engine adapters:** Stockfish and Maia remain external evaluators with their own artifacts, licenses, histories, configuration and cancellation. They are not replaced by a move-generation crate. Shared replay logic alone cannot authenticate browser-supplied engine scores.

### Chess-library licensing and actual probe

The observed stable releases were `shakmaty` 0.30.2 and `pgn-reader` 0.29.1, both GPL-3.0-or-later with declared Rust 1.97 requirements. `shakmaty` provides legal chess and FEN/SAN/UCI; it does not provide the app's detectors, grader or relaxed mental-state protocol. Selecting it for a distributed proprietary core needs an explicit compatible licensing path; a WASM wrapper is not a blanket exemption. [Shakmaty license](https://github.com/niklasf/shakmaty#license), [workspace manifest](https://raw.githubusercontent.com/niklasf/shakmaty/master/Cargo.toml).

`cozy-chess` 0.3.4 is an MIT-licensed alternative candidate. Its SAN/UCI helpers exist, but full PGN ingestion and production coverage still need evaluation. Its internal castling representation differs from standard UCI; use the conversion helper rather than assuming `e1g1` is the internal move. [Manifest](https://raw.githubusercontent.com/analog-hors/cozy-chess/master/cozy-chess/Cargo.toml), [conversion/SAN helpers](https://raw.githubusercontent.com/analog-hors/cozy-chess/master/cozy-chess/src/util/mod.rs).

The isolated [probe source](references/stack-review-2026-10-20/probe/src/main.rs), [manifest](references/stack-review-2026-10-20/probe/Cargo.toml) and [lock](references/stack-review-2026-10-20/probe/Cargo.lock) replayed F-01–F-11 with both libraries on Linux. All 11 cases per library passed, including first-illegal-ply detection, special-move occupancy and mate/stalemate. The same probe type-checked for `aarch64-linux-android`. This is not a Tauri app build, WASM execution, PGN parser test, detector test or exhaustive chess verification. [Observed results](references/stack-review-2026-10-20/probe-result.json).

## 3. Contracts: generate structure, explicitly validate semantics

Current authority remains [contracts.ts](specification/contracts.ts) and its existing fixtures. Do not replace it merely because this review evaluates a Rust alternative. If Rust is selected, migrate with conformance evidence before changing the canonical contract source.

Recommended target: one set of Rust wire DTOs with Serde naming/tagging, generated JSON Schema and generated TypeScript declarations. Schemars supplies JSON Schema; ts-rs supplies TypeScript; Typeshare additionally targets languages such as Kotlin/Swift. OpenAPI describes HTTP operations, errors/authentication and their payloads; it is not a replacement for semantic validation. Choose the smallest compatible generation pipeline, not every generator at once. [Schemars](https://graham.cool/schemars/), [ts-rs](https://docs.rs/ts-rs/latest/ts_rs/), [Typeshare](https://github.com/1Password/typeshare), [Utoipa](https://docs.rs/utoipa/latest/utoipa/).

Frontend runtime checking is still required. Preserve the current Zod suite as a conformance reference; a generated Zod path must demonstrate faithful coverage of the supported schema subset. If JSON Schema validation is selected instead, use an explicit compatible dialect/validator and retain the semantic checks. Type declarations alone never validate a network response. [JSON Schema dialect considerations](https://ajv.js.org/json-schema.html).

The native probe demonstrated that a deserialized/generated-schema grade with `basePoints=4` and `maxBasePoints=3` remains structurally valid until an explicit semantic validator rejects it. It also demonstrated a wire `u64` value of `9007199254740993` being parsed by JavaScript as `9007199254740992`; ts-rs generated `bigint`, which does not itself change JSON transport.

Required safeguards:

- Enforce numeric bounds, graph connectivity/acyclicity, candidate references, mode consistency, corruption propagation, score/rubric relationships and disclosure stage explicitly in the shared core/controller.
- Specify null versus absent, enum tagging/case, unknown-field policy and old-client compatibility. `serde(deny_unknown_fields)` is available, but policy must match each versioned payload. [Serde attributes](https://serde.rs/container-attrs.html).
- Use bounded safe JSON numbers or explicitly encoded strings for large integers; IDs/hashes stay strings. Finite probability values, time units and score perspectives remain explicit.
- Use JSON-compatible WASM serialization where the contract requires `null` and plain objects. Default `serde-wasm-bindgen` can produce `undefined` and JS Maps. Canonical hashing must not depend on incidental object/map iteration order. [Bridge serialization](https://docs.rs/serde-wasm-bindgen/latest/serde_wasm_bindgen/).
- CI regenerates artifacts and checks for drift; feed identical accepted/rejected cases to Rust native, WASM and frontend validators. Extend the existing 25 protocol/chess cases and 10 examples rather than reducing validation to generated types. Durable immutability and authorized receipt release still require storage/controller checks.

## 4. Mobile: Tauri is a candidate with concrete platform work

Tauri is a strong first candidate because the existing board can remain React/DOM/CSS and the domain can run natively in Rust. Keep pointer animation/hit testing local to the UI; invoke Rust for completed move intents, bounded validation or batched audit work, not every animation frame. Heavy native work needs bounded scheduling, not a synchronous main-thread command or CPU work hidden inside `async`. [Tauri commands](https://v2.tauri.app/develop/calling-rust/).

The mobile shell must bundle a client-capable frontend. It cannot package Next.js server rendering/actions as an offline application. A shared training UI with client-only web/mobile entry points is a candidate; a separate marketing site can still use Next.js. [Tauri Next.js guide](https://v2.tauri.app/start/frontend/nextjs/).

| Subsystem | Browser candidate | Tauri mobile candidate | Unproved gate |
| --- | --- | --- | --- |
| Board/tree input | Shared web UI | Same UI plus platform insets/haptics/accessibility | Real touch, long trees, no Strict hints, screen reader and frame pacing |
| Domain | Worker-hosted WASM | Native Rust through commands/channels | Equal rule version, errors, results and snapshot digests |
| Local records | IndexedDB adapter | App-private SQLite behind a Rust repository adapter | Transactions, migrations, restart/process-kill recovery and sync |
| Model assets | Browser cache | Versioned app-private files/cache | Integrity, space pressure, downloads, memory and rights |
| Stockfish | Pinned WASM worker artifact | Evaluate single-thread WASM in WebView; native integration if needed | Initialization, search/cancellation, CPU/memory/battery and distribution |
| Maia | Verified ONNX web adapter | Evaluate WebView WASM or native ORT Mobile adapter | Exact model/operator/encoder/history/masking/WDL parity and rights |

Tauri's SQL plugin lists Android/iOS support, but that does not validate our migrations. Keep cloud database credentials off clients and expose bounded domain persistence commands rather than unrestricted SQL as the app API. [Tauri SQL](https://v2.tauri.app/plugin/sql/).

### Engine friction

Stockfish browser multi-thread builds require cross-origin isolation; single-thread builds avoid that requirement. A Tauri WebView must be probed rather than assumed equivalent to a desktop browser. Native Stockfish integration would require a separately designed C++/FFI bridge and lifecycle; the normal desktop shell sidecar approach is not a portable mobile plan. The Tauri shell plugin only provides URL opening on Android/iOS. [Stockfish.js](https://github.com/nmrugg/stockfish.js), [Tauri shell support](https://v2.tauri.app/plugin/shell/).

ONNX Runtime documents both browser WASM and Android/iOS native execution. This supports candidate paths, not automatic compatibility of the exact Maia export. Its published Web support table does not establish WebGPU as a portable iOS baseline. Native execution also needs correct chess tensor encoding, available history, move masking, rating inputs and output perspective. [ORT Web](https://onnxruntime.ai/docs/get-started/with-javascript/web.html), [ORT Mobile](https://onnxruntime.ai/docs/get-started/with-mobile.html).

Observed `maia3-js` 0.2.0 metadata still depends on chess.js and declares MIT for the adapter; the advertised bundled 5M model is approximately 21 MB, not the obsolete 2.4 MB estimate. No Maia inference/parity run was executed here. Official Maia code declares AGPL-3.0, while the inspected 5M weight card metadata still lacks a license field. Converted weights are a separate artifact. Rights/redistribution and exact artifacts remain open; do not conflate JavaScript adapter rights with model rights. [Observed adapter metadata](references/stack-review-2026-10-20/maia-js-selected.json), [official code license](https://github.com/CSSLab/maia3/blob/main/LICENSE), [weight metadata](https://huggingface.co/api/models/UofTCSSLab/Maia3-5M).

WebView suspension/process death requires durable checkpoints and restoration. Do not assume timers, workers or engine jobs continue in the background. Native bridges for lifecycle functionality may involve Kotlin/Swift; existing Android bridge code is not an iOS implementation. iOS requires a macOS/Xcode build environment. [Mobile plugins](https://v2.tauri.app/develop/plugins/develop-mobile/), [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

### Alternative runtime

React Native is the main alternative if native UI/accessibility or native inference integration proves more suitable. It has an official ONNX Runtime binding. It would require a mobile rendering/gesture layer rather than directly reusing the DOM board; a Rust core still needs an appropriate native bridge. This review did not implement or benchmark that alternative. [ORT React Native](https://onnxruntime.ai/docs/get-started/with-javascript/react-native.html).

## Recommendation and decision gates

Recommend the Rust API and pure Rust domain direction, with a separate licensing/library decision. Favor Tauri as the first mobile prototype because of shared UI and local Rust integration, while keeping final mobile selection gated on the hardest engine/device path. No app stack was selected or scaffolded by this review.

| Gate | Acceptance before claiming compatibility | Existing work owner |
| --- | --- | --- |
| S-06: Cross-target core/contracts | Native/WASM/mobile agree on legal/relaxed transitions, all mode/disclosure fixtures, numeric/null rules and canonical hashes; malformed inputs are bounded | T-001/T-002/T-004/T-007 |
| S-07: Mobile engine/runtime | On actual Android and iOS, load pinned Stockfish/Maia, run representative branching/endgame audits, cancel/suspend/restore, and measure cold/warm latency, memory, frame pacing and sustained-session energy | T-003/T-008/T-009/T-018 |
| Import durability/load | Concurrent jobs respect provider-wide coordination, survive restart, retain cooldowns, bound resources and do not starve sync/status traffic | T-014/T-023 |
| Rights and packaging | Chosen legal chess library, parser, Stockfish integration, Maia code/weights and artwork have a compatible documented distribution path | OQ-01/OQ-02/OQ-08 |
| Multi-client acceptance | Both clients complete submission → independent repair/help → resolution → receipt → history; Attempt 1, mode and authorization survive offline recovery and sync | T-021/T-024 |

The successful native probe is useful scoped evidence. Browser/WASM execution, mobile linking/device behavior, full contract migration, PGN ingestion, server load/recovery, detector accuracy and engine/model compatibility remain unverified.
