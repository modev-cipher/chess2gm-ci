# Evidence register

Status: 2026-11-13. This register lists the research and book sources behind the [training architecture](TRAINING_ARCHITECTURE.md), with their evidence class and how far each was checked. It supplements [sources](SOURCES.md); it does not replace it.

## Verification levels

| Mark | Meaning |
| --- | --- |
| **A** | Abstract read at a bibliographic database or the publisher (Europe PMC, PubMed, Crossref, Springer) |
| **B** | Passage read in the original book in this repository |
| **E** | Existence confirmed (title, year, journal); content cited from memory and not relied on for a decision |

Limits that apply to every entry:

- No paper was read in full. An abstract shows what the authors claim, not the quality of their method.
- Evidence classes follow the architecture document: CHESS-CTRL, CHESS-OBS, OTHER-CTRL, EXP.
- A finding from another domain is a hypothesis for chess.

## 1. Chess skill and practice

| Source | Finding used | Class | Mark |
| --- | --- | --- | --- |
| Gobet & Simon 1996, *Psychological Science* | A grandmaster's strength fell only slightly in simultaneous play; recognition outweighs look-ahead | CHESS-OBS | A |
| Burns 2004, *Psychological Science* | Blitz results track rating; up to 81% of variance | CHESS-OBS | A |
| Connors, Burns & Campitelli 2011, *Cognitive Science* | De Groot replicated; results fit pattern-recognition models | CHESS-OBS | A |
| Bilalić, McLeod & Gobet 2009, *Cognitive Science* | Within their opening specialisation, experts perform about 1 SD higher and search deeper | CHESS-CTRL (quasi) | A |
| Bilalić, McLeod & Gobet 2008 (two Einstellung papers) | A familiar idea blocks better ones | CHESS-CTRL | A |
| Saariluoma 1992, *Psychological Research* | Errors stem from missed cues and wrong problem framing more than memory overload | CHESS-CTRL (protocols) | A |
| Kiesel et al. 2009; Sheridan & Reingold 2014, 2017 | Experts recognise chess patterns rapidly | CHESS-CTRL (lab) | A |
| Lane & Chang 2018, *Memory & Cognition* | Declarative chess knowledge predicts position memory | CHESS-OBS | A |
| Chassy & Gobet 2011, *PLoS ONE* | Stronger players know more opening moves | CHESS-OBS | A |
| Chabris & Hearst 2003; van Harreveld et al. 2007 | More time improves move quality | CHESS-OBS | A |
| Moxley, Ericsson, Charness & Krampe 2012, *Cognition* | The move chosen after deliberation was better than the first move considered, for experts and weaker players, on easy and hard tactical problems | CHESS-CTRL (lab) | A |
| Anderson, Kleinberg & Mullainathan 2017, *ACM TKDD* | In tablebase positions, position difficulty predicts error better than skill or time | CHESS-OBS | A |
| van der Maas & Wagenmakers 2005, *American Journal of Psychology* | A choose-a-move test battery predicts rating; response time adds validity on easy items | CHESS-OBS | A |
| Regan & Haworth 2011, AAAI | Playing strength can be estimated from move quality | CHESS-OBS | A |
| Charness et al. 2005, *Applied Cognitive Psychology* | Serious solitary study is the strongest predictor of rating | CHESS-OBS (self-report) | A |
| Howard 2012, *Applied Cognitive Psychology* | Games played is the strongest predictor; study hours had negligible effect. **Contradicts Charness** | CHESS-OBS | A |
| Gobet & Campitelli 2007 | Wide spread in practice needed for master level; starting age matters | CHESS-OBS | A |
| Macnamara, Hambrick & Oswald 2014, *Psychological Science* | Deliberate practice explains about 26% of variance in games | Meta-analysis of OBS | A |
| Vaci et al. 2019, *PNAS* | Ability and practice interact over a career | CHESS-OBS | A |
| Southwick et al. 2026, *Psychological Science* | Deliberate-practice-type activities 3.61 times as efficient as play on Chess.com; activities differed. **Per-activity results not available: full text embargoed until June 2027** | CHESS-OBS | A |
| Gaessler & Piezunka 2023, *Strategic Management Journal* | Chess computers improved players as training partners | CHESS-OBS (quasi) | A |
| De Bruin, Rikers & Schmidt 2005, *Applied Cognitive Psychology* | For novices learning an endgame, judging their own learning gave no benefit; forced restudy selection helped | CHESS-CTRL | A |
| Sala & Gobet 2017 | Far transfer from chess is weak | Meta-analysis | A |
| Hambrick et al. 2014; Burgoyne et al. 2016; Campitelli & Gobet 2004, 2008; de Bruin et al. 2007; Robbins et al. 1996; Chase & Simon 1973 | — | — | E |

