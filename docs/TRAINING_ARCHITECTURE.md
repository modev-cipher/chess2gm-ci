# Six-skill training architecture

Status: planning document, revised 2026-11-14 after the owner's third response. It specifies no code and changes no executable contract. Owner confirmations are recorded in [product decisions](PRODUCT_DECISIONS.md); sources and their verification status are in the [evidence register](EVIDENCE_REGISTER.md).

This document is the overview. Detail lives in:

- [Curriculum](CURRICULUM.md): what is taught.
- [Exercise model](EXERCISE_MODEL.md): how it is practised and graded.
- [Measurement and progress](MEASUREMENT_AND_PROGRESS.md): baselines, benchmarks, dashboard, diagnosis.
- [Validation plan](VALIDATION_PLAN.md): how effectiveness is tested, with a solo founder's means.
- [Contract and data change list](CONTRACT_AND_DATA_CHANGES.md) and the [implementation plan](../PLAN.md): how this reaches execution.

## 1. Evidence classes

| Class | Meaning | What it licenses |
| --- | --- | --- |
| **CHESS-CTRL** | Controlled study in chess | A claim about chess learning, within the study's population |
| **CHESS-OBS** | Observational, archival or quasi-experimental chess study | A design direction; no causal claim |
| **OTHER-CTRL** | Controlled evidence from another domain | **A hypothesis for chess**, to be tested here |
| **EXP** | Trainer or author opinion | A starting default |
| **HYP** | Inference made in these documents | A proposal to test |

Rule set by the owner: findings from other domains guide hypotheses. They are never cited as proof of chess improvement, in documents or in the product.

No controlled study was found showing that any chess training method raises rated strength. The platform must measure its own effects.

## 2. Decision status

### 2.1 Confirmed by the owner (C1–C14 on 2026-11-13; C15–C23 on 2026-11-14)

| # | Decision |
| --- | --- |
| C1 | Six skills: tactics, calculation, positional play, strategy, endgames, openings. Deep analysis stays central and a major differentiator. |
| C2 | Deep analysis is not forced into every session. Personalization determines the balance. |
| C3 | Grading records two outcomes per item, never merged: the decision, and its justification where the exercise asks for one. Graders differ by skill. |
| C4 | A blind self-check follows every first submission in deep analysis, before any verdict. The existing discovery order continues only if a flaw remains. |
| C5 | Instruction is routed by what the player already knows about the theme. Lessons name their theme. |
| C6 | Review repeats the exact position where the position is the knowledge, and uses unseen variations for transferable skill. |
| C7 | Clocked decision training complements untimed deep analysis and does not replace it. |
| C8 | Playing a set position out against a tablebase or engine is allowed. There is still no player-versus-player server. |
| C9 | Dashboard order: real games, benchmark tests, training. The player's own baseline is the default comparison; peer comparison is off by default. |
| C10 | Numbers and percentages of improvement are shown when statistically reliable. They are not prohibited. |
| C11 | A held-out bank of positions serves baseline and periodic benchmark tests and is never used in training. |
| C12 | Game-based diagnosis is approved in principle. Cognitive causes are not inferred from game moves alone. Re-analysing a position gives additional evidence, not proof. |
| C13 | Training performance is kept distinct from demonstrated improvement in real games. |
| C14 | Existing decisions and architecture are preserved unless evidence justifies a change. |
| C15 | Fluency items and lesson items give immediate explanatory feedback and end at the first submission. Feedback timing is a setting of each exercise, and immediate is compared with end-of-block feedback. Clocked blocks and benchmarks stay deferred. |
| C16 | Positional understanding is assessed and counts toward mastery through keyed judgement items, which need no proving line. Question drills about calculation keep the proving-line rule. |
| C17 | A play-out stops at the first result-changing move and allows a retry in practice, and runs uninterrupted in assessment. |
| C18 | Allocation follows need and goal, never drops an activity to zero for lack of evidence, and shows time per skill and depth. The benchmark baseline is optional and follows the calibration exercise. Ratings are shown in points; rates as percentage-point differences with sample sizes. |
| C19 | Research experiments are explicit opt-in. |
| C20 | Experiments that compare groups of players are deferred. Validation starts on day one with baselines, unseen benchmarks, game analysis and small experiments inside each player. |
| C21 | No research requirement, infrastructure or added complexity may block a launch. An unvalidated measure launches in a cautious state and is upgraded when its evidence arrives. |
| C22 | The first public release covers all six skills, each with meaningful educational value as defined by the release floor in the [curriculum](CURRICULUM.md), section 7. Deep analysis remains central. Specialised drills, including clocked decision blocks (C7), follow the first public release. |
| C23 | A minimal optional account (sign-in, claim of guest history, export, erasure) ships before the first public release, so that a baseline and a history outlive one device. Cross-device sync follows the release. |

