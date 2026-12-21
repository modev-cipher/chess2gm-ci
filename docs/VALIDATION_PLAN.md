# Validation plan

Status: planning document, revised 2026-11-14 after the owner's third response ([product decisions](PRODUCT_DECISIONS.md)). It states how chess2gm will learn whether its training works, with the means a solo founder has. It specifies no code. Nothing here has been run. Evidence classes are defined in the [training architecture](TRAINING_ARCHITECTURE.md); measures are defined in [measurement and progress](MEASUREMENT_AND_PROGRESS.md).

## 1. Constraints

- No peer-reviewed controlled trial shows that any chess training method raises rating ([evidence register](EVIDENCE_REGISTER.md), section 5). The learning-science results behind the design are hypotheses for chess. The platform has to produce its own evidence.
- chess2gm is built by one person, with no user base and no research team.
- **Nothing in this plan blocks a launch.** Every measure and working design has a cautious launch state (section 6) and is upgraded when its evidence arrives.
- **Research experiments are opt-in only** (section 3).
- Experiments that compare groups of players are deferred and kept as future options (section 5).

## 2. Four stages

Each stage needs more players than the one before. Stages 0 and 1 need none beyond the founder and whoever signs up.

| Stage | When | What is done | What it can show |
| --- | --- | --- | --- |
| **0. Before launch** | Now; the founder alone | Automated checks of every item's key; schema checks of the exemplar exercises; the founder trains on the product; stability of game measures on public game archives | The content is correct and the measures are computable. Nothing about learning |
| **1. Day one** | Every player, from the first session | Game baseline; optional benchmark baseline; unseen benchmark re-tests; game measures over time; a log of what each player did; versions of content and settings recorded | Each player's change against their own baseline. A description, not a cause |
| **2. Accumulating data** | Tens of players | Benchmark against rating; reliability of per-skill estimates; item statistics; trained against not-yet-trained themes | Whether the measures can be trusted; associations |
| **3. Small experiments** | Opted-in players; any number, more is better | Random assignment inside each player, by theme or by item | That one method beat another on unseen positions, among those players |
| **Future** | A player base large enough | Random assignment between groups of players; a delayed-start group | Effects on game results |

### 2.1 Stage 0: before launch

| Check | Method | Cost |
| --- | --- | --- |
| Every prepared solution, accept-set and keyed answer | Engine check with a margin; tablebase where it applies; the agreement rule in the [exercise model](EXERCISE_MODEL.md) | Automated, plus the founder's authoring time |
| Exemplar exercises against the schemas (M6) | Build the twelve payloads in the contract step | A few hours, inside the contract task |
| Founder's trial | The founder completes sessions in every exercise kind on desktop and phone and records what blocks or confuses | Ongoing |
| Game-measure stability (M3) | Compute each measure on odd-numbered and even-numbered games of players in a public archive. The Lichess game database is released under CC0 | A script; no users |
| A few invited testers | Optional. Usability only; too few for any figure | None required |

### 2.2 Stage 1: day one, with no comparison group

This is the core of the strategy. Everything here is ordinary product behaviour and needs no research consent beyond the privacy terms.

- **Game baseline** by a fixed rule, per time control ([measurement](MEASUREMENT_AND_PROGRESS.md), section 3).
- **Benchmark baseline**, optional, then **re-tests on unseen matched forms** at a provisional cadence.
- **Game measures** recomputed as new games are imported.
- **Exposure log:** which activity, skill, theme and depth, for how long, under which content and settings versions.
- **Verdicts** use the reliable-change check, so that noise is not reported as progress.

What this design cannot do, stated wherever its results are used:

- It has no comparison group. A player who improves might have improved anyway.
- Players often join after a bad run and recover regardless. The fixed baseline rule limits this and does not remove it.
- Players who stay differ from players who leave. Figures say how many started and how many remained.

### 2.3 Stage 2: checks on accumulating data

