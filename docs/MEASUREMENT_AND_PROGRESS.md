# Measurement and progress

Status: planning document, revised 2026-11-14. The owner approved the allocation safeguards, the optional benchmark baseline and the display rules (formerly open points O4–O6). It defines goals, baselines, benchmarks, the dashboard, game-based diagnosis and skill estimates under the owner's decisions in [product decisions](PRODUCT_DECISIONS.md) and [ADR 0010](decisions/0010-measurement-separation.md). It specifies no code or schema. Evidence classes are defined in the [training architecture](TRAINING_ARCHITECTURE.md).

The first screen must answer: **how much have I improved, in what areas, compared to what baseline?** Details and diagnosis come after.

## 1. Three kinds of result

| Kind | What it is | What it can show |
| --- | --- | --- |
| **Real games** | The player's rated games, imported | Demonstrated improvement |
| **Benchmark tests** | Unseen positions from a held-out bank, taken under set conditions | Results on new material from day one; a statement about playing strength only once the benchmark is shown to track rating |
| **Training** | Results on practice and review items | Practice activity and short-term performance only |

They are reported apart and never merged into one number. Performance during training is a poor guide to learning (Soderstrom & Bjork 2015, OTHER-CTRL), and a repeated position measures memory as well as skill.

## 2. Goals

Unchanged from the confirmed decisions: an online rating by platform and time control, a self-reported FIDE rating or title, or a personal training goal; all optional; progress tracked; nothing promised. A goal weights selection visibly and can be switched off.

## 3. Baselines

**Game baseline.** The player's imported games from a fixed period before starting, per time control: rating, and the game measures in section 5.

- Available on the first day, with no waiting.
- The period is fixed by rule, not chosen around a good or bad run. A player who joins after a slump will tend to recover regardless of training (regression to the mean), so a short or hand-picked window would manufacture improvement.
- The baseline states its period, time control and number of games. Too few games means "not enough data", not a baseline.

**Benchmark baseline.** A short test on held-out positions, by skill. It is optional and offered after the value-first calibration exercise, never before it (approved 2026-11-14). For a guest with no imported games it is the only baseline. A player who skips it simply has no benchmark comparison until they take one.

**Comparison.** The player's own baseline by default; the goal if one is set. Comparison with other players is off by default: it needs norms chess2gm does not have.

## 4. Benchmarks

- **Held-out bank.** Benchmark positions are never used in training, lessons or reviews, and are not shown with solutions in a way that would spoil a later form. The rule is applied to the position, not to an item number: no training item may show the same board as a benchmark item. Beyond that fixed rule, every board the product has displayed to a player, in a run, a lesson, a solution or review line or a play-out, counts as shown for that player (owner, 2026-11-16): a form containing such a position is not issued to them, and a position met after a session opened is left out of that session's figures. A position that is hidden or only stored does not count.
- **"Unseen" means not shown before on chess2gm.** A position counts as seen when it is shown, answered or not. An item taken from a public set may have been met elsewhere; chess2gm cannot know, and the result is labelled accordingly.
- **A finite bank.** An abandoned test spends its items and gives no result. When no unseen matched form remains for a player, no re-test is offered; a form is never reused.
- **Grading stays on the server.** Benchmark keys are not sent to a client or cached offline before the test closes. This limits casual leaks; it does not make the bank secret from someone who sets out to collect it.
- **Re-tests** use positions the player has not seen, drawn to match the earlier form in skill mix and difficulty. Some gain on re-test comes from familiarity with the test itself; matched unseen forms limit this and do not remove it.
- **Conditions** are recorded: assistance mode, time limits, device. Results are compared only under like conditions, in line with the confirmed mode-separated statistics.
- **Review policy:** deferred to the end of the test.
- **What a benchmark result means, by stage.**
  - From day one it is a description: the player's result on unseen positions now, against their own earlier result. That needs no other players, and it is labelled "results on unseen positions", not "playing strength".
  - It is described as tracking playing strength only after it is shown to track rating among chess2gm players (check M2 in the [validation plan](VALIDATION_PLAN.md)). A chess test battery of this kind predicted rating in one study (van der Maas & Wagenmakers 2005, CHESS-OBS); that does not validate ours.