### 2.2 Working designs, not final

The owner asked that these be validated before they are treated as decisions. Under C21 each has a launch state and an upgrade condition in the [validation plan](VALIDATION_PLAN.md), section 6; none waits for a study before the product can ship.

| # | Design | Desk validation so far | Still needed |
| --- | --- | --- | --- |
| W1 | Exercise model: one capture contract, one new play-out interaction, a review policy and a truth source per exercise | Section 4 | Exemplar payloads against the schemas (M6); the founder's trial; agreement figures per truth source (M1) |
| W2 | Deep analysis across skills | Section 3: supported for tactics, calculation and endgames; conditional for positional play and strategy; not supported as a separate openings mode | Agreement figures per skill (M1); experiment S5 |
| W3 | Separate per-skill estimates | [Measurement](MEASUREMENT_AND_PROGRESS.md) | Reliability and added-value checks on our data (M4) |
| W4 | Situation-type attribution from games | [Measurement](MEASUREMENT_AND_PROGRESS.md) | Three checks before a judged type drives training (M5); a between-group test of benefit is a future option (F2) |

### 2.3 Provisional parameters

Review intervals, mastery thresholds, reliability criteria, allocation weights, benchmark length and cadence. None is fixed by these documents. Each is versioned, logged and set from data.

## 3. Deep analysis and knowledge

**Finding.** No study gives a best proportion of calculation to knowledge work. The research shows they are complements:

- Recognition explains more of playing strength than look-ahead (Gobet & Simon 1996; Burns 2004). CHESS-OBS.
- Extra deliberation improved tactical decisions for experts and weaker players alike, on easy and hard problems (Moxley et al. 2012). CHESS-CTRL (laboratory).
- Experts search deeper inside structures they know and perform about one standard deviation better there; the authors conclude that teaching context-free problem-solving strategies is unlikely to work (Bilalić, McLeod & Gobet 2009). CHESS-CTRL (quasi-experimental).

So deep analysis is worth training, and it is best trained on positions rich in the knowledge the player is building.

**Skill and depth are separate axes.** Depth has three levels: fluency (seconds), decision (minutes, one move), deep analysis (untimed, full variations).

**Validation of deep analysis per skill (W2).**

| Skill | Verdict | Basis |
| --- | --- | --- |
| Tactics | Supported | Moxley et al. 2012; trainers |
| Calculation | Supported by definition | Aagaard, Ramesh, Shankland (EXP) |
| Endgames | Supported | Aagaard names pawn endings and studies as prime material (EXP). Tablebases give exact required lines, the most reliable authoring source |
| Positional play | Conditional | Aagaard's own taxonomy reserves deep calculation for critical and complex decisions; simple ones should be decided quickly (EXP). Use only on authored critical moments. Several good moves are normal, so grading is less reliable |
| Strategy | Conditional | As positional play. Risk: training players to over-calculate quiet positions |
| Openings | Not supported as its own mode | No evidence. A critical position from the player's own lines is a middlegame position and is trained under the skill it demands |

This is a desk check against sources. It does not show that the training works. Experiment S5 and per-skill agreement figures remain open.

**Balance (C2, C18).** No session is required to contain deep analysis. The allocator decides from the player's evidence and goal. One risk needs a safeguard: an allocator that follows measurable short-term gains will under-serve deep analysis, because its effects are the slowest and hardest to measure. Safeguards, approved 2026-11-14; their numeric settings are provisional:

