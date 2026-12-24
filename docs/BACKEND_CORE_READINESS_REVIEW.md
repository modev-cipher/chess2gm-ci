# Backend core readiness review — 2026-10-24

**Follow-up:** This review describes the pre-remediation baseline. The owner subsequently requested core/logic corrections, preservation of already implemented work and a handoff for a separate implementer. The [corrected core/database blueprint](BACKEND_CORE_BLUEPRINT.md) supersedes open design statuses below and distinguishes preserved partial implementation from remaining acceptance. Frontend/mobile/UI/UX are outside the correction pass. Original observations and evidence remain historical records.

The backend architecture is selected and its foundation passes its checks. The complete backend core is **not yet implementation-complete or specification-complete**. T-002 can proceed as a design-and-implementation task, but porting the existing training schemas unchanged and treating them as finished would preserve important gaps. Resolve the storage, history, resolution and worker contracts before freezing migrations or public training endpoints.

This review supersedes a broad interpretation of “ready to implement.” It does not reopen the approved Rust/Axum/Tokio/SQLx/PostgreSQL stack, the web/mobile topology, server-default auditing, offline capture, assistance modes, immutable Attempt 1 or receipt-last behavior. Most remaining choices are engineering decisions within that approved direction. Model rights, exercise/grading semantics and public retention/budget policies have additional product or operational ownership.

## Scope and evidence

Reviewed the product decisions and requirements; architecture and ADRs; canonical TypeScript/Zod schemas; state machines; engine, grading, rule-catalog and progression specifications; persistence, import, security and operations requirements; task dependencies; and all current API/domain/contract source and their foundation tests. The detector catalog and source index were assessed as proposed requirements, not authenticated book examples or working detectors. Existing research, extractions and historical evidence were preserved.

Validation performed:

- `npm --prefix docs ci --ignore-scripts` followed by `npm --prefix docs run verify`: existing documentation baseline passed, with 25 synthetic fixtures, 10 complete examples and 67 preserved source hashes. The final machine report includes this review document and its links.
- `npm run verify` using the project-local Node 24.22.0/npm 11.19.1 and Rust 1.99.1: formatting, three import-boundary tests, generated-contract drift, TypeScript, Clippy, seven Rust tests, production frontend build and all four Chromium/WASM tests passed. The ordinary run intentionally ignored the real-database test.
- The explicit PostgreSQL readiness integration passed separately against an isolated PostgreSQL 18.6 container, which was removed. The first fixture setup observed PostgreSQL's temporary initialization server; the readiness probe was corrected to TCP before the successful run. No application failure or migration test is implied by that fixture issue. See [database evidence](execution/evidence/2026-10-24-backend-core-postgres.json).
- [Contract probes](execution/evidence/2026-10-24-backend-core-contract-probes.cjs) reproduced 14 observations, including positive controls and missing semantics; [results](execution/evidence/2026-10-24-backend-core-contract-probes.json) retain the relevant source hashes.
- [Chess probes](execution/evidence/2026-10-24-backend-core-chess-probes.mjs) exercised the actual release WASM artifact for six controls/observations; [results](execution/evidence/2026-10-24-backend-core-chess-probes.json) retain the artifact/source hashes. This additional run used Node's WASM host; browser execution is established separately by the existing Chromium suite.

These are scoped self-review results. No independent reviewer/subagent was used. No production runtime source or normative contract was fixed by this review. Passing probes reproduce current behavior, including deficiencies; they are not new feature-acceptance tests. The current API exposes health/readiness only, so schema gaps below are not claims of presently exploitable training endpoints.

## What is sufficiently decided

| Area | Established contract | Remaining implementation |
| --- | --- | --- |
| Topology and stack | One repository, shared Rust API, web and actual mobile app; PostgreSQL | Concrete module/service interfaces and migrations |
| Legal authority | Deterministic legal replay and verified engine adapters; client legality flags are untrusted | Whole-tree replay, raw Strict state and complete rules/history adapter |
| Evidence | First submission and original assessment retained; learner retries append; transport retries reuse identity | Transactions, fixed baseline links, digest protocol and concurrency handling |
| Disclosure | Unassisted self-check precedes pinpointing; receipt follows durable resolution | Controller, storage transition guards and safe projections for every endpoint |
| Execution placement | Remote workers/caches by default for mobile/weak devices; optional desktop-local evaluation | Durable jobs, admission, process lifecycle and measured engine/model acceptance |
| Degraded operation | Preserve offline capture; uncached remote review waits for connectivity | Durable client outboxes, reconnect and platform-specific recovery |
| Scope | Practical decisions, defense, quiet play, conversion and endgames remain in scope | First verified vertical slice followed by the retained catalog/backlog |

