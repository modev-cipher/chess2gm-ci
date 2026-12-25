# Product decisions

## Authority and provenance

The owner's confirmations in this chat (2026-10-18 product behavior; 2026-10-20 topology/backend; 2026-10-21 architecture and implementation; 2026-10-25 training policies; 2026-10-26 learning-loop policies) are authoritative for the decisions below. These decisions supersede the older Gemini drafts. The [source ledger](SOURCES.md) distinguishes owner statements, historical proposals, source extractions and observed technical evidence. Engineering selections made within authorized scope remain distinct from confirmed product decisions and open acceptance gates; an agent's statement that something was approved is not independent owner approval.

## Confirmed core

The product trains calculation **and practical decision-making**, including candidate generation, exploratory verification, opponent resources, comparison, stopping decisions, move-order revisions, quiet improvements, defensive saves, winning conversions and exact endgame calculation. Target users are serious improvers; ratings inform calibration rather than hard cognitive limits. Daily 30–60 minute practice is the original intention; 45-minute sessions are a proposed preset, not a title or improvement guarantee.

The visible root position stays fixed during mental analysis. Spatial input makes the user's analysis observable without requiring notation typing. Exploration can begin immediately; no mandatory initial questionnaire or fixed number of candidates blocks entry. The player may revisit branches and transfer ideas to the root. On-board movement becomes available during the later discovery/sparring stage.

Research-derived teaching principles inform selection, assessment, coaching and progression. Engine facts are computed outside the language model. The language layer expresses verified facts; it is not the source of move legality or chess evaluation. Objective strength and human plausibility are separate signals. The five composable capabilities are analysis capture, analysis auditing, guided discovery, personal-game position selection and longitudinal progression.

## Confirmed assistance matrix

| Behavior | GUIDED | STANDARD | STRICT_OTB |
| --- | --- | --- | --- |
| Tap/drag legality | Both validated | Both validated | Relaxed recording; no legality rejection |
| Destination-first auto resolution | Allowed | Allowed | Disabled |
| Legal mover radial menu | Allowed | Allowed | Disabled |
| Origin/destination coordinate entry | Allowed | Allowed | Required |
| Visual assistance | Learning aids | Minimal transient trace | Input-registration confirmation only; no piece silhouette or board-state clue |
| Checkpoint | Verified and corrected immediately | Self-anchor; assessed after submission | Disabled or silently recorded; assessed afterward |
| Single-candidate pre-commit reminder | Enabled | Enabled | Disabled |

Mode is recorded on every node and submission, including retry snapshots. Separate mode-specific telemetry is mandatory. Implementation policy: a position run has one fixed assistance mode; switching mode starts a new linked run and leaves prior evidence intact. Rating can suggest a mode; it does not prevent the user selecting an appropriate mode.

## Confirmed submission and discovery order

1. Submit an immutable analysis snapshot.
2. If a flaw exists, offer an unassisted self-check without identifying a branch, breakdown ply, refutation, candidate omission, grade breakdown, alternatives or move probabilities.
3. Accept retry attempts, with immediate early exit when the player resolves the flaw. An explicit help request can advance assistance. A bounded retry offer can advance to pinpointing, but the player is not forced to wait for an arbitrary number of attempts.
4. If still needed, reveal the relevant breakdown location and enter interactive Socratic sparring. Assistance can progress to a geometric hint. Advice remains concrete and position-grounded.
5. Display the full Analysis Receipt only after resolution: multi-point breakdown, alternatives, human probabilities where available, explanation and learning summary. A correct initial submission can resolve directly.

Operational error/progress messages may appear earlier. They must not disclose hidden chess findings. Detailed receipt data and pinpoint information must be absent from the learner-facing self-check payload, not merely hidden by CSS. Hint requests and assistance delivery are timestamped.

## Confirmed Attempt-1 preservation

The initial submitted tree, committed choice, declared leaf evaluations, mode, engine/rule versions and initial detected faults remain immutable. Each retry references the initial submission and adds a new snapshot and audit. Record whether resolution occurred initially, through unassisted self-correction, after pinpointing, or after a stronger hint. Longitudinal initial-error rates use Attempt 1 even when the final solution is correct. Recovery and retrying a network operation must not create another cognitive attempt.

