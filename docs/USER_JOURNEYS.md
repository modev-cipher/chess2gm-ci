# User journeys and feedback sequence

## Entry and calibration

The first visit exposes a playable diagnostic position and a short interaction caption. Offer skip to account access. Explain assistance mode before collecting comparable results. A proposed three-position calibration samples candidate breadth, opponent resistance and board tracking; report limited observations and sample count rather than a fabricated rating or definitive cognitive ceiling. Saving a guest's results does not require account creation. Account linking is optional when sync is introduced.

A player may set an optional goal at any time. Nothing requires one. The goal can be:

- an online rating, by platform and time control, fetched from the imported public username;
- a self-reported FIDE rating or title;
- a personal training goal.

Progress toward it is tracked without promising a rating or title.

A weekly streak is on by default at 3 training days a week. A one-time note introduces it. The player can change the target from 1 to 7 days or switch it off in Settings. Any finished position marks the day. Progress shows consistency (showing up) apart from learning progress (calculation and decisions improving).

## One position, end to end

1. **Orientation.** Show side to move and available game/time-control context. Do not expose mining category, theme, engine score, answer or a source-game link that spoils the position. The prior move is available only when genuinely known. Accept an immediate exploratory line or optional decision-type/backup annotations. Mixed training includes quiet, equal, defensive, strategic, tactical and failed-combination positions; nothing signals that a trick exists.
2. **Analysis.** Keep root sprites fixed. Record explicit player moves, opponent replies, branches and declared evaluations. Switching branches restores that branch's mental pointer. Use the confirmed assistance matrix; checkpoints and legal input feedback must not cross modes. The player may edit, prune, compare and commit a candidate.
3. **Commit.** Create Attempt 1 atomically with an idempotency key. Audit asynchronously; show operational progress only. Workers may be cancelled without discarding the submitted snapshot. A repaired transport retry reuses the same submission, not a new attempt.
4. **Blind self-check (approved 2026-11-13; deep analysis only).** Before any verdict, and whether or not a flaw exists, ask the player to review the analysis. The player confirms it or revises it. Attempt 1 stays unchanged; a revision is a new immutable snapshot. Nothing in this step says whether the analysis is sound. Fluency and clocked items skip it. The executable contracts do not yet contain this step.
5. **Discovery.** If all required decision/assessment evidence is sound, resolve directly. Otherwise ask for self-check without fault location or solution. A retry submits another immutable tree with attempt index incremented. Resolve as unassisted self-correction only when all applicable resolution-blocking faults of the current snapshot are repaired and no clue was authorized, even when Attempt 1 was wrong. An abandoned exploratory alternative is not automatically blocking: it must be required by the exercise or support the final decision. Keep other supported observations in process feedback. The player can request help; persist authorization before revealing the location and acknowledge separately. Interactive sparring can show the relevant real board position and play the defensive resource. Accept sound alternatives through deterministic validation; exact-string matching alone is insufficient when multiple moves work.
6. **Receipt.** After resolution show the Attempt-1 baseline beside the repair history, the decision and justification outcomes as separate results, rubric credit, concrete explanation, alternatives, and human probabilities only where supported. Distinguish final correctness, initial process evidence, self-correction, and assistance required. Full engine line is available at this point.

## Skips and uncertainty

A learner can skip or leave. A skip is unresolved, not mastery. Offer an explicit “End this position and view the solution” action; it records GIVEN_UP resolution before releasing the receipt. No passive hover reveals the answer earlier. If analysis is unavailable or partial, preserve work, offer retry/leave, and mark scoring unknown rather than inventing a zero or success. A resumed run restores review stage without replaying hints as new events.

## Session closure and progression

Four deep positions in about 45 minutes is a proposed configurable preset, not a confirmed quota or effectiveness claim. The owner confirmed balanced daily recommendations across demonstrated needs, revisits and broad chess coverage, with player override. Exact proportions and spacing remain unvalidated. Recommend difficulty changes for the player to accept; mode choice remains independent. A shortage of suitable fresh/personal positions must be explicit, with the existing curated fallback only where verified content is available.

A goal, when set, adds a provisional weighting inside that balance. For example, a classical-rating goal may lean toward longer calculation. The session states this as its reason, the player can switch the weighting off, and no position's type is revealed. Difficulty suggestions need sufficient comparable evidence and the player's acceptance; difficulty never changes automatically.

Reviews come in three kinds, reported separately:

- **Retention:** the same position again. Used where the position itself is the knowledge, such as an exact ending or an opening line.
- **Transfer:** related unseen positions, unlabelled and still first exposures. This is the review for transferable skills.
- **Maintenance:** long-term reviews of authored must-know positions and of positions the player chose to keep after solving them.

Intervals are provisional.

End with a supported accurate line replay and a concise receipt of practice, initial errors, independent repairs and next steps. If no line was verified accurate, do not invent a peak performance. Unresolved-position summaries cannot reveal hidden findings. Revisit performance demonstrates recall/repair on that position; unfamiliar comparable positions are needed before making a transfer claim. Keep difficulty, assistance, drill, exposure, assessment versions and sample size visible in progress comparisons. Show a difficulty-aware skill estimate with its uncertainty beside the plain first-attempt rate. Do not show a percentage where its sample is too small to support it.

