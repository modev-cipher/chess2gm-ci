# Product logic and training intelligence review

Reviewed 2026-10-25. Scope: daily training, personal-game mining, pedagogy, grading, coaching, calibration and adaptive progression across the retained journeys. This is a domain/training review, not another system architecture review. Existing implementation, research, modes and product scope are preserved; no frontend, mobile or backend feature is implemented here.

## Verdict and decision status

The calculation-plus-practical-decision vision is coherent. Its strongest organizing principle is to assess the player's recorded decision evidence, preserve the original attempt, offer independent repair, and use verified findings to inform subsequent practice. The documentation previously blurred that principle with proposed psychological diagnoses, generic detector penalties and underspecified personalization.

Confirmed inconsistencies are corrected in the canonical documents. The owner answered all nine product choices raised in this review; [product decisions](PRODUCT_DECISIONS.md) records their authority. Algorithms, thresholds and teaching effects are **not** established by those answers or by passing a schema check. Training intelligence remains unimplemented; there is no verified adaptive curriculum, measured detector accuracy or demonstrated improvement in real games.

| Choice raised during review | Owner's confirmed answer |
| --- | --- |
| Daily selection | Balance demonstrated needs, revisits and broad chess coverage, with player override. |
| Incomplete rejected alternatives | Block only when required by the exercise or supporting the final decision; otherwise retain process feedback. |
| Personal-game training side | Mine the player's own decisions, including successful, quiet, defensive and missed-opportunity choices. |
| Question proof | Require evidence proving the answer; a NO may use a refutation. Require a replacement only when the task asks for one. Learning effects still need validation. |
| Verdict perspective | Keep prototype named-side meanings: White winning/better, equal, Black better/winning, plus uncertainty. |
| Timed-block expiry | Preserve submissions; retain unfinished drafts as unsubmitted; offer review. No automatic commit or fabricated attempt. |
| Difficulty adaptation | Recommend changes for the player to accept; no silent change. |
| Personal-game time controls | Any supported standard-game time control is eligible; preserve and separate context. |
| Interrupted clocks | Pause active-thinking time for 3/6/9; keep the shared timed-block clock running. |

No owner product choice from that set remains hidden or marked resolved without an answer. Reopening a confirmed policy requires a new explicit decision. Numeric queue proportions, difficulty parameters, point tolerances, time presets and revisit intervals remain proposed/validation work, not additional approvals inferred from these answers.

## What was corrected

| Finding and concrete consequence | Disposition |
| --- | --- |
| The daily journey called four positions/45 minutes the preset although the decision record described it as proposed | Restored the proposal label and the confirmed balanced recommendation/player-override policy. No quota or cognitive benefit is claimed. |
| Discovery said fixing “the identified flaw” could resolve while further faults remained | Require every applicable blocker of the current work to be repaired. Distinguish those blockers from non-required exploratory observations under the owner's answer. |
| All entered alternative problems could be interpreted as blockers, punishing exploration | Authored requirements and evidence supporting the final decision determine blocking status. Optional abandoned work and efficiency observations remain feedback; the typed observation/task-binding boundary is still pending. |
| Help/metric prose used delivered acknowledgement as the unassisted boundary | Use conservative authorization evidence consistently; a missing acknowledgement cannot establish independent repair. |
| A sparring success could be read as a newly improved submitted score | Retain the latest actual submitted grade; report verified challenge repair separately. No invented tree or automatic full score. |
| Metric definitions obscured assessed opportunities, repeated/retrospective work and selection bias | Define numerator membership, unknown/excluded evidence and context explicitly. A run counts once per fault family even when several explanatory tags apply. |
| Question moves inherited a generic “I will play this” meaning, making a correct NO answer appear to endorse the rejected move | Clarified the question-specific anchor and approved proof policy. Actual proposition/option/candidate/proof binding remains a required typed question definition before grading. |
| Stored verdict symbols lacked a documented side, risking reversed assessment when playing Black | Owner confirmed White-relative named-side semantics matching the prototype. No threshold mapping or UNCLEAR penalty was inferred. |
| The catalog mixed assistance modes with drill objectives and treated engine snippets as cognitive diagnoses | Added controlling adoption rules and an evidence/applicability distinction. Legacy codes are retained as identifiers; motives are not inferred. |
| The absolute-pin row said pinned pieces cannot move | Corrected: legal movement along the pin ray or capture of the pinner can be possible. A synthetic legal counterexample verifies this specific correction. |
| The time-threshold table reversed the effect of increasing a `thinkTime < threshold` reminder | Corrected the direction. A candidate reminder cannot depend on hidden engine incorrectness or force another candidate. |
| Shorter mates, branch concentration, null-move probes and score stability could be treated as sufficient fault/fortress evidence | Require concrete legal/task-relevant evidence. A slower sound win, a backward move, a revisited branch or a stable engine score alone is not such a finding. |
| Endgame shorthand and aphantasia statements sounded like universal theorems/effectiveness evidence | Retained the research families with explicit exact-position applicability and validation gates. Equal teaching effectiveness is not established. |
| Source indexing could imply 121 identifiers in every file | Corrected to 121 source-path/identifier pairs across 25 extraction files. Unnumbered source principles still require review. |
| The historical extraction called 0.970761477 an exact 9-game model deviation | Under its stated independent equal-probability W/D/L assumptions, exact enumeration gives 2123/2187 ≈ 0.9707361683 points. The approximate 0.97 remains reasonable; the extracted exact decimal is not reproduced. Original source attribution remains unverified. |