## Supporting scope retained

Value-first calibration before signup, personal Chess.com/Lichess username import, selected positions, responsive mobile interaction, session summaries, repeat practice and progress history support the core. Specialized drills include next-move decisions, find-the-win drills, binary/comparative questions with a justifying continuation, defensive-resource hunting, practical conversion, timed mixed blocks, 3/6/9 checkpoints and an explicitly assisted evaluation-bar mode. Voice input and a human coach homework/review workspace are later extensions. The player product is automated and does not require employed human coaches.

## Training-policy confirmations — 2026-10-25

The owner explicitly selected these policies during the product/training-intelligence review:

- Daily recommendations balance demonstrated needs, revisits and broad chess coverage, with player override. Exact proportions, difficulty estimates and revisit intervals require validation; they were not approved as fixed numbers.
- An unfinished alternative the player decided against blocks resolution only when the exercise requires it or it supports the final decision. Otherwise it belongs in process feedback. Required defenses and evidence supporting a claimed sound decision still need verification. Do not force completion of every exploratory branch.
- Personal-game mining trains the player's own decisions, including successful, quiet, defensive and missed-opportunity decisions. It is not limited to blunders and does not turn the opponent's turns into player decisions.
- After sufficient comparable evidence, recommend difficulty changes for the player to accept. Do not silently change difficulty. Assistance mode remains the player's choice under the existing mode policy.
- Supported standard games from any time control may be eligible; preserve and separate their time-control context. Historical bullet/five-minute exclusions are not product policy.
- At timed-block expiry, keep actual submissions and retain unfinished drafts as unsubmitted, then offer review. Do not automatically commit a draft, invent an attempt for an untouched position, or turn expiry into a chess mistake. Receipt/discovery rules still apply to review.
- Keep the prototype's named-side verdicts: `+-` White winning, `+/-` White better, `=` equal, `-/+` Black better, `-+` Black winning; `UNCLEAR` is a separate uncertain declaration. These meanings do not reverse when the learner plays Black or the side to move changes.
- In 3/6/9 practice, checkpoints use three, six and nine minutes of active thinking; interruptions pause that clock. A six-position timed block uses one shared running clock through interruptions. Preserve actual submissions and unsubmitted drafts at expiry under the preceding rule. Exact duration settings remain separate from the confirmed clock behavior.
- Question drills require the line that proves the answer: a supporting line for an affirmative answer and the opponent's refutation for a negative answer. Require a replacement move only when the authored question asks for one. The owner approved this policy after asking for an evidence-informed recommendation; its effects on chess accuracy, retention and engagement remain unvalidated.

These nine selections settle the product questions raised in this review. The [training review](TRAINING_INTELLIGENCE_REVIEW.md) distinguishes these confirmations from proposed scheduling/scoring mechanisms and real-world validation gates. No controlled learning study or Chess2GM effectiveness claim is implied.

## Learning-loop confirmations — 2026-10-26

The owner approved these learning-loop policies after the prototype [learning review](../prototype/LEARNING_REVIEW.md), and answered four follow-up questions. They extend the 2026-10-25 policies and replace none of them. The prototype learning features the owner confirmed on 2026-10-25 are recorded here too, because the canonical documents did not yet carry them:

- an optional pre-submission confidence answer;
- eye-break reminders between positions, on by default;
- confidence calibration shown in Progress;
- a suggestion, never an automatic switch, to move up an assistance mode;
- spaced review of first attempts that did not hold.

- **Goals.**
  - **Types.** Optional and flexible: an online rating (platform plus time control), a FIDE rating, an official FIDE title (CM, FM, IM, GM, WCM, WFM, WIM, WGM) or a personal training goal.
  - **Rating sources.** Online ratings come from the public username the player already imports, per platform and time control, with their fetch date. FIDE ratings and titles are entered by the player, labelled as self-reported and not verified.
  - **Tracking.** Progress toward a goal is tracked. No rating gain or title is promised.
  - **Selection.** A goal informs daily selection as an added weighting inside the confirmed balance of needs, revisits and broad coverage. The weighting is shown as the reason and the player can switch it off. It never labels a position's type before analysis.
