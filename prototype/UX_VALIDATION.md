# UX validation: consistency, eye comfort and learning psychology

Prototype-only review, 2026-10-25. It checks every screen of `prototype/` against measurable criteria, and checks the design against published research on learning and visual ergonomics. Where the research is thin, mixed, or only a lab finding, this document says so. Nothing here claims that chess2gm produces a measured learning or comfort effect. That would need studies with players.

## 1. What was checked

An automated audit (Playwright, Chromium) captured 72 screens: 18 states, both themes, at 1440×900 and 390×844, with reduced motion on. The states are:

- First run, Today, the start dialog, Summary, Progress, Games, Drills and Settings.
- The workbench at the start position, inside a line, at the confirm sheet, at self-check, at pinpoint and in sparring.
- After the §5 decisions: the start dialog (with the step-up card in Guided), the Summary sample, Progress in Guided (calibration and reviews), and a review receipt.

Visually hidden screen-reader text is excluded from the contrast results. One "unnamed" control the probe reported, the Games username field, is a false positive: it is named by its `<label for>`.

For every visible text element it recorded:

- the effective contrast against the blended background, with ancestor opacity included;
- the size and weight;
- for every control, the hit-target size and the accessible name.

The scripts are kept in the session scratchpad; the design-token checks stay in `scripts/contrast.mjs`.

| Check | Before | After |
|---|---|---|
| Page errors, horizontal overflow | none | none |
| Text below WCAG contrast (4.5:1, or 3:1 for large text) | 6 cases: move numbers inside highlighted move tokens (lowest 1.99:1 in light theme) and the verdict glyph on the amber token (4.04:1) | 0 (see §2) |
| Text smaller than 12 px | 42 kinds (eyebrows 11 px, verdict labels 11.5 px, chips, week letters, a 9 px counter) | 0 |
| Declared font sizes | 23 different values | 9-step scale: 12 · 13 · 14 · 15 · 17 · 20 · 22 · 28 · 34 (plus display headings) |
| Border radii | 17 different values | 4 tokens (`--r-1` 6, `--r-2` 10, `--r-3` 14, `--r-4` 18), plus round, pill and 1–4 px bar ends |
| Uppercase mono labels | 3 sizes, 3 letter-spacings | one style; later replaced by sentence-case 13 px labels (owner, 2026-10-25) |
| Keyboard stops on Progress | 46 (every result dot was focusable) | 0. The dots are a list with text for screen readers. |
| Targets below 24×24 px (WCAG 2.2 SC 2.5.8) | disclosure toggles 19–20 px high, 22 px logo on phones | 32 px minimum |
| Primary text contrast in dark theme | 15.9:1 | 14.5:1. A new ceiling check keeps it at 15:1 or below. |

Also fixed:

- **Receipt layout.** The receipt drew a focus ring around itself, and its text touched the panel edge.
- **Light-theme `--ink-3` and `--you-ink`.** Both were darkened, because tinted panels pushed them close to the limit. `--ink-3` is now 5.3:1 or better on every surface.
- **Light-theme status colours.** On a review receipt, which sits on the room background rather than a panel, `--warn` and `--ok` measured 4.26:1 and 4.11:1. `--ok`, `--warn` and `--error` were darkened, and `scripts/contrast.mjs` now checks them on the room background too.
- **Pinpointed move in the light theme.** Its move number was dark on chalk blue (2.4:1); it now inherits the token's white text.

## 2. Eye comfort

The evidence here is weaker than design blogs suggest. The design follows what is supported and labels the rest as convention.

- **Polarity.** Dark text on a light background produced better proofreading and acuity than light-on-dark in lab studies (Buchner, Mayr & Brandt 2009; Piepenbrock et al. 2013, 2014). The authors attribute this to higher display luminance and smaller pupils.
  - Studies of dark mode in dim rooms are mixed, and specific evidence on astigmatism and "halation" is limited.
  - **Decision:** the theme default stays *System*, so the device preference wins, and the light theme is a full equal, not an afterthought.
  - The dark theme is a choice for dim rooms, not a health claim.
- **No pure white on near-black.** Material's dark-theme guidance uses about 87% white for high-emphasis text and avoids #FFFFFF, which it says can appear to bleed into dark backgrounds. That is a design convention, not a clinical finding.
  - `--ink` moved from #ece8e0 to #e4e0d8, so the ratio is 14.5:1, close to that convention and still far above WCAG AAA (7:1).
  - The board stays the brightest object on screen. That is the design intent ("the board in the light").