## Training evidence chain

Keep these stages distinct: eligible source → verified exercise → selected opportunity → player capture → original assessment → repair/coaching → practice outcome → next recommendation. Each transformation must retain its evidence and limitations. A mining candidate is not a verified exercise; a completed engine job is not a pedagogical verdict; a repaired familiar position is not proof of generalized improvement.

| Evidence available | Defensible statement | Unsupported leap |
| --- | --- | --- |
| An entered legal line and a verified consequential omitted defense | A required defense was not recorded, or the recorded continuation fails against that resource | The player was afraid, inattentive or never thought of it |
| An illegal imagined move in Strict | The raw recorded continuation becomes illegal at the verified ply | A diagnosed working-memory disorder, or proof that every later imagined square is known |
| Guided/Standard input rejected an illegal move before entry | That aid prevented this capture error | Equivalent unassisted board-tracking accuracy to Strict |
| Several revisits/navigation events | A bounded recorded navigation pattern | Wasted thinking, fixation or inefficient calculation without further evidence |
| A model move distribution | Plausibility under that model/rating/history configuration | The player's intention, actual attention or a guaranteed real-world error probability |
| A repaired known position | Verified correction/recall on that exposure | Transfer to unfamiliar decisions or tournament rating improvement |
| Faster solving or longer time in the app | A recorded timing/usage observation with interruption context | Better calculation, sustained attention or learning by itself |

Declared leaf evaluations use the owner-confirmed named-side convention. `UNCLEAR` is a recorded uncertainty; null is absence. Do not equate either with equality or invent a universal penalty. Verification needs the authored exercise's declaration expectations, applicable score evidence and tolerances. CP, material values, mate, theoretical result and human likelihood are separate quantities. Compare compatible perspectives and bounds; finite search is evidence with an achieved scope, not exhaustive proof of all chess choices.

## Daily selection and personalization

The confirmed balance has three sources: assessed needs, revisits and broad chess coverage. Implementation needs a versioned selection policy and a reason for each recommendation. Exact weights, recency windows, success targets, novelty limits and spacing are unvalidated proposals. Player overrides must not be misclassified as failures to follow training. Difficulty recommendations and assistance-mode suggestions are separate decisions; neither silently changes the mode or difficulty.

Before ranking, require usable rights/provenance, a legal root/history, a specified training side and task, verified alternatives/defenses and an applicable assessment scope. A raw generated position, an attractive PV or an unknown fortress cannot become a graded daily exercise merely because the queue is empty. Preserve all existing content/research; content admission does not mean licensing the research corpus for distribution.

Cold starts have limited observations. The proposed three-position calibration cannot establish an Elo, a permanent horizon or a complete profile. Missing input, a single failure, assistance-masked errors and an operational outage cannot establish a weakness. A suggested focus should identify its assessed evidence/sample and uncertainty; any exact trigger remains a tested policy to develop, not a universal psychological threshold.

