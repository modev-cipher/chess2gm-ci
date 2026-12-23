# Exercise model

Status: working design, with the Play Out drill confirmed on 2026-11-20 ([product decisions](PRODUCT_DECISIONS.md)). Section 9 records which checks passed. Evidence classes are defined in the [training architecture](TRAINING_ARCHITECTURE.md).

## 1. What already exists

The draft contracts define one analysis capture (a tree of moves with declared verdicts, a committed choice, and the assistance mode on every node) and nine drill kinds:

`MIXED`, `NEXT_MOVE`, `FIND_THE_WIN`, `QUESTION`, `RESOURCE_HUNT`, `CLEAN_CONVERSION`, `CHECKPOINT_369`, `TIMED_MIXED_BLOCK`, `ASSISTED_EVAL_BAR`.

The version 2.1 draft adds `PLAY_OUT`. The exercise prompt supplies the specific goal.

`NEXT_MOVE` already permits a one-ply decision in every assistance mode. `QUESTION` already records an answer with a justifying line. A single-move exercise is therefore the existing capture bounded to one ply, not a new response type.

## 2. Four dimensions

An exercise is defined by four choices.

| Dimension | Options | Status |
| --- | --- | --- |
| **Capture** | The existing analysis capture, with a bound on depth (one ply, a short line, or a full tree) and a statement of which verdicts are required | Exists |
| **Interaction** | Single submission; or play-out, a sequence of moves against an opponent | Play-out is new |
| **Truth source** | Authored rubric; prepared solution; accept-set; keyed answer; tablebase; the player's repertoire | Rubric exists; the others are new |
| **Review policy** | Staged discovery; deferred to the end of a block; immediate explanatory feedback | The first two exist; the third is new |

Assistance mode stays a separate axis, fixed for a run and chosen by the player, exactly as confirmed.

## 3. Review policies

| Policy | Sequence | Used for |
| --- | --- | --- |
| **Staged discovery** | Submit; blind self-check; verdict withheld; if a flaw remains, the confirmed order of self-check, retry, pinpoint, sparring; receipt after resolution | Deep analysis |
| **Block-deferred** | Submit each item; no solution-bearing feedback until the block ends or the player exits it; then review per item | Clocked decision blocks (confirmed drill) |
| **Immediate explanatory** | Submit once; the item ends; the outcome and an explanation are shown at once | Fluency items, decision items inside lessons |

**Decided 2026-11-14 (was O1).** Fluency items and decision items inside lessons use immediate explanatory feedback: the item ends at its first submission and has no self-check or pinpoint stage. The single submission resolves the item, so the rule that a receipt follows resolution holds. A wrong answer resolves it as closed without correction, an outcome the contracts do not have yet (CC-15 in the [contract and data change list](CONTRACT_AND_DATA_CHANGES.md)); it is not a give-up and not a success. The owner's condition is that the timing be educationally appropriate.

**What the research says about timing.** It does not settle the question. All of it is OTHER-CTRL, so it gives hypotheses for chess.

| Finding | Source |
| --- | --- |
| Delayed feedback gave better retention in the laboratory; retrying until correct added nothing for factual items | Butler, Karpicke & Roediger 2007 |
| Delayed feedback gave better transfer in a university course, although students preferred immediate | Mullet et al. 2014 |
| Classroom studies as a group favoured immediate feedback | Kulik & Kulik 1988 |
| Across 38 college classes, immediate against feedback delayed by a few days made no difference: effect 0.002, interval −0.05 to 0.05 | Fyfe et al. 2021 |
| Whether feedback explains mattered far more than its timing: explanatory 0.49, right-or-wrong only 0.05 | Van der Kleij et al. 2015 |

Conclusions for the design:

- The content of feedback is the larger lever. Every policy shows an explanation, not just right or wrong.
- Timing is a setting, so it can change without a redesign. The exercise holds the default and each run freezes the timing it was served with, which is what lets experiment S1 serve one item both ways.
- Immediate is the default for fluency and lesson items because it is the simpler flow and the position is still in mind. This is a default, not a finding.
- A wrong answer is not finished by being explained. The item's theme returns later on an unseen position under the confirmed review rules.
- Benchmark tests and clocked blocks stay deferred, because feedback during a test changes what the test measures.
- Experiment S1 in the [validation plan](VALIDATION_PLAN.md) compares immediate with end-of-block feedback inside each opted-in player. Its result sets the default.

