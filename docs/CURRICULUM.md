# Curriculum

Status: planning document, 2026-11-13, updated 2026-11-14 with the owner's decisions that positional understanding counts toward mastery and that the first public release covers all six skills (section 7). It defines what chess2gm teaches across the six skills approved in [product decisions](PRODUCT_DECISIONS.md). How items are practised and graded is in the [exercise model](EXERCISE_MODEL.md); how progress is measured is in [measurement and progress](MEASUREMENT_AND_PROGRESS.md). Evidence classes are defined in the [training architecture](TRAINING_ARCHITECTURE.md), sources in the [evidence register](EVIDENCE_REGISTER.md).

Nothing here is a claim that the curriculum improves play. Theme lists, level bands and proportions are starting defaults to be revised from data.

## 1. Structure

- **Skill**: one of six.
- **Theme**: a unit small enough to teach in one short lesson and to recognise in a game, such as "back-rank mate", "outpost" or "Lucena position".
- **Depth**: fluency (seconds), decision (minutes, one move), deep analysis (untimed, full variations).
- **Item**: one position with its truth source, used for teaching, practice, review or benchmark. A benchmark item is never used for anything else.

Each theme records its prerequisites, which depths it supports, its truth source and its lesson. A player's state on a theme is one of: not met; introduced; succeeding in practice; succeeding on delayed unseen items; visible in own games. States are defined by kind of evidence. The counts needed to move between them are provisional parameters.

Whether the six skills are separable abilities in measurement is untested. The taxonomy is a teaching structure borrowed from trainers (Yusupov names the same six areas), not an established model of ability.

## 2. The six skills

For each skill: how it is taught, practised, assessed, retained and transferred. Assessment always records the decision and, where asked, the justification, as separate outcomes.

### 2.1 Tactics

*Recognise a motif and verify it briefly.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | One motif at a time, with contrasting examples including a look-alike where the combination fails; the player explains the difference | Self-explanation, contrasting cases: OTHER-CTRL. False combinations: EXP (Hendriks) |
| Practise | Fluency sets of easy to moderate real-game positions with motifs mixed and some positions containing no tactic. Harder positions at decision and deep-analysis depth | Pattern-fluency training: OTHER-CTRL, untested in chess. Interleaving: OTHER-CTRL. Deliberation improves tactical decisions: CHESS-CTRL (Moxley et al. 2012) |
| Assess | Accuracy and response time on unseen positions per motif; rate of unsound sacrifices on no-tactic positions | Time adds validity on easy items: CHESS-OBS |
| Retain | Each motif re-tested at spaced intervals with new positions | Spacing: OTHER-CTRL |
| Transfer | In imported games: tactics missed and allowed, by motif | Layer 1 and 2 measures; see measurement |

Starter themes: mating patterns; double attack; pin; skewer; discovered attack; removing the defender; deflection and decoy; overloading; intermediate move; trapped piece; promotion tactics; stalemate and perpetual check; defensive tactics.

### 2.2 Calculation

*Generate, compare and check variations.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | Short technique lessons: candidates, the opponent's resources, comparison, when to stop | EXP (Aagaard, Ramesh, Dvoretsky) |
| Practise | Deep analysis in the workbench on mixed, unlabelled positions. Pawn endings and studies as core content | EXP (Aagaard). No study shows tree-entry training improves over-the-board calculation |
| Assess | Required lines found, verdicts, final decision; first attempt only | Authored rubric; tablebase where available |
| Retain | Unseen variants, not the same position | OTHER-CTRL |
| Transfer | Clocked decision blocks; in games, large errors in forcing positions | See measurement |

Starter themes: forcing lines; candidate selection; the opponent's best defence; intermediate moves; comparison of similar lines; elimination; stopping point and evaluation; move order; defensive calculation.

### 2.3 Positional play