The next selector must explicitly handle no imported games, missing ratings, sparse/old evidence, exhausted fresh content, duplicate/transposed positions, player overrides and unfinished sessions. Use the already specified verified curated fallback when available. If only known/repeat work is available, label that limitation rather than fabricate novelty. Known solution exposure must not be reset by changing run IDs, mode or source-game identity; rules-history differences can still make otherwise similar boards different assessment inputs.

Mixed training must preserve uncertainty about the needed decision type. A session focus label, queue name, mining category, future result, source link, progress hint or summary can reveal the answer before analysis. Explicitly selected goal drills may state their selected goal; mixed practice must not silently become a labeled tactics set. Retrospective personal-game practice cannot honestly claim that the original game position is unfamiliar.

## Personal-game analysis and mining

Mine decision positions **before the player's move**, using the actual side to move and setup/history. Source ply is the number of applied half-moves from that game's setup, not an assumed full-move number or a White-starting parity rule. If the current position is after the player's mistake, that is a different training question; it cannot silently replace the original decision. Opponent moves can provide resources/context without becoming the player's selected decision turns.

Retain successful choices, quiet strategic crossroads, defensive saves, practical conversion decisions and missed opportunities as candidates. A large CP loss is one possible filter, not the definition of criticality. Starting in an inferior position is not itself a learner mistake; distinguish avoidable deterioration, missed drawing resistance, and the authored task's achievable goal. A game's result—especially timeout, resignation or abandonment—does not establish the objective position verdict.

Candidate mining must verify appropriate alternatives and meaningful required decision evidence, not only match an engine's first move. Quiet/no-tactic positions and multiple sound moves remain in scope. Human-model unavailability is explicit; an objective-only candidate cannot carry invented human difficulty, and a required human-dependent assessment cannot be called complete without that evidence. No fixed “computer-only” or rating-conversion label follows from a low model prior.

Preserve source identity/revision, tested ply, root/rules history, selected side, mining predicate/version, achieved evaluator evidence and exercise verification separately. Re-scans must deduplicate the same decision without erasing corrections or assessment provenance. Adjacent critical plies and structurally similar positions can create redundant practice; novelty/ranking thresholds need measurement rather than a hard-coded universal distance.

All supported standard-game time controls are eligible under the owner's answer. Keep their contexts separate in personalization; do not transfer a bullet result directly into a classical weakness estimate. Missing clocks or ratings remain missing. Remaining-clock differences alone do not reliably give active thinking time because increments, delay, missing annotations and provider semantics matter. Remembered analysis is retrospective self-report, not recorded during-game cognition, even when it matches the actual played move. Prior engine/source exposure limits diagnostic interpretation.

## Fault detection, grading and coaching

Use independent applicability, evidence and consequence decisions. First determine whether the task and observed data permit a rule to run. Then classify its predicate OBSERVED, NOT_OBSERVED or NOT_ASSESSED. Finally determine whether the observation violates authored required evidence, affects a particular credit slot, or only supports process feedback. These are not interchangeable states.

One missed reply may have several explanatory tags: vacated square, missed intermezzo and premature stopping. Preserve those links, but do not count three independent mistakes or deduct the same credit three times. Do not infer an unseen mental cause from the engine's line. Candidate omission means required recorded coverage is absent, not proof of absent internal thought. For tasks that permit a one-ply answer, that lack of continuation is expected.

The catalog's historical values are hypotheses, not tuned defaults. Parity, shortness, a capture left en prise, low mobility, geometric similarity, an uncastled king or backward movement can cue analysis; each needs legal, consequential task-specific verification. Refuting a false candidate is useful entered work. Pruning a disproven candidate and revisiting branches are supported calculation behavior. Do not turn exploratory flexibility into a compulsory linear checklist.

Keep grading scoped to authored recognition/defense/alternative slots, nonnegative base bounds and separate bonuses. Loss of a root-choice slot does not erase unrelated verified process credit. An objectively sound alternative is not wrong solely because it differs from a preferred PV, is slower to mate, or has a lower model probability. Practical-conversion criteria can assess retained counterplay/required evidence when explicitly authored and verified; they cannot invent the player's future error probability. Any difficulty stars or pass/graduation bands need their own authored/validated interpretation; source chapter thresholds do not authorize mandatory resets or locked product tiers.