## 2. Learning science (all OTHER-CTRL unless noted)

| Source | Finding used | Mark |
| --- | --- | --- |
| Roediger & Karpicke 2006; Rowland 2014; Adesope et al. 2017 | Retrieval practice beats restudy on delayed tests | A |
| Butler 2010; Pan & Rickard 2018 | Retrieval practice transfers moderately to new questions | A |
| Cepeda et al. 2006, 2008 | Spacing helps; the best gap depends on the retention interval | A |
| Latimier, Peyre & Ramus 2021 | Spaced beats massed retrieval (g = 0.74); expanding is not better than uniform (g = 0.03) | A |
| Rawson & Dunlosky 2022 | Successive relearning to criterion across spaced sessions | A |
| Brunmair & Richter 2019; Kornell & Bjork 2008; Rohrer & Taylor 2007; Foster et al. 2019 | Interleaving helps category learning (g = 0.42), partly through spacing | A |
| Sinha & Kapur 2021 | Problem-solving before instruction favoured (g = 0.36); reversed for young learners and domain-general skills | A |
| Loibl, Roll & Rummel 2017 | Problem-first works only with contrasting cases or instruction built on learners' attempts | A |
| Ashman, Kalyuga & Sweller 2020 | Explicit instruction first was better for complex material with novices | A |
| Kalyuga 2007; Chen, Kalyuga & Sweller 2017 | Guidance suited to novices loses value for advanced learners | A |
| Pan & Carpenter 2023 | Pretesting often helps when answers are studied afterwards | A |
| Bisra et al. 2018; Chi et al. 1994 | Self-explanation prompts improve learning (g = 0.55) | A |
| Van der Kleij, Feskens & Eggen 2015 | Explanatory feedback 0.49; correct answer 0.32; right/wrong only 0.05 | A |
| Wisniewski, Zierer & Hattie 2020; Shute 2008 | Feedback effects vary with information content | A |
| Butler, Karpicke & Roediger 2007; Kulik & Kulik 1988 | Delayed feedback helped in experiments; retry-until-correct added nothing; classroom results favour immediate | A |
| Fyfe et al. 2021, *Advances in Methods and Practices in Psychological Science* (abstract read as the preprint) | Across 38 college classes, immediate against feedback delayed by a few days: effect 0.002, interval −0.05 to 0.05; no moderator among 40 was credibly non-zero | A |
| Mullet et al. 2014, *Journal of Applied Research in Memory and Cognition* | Delayed feedback promoted transfer in a university course although students preferred immediate. Taken from the title; no abstract was available | E |
| Kratochwill et al. 2013, *Remedial and Special Education* | Design standards for single-case research, used here for method only: repeated measurement inside one participant can support a causal reading when the design meets stated standards | A |
| Metcalfe et al. 2025 | Interactive focus on learners' own errors beat explicit instruction | A |
| Zheng 2016; Dignath & Büttner 2008 | Self-regulation scaffolds and training improve performance | A |
| Lally et al. 2010 | Habit strength grows with repetition in a consistent context; time to plateau varies widely | A (OBS) |
| Double, Birney & Walker 2018 | Judgements of learning have no overall effect on memory performance | A |
| Tannenbaum & Cerasoli 2013 | Structured debriefs improve later performance (d = 0.67) | A |
| Kellman, Massey & Son 2010 | Short classification trials build pattern fluency | A |
| Low et al. 2021 | Practice under pressure improves performance under pressure (g = 0.67) | A |
| Kulik, Kulik & Bangert-Drowns 1990 | Mastery learning raises achievement | A |
| Barnett & Ceci 2002; Raviv, Lupyan & Green 2022; Brady 2004 | Transfer depends on similarity; variability aids generalisation | A |
| Dunlosky et al. 2013; Donoghue & Hattie 2021 | Practice testing and distributed practice are the best-supported techniques; most studies used surface outcomes | A |
| Soderstrom & Bjork 2015 | Performance during training is a poor guide to learning | A |
| Wilson et al. 2019 | The "85% rule" is derived for machine classifiers; not a human target | A |
| Locke & Latham 2002 | Goal-setting theory summary | A |
| Kluger & DeNisi 1996; Kalyuga et al. 2003; Alfieri et al. 2013; Kirschner, Sweller & Clark 2006; Mathan & Koedinger 2005; Attali 2015; Fyfe & Rittle-Johnson 2016; Dunlosky & Rawson 2012; Klinkenberg et al. 2011; Pelánek 2016 | — | E |

