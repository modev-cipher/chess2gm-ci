# Product requirements

[Confirmed decisions](PRODUCT_DECISIONS.md) define the owner-approved interaction and retry rules. This specification preserves the wider researched vision without treating every agent proposal as an approved threshold.

## Audience and purpose

Serious adult improvers and tournament-minded players want sustained, deliberate practice that improves their choices and analysis at the board. The owner's starting example was approximately 1800 Chess.com. Online and FIDE ratings are different measures and must retain platform/time-control context; do not convert them through a fixed undocumented formula.

The system supports progress toward stronger play. It does not promise a title from a fixed daily time investment or infer a person's psychological state from a move. Observations refer to submitted work and measured training performance.

On 2026-11-13 the owner broadened the scope to a complete improvement platform covering six skills: tactics, calculation, positional play, strategy, endgames and openings. Deep analysis and calculation stay central and remain the differentiator; personalization, not a fixed quota, sets their share. The [curriculum](CURRICULUM.md), [exercise model](EXERCISE_MODEL.md) and [measurement](MEASUREMENT_AND_PROGRESS.md) documents carry the detail. Requirements added that day are specified for planning; their tasks are assigned when execution is re-planned.

## Main learner journey

A guest can enter a calibration exercise before signup and skip to account access. Training presents a position without a tactical tell, permits exploratory candidate analysis on a fixed board, records the chosen move and leaf assessments, then follows the receipt-last discovery sequence. Personal-game review asks for remembered analysis before engine disclosure; remembered analysis is labeled retrospective rather than claimed as an actual during-game recording.

## Requirement inventory