Blocking faults are verified failures of the required task or evidence supporting the final decision. Non-required abandoned alternatives and efficiency observations remain process feedback. A complete assessment may therefore include a sound task result and useful nonblocking feedback. Unknown required evidence prevents certification; an optional unavailable observation is not a failure. A success outcome does not certify perfect thought, complete observation of every source rule, or future mastery.

All 13 endgame anchor families require exact-position grounding and counterexamples, including side/color symmetries, checks, rook pawns, king placement, reserve tempi, promotions, stalemate, history/draw claims and the applicable evaluator/tablebase limitations. Historical compact formulas are not universal evaluators. Null moves are synthetic analysis probes rather than legal learner/game continuations; do not put them into repetition histories or use a null-move score as proof that a legal threat is harmless. Shallow/deep convergence does not prove a fortress.

The same self-check → authorized help → pinpoint/sparring → resolution → receipt boundary applies throughout. Self-check is generic and does not disclose a fault count/category/location, score breakdown or preferred candidate. Independent repair can exit early once current required faults are resolved. No arbitrary attempt count or compulsory extra candidates are imposed. The coach describes supported position evidence, accepts equivalent verified answers and uses stage-permitted templates; it cannot diagnose fear or fatigue from a move. Optional reflection remains self-report and must not rewrite original evidence.

## Mode and journey consistency

Assistance and exercise objective are separate axes. The fixed-mode run rule applies to every row; changing mode starts a linked run and does not create a fresh unfamiliar diagnostic opportunity.

| Journey/objective | Required decision evidence | Special boundary |
| --- | --- | --- |
| Mixed daily training | Authored choice and applicable supporting lines/evaluations | No hidden-theme tells or forced candidate minimum; required coverage is exercise-specific. |
| Calibration | Observations the selected tasks and mode can actually expose | Small sample; no fabricated rating/ceiling or forced signup. |
| Personal review | The player's reconstructed choice and relevant remembered branches | Retrospective/familiar provenance; played move/result is not evidence of the original analysis. |
| NEXT_MOVE | One-ply decision may suffice under the authored task | Do not penalize missing deep branches; this does not prove a deep process was assessed. |
| FIND_THE_WIN | Verified winning objective and required resistance/continuation | Goal may be stated because the drill is explicitly selected; no arbitrary minimum ply replaces actual proof. |
| QUESTION | Answer plus the line proving the authored proposition | A NO refutes the tested candidate; no replacement unless asked. Do not grade the tested candidate as an endorsed game move. |
| RESOURCE_HUNT | Concrete defensive resource(s) required by the task | Bind the defending training side; rarity is separate model evidence, not correctness. |
| CLEAN_CONVERSION | Sound conversion plus explicitly authored counterplay/technical evidence | Support multiple sound routes; human likelihood does not replace verification. |
| CHECKPOINT_369 | Retained provisional choices at 3/6/9 active-thinking minutes | Interruptions pause the clock. Checkpoints are not automatically submissions, evaluations or clue releases. |
| TIMED_MIXED_BLOCK | Original actually submitted decisions under one shared clock | Clock keeps running through interruptions. At expiry preserve drafts without auto-submit; review starts through normal disclosure gates. |
| ASSISTED_EVAL_BAR | Applicable evidence with retained evaluation assistance | Guided/Standard only; explicit exception for during-entry evaluation. Never label it unassisted. |
| Later coach assignment | The same authored task, attempts, assessment and help evidence | Authorized coach access does not silently alter the student's assessment/disclosure policy. |

Guided immediate checkpoint correction, Standard post-submission assessment and Strict disabled/silent checkpoint handling remain the confirmed mode policy. Spatial checkpoints are distinct from the timed 3/6/9 decision snapshots. Mode-permitted legal aids remain mode provenance even when later repair is unassisted. A timed block's clock ending only releases the block barrier; it does not automatically give up each run or authorize every solution. If a retained unsubmitted draft is used in later practice, that practice must be separately identified and cannot be backdated into the original timed assessment.

## Calibration, progress and adaptation