## 3. Measurement

| Source | Finding used | Mark |
| --- | --- | --- |
| Haberman 2008, *Journal of Educational and Behavioral Statistics* | Criteria for when a subscore is worth reporting | A |
| Sinharay 2010, *Journal of Educational Measurement* | Subscores need strict reliability and distinctness; a blend with the total qualifies more often | A |
| Jacobson & Truax 1991 | Reliable-change index: change must exceed measurement error | A |
| Glickman 1999 | Rating estimates that carry their own uncertainty | A |
| Gigerenzer et al. 2007, *Psychological Science in the Public Interest* | Relative figures without the base rate mislead; absolute figures and natural frequencies are understood better | A |
| Nisbett & Wilson 1977; Ericsson & Simon 1980 (limits of reports on one's own thinking); Barnett et al. 2005 (regression to the mean) | — | E |

**Public data checked for measurement use (2026-11-14).** The Lichess open database states that its exports are released under CC0, that each puzzle carries a rating from solving attempts treated as Glicko-2 games, and that rated games carry clock times. Read at database.lichess.org. This confirms the licence statement and the existence of the data; fitness of the puzzles as benchmark items is untested.

## 4. Books in this repository (all EXP)

| Source | Passage used | Mark |
| --- | --- | --- |
| Yusupov, *Boost Your Chess 1* | Six areas; lesson then 12-position test; full credit for the move in some tests; books alone do not guarantee rating gain | B |
| Aagaard, *Excelling at Chess Calculation*, ch. 8–9 | Solve hard and easy exercises; pawn endings and studies; own-game analysis; clocked decision training | B |
| Ramesh, *Improve Your Chess Calculation*, pp. 9–10, 85–87 | Self-check before any reaction; checking and correcting as the best way to improve | B |
| De la Villa, *100 Endgames You Must Know*, introduction | Test before reading; "What would I play here?"; understand why; endings are forgotten and need repetition | B |
| Tisdall, *Improve Your Chess Now* | Stepping stones; a written move list causes "lazy focus" | B |
| Hendriks, *Move First, Think Later* | Mixed unlabelled sets; false combinations; openings worth studying | B |
| Shankland, *Grandmaster Training Camp 1*, pp. 12–13 | Solve in batches before checking; write solutions | B |
| *Bobby Fischer Teaches Chess* | Programmed instruction: teach, require an answer, show it | B |
| Volokitin & Grabinsky, *Perfect Your Chess* | Tactics as daily practice; no scoring system; five to six positions a day | B |

## 5. Searched and not found

- A peer-reviewed controlled trial of any chess training method with rating as the outcome.
- A study of spaced repetition for chess openings.
- A published version of the field experiment one training vendor cites for its personalised puzzles.

## 6. Known problems in existing project sources

Found in the 2026-11-13 [source audit](SOURCE_AUDIT.md). Dispositions are recorded in the [catalog](PEDAGOGICAL_RULES_CATALOG.md), [errata](VALIDATION_ERRATA.md) and [rule source index](RULE_SOURCE_INDEX.md); the extractions and reports themselves are preserved unchanged:

- Eight of thirty video sources are wrong or missing, and named constructs attributed to videos do not occur in their captions. Twenty-four of forty-one catalog rows cite a video.
- The endgame anchor for rook-pawn key squares was wrong (tablebase: b6 draws; b7 and b8 win). Corrected in the catalog.
- Four extractions were cut off before the end of the book.
- Numeric thresholds in the catalog and reports have no source.
- The literature report attributes at least four claims to books that do not make them.