| # | Question | Method | Needs |
| --- | --- | --- | --- |
| M1 | How often do the three readings of the agreement rule coincide, per truth source? | Counted as items are authored | Founder only |
| M2 | Does the benchmark track rating? | Benchmark scores against imported rating, per time control, with uncertainty. Handles are unverified, so a rating may not be the player's own; the check states this | Tens of rated players |
| M3 | Are game measures stable? | Odd-numbered against even-numbered games; how many games a stable figure needs | Public archives; no users |
| M4 | Are per-skill estimates reliable and distinct? | Agreement between two halves of a player's items; added value over the overall estimate (Haberman 2008; Sinharay 2010) | Tens of players with many items |
| M5 | Are judged situation types sound? | Checks 1 to 3 in the measurement document | Founder labels; public archives; benchmark data |
| M6 | Do the exemplar payloads validate? | Stage 0 | Founder only |
| M7 | Does each scored item separate stronger from weaker players? | Item statistics; items that do not are withdrawn from scoring | Tens of attempts per item |

One comparison comes free: a player's themes that have been trained against those not yet trained, on the benchmark. It is an association, because the allocator chooses the weakest themes first and weak results tend to rebound. It becomes an experiment only under stage 3.

### 2.4 Stage 3: small experiments inside each player

The design that suits a small player base: every opted-in player receives both conditions, on different themes or items chosen at random. Nobody is held back, and no group goes without training. Each player contributes many items, so far fewer players are needed than for a comparison between groups. This follows the logic of single-case and within-subject designs (Kratochwill et al. 2013, OTHER-CTRL for method).

| # | Question | Comparison | Primary outcome |
| --- | --- | --- | --- |
| S1 | Immediate or end-of-block feedback for fluency and decision items? | By block, inside each player | Unseen items on the same themes after a delay |
| S2 | When should review repeat the position, and when vary it? | By theme: exact repetition, unseen variations, or a mix | Delayed unseen items; delayed recall of the exact positions |
| S3 | Example first or attempt first, by the player's state on the theme? | By theme | Delayed unseen items on the theme |
| S4 | Do review intervals matter within a practical range? | By theme: two or three schedules | Delayed recall and unseen items |
| S5 | Does deep analysis add to decision practice on the same themes? | By theme, time-matched | Delayed benchmark items of that skill |

S1 is first, because the owner made immediate feedback conditional on it. Limits to state with every result:

- With few players only large differences can be detected. A result from a small sample is labelled preliminary and is repeated before a default changes.
- The outcome is performance on unseen positions. These experiments cannot show an effect on rating.
- Opted-in players chose to take part and may differ from the rest.

## 3. Consent

Decided by the owner on 2026-11-14.

- A **research experiment** is any random assignment of a player, or of a player's items or themes, to different training conditions in order to compare them. It runs only for players who have explicitly opted in. The setting is off by default, explained in plain words and reversible at any time.
- A player who has not opted in gets the current default everywhere and loses no feature.
- **Not research experiments,** and applied to everyone: baselines, benchmark tests, game analysis, the exposure log, varying the order of benchmark forms, and a new version of a default applied to all players. A before-and-after comparison around such a version change is observational and is reported as such.
- No condition withholds something a player asked for, and none is deceptive.
- The consent wording, data retention and withdrawal of past data are owned by [security, privacy and rights](SECURITY_PRIVACY_AND_RIGHTS.md).

## 4. Standards

These apply to stage 3 and to future experiments. They cost little and protect a small study from fooling its author.

- **Written down first:** the question, the primary outcome, the comparison and the stopping rule, using the template in section 8.
- **Random assignment,** logged with the content and settings versions in force.
- **Everyone assigned is analysed.** Drop-out is reported per condition.
- **Time matched** between conditions, or reported as an outcome.
- **One primary outcome.** Other outcomes and subgroups are labelled exploratory.
- **Null and negative results are recorded** and change the design.
- **Versions fixed** for the duration: content, settings, evaluator, engine.

Outcomes rank in this order of weight: rated-game results; delayed benchmark on unseen positions; delayed unseen training items; performance during training, which is never a primary outcome. "Delayed" means after a gap, not at the end of the session that taught the material.

