# chess2gm source audit and pedagogical assessment

Audit date: 2026-11-13. The audit changed no book, extraction, report or video file; they remain preserved. Research-paper checks made after this audit are in the [evidence register](EVIDENCE_REGISTER.md). Section 6 is the assessment as it stood at the audit; the [training architecture](TRAINING_ARCHITECTURE.md) and [product decisions](PRODUCT_DECISIONS.md) supersede it.

## 1. How to read this

Every statement below carries one of three labels.

- **Verified**: I checked it against the original (book text, OCR of a scan, tablebase, engine, video caption text, or a paper's abstract).
- **Interpretation**: the extractor, a research report or I inferred it; the source does not state it.
- **Unresolved**: I could not check it, or sources disagree.

Limits that apply throughout:

- No book was read cover to cover. Books were text-searched, and selected pages were read.
- No research paper was read in full. Paper checks are abstract-level.
- Video checks used automatic captions: keyword counts plus selected passages, not full viewing.
- "Verified" for a chess rule means the specific positions tested agree; it does not prove a general rule.

## 2. Inventory and coverage

### 2.1 Books (40 PDFs)

Thirty-one have a text layer. Nine are image-only scans; I ran OCR on eight (four in full, four on their opening pages).

| Book | PDF | My review of the original | Extraction that uses it |
| --- | --- | --- | --- |
| Aagaard, *Excelling at Chess Calculation* (194 pp.) | scan | OCR, all pages; read intro and ch. 8–9 | Aagaard calculation |
| Aagaard, *GM Preparation: Calculation* (306 pp.) | text | citation-matched only | Aagaard calculation |
| Aagaard, *Positional Play*, *Strategic Play* | text | searched; taxonomy passage read | Aagaard positional |
| Yusupov, *Boost Your Chess 1* | text | introduction and method read | Yusupov |
| Yusupov, *Build Up 1*, *Evolution 1*, *Revision & Exam 1*, *Boost 2*, *Evolution 2* | text | citation-matched only | Yusupov |
| Yusupov, *Build Up 2* | scan | OCR pp. 1–40; searched | Yusupov |
| Yusupov, *Build Up 3* | scan | OCR pp. 1–60; searched | Yusupov |
| Yusupov, *Boost 3*, *Evolution 3* | text | not reviewed | none |
| Ramesh, *Improve Your Chess Calculation* | text | pp. 9–11 and 85–87 read; searched | Ramesh |
| Hendriks, *Move First, Think Later* | text | searched; several passages read | Hendriks |
| Hendriks, *On the Origin of Good Moves* | text | citation-matched only | Hendriks |
| Tisdall, *Improve Your Chess Now* | text | searched; two passages read | Tisdall |
| Volokitin & Grabinsky, *Perfect Your Chess* (159 pp.) | scan | OCR, all pages; read pp. 5–8, 59, 106–107, 156 | Perfect Your Chess |
| Shankland, *Grandmaster Training Camp 1* (362 pp.) | scan | OCR pp. 1–110; read preface and pp. 12–13 | Shankland calculation |
| Shankland, *Small Steps to Giant Improvement* | text | searched; guideline boxes read | Shankland pawn |
| Dvoretsky, *Endgame Manual* (816 pp.) | text | key-squares chapter read; searched | Dvoretsky endgame |
| Dvoretsky, *Analytical Manual*; *Recognizing Your Opponent's Resources* | text | citation-matched only | Dvoretsky resources |
| De la Villa, *100 Endgames You Must Know* | text | searched; introduction passages read | de la Villa |
| De la Villa, *100 Endgame Patterns You Must Know* | text | citation-matched only | de la Villa |
| Van Perlo, *Endgame Tactics* | text | searched; rook-ending rules read | Van Perlo |
| Müller & Pajeken, *How to Play Chess Endgames* | text (poor quality) | searched; text too garbled for quotes | Müller |
| Shereshevsky, *Endgame Strategy* (2022) | text | searched | Shereshevsky |
| Kasparov, *My Great Predecessors 2–4* | text | searched (vol. 2) | Kasparov/Botvinnik |
| Kasparov, *My Great Predecessors 1* | scan | OCR, all pages; searched for the one cited game (Paulsen–Morphy, Game 6: found) | Kasparov/Botvinnik |
| Gelfand, *Positional Decision Making* | text | searched | Gelfand |
| Gelfand, *Dynamic Decision Making* | scan | OCR, all pages; searched | Gelfand |
| Tal, *Life and Games*; Bronstein, *Zurich 1953* | text | searched | Tal/Bronstein |
| Fischer, *My 60 Memorable Games* | text | searched | Fischer games |
| *Bobby Fischer Teaches Chess* (348 pp.) | scan | OCR pp. 1–120; read pp. 8–9, 31 | Fischer Teaches |
| *Botvinnik's Best Games, vol. 3* | text | not reviewed | none |

### 2.2 Extractions (25 files, all read at least at rule level)

"Read" means the source-derived content; I skipped the proposed engineering blocks.

| Extraction | My reading | Source coverage by the extractor | Reliability where tested |
| --- | --- | --- | --- |
| Hendriks | full | both books | Faithful. The 110-game study, the 0.970761477 figure and the 5-minute-games remark are in the book. |
| Yusupov | most | 8 of 10 volumes | Faithful. Method, star points, two attempts and "(4 points)" root credit confirmed. |
| Ramesh | most | whole book | Faithful. Helper protocol and self-check confirmed at pp. 9–10, 87. |
| Tisdall | source sections | whole book | Faithful. "Stride" and "lazy focus" confirmed. |
| Aagaard calculation | parts | **cut off**: *Calculation* to p. 150 of 306, *Excelling* to p. 99 of 194 | Faithful for what it saw. Missed the chapter "How to Train Calculation". |
| Perfect Your Chess | parts | **cut off**: pp. 1–100 of 159 | Faithful for Parts 1–2. Part 3 (the question drill) never seen. |
| Shankland calculation | parts | **cut off**: pp. 1–100 of 362 | Protocol confirmed. Solutions 16–300 and Conclusion never seen. |
| Fischer Teaches | parts | **cut off**: pp. 1–100 of 348 | Method claims confirmed. |
| Dvoretsky endgame | rule statements | chapters cited | 20 of 20 tablebase checks agree. One error: rook-pawn key squares. |
| De la Villa | most | both books | 8 of 8 positions agree with tablebase or engine. One piece-list typo. |
| Van Perlo | full | whole book | Three rules and the "snake in the grass" line confirmed. |
| Müller & Pajeken | full | whole book | Two concepts found; two quotes not findable in the garbled PDF text. |
| Shereshevsky | about 60% | whole book | Four principles confirmed. Its own audit rejects a claim the literature report makes. |
| Kasparov/Botvinnik | about half | volumes 1–4 | Knight-on-f5 quote confirmed. The one volume 1 game it cites (Paulsen–Morphy 1857, Game 6) is in the book; its move claims were not checked. |
| Gelfand | about half | both books | Three claims confirmed. |
| Tal/Bronstein | about half | both books | Two claims confirmed. |
| Shankland pawn | principles | whole book | Doubled-pawn guideline is verbatim in the book. |
| Aagaard positional | taxonomy and rule summaries | both books | Decision taxonomy confirmed; 69 of 71 cited games found. |
| Dvoretsky resources | audit sections | both books | Flags its own "weak replies first" rule as not in the source. |
| Fischer games | about a third | whole book | **Interpretive**: principles are inferred from move choices; some converted move lines are garbled. |
| Video batches A–E | passages and keyword checks | captions unavailable to extractor | **Unreliable attribution**, see 2.4. |

### 2.3 Research reports (5)

| Report | My reading | Reliability |
| --- | --- | --- |
| Cognitive research | body read in full | Mixed. Academic claims I checked are broadly right. Two dates are wrong. Trainer estimates are presented as quantitative models. |
| Literature analysis | pillars 1–2 read; 3–5 not | Contains at least four claims its own sources do not make (section 4). |
| YouTube pedagogy | pillars 1–2 read; 3–5 not | Misdescribes the 3-6-9 method. Rating-tier claims unverifiable. |
| Market research | sections 2, 3, 6 read | Sourced mostly from Reddit and forums; opinion, not evidence of learning. |
| UX architecture | pillar 2 read | Numeric claims such as "78% of plies" carry no source. |

Only about a dozen of the cognitive report's 52 citations are academic. Many book citations across the reports point to document-sharing sites.

### 2.4 Videos (30 numbered, 47 IDs listed)

- **Verified:** 40 IDs exist; 7 are dead (typing variants or wrong).
- **Verified:** 8 of the 30 primary sources are wrong or missing:
  - #5 and #11: the primary ID does not exist.
  - #17: a third-party book review, not an Aagaard lecture.
  - #24, #26, #29: other channels, not the Saint Louis lectures claimed.
  - #27: a course trailer.
  - #30: a different presenter's video.
- **Verified:** the aphantasia source is a 47-second clip. In it the speaker describes calculating as "strings of words" and memorised relations.
- **Verified:** captions were retrieved for 30 videos. The topics match the claims.
- **Verified:** named constructs attributed to the videos do not occur in what was said. Zero hits for "optimistic" and "pessimistic" (#8), "quiescence" (#7), "type 1/type 2" (#6), "three pieces" (#12), "ghost" (#15), "blurry" (#18), "15 seconds" (#22), "why not" (#3), "tension" (#1).
- **Consequence:** 24 of the 41 rows in the rules catalog cite a video as a source. Those attributions are not reliable.
- Not retrieved (rate limit): about ten videos, including #13, #21 and #25.

### 2.5 Research papers (none are in the repository)

- **Abstract verified:** Bilalić et al. 2008 (both), Sheridan & Reingold 2014, Kornell et al. 2009, Sala & Gobet 2017, Chabris & Hearst 2003, Burns 2004, Moxley et al. 2012, Gobet & Campitelli 2007, van Harreveld et al. 2007, Pan & Rickard 2018, Soderstrom & Bjork 2015, Küchelmann et al. 2024, Southwick et al. 2026.
- **Existence only:** Robbins et al. 1996, Burgoyne et al. 2016, Double & Birney 2019, Campitelli & Gobet 2004.
- **Not checked (cited from memory in my earlier review):** Hambrick 2014, Charness 2005, Brunmair & Richter 2019, Gobet & Jansen 2006, Chi 1994, Butler 2010, Rohrer & Taylor 2007, the Maia papers.

## 3. What the originals say about training (verified)

1. **Aagaard, *Excelling*, ch. 8–9.** Solve exercises "both difficult and more easy". Pawn endings are "superb for training calculation"; studies are useful because there is one route. Analysing your own games is "probably the most important". Calculation training is untimed and graded "on how much you actually see"; decision training is "a fancy expression for playing with a clock". Reward "only those variations it would be absolutely necessary to see in an actual game".
2. **Aagaard, *Excelling*, introduction.** Deep calculation "is not the primary difference" between grandmasters and club players; accuracy, visualisation, organisation and greater knowledge are.
3. **Yusupov, introduction.** Six areas: tactics, positional play, strategy, calculation, opening, endgame. Lesson first, then a 12-position test. Try without moving pieces; a second attempt may move them. Write "all the necessary variations". "It is sometimes enough to suggest a good move." The books alone "do not guarantee a rise in your rating"; also play tournaments, analyse your games and study annotated games.
4. **Ramesh, pp. 9–10, 87.** "Checking your analysis, finding mistakes and correcting them is the best way to improve." The coach asks for a self-check "before looking at the solution and giving your reaction", and withholds the location until three or more attempts.
5. **Shankland, pp. 12–13.** Solve a batch (one page) before checking; write solutions down; no engine. He calls calculation "the most important skill in all of chess" and says it "can be dramatically improved with proper training".
6. **Kraai, 3-6-9 lecture.** Write your answer at 3, 6 and 9 minutes. The stated purpose is to structure thinking and not "think forever"; 9 minutes is "the upper limit" for one move in a long game. Positions are game positions, "not tactical problems".
7. **Perfect Your Chess.** No scoring system; 5–6 positions a day; moving pieces is allowed when too hard. "Make a Move" trains intuition: results depend on "playing the maximum number of strong moves", not depth. Tactics practice should be daily "chess hygiene". Levels are FM, IM and GM.
8. **Hendriks.** Mixed, unlabelled sets; include false combinations; random positions from real games; no psychological diagnosis; concrete lines over verbal principles; openings are worth studying.
9. **Tisdall.** Place a mental "stepping stone" at your natural stride; avoid looking at a written move list, which causes "lazy focus".
10. **Fischer Teaches Chess.** Programmed instruction: teach, require an answer, show the answer at once; experienced players skip ahead with a fallback.
11. **Dojo coaches (two videos).** The skill is holding the position steady while branching, built by experience. Three coaches differ widely in mental imagery, and the weakest imager is called the best calculator.
12. **De la Villa, introduction.** Basic endings suffice to about 1900–2000; exact theory is needed from 2000.

## 4. Claims in the project's research that the sources do not make

- **Literature report:** Dvoretsky's "weak replies first when confident" rule. The extraction itself marks it as not stated.
- **Literature report:** Shereshevsky's "blockade isolated pawns with the king rather than the knight". The extraction's audit says the book shows the opposite.
- **Literature report:** Shankland's "Five Mandatory Questions". The book has chapter guidelines; the list is a synthesis.
- **Literature report:** Yusupov's levels shifted up by 300 points. The books say under 1500, under 1800, under 2100.
- **YouTube report:** 3-6-9 as "3 candidates, 6 plies, 9-minute tanks". The lecture means minutes only.
- **Rules catalog:** optimistic and pessimistic stopping short (Kavutskiy), type-1 and type-2 loose pieces (Bartholomew), "three pieces: sacrifice one, mate with two" (Ramesh), ghost-chasing (Kraai). None occurs in the captions or, for Ramesh, the book.
- **Dvoretsky endgame extraction:** rook-pawn key squares b6/b7. Tablebase, a-pawn on a5 against a king on d7 with the defender to move: king on b6 draws; king on b7 or b8 wins. The key squares are b7 and b8.
- **Cognitive report:** Küchelmann dated 2017 (it is 2024); Sheridan & Reingold dated 2013 (2014).
- **All numeric thresholds** (centipawns, probabilities, seconds, 78%): no source states them. The extractions say so; the catalog and reports present them as rules.

## 5. Chess correctness checks

- Dvoretsky positions: Maizelis, diagram 1-7 and both variants, Lucena, 9-8, Vancura, Kasparian (four cases), passive defence against knight, bishop and centre pawns. All agree with the tablebase.
- De la Villa positions: Firouzja–Carlsen, Staunton–Williams, Glek–Lerner (tablebase); Montoya–Lopez, Kharlov–Ernst, the symmetrical first-mover win (engine). All agree.
- Catalog compressions that fail as universal rules: queen against rook and pawn (result depends on king placement), "passive defence draws only against a knight pawn" (it also draws against a rook pawn).
- No extraction contains a position in FEN form, so no example is usable as an exercise without recovering the position from the book.

## 6. Pedagogical assessment at the time of the audit

Several departures listed here were later settled by the owner on 2026-11-13: the self-check now precedes any verdict, the move is graded as its own outcome, instruction is added, clocked decision training is part of the platform, and the scope covers six skills.

### Supported by the originals

- **The core loop is sound.** Untimed calculation, graded on what the player saw, with only necessary lines rewarded, is Aagaard's own definition of calculation training. Yusupov, Ramesh and Shankland prescribe the same written, no-moving-pieces method.
- **Mixed unlabelled positions with false combinations** are directly from Hendriks.
- **Own-game analysis** is the highest-value activity according to Aagaard and Yusupov. The 2026 Chess.com study found deliberate practice 3.61 times more efficient than play (abstract only; observational).
- **Fading input aids** matches Fischer's programme and Yusupov's second attempt.

### Where the product departs from its sources

1. **Self-check is conditional on a flaw.** Ramesh asks for it before any reaction. The product's offer reveals that a flaw exists.
2. **"Naming the best move earns nothing."** Yusupov gives full credit to the move in positional, strategic and opening tests.
3. **No lesson before the test.** Yusupov and Fischer teach first. The product tests only.
4. **Decision training is deferred.** Aagaard treats clocked decision training as a separate, necessary form; Shankland batches; Kraai caps at nine minutes. The product makes these later drills, yet claims to train practical decisions.
5. **Calculation is one area of six.** Yusupov says his whole course is not enough alone. Aagaard recommends easy exercises as well as hard ones. Perfect Your Chess calls tactics daily hygiene.
6. **The on-screen move list.** Tisdall warns against exactly this aid.
7. **Content level.** Perfect Your Chess targets FM to GM; a user near 1800 needs Yusupov-level material first.

### New opportunities the originals point to

- **Pawn endings and studies as core content.** Aagaard names them as prime calculation material. With seven pieces or fewer, a tablebase gives exact required lines, which solves the "what must be calculated" problem for that content.
- **The self-check as the taught habit.** Ramesh calls it the best way to improve.

### Unchanged from my earlier review (interpretation and reasoning, not source statements)

- The "to GM" promise is not supportable. Gobet & Campitelli (abstract) report an eightfold spread in practice needed and an effect of starting age.
- The diagnosis is statistically thin at 28 detector families.
- The suggestion thresholds are inconsistent, and the skill estimate rests on uncalibrated difficulties.
- Centipawn thresholds and Maia probabilities are unvalidated for deliberate analysis.

### Unresolved

- Which practice activities the 2026 study found most effective (full text not accessible).
- Whether any of this transfers to rated play for this product; no source tests it.
- Heisman's figures, the Maia-3 claims, Robbins et al. details, and Müller's "golden rules" wording.
- Contents of about ten videos, *Botvinnik's Best Games 3*, and Yusupov's *Boost 3* and *Evolution 3*.