- **Difficulty-aware progress.** Skill estimates account for position difficulty, player level, training mode and uncertainty, and are shown with that uncertainty. The plain first-attempt rate on first exposures stays alongside.
- **Reviews.** Three kinds, tracked apart from first exposures and from each other:
  - **Retention:** the same position again.
  - **Transfer:** related positions the player has not seen. They carry no label before analysis and remain first exposures.
  - **Maintenance:** long-term reviews of authored must-know positions and of any position the player chooses to keep, including ones solved correctly.
- **Rubric credit.** Credit comes from position-specific required variations and verified responses to the opponent's resources. Entering or naming the best move earns nothing by itself. A required item the exercise does not author is not assessed, not failed.
- **Adaptive difficulty.** Difficulty changes are suggested only on sufficient comparable evidence, for the player to accept. Difficulty never changes automatically.
- **Confidence and statistics.**
  - The confidence answer stays optional.
  - Every displayed rate shows its sample size.
  - A percentage is not shown where its sample is too small to support it.
- **Drills.**
  - **Start.** A drill starts in one click with the current assistance mode, shown as a chip the player can change. A change applies to that drill only; the default mode in Settings stays as it was.
  - **Excluded mode.** When the drill excludes that mode, as the evaluation-bar drill excludes Strict OTB, Start asks the player to choose. No mode is picked for them.
  - **Unchanged rules.** Assistance and exercise objective remain separate axes, and a run's mode stays fixed.
- **Realistic mixed training.**
  - **Content.** Mixed training includes quiet, equal, defensive, strategic, tactical and failed-combination positions.
  - **No implied trick.** Nothing implies that a position contains a trick.
  - **Purpose.** Better practical decisions in real games.

Numerical thresholds, review intervals, goal weighting, content proportions and skill-estimation algorithms are provisional until validated. They must be versioned and logged so that their effects can be measured. The [training review](TRAINING_INTELLIGENCE_REVIEW.md) validation boundary applies: none of these policies establishes a learning, rating or cognitive effect.

## Consistency and weekly streak — 2026-10-26