## 4. Truth sources and their checks

| Truth source | What it decides | Reliability check before an item ships |
| --- | --- | --- |
| **Authored rubric** | Required lines, defences and verdicts of a deep-analysis item | Engine or tablebase check of every required line; agreement rule below; equivalent and transposed lines listed |
| **Prepared solution** | The single correct move of a tactics item | Engine-verified at a stated depth with a clear margin over the next move; positions with two good moves are excluded or moved to an accept-set. The margin is a provisional parameter |
| **Accept-set** | The set of acceptable moves of a positional, strategic or no-tactic item, with reasons | Engine check of every member and of tempting non-members, with a margin between them; agreement rule below; expect several members |
| **Keyed answer** | The fixed answer of a judgement item (section 6.1) | Engine check that the answer is stable and clear of the boundary; agreement rule below |
| **Tablebase** | Win, draw or loss of every position within the supported piece count: five at the first release, seven at most | Exact. Distinguish a win from one the fifty-move rule would void |
| **Repertoire** | The player's chosen move in an opening position | Exact against the repertoire. An engine-equal alternative is recorded as sound, off repertoire |

A truth source that cannot be checked yields NOT_ASSESSED, never a guess.

**Agreement rule for authored keys.** A rubric, accept-set or keyed answer counts toward mastery only when three things agree: the author, the engine check, and one independent reading. The independent reading is a published annotation of the same position, or a second reviewer, or, while there is a single author, the same author keying the position again after a gap without sight of the first key. Where they disagree the item is unscored: it can still teach in a lesson, and it yields NOT_ASSESSED. The self-agreement route is the weakest of the three and is recorded on the item.

## 5. Grading

Every item records two outcomes that are never merged or summed.

- **Decision:** was the move, plan or answer acceptable?
- **Justification:** where the exercise asks for one, were the required lines and verdicts found?

| Skill | Decision | Justification | Truth source |
| --- | --- | --- | --- |
| Tactics | Correct move; "correctly declined" where there is no tactic | Key reply at decision depth; full lines at deep depth | Prepared solution; accept-set for no-tactic items |
| Calculation | Final move | Required lines and verdicts | Authored rubric; tablebase where available |
| Positional play | Move inside the accept-set; or the keyed answer of a judgement item | Reason chosen from a fixed list; lines only at authored critical moments | Accept-set; keyed answer |
| Strategy | Plan or move inside the accept-set; or the keyed answer of a judgement item | Reason chosen from a fixed list; lines at critical moments | Accept-set; keyed answer. Lowest reliability; the product says so |
| Endgames | Result kept at every move of a play-out | Not required in play-out; required lines in pawn-ending analysis | Tablebase |
| Openings | Repertoire move | Idea stated, in lessons | Repertoire |

Rules:

- In a deep-analysis item the best move alone earns no justification credit. Its decision outcome is still recorded.
- Rubric points remain a feedback breakdown. Skill estimates use a coarse outcome (full, partial, not yet) until the rubric's reliability is measured.
- Response time is recorded for every item. It counts as evidence only at fluency depth and never lowers a deep-analysis result.
- A harder selection must not read as decline; difficulty is part of every estimate.
- Existing rules stand: non-negative bounded credit, NOT_ASSESSED for unauthored items, named-side verdicts, no penalty mapping for UNCLEAR.

Basis: explanatory feedback is far more effective than right-or-wrong feedback (OTHER-CTRL); a choose-a-move test predicted rating (CHESS-OBS); Yusupov scores the move in positional and opening tests and the lines in calculation tests (EXP). No study compares grading schemes in chess.

## 6. Instruction

| Player's state on the theme | Sequence | Review policy |
| --- | --- | --- |
| New, lacking prerequisites | Worked example with contrasting cases; then attempts with guidance that fades | Immediate explanatory |
| Has prerequisites | One to three attempts that do not count toward mastery; then a lesson built on them; then practice | Immediate explanatory for the attempts |
| Succeeds on unseen items | No lesson; mixed practice | By depth |

A lesson is a composition: explanatory text plus items. It names its theme. Practice, reviews and mixed training never show a theme before analysis.

### 6.1 Keyed judgement items

**Decided 2026-11-14 (was O2).** Positional understanding is assessed and counts toward mastery, including where no calculated line proves the answer. The 2026-10-26 rule that a question drill requires its proving line stays for questions about calculation. A keyed judgement item is exempt: its answer is fixed and verified before it ships, and the player is not asked for a line.