- **Minimum text size.** No text is smaller than 12 px. Body text is 14–15 px, and the coaching text the player reads during sessions is 15–17 px.
- **Breaks.** The American Academy of Ophthalmology attributes digital eye strain to how screens are used, not to blue light. Its advice is about breaks: every 20 minutes, look about 20 feet away for 20 seconds.
  - **New:** after 20 minutes at the board, the receipt shows one quiet line. It says to rest your eyes on something across the room for about 20 seconds before the next position.
  - It never appears mid-position. Interrupting a calculation would wipe what the player is holding in working memory (see §3, Robbins et al. 1996).
  - It can be switched off in Settings → Comfort → Eye breaks.
- **Not claimed:** blue-light filters, "warm" palettes reducing fatigue, or any fixed number of minutes before strain. The AAO says blue-light filters are no better than neutral ones.

## 3. Learning psychology: what supports the design, and the gaps

Strength key: **Strong** means meta-analyses or many replications. **Moderate** means replicated lab findings with known moderators. **Mixed** means findings conflict, or the effect depends on task and learner. **Chess-specific** means studied with chess players. These are reasons for the design, not evidence that chess2gm works.

| Principle | Evidence | Where chess2gm uses it | Status |
|---|---|---|---|
| Retrieval and generation beat re-reading | Strong. Roediger & Karpicke 2006: testing beat restudy at 2 days and 1 week, while restudy raised students' confidence. | The player builds lines before seeing anything. The receipt comes last. | In place |
| Desirable difficulty | Moderate (Bjork). The fixed board keeps the effort on mental simulation, not on moving pieces. | The pieces never move during analysis. | In place. Whether this improves over-the-board play is untested. |
| Working memory in chess is visuospatial and executive | Chess-specific (Robbins et al. 1996): blocking the visuospatial or executive components hurt chess tasks; blocking articulation barely did. | The board is the input surface, with notation as a record rather than a requirement. Figurine notation is the default. No interruptions mid-calculation. | In place |
| Einstellung: a first good idea blocks a better one | Chess-specific (Bilalić, McLeod & Gobet 2008; Sheridan & Reingold 2013). Experts said they were looking for alternatives while their eyes stayed on the first solution. | The one-line reminder in Guided and Standard. Task copy invites a second first move. The film shows a player rejecting the obvious move. | In place. The reminder trigger is uncalibrated (REQ text). |
| Stronger players compare candidates, not depth | Chess-specific (de Groot): stronger players did not search deeper. They had better patterns and tried to prove their choice. | "Your lines" lists candidates side by side. "Play this" makes the comparison explicit. | In place |
| Assistance dilemma: give help late and in steps | Moderate and open (Koedinger & Aleven 2007). Productive failure: problem solving before instruction helped conceptual learning in a meta-analysis (Sinha & Kapur 2021). | Self-check without location, then pinpoint, then a stronger hint, then the solution. Receipt last. | In place. It matches the product invariant. |
| Fading scaffolds as expertise grows | Moderate (expertise reversal: Kalyuga et al. 2003; fading: Renkl & Atkinson 2003). Help that suits novices can hinder experts. | Guided → Standard → Strict OTB. | **Gap:** fading is manual. **Proposal:** suggest moving up a mode after a run of sound first attempts. Owner decision. |
| Feedback timing | Mixed (Shute 2008). Immediate feedback tends to help procedures and struggling learners; delayed feedback can help concepts and stronger learners. | Guided gives immediate legality and checkpoints. Strict delays everything until submit. | In place. Mode choice covers both. |
| Hypercorrection: confident errors get corrected more | Moderate, lab finding (Butterfield & Metcalfe 2001; reviewed by Metcalfe 2017). The surprise draws attention to the feedback. Transfer to classrooms is less studied. | Verdicts are recorded per line, but there was no "how sure" signal. | **New, as a proposal:** an optional *How sure are you?* (Sure / Fairly sure / Not sure) on the confirm sheet. It is stored with that attempt, and the receipt reflects it back. It never blocks Submit. |
| Overconfidence and calibration | Moderate (Dunlosky & Rawson; Koriat 2012): overconfident learners stop studying too early. | The confidence tap creates the data. | **Gap:** no calibration view yet. **Proposal:** a "sure vs held up" chart on Progress. |
| Interleaving and no category labels | Moderate (Brunmair & Richter 2019, g ≈ 0.42; strongest when categories look alike). | "No themes, no hints" on Today. The kind of position is revealed only after finishing. | In place |
| Spacing | Strong (Cepeda et al. 2006): longer gaps help longer retention. | Repeats exist and are tracked apart from first exposures. | **Gap:** the repeat schedule is undefined in the prototype. |
| Rewards and streaks | Strong but disputed (Deci, Koestner & Ryan 1999): expected tangible rewards reduced intrinsic motivation. Self-determination theory: autonomy and competence predict enjoyment (Ryan, Rigby & Przybylski 2006). | No streaks or badges. Mode choice (autonomy). Progress shows competence over time. | In place |
| Deliberate practice | Chess-specific (Charness et al. 2005: serious solo study was the strongest activity predictor). Reanalyses: practice explains a large share but not all of skill. | Daily solo calculation sessions. | Consistent. **No claim of ratings or titles.** |