## Critical findings before core contracts are frozen

The priorities below concern implementation readiness. They do not imply that an intentionally small T-001 foundation should already implement later tasks.

### BCR-01 — P1: Durable server acceptance and anonymous ownership are not yet specified together

**Evidence:** [persistence](DATA_MODEL_AND_PERSISTENCE.md), [remote-audit requirements](ENGINE_AND_AUDIT_SPEC.md), [architecture](../ARCHITECTURE.md) and [T-007](execution/tasks/T-007.md). Before this review, persistence said server storage was optional until account sync, while the approved audit path required accepted guest jobs to survive API restart and disconnected clients. That lower-level sentence has been corrected to reflect the approved direction. There are no migrations, submission endpoints or server job tables yet.

**Trigger and consequence:** A guest submits and disconnects while a worker finishes, or the API restarts after acknowledging acceptance. A local-only record/process queue cannot establish restart-resilient remote acceptance. An unscoped `runId` or `jobId` also cannot establish who may retrieve the result. Deferring all identity work to T-021 leaves the early guest server flow without an access contract.

**Required engineering decision:** Define an anonymous principal/session or scoped capability, server-side run/job ownership, bounded admission and credentials appropriate to both web and Tauri. Optional account signup stays optional. Commit accepted submission identity, immutable snapshot and durable audit intent atomically, or specify an equivalent durable handoff. Define the acknowledgement boundary and client outbox reconciliation when the response is lost. Account sync and coach identity can still follow later.

**Acceptance:** Cross-session job/result access fails; committed work survives restart/disconnect; lost acknowledgements return the original submission/job; owner/session expiry never exposes records or silently erases local attempts. T-002/T-007 own this work before a public remote audit path.

### BCR-02 — P1: Chess history and draw semantics exceed the selected library wrapper

**Evidence:** [domain replay](../packages/chess-domain/src/lib.rs), [foundation terminal enum](../packages/contracts/rust/lib.rs), [training history fields](specification/contracts.ts), and chess probe results. The locked cozy-chess 0.3.4 source rejects input halfmove clocks above 100 and caps move updates at 100. The wrapper reports only checkmate/stalemate/none, retains no preceding game history and determines terminal status from available moves/check alone. Training trees/critical positions allow only eight preceding FENs, which is not a general repetition-history representation.

**Reproduced:** Bare kings returned `NONE`; a legal sequence reaching the initial position for the fifth time returned `NONE`; a quiet sequence starting at halfmove 99 ended with a capped counter of 100 after two plies; a root with halfmove clock 150 returned `INVALID_ROOT`. Existing castling and legal-ancestor controls still passed.

**Consequence:** Using this wrapper as the complete audit rules authority would misclassify drawn or claimable positions, lose relevant history and make cache/engine inputs semantically incomplete. This is an uncovered domain layer, not proof that cozy must be replaced.