- Allocation follows demonstrated need and the player's goal, not which activity shows the fastest score gains.
- Missing evidence never reduces an activity to zero; each depth level keeps a default share until evidence says otherwise.
- Progress shows time spent per skill and depth, so drift is visible.
- The player can override.

## 4. Exercise model (W1)

**What the existing contracts already cover.** The draft contracts define one analysis capture and nine drill kinds, including a one-move decision (`NEXT_MOVE`), a question with a justifying line (`QUESTION`), find-the-win, resource hunt, clean conversion, 3/6/9 checkpoints and timed blocks. A single-move answer is therefore not a new response type: it is the existing capture limited to one ply. The earlier proposal of three response types overstated what is new.

**Restated design.** An exercise is defined by four things:

| Dimension | Options | New work |
| --- | --- | --- |
| **Capture** | The existing analysis capture, bounded per exercise (one ply up to a full tree) | None for capture itself |
| **Interaction** | Single submission (existing); play-out, a sequence of moves against an opponent | Play-out is new |
| **Truth source** | Authored rubric (existing); prepared solution or accept-set; keyed answer; tablebase; the player's repertoire | Four new sources |
| **Review policy** | Staged discovery (existing); deferred to the end of a block (existing); immediate explanatory feedback (C15) | One new policy |

Lessons, model games, line recall and game debrief are compositions of these, not new formats.

**Desk validation.**

- *Coverage.* Every exercise in the [curriculum](CURRICULUM.md) can be expressed with these four dimensions. Only endgame, conversion and structure play-outs need the new interaction.
- *Contract fit.* Fluency and decision items use existing drill kinds. Immediate feedback against a prepared solution needs no engine job, which fits the already approved use of compatible prepared facts.
- *Grading reliability.* Exact for tablebase and repertoire sources; high for engine-verified unique solutions; moderate for authored accept-sets, keyed answers and rubrics, which are scored only when author, engine and one independent reading agree.
- *Feasibility risks.* Play-out needs low-latency replies, which the durable-job path was not designed for. Six- and seven-piece tablebases are too large for a client. Both are engineering gates.

**Not yet validated:** exemplar payloads against the executable schemas; a trial by the founder; agreement figures for rubrics, accept-sets and keyed answers. None needs players. Until these pass, W1 is a working design.

**Admission rule.** A new exercise kind ships only with all four: a learning rationale with its evidence class; a grader with a named truth source and a reliability check; a transfer measure; a feasible content source with clear rights.

## 5. Grading (C3)

Principles:

1. **Feedback explains; measurement stays simple.** Explanatory feedback produced much larger effects (0.49) than right-or-wrong feedback (0.05) in computer-based learning (Van der Kleij et al. 2015). OTHER-CTRL.
2. **Two outcomes, never merged.** Decision: was the move or answer acceptable? Justification: were the required lines found? A right move with wrong reasons is luck; a wrong move after sound lines is a comparison error.
3. **Coarse levels until finer ones prove reliable.** Rubric points remain a feedback breakdown.
4. **Time is evidence only where speed is the skill** (van der Maas & Wagenmakers 2005, CHESS-OBS). Deep analysis is never penalised for time.
5. **Every grader names its truth source and its check.**

The per-skill table is in the [exercise model](EXERCISE_MODEL.md).

## 6. Instruction (C5)

The evidence conflicts. Problem-solving first wins on average but reverses for young learners and domain-general skills (Sinha & Kapur 2021); it needs contrasting cases or instruction built on the learner's attempts (Loibl et al. 2017); explicit instruction first was better for novices on complex material (Ashman et al. 2020); guidance that helps novices loses value for advanced learners (Kalyuga 2007). All OTHER-CTRL. Trainers disagree as well.

| Player's state on this theme | Sequence |
| --- | --- |
| New, lacking the prerequisites to attempt it | Worked example with contrasting cases, then attempts with guidance that fades |
| Has the prerequisites | One to three attempts that do not count toward mastery, then a lesson built on them, then practice |
| Already succeeds on unseen items | No lesson; mixed practice. The lesson is available on request and after repeated errors |