| ID | Required capability | Phase | Canonical detail |
| --- | --- | --- | --- |
| REQ-CORE-01 | Calculation and practical decisions across tactics, strategy, defense, conversion and endgames | 1 | [PRODUCT_REQUIREMENTS.md](PRODUCT_REQUIREMENTS.md) |
| REQ-UX-01 | Comfortable workspace for sustained calculation, sound/haptic controls | 1 | [DESIGN_SYSTEM_AND_UX.md](DESIGN_SYSTEM_AND_UX.md) |
| REQ-UX-02 | Fixed-board spatial input, editable branches and leaf evaluations | 1 | [CONTRACTS_AND_SCHEMAS.md](CONTRACTS_AND_SCHEMAS.md) |
| REQ-UX-03 | Three assistance modes with consistent tap/drag behavior | 1 | [PRODUCT_DECISIONS.md](PRODUCT_DECISIONS.md) |
| REQ-UX-04 | Full board visible on portrait mobile with compact tree navigation | 1 | [DESIGN_SYSTEM_AND_UX.md](DESIGN_SYSTEM_AND_UX.md) |
| REQ-UX-05 | Value-first calibration, optional signup and personalized training home | 1 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-CHESS-01 | Relaxed mental state in Strict OTB and legal-ancestor engine gate | 1 | [CONTRACTS_AND_SCHEMAS.md](CONTRACTS_AND_SCHEMAS.md) |
| REQ-CHESS-02 | Mode-dependent stepping-stone checkpoints | 1 | [PRODUCT_DECISIONS.md](PRODUCT_DECISIONS.md) |
| REQ-CHESS-03 | Exploratory candidates, retroactive ideas and mode-aware reminder | 1 | [PEDAGOGICAL_RULES_CATALOG.md](PEDAGOGICAL_RULES_CATALOG.md) |
| REQ-AUDIT-01 | Objective analysis plus rating-conditioned human plausibility | 1 | [ENGINE_AND_AUDIT_SPEC.md](ENGINE_AND_AUDIT_SPEC.md) |
| REQ-AUDIT-02 | Multi-point process assessment and outcome tracked separately | 1 | [GRADING_AND_TELEMETRY.md](GRADING_AND_TELEMETRY.md) |
| REQ-AUDIT-03 | Research-derived detector/coaching catalog and endgame anchor families | 1–2 | [PEDAGOGICAL_RULES_CATALOG.md](PEDAGOGICAL_RULES_CATALOG.md) |
| REQ-COACH-01 | Unassisted self-check, retries, optional help and progressive sparring | 1 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-RECEIPT-01 | Full receipt after resolution | 1 | [STATE_MACHINES.md](STATE_MACHINES.md) |
| REQ-ATTEMPT-01 | Immutable Attempt-1 tree and faults, independent retry and resolution evidence | 1 | [GRADING_AND_TELEMETRY.md](GRADING_AND_TELEMETRY.md) |
| REQ-MODE-TRACE-01 | Mode on every node/submission and separated longitudinal statistics | 1 | [CONTRACTS_AND_SCHEMAS.md](CONTRACTS_AND_SCHEMAS.md) |
| REQ-IMPORT-01 | Public personal-game import and critical-position practice | 1 | [DATA_MODEL_AND_PERSISTENCE.md](DATA_MODEL_AND_PERSISTENCE.md) |
| REQ-COACH-02 | Optional assisted evaluation-bar mode | 2 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-MODE-01 | Next move, find the win and binary/comparative questions with justification | 2 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-MODE-02 | Defensive resources and practical clean conversion | 2 | [PEDAGOGICAL_RULES_CATALOG.md](PEDAGOGICAL_RULES_CATALOG.md) |
| REQ-MODE-03 | 3/6/9 checkpoints and six-position timed blocks | 2 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-VOICE-01 | Optional voice entry with confirmation and browser fallback | 2 | [DESIGN_SYSTEM_AND_UX.md](DESIGN_SYSTEM_AND_UX.md) |
| REQ-TELEM-01 | Personal progression, repeat practice, summary and best-line replay | 1–2 | [GRADING_AND_TELEMETRY.md](GRADING_AND_TELEMETRY.md) |
| REQ-B2B-01 | Human coach assignment and authorized student review workspace | 3 | [SECURITY_PRIVACY_AND_RIGHTS.md](SECURITY_PRIVACY_AND_RIGHTS.md) |
| REQ-SYNC-01 | Idempotent cross-device sync of offline records for account holders | 3 | [DATA_MODEL_AND_PERSISTENCE.md](DATA_MODEL_AND_PERSISTENCE.md) |
| REQ-COMPOSE-01 | Reusable contract-bound capabilities and composition tests | 1 | [../ARCHITECTURE.md](../ARCHITECTURE.md) |
| REQ-PLATFORM-01 | Actual web and mobile clients sharing one API, reusable domain/contracts and equivalent training invariants | Client release sequence open | [../ARCHITECTURE.md](../ARCHITECTURE.md) |
| REQ-GOAL-01 | Optional goals (online rating by platform/time control, self-reported FIDE rating or title, personal training goal) tracked without promises and informing selection as an overridable weighting | Phase open | [PRODUCT_DECISIONS.md](PRODUCT_DECISIONS.md) |
| REQ-CONSIST-01 | Optional weekly streak (default 3 days, 1–7 or off) reported apart from learning progress, with per-week target history and no punitive mechanics | Phase open | [PRODUCT_DECISIONS.md](PRODUCT_DECISIONS.md) |
| REQ-TELEM-02 | Difficulty-aware skill estimate per mode with visible uncertainty and sample sizes | Phase open | [GRADING_AND_TELEMETRY.md](GRADING_AND_TELEMETRY.md) |
| REQ-REVIEW-01 | Separate retention, transfer and maintenance reviews, including must-know and player-kept positions | Phase open | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-MODE-04 | One-click drill start with a changeable assistance-mode chip; excluded modes ask before start | 2 | [USER_JOURNEYS.md](USER_JOURNEYS.md) |
| REQ-INGEST-01 | Historical research collection and extraction pipelines | Research only | [SOURCES.md](SOURCES.md) |
| REQ-SKILL-01 | Six-skill curriculum by theme and depth, with deep analysis central and balanced by personalization; all six skills in the first public release, each meeting the release floor | Phase open | [CURRICULUM.md](CURRICULUM.md) |
| REQ-LESSON-01 | Instruction routed by the player's prior knowledge of a theme; lessons name their theme, practice and reviews stay unlabelled | Phase open | [EXERCISE_MODEL.md](EXERCISE_MODEL.md) |
| REQ-GRADE-01 | Decision and justification recorded as separate outcomes; a named truth source and check for every grader | Phase open | [EXERCISE_MODEL.md](EXERCISE_MODEL.md) |
| REQ-COACH-03 | Blind self-check after every first submission in deep analysis, before any verdict | Phase open | [STATE_MACHINES.md](STATE_MACHINES.md) |
| REQ-PLAYOUT-01 | Play a set position out against a tablebase or engine, with stop-and-retry in practice and uninterrupted play in assessment; no player-versus-player | Phase open | [EXERCISE_MODEL.md](EXERCISE_MODEL.md) |
| REQ-BENCH-01 | Game baseline and optional benchmark baseline; periodic benchmark tests on a held-out bank never used in training | Phase open | [MEASUREMENT_AND_PROGRESS.md](MEASUREMENT_AND_PROGRESS.md) |
| REQ-DASH-01 | Dashboard that first answers how much, in what areas and against what baseline: real games, then benchmarks, then training; numbers and percentages only when statistically reliable | Phase open | [MEASUREMENT_AND_PROGRESS.md](MEASUREMENT_AND_PROGRESS.md) |
| REQ-DIAG-01 | Game-based diagnosis from computed facts; situation types only after validation; no cognitive cause inferred from games | Phase open | [MEASUREMENT_AND_PROGRESS.md](MEASUREMENT_AND_PROGRESS.md) |
| REQ-VALID-01 | Activity log and versioned settings from the first release, so the platform can describe its own effects without a comparison group | Phase open | [VALIDATION_PLAN.md](VALIDATION_PLAN.md) |
| REQ-JUDGE-01 | Positional understanding assessed toward mastery through keyed judgement items that need no proving line; free-text reasons never scored | Phase open | [EXERCISE_MODEL.md](EXERCISE_MODEL.md) |
| REQ-RESEARCH-01 | Research experiments only for players who explicitly opt in; no feature lost by declining | Phase open | [VALIDATION_PLAN.md](VALIDATION_PLAN.md) |
| REQ-ACCOUNT-01 | Optional account before the first public release: sign-in, claim of guest history, export and erasure; guest practice stays available | Before first public release | [DATA_MODEL_AND_PERSISTENCE.md](DATA_MODEL_AND_PERSISTENCE.md) |