**Required decision:** Keep exact counters/history outside the capped legal primitive, separate bounded model context from rules history, define repetition identity including effective en passant/castling rights, and represent history completeness. Preserve original input while adapting to the legal primitive. Add dead-position/automatic-draw handling with explicit assessment limits; do not equate a short insufficient-material list with all dead positions. Define whether a training line explicitly claims an available draw or assumes an optimal claim. The automatic/claimable distinction follows [FIDE Articles 5.2.2, 9.2, 9.3 and 9.6](https://handbook.fide.com/chapter/e012023); the training treatment of a claim is still an application choice.

**Acceptance:** Cover repeated positions with different histories, missing history, 50/75-move boundaries and checkmate precedence, dead positions, captures/pawn resets, castling/en-passant identity and equivalent native/WASM behavior. T-002/T-004/T-007/T-008 own the representation and gates.

### BCR-03 — P1: Assisted first success and sparring resolution do not fit the current evidence model

**Evidence:** [resolution/run schemas](specification/contracts.ts), [learner state machine](STATE_MACHINES.md), [journeys](USER_JOURNEYS.md). Contract probes GAP-1/GAP-2 reproduce the mismatch.

**Reproduced:** A sound first submission in `ASSISTED_EVAL_BAR` with a recorded `EVAL_BAR` event is rejected under every success outcome. `INITIAL_SUCCESS` forbids help, `UNASSISTED_CORRECTION` forbids help/requires another submission, and `ASSISTED_CORRECTION` requires an initially flawed audit. Meanwhile, the state machine permits sparring challenge completion to resolve, but there is no challenge-attempt/evidence schema; successful resolution requires a complete sound audit of `finalSubmissionId`.

**Consequence:** Faithful implementation needs either invented evidence, an unnecessary synthetic cognitive attempt, or an undocumented transition. A sound assisted first attempt must not be mislabeled as unassisted or given up. A completed challenge must not rewrite the original flawed submission/audit.

**Required decision:** Model success, first-attempt correctness and assistance as separate dimensions, or extend the outcome taxonomy compatibly. Define durable challenge moves/verification and how they satisfy resolution: a distinct assisted repair snapshot or an explicit challenge-resolution record are possible designs. Specify which faults/challenges must be resolved and how remaining unknown/unresolved items are reported. Repairing one challenge must not silently certify the entire original analysis. The state table also needs an assisted-success path when a helped retry audits sound.

**Acceptance:** Correct first attempt with evaluation-bar assistance, assisted retry success, alternative sound challenge moves, multiple faults, give-up after an operational failure and restart during sparring each produce valid immutable evidence and correctly gated receipts. T-002 reserves the records; T-012/T-013/T-019 implement the flows.

### BCR-04 — P1: The original audit baseline is not pinned by the aggregate contract

**Evidence:** [RunEvidence/Audit schemas](specification/contracts.ts), [immutable grading baseline](GRADING_AND_TELEMETRY.md). GAP-3/GAP-4/GAP-12 reproduce the gaps.

**Reproduced:** An aggregate retaining a flawed first audit and a later sound re-audit of the same submission accepts `INITIAL_SUCCESS` when resolution points both audit IDs to the later record. Conflicting audits with the same `auditId` are also accepted. The documented `supersedes` link cannot be represented by the strict Audit schema.

**Consequence:** Checking only schema validity could retain the raw records yet still erase the original assessed fault from the selected baseline. Identifier ambiguity also makes receipt references unreliable.

**Required engineering decision:** Pin the first authoritative completed audit once, define the treatment of earlier partial/failed operational runs, keep analytic reprocessing separately linked/versioned, enforce audit-ID uniqueness and scope references to the correct run/submission. Snapshot evaluator configuration before work begins; retain the actual engine/network/model/rule/rubric manifests with resulting evidence. The client must not select the authoritative original audit.

**Acceptance:** Re-audit never changes original weakness metrics; duplicate/conflicting completions are rejected; incomplete operational audits do not become cognitive attempts or an arbitrary baseline. T-002/T-007/T-016 own this boundary.

### BCR-05 — P1: Digest, idempotency and transaction behavior need a production protocol

**Evidence:** [submission schema](specification/contracts.ts), [contract semantics](CONTRACTS_AND_SCHEMAS.md), [persistence](DATA_MODEL_AND_PERSISTENCE.md), [T-002](execution/tasks/T-002.md). GAP-8/GAP-9/GAP-11 illustrate current limits; some are deliberately assigned to storage rather than schemas.

**Reproduced:** Documentation hashing differs after reordering otherwise identical object keys; integer timing accepts values beyond JavaScript's exact integer range; two aggregate submissions may reuse one idempotency key. The documentation hash helper explicitly is not a production canonicalization protocol, and the schema does not claim to enforce a database uniqueness constraint.

**Required engineering decisions:** Specify canonical bytes/digest scope and version, accepted numeric ranges/units, JSON duplicate-key behavior, null/absence handling and treatment of raw versus server-derived fields. Scope idempotency keys to a principal/operation; equal key/equal content returns the original result, while equal key/different content is an explicit conflict. Allocate attempt indexes transactionally across tabs/devices. Enforce frozen mode, foreign-key ownership, append-only evidence and durable job intent in the database/repository, with an explicit correction/erasure policy.

**Acceptance:** Shared Rust/TypeScript/WASM digest vectors, reordered keys, unsafe numbers, duplicate keys, concurrent commits, response loss, key/content conflicts and transaction rollback/restart. Database migrations must be exercised against PostgreSQL; `SELECT 1` proves none of these behaviors. Resolve this as part of T-002 before its acceptance.

### BCR-06 — P1: The worker envelopes are not yet the durable multi-worker protocol

**Evidence:** [worker schemas](specification/contracts.ts), [job lifecycle](STATE_MACHINES.md), [operations](DEPLOYMENT_AND_OPERATIONS.md), [T-007](execution/tasks/T-007.md). The current request describes one FEN and a time budget. It lacks the submission-level work plan, engine/model settings and per-node/reply evidence required by the intended audit. GAP-5 shows a `TERMINAL` result with no terminal classification is shape-valid.

**Trigger and consequence:** Worker A's lease expires, worker B reclaims the same logical work, then A reports a result with otherwise matching job/submission/digest/version fields. These identifiers alone do not establish the current lease owner. Similarly, a fixed per-FEN budget does not define whether the complete submitted tree and required omitted replies were assessed.

**Required engineering decisions:** Define parent audit jobs and position work units, the required coverage/completion predicate, operational attempt identity, lease/fencing token, transactional completion/cancellation, retry exhaustion, worker shutdown and reconnect observation. Distinguish operational failure, partial analysis and cognitive faults. Version cache compatibility by full relevant history, evaluator/model/rule settings and achieved search quality. Bound aggregate CPU, model memory, per-principal work and queue age without silently dropping required branches. A PostgreSQL-backed queue is a viable first design to evaluate; no Redis/broker choice is necessary merely because jobs exist.

**Acceptance:** Kill/reclaim a worker, reject a stale completion, race cancel/complete, retry after engine crash, reconnect with duplicate events and overload admission. Required coverage must remain explicit and missing work must not produce a final fault/grade. These are T-007/T-008 design and acceptance gates.

### BCR-07 — P1 before grading: Exercise truth, rubric authoring and model artifacts remain unsettled

**Evidence:** [audit specification](ENGINE_AND_AUDIT_SPEC.md), [grading](GRADING_AND_TELEMETRY.md), [candidate catalog](PEDAGOGICAL_RULES_CATALOG.md), [OQ-02/OQ-06](OPEN_QUESTIONS.md), T-008 through T-011. `GradeSchema` bounds totals but contains no authored rubric definition. The fault catalog is a candidate layer; protocol fixtures inject findings instead of producing them.

**Required decisions:** Define a versioned exercise/rubric representation: training side, goal, acceptable alternatives/transpositions, required ideas/defenses, leaf evaluation tolerances, partial credit, applicability, grading completeness and permitted source content. Specify how personal-game positions obtain a defensible rubric and how exercises without sufficient evidence remain pending/unknown. Select a first representative fixture slice covering tactical, quiet, defensive, conversion and endgame behavior while retaining the full agreed backlog. Thresholds in the research catalog are not calibrated defaults.

Select exact Stockfish build/network/settings and normalize perspective, bound scores and mate units with real adapter fixtures. UCI mate output is not already the schema's exact `distancePlies`; the conversion/uncertainty must be explicit. [Upstream score-formatting source](https://github.com/official-stockfish/Stockfish/blob/master/src/uci.cpp) demonstrates this distinction, but is not evidence of a pinned application adapter.

For human policy, select the model/checkpoint and runtime from measured correctness/resources, then pin hashes, preprocessing/history/rating semantics and rights. The [official Maia code repository](https://github.com/CSSLab/maia3) declares AGPL-3.0; the [79M model card](https://huggingface.co/UofTCSSLab/Maia3-79M) labels AGPLv3, while the [5M card](https://huggingface.co/UofTCSSLab/Maia3-5M) points to the repository for code/weight terms and labels CC BY 4.0 specifically for the paper. These observations narrow the uncertainty; they do not approve any particular commercial integration or converted asset. A wrapper's license does not settle every artifact's terms. No model was downloaded or run in this review.

**Acceptance:** Actual objective/human adapter golden cases, positive/negative/boundary detector cases, alternative sound moves, unsupported history and missing-model behavior. Where human-dependent assessment is unavailable, make the assessment scope explicit rather than fabricate probabilities or certify an unassessed requirement. Storage work can proceed before these gates close; a claimed complete grading flow cannot.

## Additional gaps to resolve in their owning tasks

| Finding | Observed gap | Required treatment / timing |
| --- | --- | --- |
| BCR-08, P2 | Strict normalized-game schema cannot preserve promised result/time-control/variant metadata (GAP-7) | Preserve source metadata, missing values, clock-to-ply alignment and variant disposition in T-014 contracts; test real provider fixtures and shared provider backoff. |
| BCR-09, P2 | Question justification may point to the root (GAP-6) | Require a meaningful continuation linked to the selected answer; define objective-specific verification in T-019. |
| BCR-10, P2 | Human-policy entries may duplicate moves or exceed total probability one (GAP-10) | Validate legal unique moves, perspective, full versus truncated distribution and unavailable mass; do not require a truncated top-k list to sum to one. T-009. |
| BCR-11, P1 before public expensive input | Tree depth is bounded but total width/work is not; PGN adapter bounds bytes/game count without a node/nesting/time contract | Add total body/node/branch/work limits and parser/provider limits before accepting expensive public work. Reject explicitly and preserve the local draft; never truncate accepted coverage silently. The esca reader constructs a game before the wrapper checks its game-count limit, so a game-count cap is not a per-game CPU/memory cap. T-002/T-007/T-014. No denial-of-service exploit was exercised. |
| BCR-12, P2 | Help delivery is a single event/timestamp; the durable event/response-loss boundary is unspecified | Define stable help-command identity, authorization versus actual exposure/acknowledgement and conservative treatment of ambiguous delivery. An HTTP disconnect cannot prove a hint was unseen; replay cannot create new help. T-012/T-013. |
| BCR-13, P2 | Timed-block membership/release barrier, checkpoint snapshots, retrospective personal analysis and repeat exposure are not fully modeled | Reserve the necessary provenance and ownership; keep block feedback withheld durably across devices/restarts. T-002/T-016/T-019/T-021. |
| BCR-14, P2 before sync/public retention | Imported client audits/resolutions are not inherently authoritative; retention, erasure tombstones and backup retention are not selected | Keep local evidence/provenance separate from server verification, reject forged authoritative grades, prevent erased offline records resurrecting on sync and reconcile append-only history with authorized erasure. T-021/T-023. |
| BCR-15, P2 | Readiness is database connectivity only; no engine/model/queue recovery/load evidence exists | Distinguish liveness, DB readiness and audit capability; define operational degradation, migrations/restore/rollback and capacity measurements before deployment. T-007/T-023. |

Language-provider selection can wait: deterministic, stage-safe templates are the agreed fallback. The formatter must consume permitted verified facts, and every output/fallback requires disclosure validation. Detailed audit, source-game, mining, cache and progress endpoints must all use the same server-owned disclosure policy; a strict self-check object alone does not authorize other reads. Full account/coach providers, billing and final hosting are later gates, while guest access and durable remote-job ownership belong to the first server flow.

## Decisions and ownership

| Decision | Who can resolve it | Needed before |
| --- | --- | --- |
| Guest capability/session design; storage/job schema; digest/idempotency protocol; audit baseline; lease fencing | Engineering within approved product behavior | T-002/T-007 migration and endpoint contracts are frozen |
| Complete chess history/counters, cache identities, automatic-draw representation | Engineering, verified against deterministic rules | Domain/audit adapter acceptance |
| Whether/how an exercise assumes or records a claimable draw | Product-facing grading semantics; document a proposed default for owner review | Exercises depending on claimable draws |
| Assisted first-success classification and evidence from sparring | Engineering representation; owner review only if the proposed behavior changes the confirmed experience/metrics | Resolution contract freeze |
| Exercise/rubric policy and enabled detector evidence | Product/content plus engineering validation; thresholds remain proposed until tested | First complete graded training slice |
| Exact human-model/runtime/assets and acceptable artifact obligations | Technical investigation plus the owner's distribution/commercial policy | Production human-policy integration |
| Anonymous retention/work budget and public privacy terms | Owner operational/product policy, with engineering recommendations | Public guest service |
| Hosting, account provider, billing and coach policy | Later product/operational decisions | Their respective deployment/sync/paid/coach features |

## Recommended sequence

1. Close BCR-01 through BCR-05 in the T-002 design: concrete records, ownership, baseline, canonical bytes and resolution/challenge evidence. Preserve the existing normative baseline until a tested, explicitly versioned migration incorporates corrections. Do not interpret parity as a requirement to perpetuate a reproduced defect.
2. Implement PostgreSQL and client repositories with transaction/concurrency/restart checks, including an atomic durable audit handoff. Browser and mobile adapters need their own storage acceptance; a database health test is insufficient.
3. Complete the T-007 protocol and a real objective-engine vertical slice with worker failure/reclaim/cancellation tests. Measure resources and enforce complete-versus-partial coverage.
4. Resolve exact human artifacts, construct representative authored rubrics/detector fixtures and prove one real submission → self-check → retry/help → resolution → receipt flow. Include assisted success, sparring, retained original fault and operational recovery.
5. Expand personal import, progression and the retained specialized scope through their existing tasks, then satisfy supported-device, deployment, rights and restore gates.

The result is a viable approved foundation with consequential contracts still to finish. The remaining work does not justify a stack restart, mandatory signup, reduced audit accuracy or a narrower training product.