Track separate outcomes: original required fault, move quality, original authored credit, later submitted credit, independent correction, assisted challenge repair, give-up, unresolved work and retained assistance. A sparring resolution can repair a flaw while the latest submitted tree/grade remains unchanged. This is successful assisted practice, not an invented independently solved snapshot.

Use assessed opportunities as denominators and preserve sample/window/context. Count a run once per initial fault family; retries and duplicate tags are not independent exposure samples. A partial/failed evaluator, mode-suppressed error, omitted required input or unverified predicate is not negative evidence that a weakness is absent. Keep first-app exposure, repeat exposure, known/familiar source and retrospective reconstruction distinguishable. The current single `analysis_origin` field is insufficient to express every combination; that is an explicit contract/projection gap rather than a reason to rewrite immutable runs.

Success on repeated positions can reflect memory. Adaptive queues also change topic/difficulty distributions, and people who quit or skip may differ from completers. A raw improved solve rate cannot establish skill transfer, while a lower rate after harder selections cannot establish regression. Report these contexts and exclusions. Changes after a new detector/rubric/evaluator version need labeled compatible comparisons; reprocessing does not silently replace historical weaknesses.

The ±0.97/9-game number is an expected absolute deviation under a particular equal-probability independent W/D/L model, not a confidence interval, universal acceptable band or appropriate training-score threshold. Exact enumeration gives 2123/2187 ≈ 0.9707361683 points, which does not match the historical extraction's asserted exact 0.970761477; preserve that extraction as evidence rather than propagate its exact-decimal claim. This calculation does not validate the model for players. The historical N=50 proposal is likewise not a universal sample-size rule. Difficulty recommendations need a declared comparable-evidence policy, uncertainty and actual validation; the owner accepts recommendations rather than silent changes.

## Learning, attention and motivation: evidence versus proposal

The owner emphasized chess accuracy and sustained attention, not merely completion of more steps. The following sources inform hypotheses; none tests this entire product or proves broad “brain improvement.” Public abstracts are identified where full methods were not inspected.