**Why closed, keyed answers.** The only chess evidence on assessing this kind of knowledge uses them. The Amsterdam Chess Test used closed tasks, among them a choose-a-move task and a verbal knowledge questionnaire; the battery was reliable and predicted rating (van der Maas & Wagenmakers 2005, CHESS-OBS). Yusupov's positional tests score the move chosen (EXP). No study validates grading a free-text chess explanation, and the product's rule is that chess truth never comes from a language model.

| Form | The player | Key |
| --- | --- | --- |
| **Move choice** | Plays one move | Accept-set. This is the existing one-ply decision |
| **Assessment** | Chooses: clearly better for White, about equal, clearly better for Black | Engine evaluation, stable across depth, well inside one band |
| **Target** | Taps a square, a piece or a pawn move: the weak square, the piece to exchange, the pawn break | Authored, with the engine check that acting on it holds or gains value |
| **Plan choice** | Chooses one of a few stated plans | Authored, with the engine check of each plan's main continuation |

Rules:

- **Only clear positions are scored.** An assessment item is used only when the evaluation is stable and far from a band boundary. A position where strong sources disagree is lesson material, not a scored item. The margins are provisional parameters.
- **Agreement rule** of section 4 applies to every key.
- **Guessing is accounted for.** A three-way choice is right one time in three by chance. One item is weak evidence; mastery of a theme needs several items on unseen positions and must include move-choice items, not judgement items alone.
- **Free-text reasons are never scored.** The player may write why. The text is shown beside the authored explanation for comparison and is not graded.
- **Items are checked against results once data exists.** An item that stronger players do not answer better than weaker players is withdrawn from scoring, and the estimates are recomputed under a new version. Until then the item counts on the strength of its key.
- **Feedback** is immediate and explanatory in lessons and practice, deferred in benchmarks.

Limits to state in the product: closed items show whether the player reaches the right judgement, not the quality of their reasoning; reliability is below that of tactics and endgames; the evidence that such items track rating comes from one battery and has not been shown for chess2gm's items.

## 7. Play-out

The player makes moves in sequence against an opponent that replies at once.

| Aspect | Design |
| --- | --- |
| Opponent | Tablebase best defence for exact endings; an engine at a set level for practical endings, conversions and structures. Never a human |
| Sides | Either: win the won position, hold the drawn one |
| Grading with a tablebase | Each move keeps or changes the result. A slower win is not an error |
| Grading with an engine | Value held or lost across the play-out, in coarse bands. Less reliable; labelled as such |
| Evidence | The first play-out is the immutable first attempt. Repeats are separate attempts. Each attempt is sealed as one submission when it ends |
| Where the game lives | On the server. It validates each move, stores it, and stores its reply before returning it, so a repeated request gets the same reply |
| How an attempt ends | Mate; a result lost or drawn where it was to be kept; a draw by the fifty-move rule or repetition; the move limit; the player leaving. A rule draw or the move limit from a won position counts as a changed result |
| Assistance mode | Applies to move entry as in any run |

**Decided 2026-11-14 (was O3).** Two behaviours.

| | Practice | Assessment |
| --- | --- | --- |
| When a move changes the result | Play stops. The player is told the result changed, not which move was right, and retries from that position | Play continues without comment against best defence |
| Feedback | After each stop, and at the end | At the end only |
| Recorded | The first attempt up to its first result-changing move; each retry as a separate attempt | The whole play-out: final result, and each result-changing move |
| Used for | Learning; training statistics | Benchmark tests and any check that decides mastery |

Reasons: stopping at the error lets the player correct it while the position is on the board (HYP; no study was found), and an assessment that gives feedback part-way measures the feedback as well as the player. With an engine opponent in place of a tablebase, "changes the result" means leaving a coarse value band; this is less reliable and is labelled so. A play-out has a move limit and, in practice, a retry limit; both are provisional parameters. At the retry limit the item closes with its explanation.

Engineering gates, not decided here: replies must be fast, which the durable-job audit path was not designed for; tablebases for six and seven pieces need a server probe; how a tablebase opponent chooses among equally good defences.

## 8. Compositions