A strong player meeting a new theme is a novice for that theme. This routing is a hypothesis; experiment S3 tests it.

## 7. Self-check (C4)

1. The first submission is stored as the immutable Attempt 1.
2. Blind check, always, in deep analysis: the player reviews and either confirms or revises. A revision is a new snapshot. No verdict has been shown.
3. If a flaw remains, the confirmed discovery order continues unchanged.

It applies to deep analysis only, not to fluency or clocked items. It happens after submission, so Strict mode's ban on pre-commit interventions holds. It yields three measures: flaws caught blind, correct lines changed to wrong ones, and time spent. Whether it builds an independent habit is a future experiment (F1).

## 8. Diagnosis (C12)

See [measurement](MEASUREMENT_AND_PROGRESS.md). In short: facts computed from games are used now; situation types only after validation; cognitive cause is never asserted. A re-posed position analysed in the workbench shows what the player finds under training conditions. It is added evidence about a pattern, not proof of what happened in the game.

## 9. Measurement and dashboard (C9–C11, C13)

See [measurement](MEASUREMENT_AND_PROGRESS.md). Real games, benchmarks and training are reported apart. Numbers and percentages appear when they pass a reliability check; otherwise the dashboard says no reliable change yet.

## 10. What is preserved

Unchanged: the assistance matrix and modes; mode on every node; immutable Attempt 1; receipt only after resolution; unassisted self-check before pinpointing; named-side verdicts; engine facts outside the language model; objective strength and human plausibility as separate signals; suggested-only difficulty and mode changes; goals; the three review kinds; drill policies and clock rules; the weekly streak; system diagnosis with no focus picker; the repository, stack, durable-job and contract architecture; no chatbot, no player-versus-player server, no title promise.

Changed by C3–C5 and C8: the scope of the rubric-credit rule; one added step in the discovery order; a lesson exemption from the no-label rule; play-out against a tablebase or engine. Changed by C16: a keyed judgement item is exempt from the proving-line rule for question drills.

## 11. Documentation roadmap

Planning and documentation only. No application code, schema or executable-contract change in any phase.

| Phase | Purpose | Status |
| --- | --- | --- |
| D0 | Record feedback and the architecture | Done |
| D1 | Close decisions: product decisions, decision register, ADRs [0009](decisions/0009-six-skill-exercise-model.md) and [0010](decisions/0010-measurement-separation.md) | Done |
| D2 | Correct the evidence base: [source audit](SOURCE_AUDIT.md), catalog, errata, sources | Done |
| D3 | What is taught: [curriculum](CURRICULUM.md), requirements, journeys | Done; owner decisions of 2026-11-14 applied |
| D4 | How it is practised and graded: [exercise model](EXERCISE_MODEL.md), grading, state machines, engine specification | Done; W1 and W2 remain working designs with launch states |
| D5 | How progress is measured: [measurement](MEASUREMENT_AND_PROGRESS.md) | Done |
| D6 | How effectiveness is tested: [validation plan](VALIDATION_PLAN.md), open questions | Done; rewritten for a solo founder |
| D7 | Re-plan execution: [implementation plan](../PLAN.md), [task briefs](execution/README.md) T-025 to T-036, the [contract and data change list](CONTRACT_AND_DATA_CHANGES.md) | Done as planning. Implementation of the new tasks waits for the owner's go-ahead |

The executable contracts under `specification/` still describe the earlier discovery order and drill set. They are deliberately unchanged in this phase; the change list names what they need and which task owns each change.

## 12. Evidence gaps

1. No controlled evidence that any chess training activity raises rating.
2. Per-activity results of the 2026 Chess.com study; full text embargoed until June 2027.
3. Whether tree-entry analysis improves over-the-board calculation.
4. Whether puzzle fluency transfers to games.
5. Whether the six skills are separable in measurement.
6. Reliable grading of positional play and strategy.
7. Every numeric parameter listed in 2.3.