| Source inspected | Supported scope | Product inference and limit |
| --- | --- | --- |
| [Kornell, Hays & Bjork (2009)](https://pubmed.ncbi.nlm.nih.gov/19586265/) — public study abstract | Failed retrieval attempts followed by answers improved later learning for the tested general-knowledge/word-associate materials. | Supports investigating an attempt-before-feedback loop; does not establish a required number of chess retries, benefit from indefinite struggle, or the best NO-answer drill. |
| [Chi et al. (1994)](https://www.public.asu.edu/~mtchi/papers/Self-explanations94.pdf) — abstract in the author-hosted paper | Prompted self-explanation improved understanding in the reported small school-text learning study. | A concrete supporting/refuting line is a plausible domain-specific explanatory task. Its chess transfer and additional effort require testing; this is not proof that more required steps always help. |
| [Butler (2010)](https://pubmed.ncbi.nlm.nih.gov/20804289/) — public study abstract | Repeated testing improved delayed retention and transfer on the tested prose/concept questions versus repeated study. | Motivates measuring delayed/unfamiliar performance, rather than treating immediate repeat success as the learning outcome. |
| [Rohrer & Taylor (2007)](https://eric.ed.gov/?id=EJ786797) — authors' study abstract in ERIC | Spaced/mixed mathematics practice improved later tested performance in those experiments. | Supports investigating balanced/interleaved practice under the approved policy. It does not supply Chess2GM's proportions, spacing intervals or an optimal difficulty rate. |
| [Niemiec & Ryan (2009)](https://selfdeterminationtheory.org/SDT/documents/2009_NiemiecRyan_TRE.pdf) — author/theory research overview | Discusses autonomy, competence and relatedness in educational motivation. | Supports the rationale for player choice, informational feedback and attainable challenge. It is not a product experiment, attention-duration guarantee or basis for coercive retention tactics. |
| [Southwick et al. (2026)](https://www.psychologicalscience.org/journals/psychological-science/09567976261452568/) — publisher's public abstract only | Longitudinal chess activity/performance associations favor some deliberate-practice-aligned activities over gameplay. | Chess-specific but observational; it does not establish causation for this intervention or prove that refutation-only beats refutation-plus-replacement. Full methods were not inspected. |

The owner adopted question-matched proof: YES/support, NO/refutation, and replacement only when asked. The rationale is task alignment and preserving distinct candidate-generation/refutation practice without an automatic extra obligation. That is an approved product choice informed by evidence, **not** a measured learning advantage.

Proposed engagement mechanisms are meaningful task variety, a manageable assessed challenge, concrete evidence of progress, autonomy in goals/difficulty and opportunities to recover after an error. Existing leave/help/skip choices remain available. Their effects on voluntary return, useful practice and experienced burden require evaluation. No new streak, artificial lock, reward schedule, break schedule or engagement mechanism is implemented/approved by this review. Later owner decisions approved eye-break reminders (2026-10-25) and optional, non-coercive goals (2026-10-26), recorded in [product decisions](PRODUCT_DECISIONS.md). A non-punitive weekly streak, kept separate from learning measures, was later approved (2026-10-26, [product decisions](PRODUCT_DECISIONS.md)). Locks and reward schedules remain unapproved. Longer sessions and more retries are not sufficient success measures, and interface telemetry does not prove attention.

## Validation plan and completion boundary

| Question to validate | Applicable evidence required |
| --- | --- |
| Does question-matched proof teach the intended skill? | Compare matched questions with and without an additionally authored replacement task. Match training time/content/difficulty and assistance; measure delayed unfamiliar-position performance, error/resource recognition and burden. State selection/allocation and attrition; a usage correlation is not a causal result. |
| Do detector observations match defensible labels? | Grounded positive, negative and boundary legal positions, including equivalent alternatives and mode-masked inputs; independent adjudication criteria and false-positive/negative reporting. No accuracy percentage before measurement. |
| Does the daily balance personalize usefully? | Compare comparable unseen tasks, repeats and broad coverage; retain selection reason/version and player overrides. Evaluate learning and voluntary continuation, not minutes alone. |
| Does repair transfer? | Separate original error, immediate repair, delayed same-position recall and unfamiliar related tasks. Real-game measures retain platform/time-control/opponent context and uncertainty. No rating-gain promise. |
| Do clocks preserve the intended practice? | Test resumed 3/6/9 active time, uninterrupted block deadline semantics, expiry with valid/incomplete/untouched drafts and delayed review. No extra attempt or hidden automatic solution. |
| Are summaries/mode combinations consistent? | Cross-journey cases for all rows above: wrong/sound/partial inputs, Black training side, missing context, prior exposure, early repair, optional versus blocking observations and assisted sparring without a new submission. |

The 2026-11-13 [validation plan](VALIDATION_PLAN.md) extends this table to the six-skill scope with measurement studies, experiments and standards; the rows above stand.

T-010/T-011 own rule/assessment meaning and required-versus-observed evidence; T-012/T-013 own repair/coaching correctness; T-015 owns mining eligibility; T-016/T-017 own comparable progression and recommendation policy; T-019 owns question/specialized-task binding and clocks. Task statuses remain unchanged. Current V1 mining/telemetry schemas, incomplete V2 question/rubric binding and observation provenance are visible remaining contract implementation gates. This review does not close them through prose.

Review coverage: current canonical product/journey/grading/audit/contract documents and relevant task briefs; all 28 normalized detector rows and 13 anchor families; the 25-file extraction index and five video synthesis matrices; focused Hendriks, Yusupov, Ramesh, Aagaard, Shankland, Müller/Pajeken and question-drill sections; prototype verdict wording read only. Original books/videos and every extraction attribution were not independently re-audited. Existing research bytes are preserved. [Dated evidence](execution/evidence/2026-10-25-training-intelligence-review/evidence.json) records checks, demonstrations and hashes. Documentation/contract validation establishes consistency for its cases, not learner effectiveness, a deployed training flow or psychological state detection.

Verification for this phase: documentation dependencies installed with scripts disabled; schema/specification/link/source verification and 33 contract/task/decision checks passed. Two added capture tests cover the three assistance modes without certifying chess correctness. The synthetic pin check and conditional statistical enumeration passed within their declared scope. No production code, schema migration, runtime contract or existing capture vector changed. Native/WASM/database/real-engine/device suites were not rerun for these documentation/test-only edits; earlier evidence retains its original scope.
