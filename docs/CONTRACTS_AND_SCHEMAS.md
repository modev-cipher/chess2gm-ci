# Contracts and schemas

## Canonical executable specification

[contracts.ts](specification/contracts.ts) preserves the version-1 baseline, examples and compatibility behavior. New core writes use the corrected [version-2 specification](specification/backend-core.ts), [snapshot wire protocol](specification/snapshot-wire.ts) and implemented [Rust capture validator](../packages/contracts/rust/training.rs). The [core blueprint](BACKEND_CORE_BLUEPRINT.md) assigns ownership and migration boundaries. Version 1 is retained for reading/conversion and historical verification; its reproduced gaps are not approved behavior for new writes. [Complete legacy examples](specification/examples.json), the [original fixtures](specification/acceptance-fixtures.json), [version-2 snapshot corpus](../packages/contracts/fixtures/snapshots-v2.json) and [core contract checks](verification/backend-core.test.cjs) distinguish those versions.

The [version 2.1 snapshot schema](specification/six-skill.ts) supports a tree, closed answer or move sequence and optional reason fields. Rust and WASM replay version 2.1 to verify its declared legality facts. TypeScript validates the capture shape. Both versions use the existing canonical digest prefix. The API stores version 2.1 when the run is bound to a matching exercise answer kind. Unauthored runs use version 2.0.

Rust owns the implemented version-2 capture shape, semantic validator and canonical bytes. Version-2 audit/worker/help/resolution behavior is currently specified in TypeScript/Zod; its complete Rust boundary migration remains implementer work. Do not independently redefine either boundary or infer complete migration from capture parity alone. Executable specifications are not proof of a complete endpoint/controller or a verified engine. The ownership table below names the preserved version-1 schemas; the version-2 equivalents and changed semantics are in the blueprint and executable version-2 file.

## Preserved version-1 contract ownership

| Boundary | Runtime schemas | Meaning / constraints |
| --- | --- | --- |
| Shared primitives | ModeSchema, SquareSchema, UciSchema, FenSchema, FaultSchema, DrillSchema | Explicit mode, raw moves and syntactic six-field FEN; semantic legality requires replay |
| Comp 1 input | MoveIntentSchema, CheckpointSchema, NodeSchema, VariationTreeSchema, SubmittedVariationTreeDAGSchema | Empty drafts allowed; connected acyclic prefix tree; all nodes match mode; submitted candidate and commitment required |
| Submission | SubmissionSchema | Immutable snapshot/digest, initial/previous submission links, attempt index and idempotency identity |
| Comp 2 audit | AuditSchema, RuleEvidenceSchema, GradeSchema, ScoreSchema | Internal full findings; partial analysis cannot claim final assessment; bounded credit and distinct mate scores |
| Worker protocol | WorkerRequestSchema, WorkerResultSchema | Correlation identities, digest/configuration, budgets and terminal/partial/error states |
| Comp 3 discovery | SelfCheckViewSchema, PinpointViewSchema, ReceiptViewSchema, LearnerReviewViewSchema | Strict stage-specific objects; self-check cannot accept hidden breakdown/score/probabilities |
| Comp 3 formatting | SocraticFormatRequestSchema, SocraticFormatResponseSchema | Bounded verified-fact projection, explicit persona, token limits and fallback provenance |
| Help/resolution | AssistanceEventSchema, ResolutionSchema, RunEvidenceSchema | Every help delivery and run outcome references the original submission; unassisted excludes delivered help |
| Comp 4 import | GameImportRequestSchema, NormalizedGameSchema, GameImportStreamChunkSchema, CriticalPositionSchema | Platform allowlist, bounded input, nullable missing metadata, complete/progress/game/error stream and source status |
| Comp 5/sync | CognitiveTelemetrySnapshotSchema, ClaimAnonymousSyncRequestSchema, ClaimAnonymousSyncResponseSchema | Mode-specific aggregates; bounded records and per-record acknowledgement |

## Semantic rules beyond shape validation