## Product boundaries and acceptance

No mandatory candidate count or questionnaire precedes initial exploration. Single-candidate reminders belong only to Guided/Standard and can be acknowledged without forcing a second candidate in a genuinely forced position. The exact time/probability trigger is configurable and uncalibrated.

Training modes are separated along two axes: assistance (Guided/Standard/Strict) and exercise objective (mixed, next move, resource hunt, conversion, explicit find-the-win, question, timed block). An explicitly selected find-the-win exercise may state its goal; the default mixed workbench must not reveal the hidden position category.

The owner's [2026-10-25 training-policy confirmations](PRODUCT_DECISIONS.md) select balanced daily recommendations with override, accepted difficulty recommendations, own-decision mining across supported time controls, question-matched proof and task-relevant resolution blockers. They also settle named-side verdicts and distinct active-thinking versus shared-block clocks. The [training review](TRAINING_INTELLIGENCE_REVIEW.md) preserves these choices separately from unvalidated scheduling, detector, grading and effectiveness assumptions; no automatic quota, module reset, rating conversion or benefit guarantee follows from a research proposal. The [2026-10-26 learning-loop confirmations](PRODUCT_DECISIONS.md) add optional goals, difficulty-aware progress, three review kinds, required-variation credit, sample-size honesty, one-click drills and realistic mixed content. Their parameters are provisional.

The same five capabilities compose calibration, daily training, personal blunder practice and later coach homework. Feature completion requires its linked observable acceptance checks; document or test names alone are not evidence that the app works. [Traceability](REQUIREMENTS_TRACEABILITY.md) lists those checks and [verification](VERIFICATION_REPORT.md) distinguishes executed document checks from future application gates.

The confirmed multi-client topology includes a mobile application, not merely a portrait browser layout. Shared state, assistance/disclosure policy, immutable attempts and cross-device sync must preserve the same contracts across clients. OS/version floors, client release order, native storage and mobile engine runtime are technical decisions with real-device acceptance gates, not reasons to silently remove mobile scope.
