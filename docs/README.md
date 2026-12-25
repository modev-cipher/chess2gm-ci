# Documentation index

Read [Product decisions](PRODUCT_DECISIONS.md) before implementation details. The latest owner confirmation controls assistance, discovery timing and Attempt-1 evidence. The approved architecture stands; selected engineering designs, provisional settings and open implementation/evidence gates are distinguished in the [core decision register](specification/core-decisions.json).

## Specifications

| Document | Canonical responsibility |
| --- | --- |
| [PRODUCT_DECISIONS.md](PRODUCT_DECISIONS.md) | Confirmed product behavior and supersession authority |
| [PRODUCT_REQUIREMENTS.md](PRODUCT_REQUIREMENTS.md) | Complete core and phased feature inventory |
| [USER_JOURNEYS.md](USER_JOURNEYS.md) | Guest entry, daily practice, personal review, discovery and specialized modes |
| [CONTRACTS_AND_SCHEMAS.md](CONTRACTS_AND_SCHEMAS.md) | Executable boundary contracts and examples |
| [STATE_MACHINES.md](STATE_MACHINES.md) | Input, audit, review, resolution and disclosure transitions |
| [ENGINE_AND_AUDIT_SPEC.md](ENGINE_AND_AUDIT_SPEC.md) | Objective/human adapters, legality gate, evidence and uncertainty |
| [GRADING_AND_TELEMETRY.md](GRADING_AND_TELEMETRY.md) | Rubric bounds, immutable first attempt and separate repair dimensions |
| [TRAINING_INTELLIGENCE_REVIEW.md](TRAINING_INTELLIGENCE_REVIEW.md) | Product/training coherence, confirmed selection and drill policies, observation limits and learning-validation plan |
| [TRAINING_ARCHITECTURE.md](TRAINING_ARCHITECTURE.md) | Six-skill planning overview: confirmed decisions, working designs awaiting validation, and the documentation roadmap |
| [CURRICULUM.md](CURRICULUM.md) | Planning: how each of the six skills is taught, practised, assessed, retained and transferred |
| [CONTENT_PLAN.md](CONTENT_PLAN.md) | Which exercises and lessons are made, in which order, and how each is checked |
| [EXERCISE_MODEL.md](EXERCISE_MODEL.md) | Working design: capture, interaction, truth source and review policy per exercise; grading per skill; validation status |
| [MEASUREMENT_AND_PROGRESS.md](MEASUREMENT_AND_PROGRESS.md) | Planning: baselines, benchmarks, dashboard order, when numbers are shown, game-based diagnosis and skill estimates |
| [VALIDATION_PLAN.md](VALIDATION_PLAN.md) | Staged validation for a solo founder: day-one measures, checks, opt-in experiments, future options, launch states and permitted claims |
| [CONTRACT_AND_DATA_CHANGES.md](CONTRACT_AND_DATA_CHANGES.md) | Planning list: every contract and data-model change the six-skill decisions need, with its owning task; none made |
| [EVIDENCE_REGISTER.md](EVIDENCE_REGISTER.md) | Research and book sources by evidence class and verification level; known problems in existing sources |
| [SOURCE_AUDIT.md](SOURCE_AUDIT.md) | 2026-11-13 audit of extractions, video attributions and reports against their sources |
| [PEDAGOGICAL_RULES_CATALOG.md](PEDAGOGICAL_RULES_CATALOG.md) | Normalized detector and endgame candidate families |
| [RULE_SOURCE_INDEX.md](RULE_SOURCE_INDEX.md) | Full source identifier routing across the 25 extraction files |
| [DESIGN_SYSTEM_AND_UX.md](DESIGN_SYSTEM_AND_UX.md) | Functional input, responsive and accessibility rules, and the Horizon visual language |
| [HORIZON_DESIGN_REVIEW.md](HORIZON_DESIGN_REVIEW.md) | December 2026 design review: findings, rulings, research and what was not tested |
| [DATA_MODEL_AND_PERSISTENCE.md](DATA_MODEL_AND_PERSISTENCE.md) | Local/cloud entities, transactional integrity and sync recovery |
| [SECURITY_PRIVACY_AND_RIGHTS.md](SECURITY_PRIVACY_AND_RIGHTS.md) | Trust, authorization, privacy, content and artifact rights |
| [DEPLOYMENT_AND_OPERATIONS.md](DEPLOYMENT_AND_OPERATIONS.md) | Runtime configuration, observability, rollback and recovery |
| [INGESTION_PIPELINES.md](INGESTION_PIPELINES.md) | Research-only provenance versus shipped personal-game import |
| [TESTING_AND_ACCEPTANCE.md](TESTING_AND_ACCEPTANCE.md) | Executed-document scope and future application acceptance gates |
| [REQUIREMENTS_TRACEABILITY.md](REQUIREMENTS_TRACEABILITY.md) | Requirement → specification → task → observable acceptance |
| [VALIDATION_ERRATA.md](VALIDATION_ERRATA.md) | Corrected/superseded assumptions and actual evidence status |
| [SOURCES.md](SOURCES.md) | Owner/history/corpus/upstream provenance and review limits |
| [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) | Technical decisions and named feasibility spikes |
| [BACKEND_CORE_READINESS_REVIEW.md](BACKEND_CORE_READINESS_REVIEW.md) | Backend contract review, reproduced gaps, decision ownership and implementation gates |
| [DATABASE_DESIGN_REVIEW.md](DATABASE_DESIGN_REVIEW.md) | Database integrity, complexity/scaling review, safe schema evolution and explicit feature schema gates |
| [CORE_EXECUTION_REVIEW.md](CORE_EXECUTION_REVIEW.md) | Application commands, stale/repeated requests, worker input/plan truth and review/disclosure acceptance |
| [FINAL_CORE_REVIEW.md](FINAL_CORE_REVIEW.md) | Final core corrections, verification scope and explicit remaining gates |
| [BACKEND_CORE_BLUEPRINT.md](BACKEND_CORE_BLUEPRINT.md) | Corrected core/database rules, version boundaries, finding dispositions and next-implementer handoff |
| [HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) | Independent system, cozy/PGN coverage and probes, hybrid recommendation, AI Studio and stable pin evidence |
| [STACK_FEASIBILITY_REVIEW.md](STACK_FEASIBILITY_REVIEW.md) | Rust/native/WASM/contracts/mobile investigation, actual probes and unverified gates |
| [VERIFICATION_REPORT.md](VERIFICATION_REPORT.md) | Observed verification outcomes and unrun scope |

## Root architecture and execution

[Architecture](../ARCHITECTURE.md), [technical candidates](../TECH_STACK.md), [implementation plan](../PLAN.md), [task index](execution/README.md), [milestone plan](execution/MILESTONES.md), [PR tasks](execution/slices/README.md), [progress](execution/PROGRESS.md), and [ADRs](decisions/0001-composable-capabilities-and-runtime-boundaries.md).

## Precedence and maintenance

Current owner instructions → confirmed product decisions → canonical domain/contracts/state specifications → ADRs and technical proposals → extracted research → historical drafts. When documents conflict, correct the lower-level text and record the change; do not silently choose a convenient version. Hypotheses and incomplete evidence remain explicitly scoped. Do not require the owner to reapprove a faithful transcription of confirmed behavior.

## Verify documents

```sh
npm --prefix docs ci --ignore-scripts
npm --prefix docs run verify
```

The documentation package has its own private verification manifest; it is not the application package. [Specification examples](specification/examples.json), [fixture inputs](specification/acceptance-fixtures.json), [source inventory](references/inventory.json) and [check results](verification/results.json) are inspectable artifacts.
