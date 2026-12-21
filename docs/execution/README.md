# Execution task index

Implementation is authorized from 2026-10-21. T-001 has foundation CHECKS_PASSED; subsequent tasks retain their dependencies. Documentation verification is separate.

| Task | Outcome | Dependencies | Status |
| --- | --- | --- | --- |
| T-001 | Workspace/runtime and import boundaries | Approved architecture | CHECKS_PASSED |
| T-002 | Contracts and immutable attempt repository | T-001 | IN_PROGRESS |
| T-003 | Board renderer and input prototype | T-001 | NOT_STARTED |
| T-004 | Mental-origin and relaxed coordinate entry | T-002, T-003 | NOT_STARTED |
| T-005 | Candidate tree editing and evaluations | T-004 | NOT_STARTED |
| T-006 | Assistance and checkpoint policies | T-005 | NOT_STARTED |
| T-007 | Audit supervisor and safe worker protocol | T-002 | IN_PROGRESS |
| T-008 | Objective engine adapter and capability spike | T-007 | CHECKS_PASSED |
| T-009 | Human policy adapter and provenance spike | T-007 | IN_PROGRESS |
| T-010 | Symbolic evidence and first detector slice | T-008 | CHECKS_PASSED |
| T-011 | Versioned multi-point rubric | T-009, T-010, T-025 | CHECKS_PASSED |
| T-012 | Self-check, retries and receipt gate | T-006, T-011 | IN_PROGRESS |
| T-013 | Socratic sparring and constrained formatting | T-012 | NOT_STARTED |
| T-014 | Public game import normalization | T-007 | IN_PROGRESS |
| T-015 | Critical-position selection and personal practice | T-009, T-010, T-014, T-031, T-033 | NOT_STARTED |
| T-016 | Mode-separated progression and resolution metrics | T-012 | NOT_STARTED |
| T-017 | Calibration, training home and session summary | T-013, T-015, T-016, T-032, T-035 | NOT_STARTED |
| T-018 | Responsive accessibility and interaction validation | T-005, T-017, T-034 | NOT_STARTED |
| T-019 | Specialized drills and extended research rules | T-017, T-027 | NOT_STARTED |
| T-020 | Optional voice input | T-018, T-019 | NOT_STARTED |
| T-021 | Cross-device sync of offline records | T-016, T-023, T-037 | NOT_STARTED |
| T-022 | Coach assignment and review workspace | T-019, T-021, T-029 | NOT_STARTED |
| T-023 | Deployment, observability and recovery | T-018, T-028, T-037 | NOT_STARTED |
| T-024 | Composition and product acceptance | T-013, T-017, T-018, T-023, T-028, T-029, T-030, T-032, T-034, T-035, T-036, T-037 | NOT_STARTED |
| T-025 | Exercise definition and two-outcome record | T-002 | IN_PROGRESS |
| T-026 | Prepared-truth items with immediate feedback | T-006, T-007, T-012, T-025 | NOT_STARTED |
| T-027 | Tablebase adapter | T-007, T-025, T-026, T-031, T-033 | NOT_STARTED |
| T-028 | Play-out against a tablebase or engine | T-008, T-026, T-027 | NOT_STARTED |
| T-029 | Lessons and instruction routing | T-016, T-026, T-031, T-035, T-036 | NOT_STARTED |
| T-030 | Repertoire and opening recall | T-008, T-016, T-026, T-031, T-033 | NOT_STARTED |
| T-031 | Item bank, key verification and rights | T-008, T-025 | NOT_STARTED |
| T-032 | Benchmark tests and baselines | T-016, T-026, T-031 | NOT_STARTED |
| T-033 | Game measures and game baseline | T-008, T-014, T-025 | NOT_STARTED |
| T-034 | Progress dashboard with reliable-change verdicts | T-016, T-032, T-033, T-036 | NOT_STARTED |
| T-035 | Allocation across skills and depths | T-016, T-025 | NOT_STARTED |
| T-036 | Activity log, settings versions and research opt-in | T-003, T-025 | NOT_STARTED |
| T-037 | Minimal account, history claim, export and erasure | T-002, T-016, T-017, T-036 | NOT_STARTED |

T-002 contains partial capture/repository foundations; T-007 contains partial protocol/storage work. Neither status is full task acceptance. Dependencies gate acceptance and integration; preparatory work may proceed against defined upstream contracts. The [current core decision register](../specification/core-decisions.json) and [blueprint](../BACKEND_CORE_BLUEPRINT.md) distinguish selected design from pending evidence.

T-025 to T-036 were added on 2026-11-14 from the six-skill decisions. They are planned, not authorized to start. The first public release covers all six skills (owner, 2026-11-14), so T-024 depends on them. Their order and the changes each owns are in the [implementation plan](../../PLAN.md) and the [contract and data change list](../CONTRACT_AND_DATA_CHANGES.md).

T-037 was added on 2026-11-14 when the owner decided that a minimal account, export and erasure ship before the first public release. It takes sign-in, history claim, export and erasure out of T-021, which keeps cross-device sync and follows the release.

PR tasks were added on 2026-11-14. Each work package from T-002 to T-037 is broken into PR tasks, one pull request each, in [slices](slices/README.md); the [milestone plan](MILESTONES.md) gives their order, the owner's gates and the requirement-to-PR traceability. Writing them showed seven missing work-package dependencies, which are now in the table above: T-011 on T-025; T-015 on T-031 and T-033; T-026 on T-007; T-027 on T-031 and T-033; T-029 on T-031 and T-035; T-030 on T-016; T-034 on T-036. This is planning; no task was started.