*Judge a position, improve the pieces, restrain the opponent.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | Concept lessons with contrasting positions. Aagaard's three questions (weaknesses, worst piece, the opponent's idea) as prompts, not a scored ritual | EXP |
| Practise | One move with a reason chosen from a short list; keyed judgement items (who is better, the weak square, the piece to exchange, the plan). Deep analysis only at authored critical moments | Choose-a-move tests predict rating: CHESS-OBS. Critical-moment restriction: EXP (Aagaard's taxonomy) |
| Assess | Counts toward mastery (owner, 2026-11-14): move inside an authored accept-set, and keyed judgement answers, on unseen positions. Several good moves are normal. No proving line is required; free-text reasons are not scored | Moderate reliability. Scored only when author, engine and one independent reading agree ([exercise model](EXERCISE_MODEL.md), section 6.1) |
| Retain | Spaced, mixed concept questions on new positions | OTHER-CTRL |
| Transfer | In games: value lost on quiet moves with no tactical cause | Layer 2; needs validation |

Starter themes: weak squares and outposts; pawn weaknesses; open files and the seventh rank; good and bad bishops; piece activity and the worst piece; prophylaxis; exchanges; space; king safety as a positional factor.

### 2.4 Strategy

*Choose plans from the structure and the long-term balance.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | Model games grouped by pawn structure, played through by predicting each move, then reading the reason | Knowledge is structure-specific: CHESS-CTRL quasi (Bilalić et al. 2009). Model games: EXP |
| Practise | Plan-choice questions. Play-out from a structure's standard position against an engine at the player's level, then review | Training against computers helped players: CHESS-OBS (Gaessler & Piezunka 2023) |
| Assess | Plan inside the authored accept-set or keyed plan choice; value held in an uninterrupted play-out | Lowest reliability of the six; the product must say so |
| Retain | Recall questions on typical plans; new fragments from the same structure | Retrieval practice: OTHER-CTRL |
| Transfer | Results by structure family in the player's games | Layer 1 facts |

Starter themes: the structures the player actually reaches, taken from imported games, before any fixed list. Then the common families: isolated queen's pawn; hanging pawns; Carlsbad; closed centre; open Sicilian structures; minority attack; pawn majorities; conversion of an advantage; defence of a worse position.

### 2.5 Endgames

*Know the exact positions; apply technique.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | A pre-test, then each position with the reason behind its rule and its exceptions | EXP (de la Villa: test first, ask "What would I play here?", understand why). Attempt before study: OTHER-CTRL |
| Practise | Play the position out against perfect defence from both sides. Then shifted versions that show where the rule stops working. Practical endings against an engine afterwards | Exact truth from tablebases. Pawn endings also serve calculation |
| Assess | Each move keeps or changes the tablebase result. A slower win is not an error | Exact within the supported piece count: five at the first release |
| Retain | Play to success, then again at spaced intervals. Here the same position is legitimately the thing to remember; variants test understanding | Successive relearning: OTHER-CTRL. De la Villa: endings "are likely to be forgotten" |
| Transfer | Tablebase grading of the player's own endgames; conversion of won endings | CHESS-OBS method (Anderson et al. 2017) |

Starter themes: king and pawn (key squares, opposition, the square, triangulation); rook endings (Lucena, Philidor, short and long side, Vancura); minor-piece endings; queen against pawn; basic mates; then endgame technique (activity, two weaknesses, do not hurry). The 13 anchors in the [rules catalog](PEDAGOGICAL_RULES_CATALOG.md) are candidates; each needs exact positions and tablebase checks before use, and two rows were corrected in the 2026-11-13 audit.

### 2.6 Openings

*A personal repertoire, understood.*

| | Design | Evidence |
| --- | --- | --- |
| Teach | Start from the player's games: where they leave their own repertoire and where the value first drops. No opening book stands in for the repertoire. Lessons give ideas, typical structure, plans and traps, linked to strategy themes. Principles and traps before a repertoire for less experienced players | Stronger players know more opening moves: CHESS-OBS, causation unknown. Familiar openings give a large advantage in the resulting positions: CHESS-CTRL quasi. Order for less experienced players: EXP |
| Practise | Recall the move and state its idea. Opponent replies sampled by how often players at that level choose them. "First deviation" positions: the opponent leaves the book, find a good move | Spaced repetition for openings is commercial practice; no study tests it |
| Assess | Recall per line; an engine-equal alternative is recorded as sound but off repertoire | Exact against the repertoire |
| Retain | Spaced retrieval of the same lines | Retrieval and spacing: OTHER-CTRL, a good fit for declarative material |
| Transfer | In games: depth before first deviation; value and clock leaving the opening | Layer 1 facts |

No deep-analysis mode belongs to openings. A critical position from the player's lines is trained under the skill it demands.

Risk: memorising without understanding. Daily load is limited, and the player's actual opening results decide the share of time.

## 3. Integrating activities

- **Own-game debrief.** The player marks the critical moments and gives a judgement before any engine comparison. Structured debriefs improve later performance in other domains (OTHER-CTRL); trainers rate own-game analysis highest (EXP).
- **Clocked decision blocks.** Mixed positions, one move each, a shared time budget. Complements deep analysis and never replaces it.
- **Playing.** chess2gm hosts no games. It says plainly that playing rated games is part of training and imports them. One longitudinal study found games played the strongest predictor of rating, another found solitary study; both are CHESS-OBS and they conflict.

## 4. Levels

Trainer bands are priors only (EXP):

- Yusupov's three series are written for players under about 1500, 1800 and 2100.
- De la Villa: basic endings suffice to about 1900–2000; exact theory is needed beyond.
- *Perfect Your Chess* targets FM to GM strength; it is not material for a club player.

These use different rating scales and none is validated. The player's own evidence overrides a band as soon as it exists. No online-to-FIDE conversion is assumed.

## 5. Allocation

No research supports fixed proportions between skills or depths. Deep analysis is central and is not forced into any session. The allocator works from:

1. the player's demonstrated needs, from benchmarks, training and game facts;
2. reviews that are due;
3. broad coverage, so that no skill is left unvisited;
4. the player's goal, as a visible weighting the player can switch off.

Safeguards against starving slow-to-measure work are in the [training architecture](TRAINING_ARCHITECTURE.md). All weights are provisional and logged.

## 6. Content sources and admission

| Source | Use | Constraint |
| --- | --- | --- |
| Positions from real games | Tactics, positional play, strategy, calculation | Each needs an engine-verified solution or an authored accept-set |
| Tablebase positions | Endgames, pawn-ending calculation | Exact; server probe for six or seven pieces |
| Studies | Calculation, endgames | Rights per study |
| The player's own games | All skills; opening repertoire | Labelled as familiar; never claimed as unseen |
| Exercises from the books in this repository | All skills, PRO accounts only | Owner permission (2026-12-23). Position and solution only. Each board is read by an image matcher and by models of different families, which must agree on every square, the side to move, the orientation and the exercise number; then it is checked by the engine and sampled by a person. No existing extraction contains a position in FEN form |
| Book prose and annotations | Reference only | Not shipped |
| Games fetched by players, and public rated games | Tactics, calculation, endgames | Shared pool; no personal data; engine-verified; training pool only |
| Grandmaster games with permission | Positional play, strategy, openings | PRO accounts only; training pool only |
| Lessons | All skills | Written for chess2gm; any quoted source needs rights review |

An item is admitted only with: a legal position and history; side to move and task; a named truth source; verified alternatives; a difficulty estimate marked provisional until calibrated from responses; rights recorded; and, for authored accept-sets, keyed answers and rubrics, agreement of author, engine and one independent reading ([exercise model](EXERCISE_MODEL.md), section 4). An item that fails this is admitted unscored.

## 7. First public release: all six skills

Decided by the owner on 2026-11-14 ([product decisions](PRODUCT_DECISIONS.md)): the first public release covers all six skills, each with meaningful educational value, and deep analysis remains central. The owner approved the floor below. Specialised drills, including the clocked decision blocks of section 3, follow the first public release and are not part of the floor.

### 7.1 The release floor

A skill is in the release only when it does all five jobs for its release themes.

| Job | Minimum for each release theme |
| --- | --- |
| Teach | A lesson written for chess2gm, routed by what the player already knows |
| Practise | Scored items on positions the player has not seen, at the depths the theme supports |
| Assess | A truth source that passed its check; decision and justification recorded apart |
| Retain | Later review: the exact position where the position is the knowledge, unseen positions otherwise |
| Transfer | Items held out for benchmark forms; the matching fact from the player's games where one exists |

Two consequences for content:

- A theme needs enough verified items to serve practice, review and at least two benchmark forms without reuse. The count follows from that and from the review settings; it is not fixed here.
- **Fewer themes, fully served.** A skill launches with a short list of themes that meet the floor, not a long list that does not. The release theme list for each skill is set in the item-bank task from what passes verification.

Not meeting the floor: a skill that exists only as a label on tactics puzzles; lessons with no practice; practice made of unscored items; no benchmark form.

### 7.2 Floor by skill

| Skill | At release | Deep analysis at release | Limit the product states |
| --- | --- | --- | --- |
| Tactics | Motif lessons with look-alike failures; fluency and decision items, some with no tactic; a benchmark form | Yes, on harder positions | Missed and allowed tactics in games are counted as unvalidated until checked |
| Calculation | Technique lessons; the workbench with blind self-check and an authored rubric; pawn endings with exact truth | Yes; it is the skill | No study shows that entering variations improves over-the-board calculation |
| Positional play | Concept lessons with contrasting positions; move choice with a reason; keyed judgement items | At authored critical moments only | Reliability below tactics and endgames; closed answers show the judgement reached, not the reasoning |
| Strategy | Lessons by pawn structure built on model games; plan choice; play-out from a structure against an engine | At authored critical moments only | Lowest reliability of the six |
| Endgames | A pre-test; lessons on exact positions; play-out against a tablebase from both sides; spaced review of the same positions | Yes, with exact required lines | Exact results for five pieces or fewer at release |
| Openings | The player's own repertoire; recall of the move and its idea; first-deviation items; depth before departure in the player's games | No separate mode. A critical position from the player's lines is trained under the skill it demands | Recall is not understanding; daily load is limited |

### 7.3 What this costs

Positional play and strategy depend on authored keys, the slowest content for one author to produce and the hardest to verify. They now set the date of the first release. The plan keeps quality by limiting the number of themes at release, not by lowering the floor or scoring unverified keys.

## 8. Open points

- Theme lists are starters, not a complete syllabus.
- Level bands, state thresholds and allocation weights are provisional.
- Authoring cost for positional play and strategy is high and sets their pace.
- Whether per-skill progress can be measured separately is a validation question.