Use a canonical serialization for production snapshot hashes; the documentation verifier uses deterministic JSON serialization for its own fixtures. Enforce append-only storage/idempotency transactionally. Audit.primaryFault describes that particular submitted snapshot; initial-error metrics select the exact initialSubmissionId and initialAuditId, while final results select finalSubmissionId and finalAuditId. A schema cannot by itself prevent storage overwrite, authenticate a learner, prove an engine finding or authorize receipt release. The controller must check the durable resolution/help record; [state machines](STATE_MACHINES.md) governs timing.

Raw Strict input is retained even after legality fails. Strict imagined-state descendants inherit firstCorruptionPly, never obtain a legal FEN and never enter an engine. Promotion identity is explicit. A 64-square shadow projection can contain unknown piece identity; raw origin/destination events remain authoritative. Pure legal terminal positions are valid input and get explicit terminal outputs rather than an invalid-position fault.

For every external result verify job/submission/digest/version correlation, not just schema shape. Partial policy/engine data remains unavailable rather than fabricated. CPU/latency/depth settings have explicit units. Centipawn score perspective is declared; human probabilities are bounded and remain separate from objective soundness.

## Versioning

Version 1.0.0 is the preserved baseline; version 2.0.0 is the draft corrected core write contract, not a released/stable public API. Required changes to history, audit baseline/purpose, assistance and resolution are explicit version changes. Additive optional fields still require consumer/default/migration checks. Preserve original versions, bytes, digests and assessments during conversion; absent history is partial/unknown, never invented complete history. Shared contract modules must not import UI or server secrets.

## Approved safeguards and proposed Rust migration

The owner approved contract-validation safeguards with the Rust backend. Preserve closed objects, tags, null/absence, numeric units and explicit canonical hashing; generated TypeScript/OpenAPI alone does not enforce these behaviors. Version-2 capture has a shared accepted/rejected corpus and Rust validation; broader audit/controller migration remains pending. Remote audit transport and leases are explicitly versioned in the corrected core specification and preserved migrations. Their runtime supervisor, transport/reconnect integration and full acceptance remain T-007 work, not silently added behavior in version 1.0.0.

## Foundation transport slice

T-001 adds generated Rust health/replay DTOs, JSON schemas and TypeScript declarations under packages/contracts. It does not replace the full training contracts in specification/contracts.ts. Foundation parsers close their objects and validate wire values; accepted/rejected transport fixtures and native/browser replay are separate from the pending full T-002 migration. Root `npm run check:contracts` checks generation drift.

## Draft V2 boundary authority

| Boundary | Current owner / specification | Completion boundary |
| --- | --- | --- |
| Capture and wire identity | Rust capture/canonical validator plus shared native/TypeScript/WASM corpus | Implemented bounded V2 capture; no public mutation route |
| Submission/run evidence | SubmissionV2Schema, RunEvidenceV2Schema; repository and migrations | Fixed position/drill/mode/history/manifest, safe revisions and immutable original baseline; full typed boundary migration pending |
| Objective worker | WorkerRequestV2Schema, WorkerResultV2Schema | Position/history/budgets and fenced correlation; COMPLETE needs score, TERMINAL needs supported terminal fact |
| Assessment/human worker | AssessmentWorkResultV2Schema, HumanPolicyRequestV2Schema, HumanPolicyV2Schema | Distinct rubric/coverage/human evidence; original rating scale and model history; actual adapters/planner pending |
| Assessment and import | AuditV2Schema, GradeV2Schema, RubricV2Schema, NormalizedGameV2Schema | Finite grades, authored defense/alternative/bonus slots and nullable metadata; bounds checking is not implemented grading/import |
| Assistance and resolution | AssistanceV2Schema, ChallengeV2Schema, ResolutionV2Schema | Original correctness and latest committed repair, conservative authorization, no fabricated precommit attempt |
| Learner projections | SelfCheckViewV2Schema, PinpointViewV2Schema, SparringViewV2Schema, ReceiptViewV2Schema | Strict stage shapes; durable owner/controller/block authorization remains mandatory and incomplete |