**Claims the product must not make.** Chess training's "far transfer" to general cognition or school results is weak, and it shrinks as study quality improves (Sala & Gobet 2017). The product should stay silent on it.

**Note on `researches/`.** The earlier reports in that folder were reviewed as reference only. Some of their claims were not found in primary sources and should not be repeated, for example:

- that halation causes "ciliary muscle micro-spasms within 15 minutes";
- "cortisol spikes" from red;
- the exact Elo drop attributed to the Einstellung effect.

The underlying Einstellung and working-memory studies are real and are cited above from their primary sources.

## 4. Copy and tone

A sweep of user-facing strings found no shaming language:

- Faults are named ("Missed a stalemate defence after promotion"), never "wrong" or "blunder".
- The self-check says "Something in your analysis doesn't hold".
- Sound "never signals right or wrong", and Today says "No streaks — rest days count as training."

The new calibration lines follow the same rule. They describe the attempt, not the person.

## 5. Decisions applied (owner, 2026-10-25)

The owner approved the first four proposals and the eye-break default. Usability sessions with 5–8 serious improvers remain the next real validation. The thresholds below are prototype choices, not calibrated values. They live in one place: `js/learning.js`.

| Decision | Where | States and flow |
|---|---|---|
| **Confidence stays optional** | Workbench confirm sheet; the Strict OTB film in the start dialog shows it once | Unanswered (default) or one of Sure / Fairly sure / Not sure. Tapping again clears it. Submit never waits for it. The answer is stored with that attempt. The receipt reflects it back in one line, and the Summary shows "You said: …" under Attempt 1. |
| **Eye breaks on by default** | Receipt, before "Next position"; Settings → Comfort | Shown only after 20 minutes since the session start or the last break. Never shown during a position. Pressing "Next position" after a reminder restarts the 20 minutes. It can be switched off. |
| **Calibration on Progress** | Progress, per mode: the "Sure vs. held" card under "By kind" | Fewer than 10 answers: a progress bar ("6 / 10 answers") and no percentages. From 10 answers: one row per level ("4 of 15 held") and a single plain note. The note says confidence tracks results, or that being sure often didn't hold, or that it's still unclear. The question's optional status is always stated. |
| **Mode step-up suggestion** | Start dialog (under the mode options) and Summary | Appears when 6 of the last 8 first attempts in the current mode held, and only below Strict OTB. In the start dialog, "Use Standard" selects it for this session, switches the film to Standard and confirms inline; on the Summary it sets the default for the next session. It never changes mode mid-session: the card is hidden on Resume. "Not now" hides it until 8 more positions in that mode. Choosing a mode by hand clears the confirmation. |
| **Spaced review** | Today rows, the workbench context and receipt, Summary "Coming back", and Progress "Reviews · all modes" | A first attempt that doesn't hold comes back after 1, 3, 7 and 21 days. A review that holds moves to the next gap; one that doesn't starts again. After the last gap the position leaves the list. Reviews are always fresh attempts, stay veiled on Today ("Review · First tried yesterday, didn't hold"), and are never counted as first exposures. At most one review joins a session of four. Due reviews beyond that wait as "Waiting for a session" rather than being shown as overdue. |

**Also changed for consistency.**

- Today's rows and the workbench header no longer show a category such as "Rook endgame" or "Composed endgame" before the position is finished. That contradicted "no hints about what kind of position it is" and the interleaving rationale in §3.
- The provenance still appears with the source on the receipt and in the Summary.

**Open, needing owner input.**