The owner approved a weekly streak and separated two questions everywhere the product reports progress. This decision supersedes the [training review's](TRAINING_INTELLIGENCE_REVIEW.md) "streaks remain unapproved" status for this one mechanism. Locks and reward schedules remain unapproved.

- **Two questions, kept apart.**
  - **Consistency:** is the player showing up? Training days, the weekly streak and reviews waiting.
  - **Learning progress:** are calculation and decision-making improving? Tree depth and width, recurring mistakes, retention and transfer, first-attempt rate, skill estimate and calibration.
  - Volume never counts as improvement. A streak never raises a learning measure, and a missed week never lowers one.
- **What counts.** A training day is any day with at least one finished position, in any mode and with any outcome.
- **Streak rule.**
  - A week counts when its training days reach that week's target.
  - The week in progress can extend a streak but never breaks it.
  - Weeks with the streak switched off pause it.
  - The longest streak stays visible after a reset.
- **Target.** On by default at 3 days a week, adjustable from 1 to 7, or switched off.
  - A change applies from the current week. Earlier weeks keep the target they had, so changing it never rewrites past streaks.
  - Resetting other settings does not erase this history.
- **Presentation.**
  - A one-time introduction explains the feature where it first appears.
  - Afterwards it stays a quiet header element on Today, with a Consistency section on Progress.
  - No notifications, countdowns, loss warnings, guilt copy, locks, paid freezes or punitive mechanics.
- **Validation.** The default target and the presentation are provisional. No effect on retention, return rate or learning is claimed.

## Diagnosis, verdict summary and session clock — 2026-10-26

The owner answered five questions raised by the prototype [design review](../prototype/DESIGN_REVIEW_V3.md) and asked that existing decisions be preserved.

- **System diagnosis is a core product principle.**
  - chess2gm identifies training needs itself, from verified attempts, recurring mistakes, chess knowledge, GM materials and learning research.
  - Training and coaching are personalized from that evidence, without unsupported assumptions or spoilers.
  - Players keep control (overrides, mode choice, accepting difficulty suggestions); diagnosis is the system's job.
  - There is no player-chosen habit or focus picker.
- **Standard trace.** Follows the confirmed assistance matrix: a minimal transient trace.
- **Skill estimate display.** A difficulty ladder may replace the bare number if it is clearer, provided it keeps meaningful skill information and its uncertainty.
- **Lines without a verdict.** The confirm sheet may note, neutrally and without spoilers, which of the player's lines end without a verdict, where this fits the training logic and each mode's rules. Strict OTB keeps no pre-commit interventions.
- **Clock.** Hidden by default in untimed sessions; the player can choose to show it. Timed drills keep their confirmed clock rules.

Existing rules still bound the diagnosis principle: mixed practice must not reveal a position's type or the need it serves before analysis ([training review](TRAINING_INTELLIGENCE_REVIEW.md)), a suggested focus states its evidence and sample, and no motive or psychological cause is inferred from a move ([rules catalog](PEDAGOGICAL_RULES_CATALOG.md)). The v3 study applies this by explaining selection at session level before play, and a position's own selection reason and recurring-pattern link only after it is resolved; that presentation is a design proposal, not a further owner decision.

## Six-skill platform — 2026-11-13

The owner reviewed the six-skill proposal and gave the feedback below. The [training architecture](TRAINING_ARCHITECTURE.md) refines the design and the [evidence register](EVIDENCE_REGISTER.md) lists its sources. This phase is planning and documentation only: no feature implementation, application code or development was authorized.

- **Approved.**
  - **Scope.** chess2gm is a complete improvement platform covering tactics, calculation, positional play, strategy, endgames and openings. Deep analysis and calculation stay central and remain a major differentiator: the aim is to improve how players think, calculate and decide, not only what they know. This broadens the first sentence of the confirmed core; it removes nothing from it.
  - **Retention.** Repeat the exact position where that is appropriate, and use unseen variations to build transferable skill. This refines the Retention and Transfer review kinds; all three kinds stay.
  - **Clocked decision training.** Part of the platform. It complements untimed deep calculation and does not replace it.
  - **Game-based diagnosis.** Approved in principle, for personalization, goals, benchmarks and measuring real improvement. Skill attribution must be validated before it drives personalized training, because engine evaluation alone cannot identify the cognitive reason for a mistake.
- **Agreed, subject to validation.**
  - **Instruction.** Teaching is added. Whether attempt, then lesson, then practice is the best order, and how that differs between beginners and advanced players, must be validated.
  - **Skill estimates.** Separate per-skill estimates are acceptable only if shown to be reliable and meaningful.
- **Undecided in the first response; resolved in the second, below.** Grading and self-check.
- **Principles the owner set for this work.**
  - Learning-science findings from other domains guide hypotheses. They are not proof of chess improvement.
  - Goals, baselines, benchmarks and measurable progress must be clear. The dashboard first answers how much the player has improved, in what areas and against what baseline; details and diagnosis come after.
  - Training performance is kept distinct from demonstrated improvement in real games. No misleading improvement percentages or unsupported precision.
  - Avoid unnecessary complexity in exercise formats; design for extension without overengineering.
  - Existing architectural work and decisions are preserved unless evidence justifies a change.

### Second response — 2026-11-13

The owner approved the overall direction and recommendations A1–A3 and A5–A7, with four notes. A4 (a deep-analysis block in every session) was not adopted.

- **Grading.** Every item records two outcomes that are never merged:
  - the **decision**: was the move or answer acceptable;
  - the **justification**, where the exercise asks for one: were the required lines and verdicts found.

  Graders differ by skill and each names its truth source. The 2026-10-26 rule "Entering or naming the best move earns nothing by itself" now governs only the justification score of an analysis exercise. An item the exercise does not author remains not assessed.
- **Self-check.** In deep analysis, after the first submission and before any verdict, the player is always asked to review the analysis and may revise it.
  - The first submission stays the immutable Attempt 1. A revision is a new snapshot.
  - If a flaw remains after this blind check, the confirmed discovery order continues unchanged from its step 2.
  - It does not apply to fluency or clocked items. It happens after submission, so Strict keeps no pre-commit interventions.
- **Instruction.** The sequence depends on what the player already knows about the theme: a worked example first for a player new to it, attempts first for a player with the prerequisites, no lesson for a player who already succeeds on unseen positions. Lessons name their theme. The rule that nothing labels a position's type before analysis continues to govern practice, reviews and mixed training.
- **Play-out.** A set position may be played out against a tablebase or engine. There is still no player-versus-player server.
- **Dashboard.** Order: real games, then benchmark tests, then training results. The player's own baseline is the default comparison; comparison with other players is off by default.
  - Measurable improvement is shown, with numbers and percentages when they are statistically reliable. They are not prohibited.
  - This keeps the 2026-10-26 rules: every rate shows its sample size, and no percentage is shown on a sample too small to support it.
- **Benchmarks.** A held-out bank of positions serves baseline and periodic tests and is never used in training.
- **Deep analysis.** It stays central to chess2gm, and is not forced into every session. Personalization determines the balance.
- **Diagnosis.** Cognitive causes are not inferred from game moves alone. Re-analysing a position provides additional evidence, not definitive proof.
- **Still to validate before they are final.** The exercise model (first proposed as three response types) and the extension of deep analysis across all six skills. They are working designs in the [training architecture](TRAINING_ARCHITECTURE.md), not decisions.

Every parameter these decisions imply (reliability criteria, thresholds, intervals, allocation weights, benchmark length) is provisional, versioned and logged. No learning, rating or cognitive effect is claimed. The executable contracts are unchanged in this planning phase; the changes they need are listed for a later, separately authorized step.

### Third response — 2026-11-14

The owner decided the eight open points and set a constraint on the roadmap.

- **Immediate feedback (O1).** Approved for fluency items and for decision items inside lessons: the item ends at its first submission and the outcome and explanation are shown at once. Condition: the timing must be educationally appropriate, so immediate and end-of-block feedback are to be compared. Clocked blocks keep their confirmed end-of-block feedback. Feedback timing is a setting of each exercise, not a fixed property.
- **Positional understanding (O2).** It is assessed and counts toward mastery, including where no calculated line proves the answer. The grading must be reliable and evidence-based. The design is the keyed judgement item in the [exercise model](EXERCISE_MODEL.md).
  - This amends the 2026-10-26 question-drill rule in one respect: a keyed judgement item does not ask the player for a proving line. Its answer is fixed and verified before the item ships.
  - Question drills about calculation keep the rule unchanged.
- **Play-out (O3).** Two behaviours:
  - in practice, play stops at the first move that changes the result, without showing the right move, and the player retries from that position;
  - in assessment, the player plays the position out without interruption and sees nothing until the end.
- **Allocation, benchmark baseline, display of figures (O4–O6).** Approved as written in the [training architecture](TRAINING_ARCHITECTURE.md) and [measurement and progress](MEASUREMENT_AND_PROGRESS.md).
- **Research experiments (O7).** Explicit opt-in only. A player who has not opted in is never randomly assigned to a training condition.
- **Controlled group experiments (O8).** Deferred. chess2gm is built by a solo founder with no user base or research team. Validation starts from day one with baselines, unseen benchmarks, game analysis and small experiments when feasible. Stronger designs are kept as future options in the [validation plan](VALIDATION_PLAN.md).
- **Roadmap constraint.** The architecture stays scientifically grounded and the roadmap stays practical for a solo founder. No research requirement, infrastructure or added complexity may block launching the product. A feature whose measure is not yet validated launches in a cautious state and is upgraded when its evidence arrives.

The [implementation plan](../PLAN.md) and the [contract and data change list](CONTRACT_AND_DATA_CHANGES.md) carry these decisions into execution planning. No application code or executable contract was changed.

### Play Out drill — 2026-11-20

The owner chose one shared **Play Out** drill for the strategy and Lucena exercises. Each exercise's public prompt states its own goal. The strategy fixture asks the player to maintain a sound position while developing. The Lucena fixture asks the player to convert the rook ending to a win. The version 2.1 contract uses `PLAY_OUT` for the drill and keeps interaction, answer kind and review policy as separate fields.

### First public release — 2026-11-14

The owner decided the scope of the first public release (it was open question OQ-18).

- **All six skills are in the first public release:** tactics, calculation, positional play, strategy, endgames and openings.
- **Each skill must give meaningful educational value, not superficial coverage.** The test is the release floor in the [curriculum](CURRICULUM.md), section 7: for its release themes a skill is taught, practised on unseen positions, assessed against a verified truth source, reviewed later and measured.
- **Deep analysis remains central.** It is present at release for tactics, calculation and endgames, and at authored critical moments for positional play and strategy. It is balanced by personalization and not forced into every session, as already decided.
- **The release floor is approved** as the definition of meaningful coverage, together with launching each skill on a short list of themes that fully meet it.
- **Specialised drills, including clocked decision blocks, follow the first public release,** as the existing plan had them. Clocked decision training stays an approved complement to deep analysis; only its timing is set here.

Consequences recorded in the [implementation plan](../PLAN.md): the build order stands as an order of construction, the first public release follows its last step, and the earlier steps end in private milestones. Authored content for positional play and strategy is now on the release path. The decisions that no study gates a launch and that an unverified key ships unscored are unchanged; a skill whose release themes lack scored items does not meet the floor.

### Account before the first public release — 2026-11-14

A design review found that the first public release measures progress over months while accounts, export and erasure were scheduled after it (it was open question OQ-20). The owner decided:

- **A minimal account ships before the first public release:** sign-in, claim of the guest history, export and erasure. It is task T-037.
- **The account stays optional.** Value-first calibration before sign-up and guest practice are unchanged. A guest is told plainly that the history lives on one device until an account is created.
- **Cross-device sync of offline records follows the release,** in T-021. The coach workspace is unchanged.

Not decided here: the identity provider (OQ-04, resolved inside T-037) and the public retention, backup and guest-lifetime periods (gate G-05).

### Review decisions — 2026-11-16

A review of the PR-level plan left four choices to the owner. The owner decided:

- **Mined positions.** An accept-set that has not passed the agreement rule stays unscored, including one built from a player's own game by the engine. Scoring on engine verification alone is not ruled out: it may be added once it has been properly validated.
- **Declined guest history.** A player who signs in on a device with guest history and does not attach it keeps that history separate. It is deleted only by the player's explicit request, and the two identities are never mixed.
- **Exposure.** Any position actually displayed to the player counts as shown, including the boards inside a solution line. A position that is hidden or merely stored does not.
- **First-attempt figures.** The first attempt is preserved, immutable, as soon as it is made. Pending and abandoned runs must not bias progress figures, and their counts are shown.

How each is built is in the [change list](CONTRACT_AND_DATA_CHANGES.md), findings F-17, F-24, F-25 and F-28.

## Multi-client structure confirmed on 2026-10-20

The owner explicitly approved one repository containing `apps/web`, `apps/mobile`, `apps/api` and `packages/*`. The product includes an actual mobile application alongside the website, both served by the shared API. Responsive mobile-browser support alone is insufficient. Client release order and supported OS/version floors remain open; a runtime choice must be checked on actual Android/iOS targets before claiming that support.

The owner subsequently approved **Axum + Tokio + SQLx + PostgreSQL** and contract-validation safeguards on 2026-10-20. chess2gm is a completely independent product/system: no txtCast infrastructure, queue, audience or product assumptions apply. At the end of that 2026-10-20 review, the remaining core/generation/hybrid/client choices were proposals. The 2026-10-21 approval below supersedes that earlier status; exact adapter, artifact and deployment acceptance still requires evidence.

## Explicit exclusions and unfinished choices

Book OCR, transcript alignment, extraction prompts and research collection are the owner's preparation process. No research-ingestion CLI/service is required as a shipped feature. There is no free-form chess chatbot, live PvP server or promise to award a chess title. Deployment, model adapter, content rights, billing, supported device floors and exact numeric defaults are tracked through [open questions](OPEN_QUESTIONS.md), not by historical draft language.

## Architecture and implementation approved on 2026-10-21

The owner approved the independent stack/hybrid/frontend review and authorized proceeding. The selected direction is one web/mobile/API repository, Rust Axum/Tokio/SQLx/PostgreSQL, a pure Rust legal/domain core with cozy-chess and an esca PGN adapter subject to the documented acceptance checks, React/TypeScript/Vite/Tailwind SPA, and Tauri 2 as the first mobile implementation. The recommended generated-contract/semantic-validation approach is approved; the existing executable specification remains authoritative until migration parity passes.

Mobile/mobile-web/weak-device engine auditing defaults to backend workers or compatible prepared caches; capable desktop-local execution remains optional. Offline capture is retained; full uncached review requires connectivity or an installed optional local evaluator. The assisted evaluation-bar exception and all mode/disclosure/Attempt-1 invariants remain intact.

The owner will scale server compute as the user base grows. Worker capacity is an operational scaling concern, not a reason to reduce analysis accuracy, silently omit required tree branches, mix cognitive attempts with transport retries or expose results early. Independently deployable worker processes, durable jobs and bounded admission must support additional capacity; no assumed fixed user ceiling or premature fleet is part of the product. Exact production capacity, artifacts/rights, device support and provider choices still require their applicable evidence.

## Product positioning, UX & QA decisions — 2026-12-11

Following the 3-part competitive audit (strategy/positioning, UX/retention teardown, and 2025–2026 VoC/churn audit), the owner confirmed the following positioning, voice, ergonomics, ownership, and billing rules while preserving all prior invariants (Attempt-1 immutability, Strict OTB zero pre-commit intervention, location-free Stage 2 `SelfCheckView`, named-side verdicts, and time-control eligibility):

- **Audience & surface.** Desktop-first analytical workbench (Web) paired with a focused Mobile Companion, built for serious **1400–2200+ Elo** club and tournament improvers—not casual 0–1200 gamification.
- **Anti-"AI Slop" & anti-gimmick stance.**
  - Never label features as "AI Coach" or ship vanity gimmicks (no rating-scaled "Brilliant!" badges, inflated "Estimated Game Ratings", XP levels, or cheerleading copy after failed attempts).
  - Default feedback tone is **Concise Analyst**: dry, factual, and engine-verified.
  - **Deterministic Verification Gate:** every rendered square reference, piece relationship, threat assertion, or PV line must derive from verified board-state or engine data; unverified prose claims are never rendered.
- **Model-agnostic architecture.** Do not hardcode or select a specific LLM or TTS vendor/model. Keep deterministic templates, engine-verified pipelines, and narration behind clean ports so future providers plug in without UI or contract rewrites.
- **Audio readiness.** Default **Text-First (Audio OFF)** on desktop, persistent `M` mute toggle, instant preemption on move navigation, and non-exclusive ambient audio behavior.
- **Player data ownership & billing hygiene.**
  - Players permanently own and can 1-click export (JSON/PGN) their trees, annotations, and archive data.
  - Web-first checkout via **Polar** with a single unambiguous SKU per tier, **1-click Cancel inside Settings** (via the Polar customer portal, never email-only), and email/magic-link recovery independent of third-party OAuth.
- **Staged discovery & 4-pip hint ladder reconciliation.**
  - Stage 1 (`BlindCheckView`) and Stage 2 (`SelfCheckView`) remain strictly location-free and spoiler-free (`breakdownNodeId` stays absent from both payloads).
  - User-pulled assistance uses a 4-pip progressive ladder (`● ○ ○ ○`) guarded by a **450ms press-and-hold radial fill** on touch/mobile (and deliberate `H` on desktop) mapped onto server-authorized disclosure boundaries: **Pip 1** (`PINPOINT` + `/ack`, highlighting the exact Ply of Divergence in warm ochre/amber), **Pip 2** (`GEOMETRIC_HINT`, board-grounded square/piece nudge), **Pip 3** (`SPARRING` / "Test My Idea" live legal board dimmed ~60% off-root with `Return to Root (Esc)`), and **Pip 4** (guarded `GIVE_UP` solution reveal).
  - Valid sound alternatives receive non-punitive feedback rather than false blunder penalties.
  - Compact 5-band **20-Second Analysis Receipt** (`Precision & Impact` with sigmoid win-probability delta when verified objective scores exist, `Tree Audit Diff`, single bold `Causal Takeaway` tagged to one of 5 error classes, `Six-Skill & Recurrence Strip`, and `Action Footer` with `Queue Spaced Retest` / `Mastered / Archive` + `Play Out From Position` and `"Test My Idea"` sparring access).
- **Daily habit, SRS safeguards & queue filtering.**
  - Today exposes two front-door modes: **Quick Review (8–12 min)** (bounded spaced retries subject to a configurable Daily Review Cap, default 12/day, with non-punitive overflow reserve) and **Deep Workbench (20–30 min)** (bounded 3–4 fixed-root calculation audits with explicit `n / total` counter).
  - Weekly target remains configurable `1–7` days/week plus `Off` (Vacation/Pause Freeze) with a **4 days/week** UI default, rolling 14-day Consistency Ratio, and `Hide Streaks` / `Hide Ratings` settings toggles.
  - All standard time controls remain eligible on the backend; the Games list ships with a toggleable default UI filter excluding Bullet (`<3 min`) and sub-10-move aborts while `/api/personal` keeps neutral spoiler-free headers.
  - Direct server-side PGN upload for Games and manual OTB game logging remain deferred rather than bypassed with client-only workarounds.

## Exercise sources, varied training and openings — 2026-12-23

The owner decided the following. Shares, thresholds and limits are starting values: provisional, versioned and logged like every other parameter.

- **Books.** The owner states that they hold permission to use the exercises of every book in `books/` in the paid product. Positions and solutions may become exercises. Book prose, page images and annotations are still not shipped; explanations are written for chess2gm. Book exercises are for PRO accounts only, belong to the training pool only, and never enter a benchmark.
- **Shared pool from games.** The owner states that they hold permission to use Chess.com games; Lichess publishes its rated games under CC0. A good position from a fetched game may join one pool that serves every player. Either side's turn may be used. The shared exercise holds the position and its solution only: no player name, account, game link or date. It stays when the account that imported the game is erased; the private game is erased. No table records which account a shared exercise came from. Only standard rated games fetched from the provider are used, never uploaded PGN, casual, bot or custom-position games. Endings with seven pieces or fewer wait for tablebase verification.
- **Private mining is unchanged.** It still trains the player's own decisions, stays private to that player and is erased with the account.
- **Grandmaster games.** Games used with a grandmaster's permission are a separate source for PRO accounts only. They belong to the training pool only and never enter a benchmark. On 2026-12-25 the owner stated that this permission was arranged before the project started and covers championship and Olympiad games taken from Chess.com.
- **Leaving PRO.** A player whose PRO access ends keeps the results of finished PRO exercises and may finish one already started, but cannot start another. A lesson open to FREE accounts never contains a PRO exercise.
- **Varied, unexpected practice.** Mixed practice must surprise the player. It mixes positions at the player's level, clearly easier one-look positions, harder positions, and positions where a sound move is all that is asked, graded by an engine tolerance so that several moves can be right. Kind, level and number of moves are hidden until the position is resolved. Missed easy positions are recorded apart and raise their share. A new idea is still taught in a focused block first. Starting shares: 55 % own level, 15 % easier, 10 % harder, 20 % sound move. The player chooses easy, medium or hard, medium until then, and only the player changes it; the app may suggest. Raising the share of missed easy positions changes the mix, not that level.
- **A better move exists.** When a move wins but a much better one exists, such as a free piece while there is a forced mate, the player is told so after submitting it and tries again. This applies to quick exercises with immediate review; staged review, benchmarks and the no-hints rule before a submission are unchanged. The first try is kept. The result is at most partial, and a wrong move afterwards makes it not yet.
- **Explanations.** The engine and the rules code supply every chess fact. A language model may only word those facts; a check rejects any claim outside them and falls back to a template. Wording is prepared in advance, never while an answer is being graded.
- **Levels.** Players see easy, medium and hard. Storage keeps bands 1 to 5: easy is 1–2, medium is 3, hard is 4–5. Exercise versions stay immutable; a level corrected from results is stored in its own table.
- **Openings.** Training covers the ideas, replies, traps, sacrifices and gambits of an opening and the unexpected replies a player will meet, not only named variations. Openings are recognised by position. Training starts with the openings the player meets most and grows from there. Ideas come from written, reviewed content or engine evidence, never from unchecked model text. A gambit is labelled sound or risky from engine evidence, and one below a set engine limit is shown only as something to refute. Facing surprises comes before using them.
- **Phases.** Opening, middlegame and endgame are decided from the position rather than a fixed move number, and never run backwards within a game.
- **Order.** Before launch: the PRO lock, varied selection, multi-move exercises, explanations, first exercises and tactics books that pass their checks. Right after launch: the live pool from players' games, then opening training.

These are the owner's statements about permission, not a legal clearance; the permission itself is kept by the owner.