Do not pair a V2 resolution with the V1 receipt schema. Null submission IDs mean no cognitive attempt exists (precommit give-up); null audit IDs mean no completed assessment was available at resolution. Analytic reprocessing cannot certify cognitive repair. Standalone DTO validation never authenticates or authorizes a learner. The SQL foundation's minimal JSON work checks do not replace the complete typed packet/correlation validation required at the future service boundary.

In a V2 receipt, `initialAudit` is the original baseline as known at resolution; `finalAudit` is the latest snapshot’s canonical completed assessment, including the flawed source assessment repaired by sparring. Challenge verification carries the successful repair separately. A give-up may include an already completed current assessment or null when unknown; later reprocessing must not impersonate evidence available at resolution.

The [core execution contract](CORE_EXECUTION_REVIEW.md) adds draft V2 source binding: self-check/pinpoint/sparring include `submissionId` and `auditId`; assisted projections also include `assistanceEventId`. Worker correlation now requires `workInputSha256`, distinct from the submission digest. Objective/human requests retain `rootFen` and `movesFromRoot` separately from captured root history; replay must establish the target FEN. These fields have no released public compatibility obligation; V1 evidence and the capture wire/corpus remain unchanged. Full Rust migration, actual descriptor hashing/storage and authorized stage projection are still acceptance gates. Timestamp consistency and opaque IDs alone do not prove ordering or authority.

## Training semantics clarified on 2026-10-25

The [training review](TRAINING_INTELLIGENCE_REVIEW.md) and current [owner confirmations](PRODUCT_DECISIONS.md) govern these domain meanings:

- Declared evaluation symbols are White-relative named-side verdicts; `UNCLEAR` is uncertainty, not equality. This interpretation does not change canonical capture bytes. An old unverified record is not retroactively certified to have followed this convention.
- In ordinary move-choice drills, `committedNodeId` is the player's chosen root move. In QUESTION, it anchors the candidate being answered about: the tested candidate for YES/NO, or the selected candidate for A/B. A NO answer does not endorse that candidate as a game move. `justificationNodeId` points to its entered supporting/refuting continuation; no replacement candidate is required unless the authored task asks for one. The existing graph validator checks only this anchor relationship, not whether the answer or proof is correct.
- The run's versioned question definition must bind the proposition, training side, YES/NO or A/B meaning, candidate identities, required proof and any replacement requirement before grading. The T-011-01 rubric binding records the tested YES/NO candidate or two A/B candidates, the authored answer, its required proof slots and whether a replacement is required. Each required proof slot includes a line under the tested or expected candidate. Grading and learner disclosure require later integration; stored QUESTION captures without an authored binding remain unverified.
- Audit `faults` are resolution-blocking verified failures of authored required evidence or evidence supporting the final decision. Non-required abandoned alternatives and process observations belong outside that blocker set. The current V2 audit DTO does not yet carry the full typed observation/applicability/rubric-binding evidence; T-010/T-011/T-012 must complete that boundary before using it for this policy.
- `CriticalPositionSchema` and `CognitiveTelemetrySnapshotSchema` are retained V1 contracts. They do not provide a complete current selection/personalization contract. T-015/T-016/T-017 need explicit training side, rules history, exercise binding, source/exposure/selection provenance and comparable assessed-opportunity denominators. The database's single `analysis_origin` enum cannot alone represent repeated retrospective work; retain both dimensions in future versioned projections without rewriting historical runs.

## Six-skill changes planned on 2026-11-14

The contracts in this document are unchanged. The [contract and data change list](CONTRACT_AND_DATA_CHANGES.md) names the additive changes the six-skill decisions need (exercise definition, two outcomes, blind self-check, immediate review policy, keyed judgement, truth-source records, play-out, benchmark, game measures, activity log) and the task that owns each. Until a task makes its change and parity passes, the executable specification here stays authoritative. A design review on 2026-11-14 found that four of those changes meet existing version-2 rules (a required audit job, the resolution outcome set, the snapshot version, and a question's required continuation); section 3 of the change list records the direction selected for each, to be confirmed by the exemplar payload check in T-025.