- **Matching forms without a user base.**
  - Tactics forms can draw on positions whose difficulty is already estimated from many solving attempts. The Lichess puzzle database is one such source: it publishes a rating per puzzle and is released under CC0 (checked at database.lichess.org on 2026-11-14). Its fitness for this use is a content decision for the re-plan, not made here.
  - Forms for the other skills are matched on theme and authored difficulty tier. This is weaker, so their ranges are wider.
  - The order in which a player meets the forms is varied, so that a difference between forms does not always point the same way. This is a measurement procedure applied to everyone, not a research experiment.
- Length and cadence are provisional. Short tests are noisy; long ones are a burden. Both are set from data.

## 5. Real-game measures

All are computed facts (layer 1 in section 8).

| Measure | Notes |
| --- | --- |
| Rating, per platform and time control | With its uncertainty where the platform provides one, and the fetch date |
| Move quality by phase | Opening, middlegame, endgame. Depends on engine, depth and version, which are recorded |
| Endgame accuracy | Tablebase-exact within the supported piece count (five at the first release): results kept or changed |
| Opening | Depth before first departure from the player's repertoire, once the player has one; value and clock on leaving the opening. No opening book stands in for the repertoire, because none with clear rights is shipped |
| Time use | Time spent on moves that lost value; errors made at low clock |
| Conversion | Share of clearly winning positions won |

Limits to state wherever these are shown: opponents, openings and time controls change from game to game; a measure from few games is unstable; engine-based measures depend on their configuration; none identifies why a move was played.

Two rules follow from those limits.

- **Same configuration on both sides.** A baseline and a later figure are compared only when both were computed under the same engine configuration version. When the configuration changes, the baseline games are computed again under the new version. Otherwise an engine upgrade would appear as a change in the player.
- **New games must keep arriving.** The comparison needs games played after the baseline, so import fetches new games incrementally. A handle is not proof that the games are the player's own; the baseline names the handle it came from.

## 6. Showing change

The owner's rule: show measurable improvement, with numbers and percentages when they are statistically reliable.

**Verdict for every area:** improved; no reliable change yet; declined; not enough data.

**When a number is shown.** A change is stated as a number only when it is larger than measurement error alone would plausibly produce (the reliable-change idea of Jacobson & Truax 1991). The criterion is declared per measure, versioned and provisional. When the check fails, both values are still visible with their ranges, under the verdict "no reliable change yet".

**How a number is shown.**

| Measure type | Form | Reason |
| --- | --- | --- |
| Rating | Points, with ranges: "1490–1550 then, 1540–1600 now" | Ratings carry uncertainty (Glickman 1999). A rating scale has no true zero, so "5% higher rating" has no meaning |
| Rate (accuracy, conversion, errors per 100 moves) | Both values with sample sizes, and the difference in percentage points: "61% of 140, now 68% of 155, up 7 points" | A relative change alone ("11% better") hides the base and inflates small numbers (Gigerenzer et al. 2007) |
| Relative percentage | Shown beside the absolute figures, only when the baseline rate and sample are large enough for it to be stable | Same |
| Benchmark score | Score on each form with its range, and the difference | Forms differ; ranges make that visible |

**Always shown with the number:** the baseline period, the sample sizes, and which kind of result it is.

**Two cautions built into the rules.**

- *Many areas, some chance findings.* With six skills, several phases and several time controls, some comparisons will pass by chance. The headline uses a small, fixed set of measures; the rest are labelled as detail.
- *Selection changes difficulty.* Adaptive training serves harder items as the player improves. A falling training success rate is not decline, and training rates are never the evidence of improvement.

This keeps the confirmed rules: every rate shows its sample size, and no percentage appears on a sample too small to support it.

## 7. Dashboard

Order of the first screen:

1. **Real games** — verdict and figures since the baseline, by time control, then by area.
2. **Benchmark tests** — verdict and figures since the baseline, by skill.
3. **Training** — labelled as practice results, not improvement.

Then, below: progress toward the goal; consistency (training days and the weekly streak, kept apart from learning as already confirmed); time by skill and depth; diagnostics and explanations.