## Six-skill journeys — approved 2026-11-13, planning detail

These journeys follow the owner's six-skill decisions. The [curriculum](CURRICULUM.md), [exercise model](EXERCISE_MODEL.md) and [measurement](MEASUREMENT_AND_PROGRESS.md) documents hold the detail; tasks are assigned when execution is re-planned.

- **Baseline.** A player who imports games gets a game baseline from the games played before starting. Every player can take a short, optional benchmark on positions held out from training, offered after the calibration exercise. Both state their period and sample. The existing calibration exercise remains the first experience; the benchmark does not block it.
- **Meeting a theme.** A player new to a theme, lacking its prerequisites, sees a short worked example with contrasting cases, then attempts with guidance that fades. A player with the prerequisites attempts one to three positions first, which do not count toward mastery, then reads a lesson built on those attempts. A player who already succeeds on unseen positions gets no lesson unless they ask or errors recur. A lesson names its theme; practice and reviews never do.
- **Fluency and decision items.** One move, optionally with a reason. Feedback is immediate and explains. There is no self-check stage and no staged discovery. A missed theme returns later on an unseen position. In a clocked block and in a benchmark, feedback waits until the end.
- **Positional judgement.** The player answers a closed question about a position: who is better, which square is weak, which piece to exchange, which plan fits. The answer is checked against a key verified in advance and counts toward mastery. The player may add a reason in words; it is shown beside the explanation and is not scored.
- **Play-out.** The player plays a set position against a tablebase or engine, from either side. With a tablebase, each move is marked as keeping or changing the result; a slower win is not an error. In practice, play stops at the first move that changes the result, without showing the right move, and the player retries from there. In a benchmark the player plays on without interruption and sees the review at the end. There is no human opponent.
- **Session balance.** Deep analysis is central and is not required in every session. The session states its reason for what it recommends, and the player can override it.
- **Dashboard.** The first screen answers how much the player has improved, in what areas and against what baseline, in this order: real games, benchmark tests, training. A number or percentage appears when it is statistically reliable; otherwise the area reads "no reliable change yet". Goals, consistency and diagnostic detail follow.
- **What a game can and cannot show.** Game review states facts: where value was lost, in what phase, with how much time. It does not say why. Re-posing one of the player's positions in the workbench adds evidence about what the player finds now; it is not proof of what happened in the game.

## Personal-game review

Public username import is distinct from authentication. Show source platform, imported sample and missing metadata. Before engine feedback, invite the player to reconstruct what they remember considering. Label reconstructed analysis as retrospective. Use the same analysis/discovery loop. Deduplicate positions, support cancellation and an offline curated fallback; a public handle alone does not prove account ownership.

Mine the player's own decisions, including correct decisions, quiet choices, defensive resources and missed opportunities; include supported standard games from any time control while keeping their contexts separate. Present the position before the decision being trained, not automatically the position after a mistake. The actual played move, later game result and revealed source analysis cannot serve as evidence of what the player originally calculated. Preserve this familiar/retrospective provenance when mixing personal and curated work. Mining candidates need verified training suitability; a centipawn swing alone does not make an exercise.

## Specialized modes and later extensions

- A drill starts in one click with the current assistance mode shown as a changeable chip; a change applies to that drill only and leaves the default mode unchanged. If the drill excludes that mode, Start asks the player to choose instead of picking one.
- Next-move mode permits a one-ply choice; do not penalize it for lacking a long tree.
- Find-the-win is an explicit objective selected by the learner, distinct from default mixed training.
- Binary/comparative questions require a supporting continuation before verification credit; retain both the initial choice and justification.
- For a negative answer, the proof may be the opponent's refutation of the tested move. A replacement move is required only if the authored question asks for one. In this drill, a recorded tested move is not automatically a move the player endorses; score the actual answer/proof against the question, not the tested move as though it were a game choice.
- Resource hunt and clean conversion train concrete resistance and practical alternatives. Human probability is context, not proof of soundness.
- 3/6/9 mode captures provisional choices at each checkpoint, with a monotonic elapsed clock and pause/recovery policy recorded.
- Those checkpoints are at three, six and nine minutes of active thinking; interruptions pause that drill clock. A timed block instead keeps its shared clock running through interruptions. A 3/6/9 checkpoint is a retained provisional choice, not automatically a new cognitive submission or correctness hint.
- Six-position timed blocks defer solution-bearing feedback until the block ends or the player explicitly exits the block. The receipt-last discovery flow then runs per position, preserving the original timed submissions. This is deliberately distinct from immediate review in the daily preset.
- At block expiry, preserve submitted work, retain unfinished drafts as unsubmitted and leave untouched positions unattempted. Offer review through the same discovery/resolution rules; expiry alone is not give-up or receipt authorization.
- Evaluation-bar practice is explicitly assisted and cannot produce an unassisted-resolution label.
- Optional voice uses user confirmation for ambiguity; Strict cannot use legality-based choice suggestions.
- Later coach assignments reuse the same evidence and grade contracts; coaches receive results only through authorized relationships.