- **Review cap.** One review per session keeps new positions dominant, but a backlog builds after a bad week (the fixture shows 7 waiting). Options: a cap of 2 of 4, or an optional review-only block.
- **Stepping down.** The suggestion only goes up a mode. A step-down suggestion after a poor run could feel punitive. I recommend leaving it to the player.

## Sources

- Roediger & Karpicke (2006), *Psychological Science* — [PDF](https://psychology.ecu.edu/wp-content/pv-uploads/sites/216/2019/03/Roediger-Karpicke-2006.pdf)
- Butterfield & Metcalfe (2001); review of hypercorrection — [PMC4036076](https://pmc.ncbi.nlm.nih.gov/articles/PMC4036076)
- Koedinger & Aleven (2007), *Educational Psychology Review* — [doi:10.1007/s10648-007-9049-0](https://link.springer.com/doi/10.1007/s10648-007-9049-0)
- Expertise reversal — [overview](https://en.wikipedia.org/wiki/Expertise_reversal_effect); fading review — [PDF](https://opus.bibliothek.uni-augsburg.de/opus4/files/118925/118925.pdf)
- Brunmair & Richter (2019), *Psychological Bulletin* — [manuscript](https://www.psychologie.uni-wuerzburg.de/fileadmin/06020400/2019/Brunmair_Richter_in_press__2019_META-ANALYSIS_OF_INTERLEAVED_LEARNING.pdf)
- Piepenbrock, Mayr & Buchner (2013, 2014), *Ergonomics* — [record](https://documentacion.fundacionmapfre.org/documentacion/bib/143702.do); [dissertation](https://docserv.uni-duesseldorf.de/servlets/DerivateServlet/Derivate-31413); [luminance account](https://madoc.bib.uni-mannheim.de/26118/)
- Charness et al. (2005); Burgoyne et al. (2019) reanalysis — [PDF](https://englelab.gatech.edu/articles/2019/Burgoyne_et_al_2019_AJP.pdf)
- Chabris & Hearst (2003) and Gobet's reply — [PDF](https://bura.brunel.ac.uk/bitstream/2438/1391/1/Chabris_Hearst_Reply.pdf)
- Bilalić, McLeod & Gobet (2008); Sheridan & Reingold (2013) — [PMC3790829](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC3790829/)
- Robbins et al. (1996), *Memory & Cognition* — [doi:10.3758/BF03197274](https://link.springer.com/article/10.3758/BF03197274)
- de Groot, *Thought and Choice in Chess* — [text](https://dn721804.ca.archive.org/0/items/adriaan_d._de_groot_-_thought_and_choice_in_chess_2nd_ed._1978/adriaan_d._de_groot_-_thought_and_choice_in_chess_%282nd_ed._1978%29_text.pdf)
- Shute (2008), *Review of Educational Research* — [doi:10.3102/0034654307313795](https://journals.sagepub.com/doi/10.3102/0034654307313795)
- Sinha & Kapur (2021), productive failure — [summary](https://www.weforum.org/stories/2021/09/students-who-productively-fail-learn-more/)
- Koriat (2012) on calibration — [PDF](https://newiipdm.haifa.ac.il/wp-content/uploads/2015/05/2012-Koriat-LI.pdf)
- Cepeda et al. (2006), *Psychological Bulletin* — [PDF](https://www.evullab.org/pdf/CepedaPashlerVulWixtedRohrer-PB-2006.pdf)
- Deci, Koestner & Ryan (1999) — [PDF](https://depts.washington.edu/techdocs/papers/deciExtrinsicRewardsAndIntrinsicMotivation99.pdf)
- Ryan, Rigby & Przybylski (2006) — [PDF](https://www.rochester.edu/warner/lida/wp-content/uploads/2022/11/02bfe513dd59366750000000.pdf)
- Sala & Gobet (2017), far transfer — [PMC5724589](https://pmc.ncbi.nlm.nih.gov/articles/PMC5724589)
- American Academy of Ophthalmology, screen time and eye strain — [news release](https://aao.org/newsroom/news-releases/detail/protect-your-eyes-from-too-much-screen-time)
- Material Design dark theme (87% emphasis, avoid #FFFFFF) — [codelab](https://codelabs.developers.google.com/codelabs/design-material-darktheme/)
- WCAG 2.2 SC 2.5.8 Target Size (Minimum) — [Understanding](https://w3c.github.io/wcag/understanding/target-size-minimum)