A new player sees honest empty states: the baseline being formed, "not enough data", and what will make a verdict possible.

## 8. Diagnosis from games

An engine can say that a move lost value. It cannot say why the player chose it.

| Layer | Content | Reliability | Use |
| --- | --- | --- | --- |
| **1. Facts** | Phase, material, time spent, clock, change in value, tablebase result, departure from the opening repertoire | High; computed | Dashboard; choosing the player's own positions for training |
| **2. Situation type** | Missed forcing win, allowed tactic, quiet-position drift, failed conversion, exact endgame error, opening departure | Unknown until validated | Drives training only after the checks below |
| **3. Cognitive cause** | Why the player erred | Not obtainable from game moves | Never asserted |

**Two sorts of situation type.** Some are defined entirely by computation: an exact endgame error is a tablebase result that changed; an opening departure is a move off the player's repertoire. These are facts and are used from launch. Others need judgement, such as quiet-position drift or an allowed tactic. Only the second sort needs the checks below.

**Checks before a judged situation type drives personalization.**

1. Agreement with labels made by hand on a sample, under the agreement rule of the [exercise model](EXERCISE_MODEL.md).
2. Stability: a player's profile from odd-numbered games matches the profile from even-numbered games. This can be checked on public game archives before there are users.
3. Convergence: the profile predicts the player's results on unseen benchmark items of the same skill.

A fourth question, whether training chosen by the profile works better than training not chosen by it, needs a comparison between groups of players. The owner deferred such experiments on 2026-11-14 (experiment F2 in the validation plan). Until it is run, a type that passes checks 1 to 3 may drive selection, and no claim is made that doing so works better.

**Re-analysis is additional evidence, not proof.** A player's own position can be re-posed in the workbench without a label. What the player then enters shows what they find now, untimed, in a position the system chose to show them, possibly remembering the game. It does not show what they saw during the game. The existing rule already labels remembered analysis as retrospective.

**How a pattern is stated.** Only as an observation with its evidence and sample: "in 6 of 9 analysed positions, the opponent's checking reply was not in your lines". Never as a cause, a trait or a state of mind. A pattern needs several independent positions; one position establishes nothing. This applies the confirmed rules that a suggested focus states its evidence and sample and that no motive is inferred from a move.

## 9. Skill estimates

A subscore is worth reporting only when it is reliable and distinct from the total; in practice these standards are strict, and a blend of subscore and total qualifies more often (Haberman 2008; Sinharay 2010).

- Evidence is stored per skill and theme from the start.
- One overall estimate is shown with its uncertainty and algorithm version, as already confirmed.
- A separate estimate for a skill is shown only when it passes three checks on chess2gm's own data: enough graded items; adequate agreement between two halves of the player's items; and added information beyond the overall estimate. The criteria are versioned and provisional.
- Until then, per-skill evidence appears as counts and a cautious band (stronger than, similar to or weaker than the overall level; or not enough evidence), blended toward the overall estimate.
- Whether the six skills are separable abilities is an open question. The design works if they are not.

## 10. Decided on 2026-11-14

The owner approved the three points that were open here.

- **Allocation safeguards** (was O4), in the [training architecture](TRAINING_ARCHITECTURE.md): allocation follows need and goal, not the fastest-moving score; missing evidence never drops an activity to zero; time by skill and depth is visible.
- **Benchmark baseline** (was O5): offered after the calibration exercise, and optional.
- **Display of figures** (was O6): ratings in points, not as a percentage of rating; rates as before, after and the difference in percentage points, with a relative percentage beside them only when stable.

## 11. Provisional parameters

Reliable-change criteria per measure; minimum games and items; baseline period; benchmark length and cadence; subscore criteria; engine configuration for game measures. Each is versioned and logged with the results it produced, so that a later change never silently rewrites history.

## 12. What this does not establish

No measure here has been validated on chess2gm players. Agreement of a benchmark with rating, stability of game measures and reliability of per-skill estimates are open evidence gates. None of them blocks a launch: each measure has a cautious launch state in the [validation plan](VALIDATION_PLAN.md), section 6. No improvement claim follows from this document.