## 5. Future options, preserved

Deferred by the owner on 2026-11-14. None is scheduled and none gates a launch or a working design. They become feasible when enough players have opted in.

| # | Question | Design |
| --- | --- | --- |
| F1 | Does the blind self-check build independent checking? Outcome: initial fault rate on later unseen deep-analysis items, not the yield of the check itself | Between groups, or inside each player by period |
| F2 | Does training chosen from game attribution beat training not chosen by it? | Between groups, time-matched |
| F3 | Does clocked decision training help decisions under time pressure in games? | Between groups, total time matched |
| F4 | Does the whole programme improve play? | A delayed-start group: everyone gets the full product, some a set time later. Outcome: rated-game results |

Until F4 is run, the answer to "does chess2gm improve play" rests on stage 1 figures and is stated as a description of what players' results did, never as an effect.

## 6. Launch state and upgrade of each working design

| Item | State at launch | Upgraded when |
| --- | --- | --- |
| **W1 Exercise model** | Ships. Truth sources with automated checks (prepared solution, tablebase, repertoire) are scored. Accept-sets, keyed answers and rubrics are scored only when they pass the agreement rule; otherwise unscored | Final after M6 and the founder's trial find no blocking problem. Agreement figures (M1) are reported per truth source |
| **W2 Deep analysis across skills** | Tactics, calculation and endgames. Positional play and strategy only at authored critical moments. No separate openings mode | Widened or narrowed by S5; no change without it |
| **W3 Per-skill estimates** | One overall estimate, with a cautious band per skill | A skill shows its own estimate when M4 passes for it |
| **W4 Situation types from games** | Types defined by computation are used as facts. Judged types are counted and shown as unvalidated, and do not drive selection | A judged type drives selection after checks 1 to 3. No claim that this works better until F2 |
| **Benchmark tests** | Shown as results on unseen positions against the player's own baseline | Described as tracking playing strength after M2 |
| **Feedback timing** | Immediate for fluency and lesson items; end of block for clocked blocks and benchmarks | Default set by S1 |
| **Every numeric setting** | A versioned, logged default | Changed from data, under a new version |

"Passes" needs a criterion. Each criterion is a provisional setting, written down before the data is examined.

The initial stored settings version records provisional justification thresholds of 1.0 and 0.5 for full and partial credit. It also retains the 2,000-game import default. Reliable-change, sample-size, baseline, benchmark and game-measure parameters are unset until their implementation slices supply them.

## 7. What may be claimed

| Evidence in hand | Permitted statement |
| --- | --- |
| None | "Designed from research in chess and learning"; no effect claimed |
| Stage 1 figures | What players' results on unseen positions and in games did after they trained, with counts, and the statement that there was no comparison group |
| Measurement checks pass | Progress figures are reliable to the stated degree |
| A stage 3 experiment succeeds | That method did better on unseen positions among opted-in chess2gm players |
| A future between-group experiment succeeds on game outcomes | That method improved game results among those players, with the effect and its uncertainty |
| Observational data only | An association, labelled as such |

No rating gain is promised to any player at any stage.

## 8. Study declaration template

1. Question and hypothesis.
2. Design and unit of assignment.
3. Conditions, and what is matched between them.
4. Who is included; exclusions.
5. Primary outcome, its measure and the delay.
6. Secondary outcomes, labelled exploratory.
7. Planned sample and its basis, or the stopping rule.
8. Analysis, including handling of drop-out.
9. What each result would change in the product.
10. Versions: content, settings, evaluator, engine.
11. Date declared; date and outcome when closed.

## 9. What the platform must provide

Carried into the [implementation plan](../PLAN.md) and the [contract and data change list](CONTRACT_AND_DATA_CHANGES.md); none is built now.

| Needed from day one | Needed only for stage 3 |
| --- | --- |
| Exposure log per activity; versioned settings; the held-out benchmark bank; imported games with stable measures; item-level results for item statistics | The opt-in setting; random assignment by theme or item with a logged record |

Nothing on the right is required for a launch.