| Composition | Built from |
| --- | --- |
| Lesson | Text plus items under the immediate policy |
| Model game | One-ply decisions in game order, each followed by the played move and its reason |
| Line recall | One-ply decisions against the repertoire, or a play-out against a book opponent |
| Clocked block | The confirmed timed block of one-ply decisions |
| Own-game debrief | One-ply decisions or deep analysis on the player's own positions, answered before any engine comparison, labelled as familiar |
| Benchmark | Items from the held-out bank under the block-deferred policy. A deep-analysis item in a benchmark records the first submission only |

## 9. Validation status

**Exemplar walk-through (desk).** Two exercises per skill, checked against the drill kinds and capture in the draft contracts.

| # | Exemplar | Capture bound | Interaction | Truth | Review | Drill | New work |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Tactics fluency: find the fork | Move and key reply | Single | Prepared solution | Immediate | `NEXT_MOVE` with a short line | Immediate policy; prepared solution |
| 2 | Tactics: tempting sacrifice that fails | One ply | Single | Accept-set | Immediate | `NEXT_MOVE` | Accept-set |
| 3 | Calculation: mixed middlegame | Full tree | Single | Authored rubric | Staged | `MIXED` | Blind self-check stage |
| 4 | Calculation: pawn ending | Full tree | Single | Tablebase | Staged | `MIXED` | Tablebase source |
| 5 | Positional: improve the worst piece | One ply plus reason | Single | Accept-set | Immediate | `NEXT_MOVE` | A reason field |
| 6 | Positional: who is better | Closed answer, no line | Single | Keyed answer | Immediate | `QUESTION` | Keyed judgement with a closed answer |
| 7 | Strategy: choose the plan | One ply or plan plus reason | Single | Accept-set | Immediate | `NEXT_MOVE` | A reason field |
| 8 | Strategy: play the structure | Sequence | Play-out | Engine | After play | `PLAY_OUT` | Play-out |
| 9 | Endgame: win the Lucena position | Sequence | Play-out | Tablebase | Stop and retry in practice; at the end in assessment | `PLAY_OUT` | Play-out and tablebase |
| 10 | Endgame: recall the drawing move | One ply | Single | Tablebase | Immediate | `NEXT_MOVE` | Tablebase source |
| 11 | Opening: recall the line | One ply, repeated | Single or play-out | Repertoire | Immediate | `NEXT_MOVE` | Repertoire source |
| 12 | Opening: first deviation | One ply | Single | Accept-set | Immediate | `NEXT_MOVE` | Accept-set |

**Check M6 passed on 2026-11-20.** The [twelve synthetic payloads](specification/six-skill-exemplars.json) validate against the [versioned schemas](specification/six-skill.ts). The verifier replays their recorded positions and lines with chess.js. Both Play Out examples use the same drill with distinct public goals. The fork fixture records full justification with the keyed reply and `NOT_YET` with the move alone. The [verification report](verification/results.json) records rejected boundary variants.

**Not yet validated.**

1. Prototype use of the immediate policy, the reason field and play-out.
2. Agreement between verification readings for each truth source, including engine and tablebase verification of fixture keys.
3. Mobile entry speed for fluency items in each assistance mode.
4. Learning effect.

The [validation plan](VALIDATION_PLAN.md) tracks the founder's trial and the remaining checks. A truth source that fails its check ships unscored.

## 10. Changes the contracts would need

Summary only. The full list, with the task that owns each change, is the [contract and data change list](CONTRACT_AND_DATA_CHANGES.md). None is made now.

- A blind self-check stage and a record of whether a correction came before or after the flaw notice.
- Decision and justification as separate stored outcomes.
- Truth-source type on each exercise, with its verification record.
- Review-policy type on each exercise.
- A reason field on one-ply decisions.
- A closed answer without a required line, for keyed judgement items.
- Practice and assessment behaviour for play-outs.
- A play-out interaction, each attempt sealed as a move-sequence submission.
- Skill, theme and depth on each exercise; a pool (training or benchmark) that bars a benchmark item from training.
- A run context frozen on each run: purpose, effective review policy, and whether the result counts toward mastery.
- A resolution outcome for an item closed at one submission without a correct answer.
- A stable item identity, a normalized position key and an exposure record, so that "unseen" can be decided.

## 11. Admission rule

A new exercise kind or composition ships only with all four: a learning rationale with its evidence class; a grader with a named truth source and reliability check; a transfer measure in games or benchmarks; a feasible content source with clear rights.
