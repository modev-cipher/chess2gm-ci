# Learning-logic review of the training loop

Reviewed 2026-10-25, in the prototype session. Read-only for code and docs: this file is the only output.

**Status, 2026-10-26:** the owner approved the recommendations, with clarifications, and answered four follow-up questions. They are recorded in [docs/PRODUCT_DECISIONS.md](../docs/PRODUCT_DECISIONS.md) and reflected in the prototype (see README, "Learning loop"). Thresholds, intervals and the skill model stay provisional (docs OQ-13).

**Method.** Each idea was first judged on whether it is correct for chess, learning science, motivation, statistics and UX. Only then was it compared with `docs/PRODUCT_DECISIONS.md`, `docs/TRAINING_INTELLIGENCE_REVIEW.md` and the prototype. Where they disagree, this review says which is right.

**Evidence levels used below.**

- **Trainer**: the project's own book extractions in `books-extractors/`. The PDFs themselves were not re-read.
- **Research**: peer-reviewed findings. Most were checked through the abstract or secondary summaries, not the full text, so each is marked as one of:
  - *abstract*;
  - *secondary*;
  - *full text*, not used anywhere in this review.
- **Reasoning**: an argument from statistics or chess logic, with no study behind it.

None of the research tests chess2gm itself. Nothing here proves a cognitive effect of the app.

---

## 1. Verdict

The loop's backbone is sound and better grounded than most chess trainers:

1. You calculate first.
2. Attempt 1 is kept exactly as submitted.
3. You get a self-check before any help.
4. Help becomes stronger only when you ask for it or retries run out.
5. The full explanation comes only after the position is resolved.
6. Positions are mixed, with nothing telling you what kind they are.
7. Assistance fades from Guided to Standard to Strict.

Each of these has support from both trainers and research.

The weak points are in what happens **after** a position:

- Reviews stop at 21 days.
- Positions that held are never revisited, not even must-know endgames.
- There is no check that skill carries over to new positions.
- The player can't set a target.
- Progress numbers aren't adjusted for how hard the positions were.
- Percentages are built from samples too small to mean much.

These limit "continuous learning toward a target" more than anything in the capture or feedback stages.

---

## 2. Stage by stage

| Stage | Idea | Verdict | Why (evidence) | Recommendation | Owner decision? |
|---|---|---|---|---|---|
| Daily selection | Mix needs, revisits and broad coverage | **Correct** | Mixed practice of hard-to-tell-apart problem types helps later performance. Interleaving meta-analysis g = 0.42, with the largest benefit for similar, easily confused categories (Brunmair & Richter 2019, *abstract*). Random practice looks worse during training but is retained better (Shea & Morgan 1979, *abstract*). Hendriks: themed sets inflate results because the reader knows a trick exists (*trainer*). | Keep. The mix must also contain positions **without** a winning trick: equal positions, quiet best moves, and "false combinations" whose obvious sacrifice fails. All current fixtures have a clear winning or saving idea, which teaches "there is always something". | No |
| Daily selection | Hide positions until played; no type labels | **Correct** | Hendriks: mixed, clue-free presentation; "random puzzling" from real games (*trainer*). *Perfect Your Chess* diagrams show only who is to move (*trainer*). | Keep. Labelling a revisit "Review" is acceptable: a player may recognise the position anyway, and the label is honest. | No |
| Today / start | The player picks the assistance mode and a step-up is only suggested | **Correct** | Self-determination: perceived autonomy and competence predicted enjoyment and continued play (Ryan, Rigby & Przybylski 2006, *abstract*). The owner rule "recommend, never change silently" fits this. | Keep. | No |
| Today / start | Step up after 6 of the last 8 held | **Plausible but statistically weak** | 75% matches Yusupov's "good" band (about 68–75% of points) for moving on (*trainer*). But 6 of 8 has a 95% Wilson interval of about 41%–93% (*reasoning*), so a lucky run triggers it. | Keep 75% as the bar, but require at least 12–16 first exposures, or a check that the success rate is credibly above 60%. Because it is only a suggestion, a false positive costs little. | Threshold: yes |
| Capture | Three modes as fading support (Guided → Standard → Strict) | **Correct and well supported** | *Bobby Fischer Teaches Chess* removes visual prompts step by step and lets experienced readers skip ahead with a fallback (*trainer*). Help that is too frequent can hurt learning once it is withdrawn (Salmoni, Schmidt & Walter 1984, *secondary*). Support that helps novices can hurt experts (Sweller, Ayres, Kalyuga & Chandler 2003, *abstract*). *Perfect Your Chess* lets weaker solvers move pieces on a real board (*trainer*). | Keep. Treat the mode as the player's **level**, not something chosen per task (see open question 3). | No |
| Capture | No required number of candidates; reminder only when there is a single line | **Correct** | Tisdall: a single exploratory line first is natural. Listing candidates is for when the line fails, calculation stalls, the position branches widely, or as a final check before moving (*trainer*). Hendriks: no pre-move checklist (*trainer*). Aagaard does recommend a candidate scan, but as a habit, not a rule enforced by count (*trainer*). The one-line reminder matches Tisdall's final inventory. | Keep. Do not score how many candidates a player enters (see the rubric). | No |
| Capture | Optional "How sure are you?" before submitting | **Useful, with a known risk** | Errors made with high confidence are corrected more often after feedback (Butterfield & Metcalfe 2001, *secondary*). Overconfidence leads to studying too little (Dunlosky & Rawson 2012, *secondary*). **Risk:** asking for confidence ratings can lower performance on hard reasoning items (Double & Birney 2019, *abstract*). | Keep it optional. Log whether it was answered so its effect on held rates can be measured. Use the answer: on a confident miss, make that the first line of the receipt. | Measurement: yes |
| Submit → self-check | Attempt 1 is immutable and counts toward progress | **Correct** | The first attempt on an unseen position is the only clean measure of independent calculation. Later attempts mix in hints and memory (*reasoning*). Performance during practice is a poor guide to learning (Soderstrom & Bjork 2015, *abstract*). | Keep. | No |
| Self-check → pinpoint → sparring | Try first, get help later, and the full answer only after resolution | **Correct, with a known failure mode** | Failed retrieval attempts followed by the answer improve learning (Kornell, Hays & Bjork 2009, *abstract*, cited by the earlier review). Problem-solving before instruction helps when learners have some prior knowledge and the problem is challenging but not impossible (Sinha & Kapur 2021, *secondary*). Help that is too frequent breeds dependence (guidance hypothesis, *secondary*). | Keep the limited retry offer: for a position far above the player's level, struggling stops being productive. Track how often pinpoint is reached as a signal that difficulty is too high. | No |
| Receipt | Coach phrased only from checked facts; no diagnosis of the player's mind | **Correct** | Hendriks: never blame "tunnel vision", "greed" or "fear". Every criticism needs a concrete refutation line, and no generic self-help advice (*trainer*). | Keep. Generic tips should only appear when tied to this position. The "checks, captures, threats" tip now appears only when the missed move is a check or capture, which meets that bar. | No |
| Receipt | Rubric: decision 4, depth 3, evaluation 2, plus a required-side-lines slot | **Corrected (see §5.2)** | Yusupov's tests give points for the root move, for the opponent's critical defences, and partial credit for omitted sub-lines (*trainer*). Dvoretsky, Aagaard and Tisdall identify the opponent's hidden resources as the main error source (*trainer*). Counting candidates rewarded padding. Merely *entering* the best move proves neither verification nor understanding. | The fourth slot now scores only side lines the position authors, matched move for move including the answer. Otherwise it is "not assessed" and the base drops to 9, not 0. Weights still need authoring per position. | Yes |
| Summary | Coach note with a small-sample caveat | **Correct** | Hendriks: do not read form or psychology into results that fall within normal variance (*trainer*). | Keep. | No |
| Spaced review | Missed positions return after 1, 3, 7 and 21 days, then stop | **Partly valid** | Spacing improves retention, and the best gap grows with how long you need to remember (Cepeda et al. 2008, *abstract*). Expanding gaps are not clearly better than equal gaps. What matters most is delaying the first test (Karpicke & Roediger 2007, *abstract*), though replications are mixed. The 1-day first gap is fine. **Stopping at 21 days** gives no maintenance for months-long retention. | After the fourth hold, keep the position in a low-frequency maintenance pool (about 60 and 120 days) instead of marking it done. | Gaps: yes |
| Spaced review | Only positions that **didn't** hold are reviewed | **Incomplete** | Hendriks: rehearse high-value verdict positions (Lolli, Stamma, basic fortresses) periodically so they can be played without errors (*trainer*). Must-know endgames like Lucena are knowledge to maintain, not just mistakes to fix. | Add a second review type for must-know positions that held, at long gaps. | Yes |
| Progress | Held % on first exposures, per mode | **Correct backbone, missing a difficulty adjustment** | First exposures are unseen positions, so they are the closest thing the app has to a transfer measure (Soderstrom & Bjork; Pan & Rickard 2018, *abstract*). But as selection adapts, harder positions lower the rate without any loss of skill (*reasoning*). | Add a difficulty-aware skill estimate (an Elo- or Glicko-style rating on positions), shown as a trend with an uncertainty band. Keep held % as the plain-language view. | Yes |
| Progress | Weekly trend; weeks under 5 positions outlined | **Correct** | Small-sample noise (*reasoning*; Hendriks on variance, *trainer*). | Keep. The cut-off of 5 is a prototype choice. | No |
| Progress | "Sure vs. held" from 10 answers in total | **Too small per row** | 10 answers split across three confidence levels can leave 1–2 in a row, so its percentage is meaningless (*reasoning*). | Require about 5 answers per confidence level before showing that row's percentage. | Threshold: yes |
| Drills | Formats such as next move, find the win, resource hunt, question, 3·6·9 | **Correct as separate tracks** | Telling the player the goal changes the task. *Perfect Your Chess* keeps "make a move" and "find the win" apart (*trainer*). Pooling a one-move drill with full calculation in one held % mixes different tasks (*reasoning*). | Track each drill separately on Progress. The drill screen already says so, but Progress doesn't have the tracks yet. | No |
| Games | Your own decisions, before your move, without labels; "your thinking first" | **Correct** | Hendriks: log candidates before using the engine; harvest your own games; mix good moves with misses (*trainer*). Individualised practice matters (2021 chess study cited in Hambrick commentary, *secondary*). | Keep. Personal positions are the most valuable source for reaching a real-game target. | No |
| Comfort | Eye-break reminder (20-20-20) | **Evidence mixed** | A before-and-after study with no control group found fewer symptoms only while reminders ran (Talens-Estarelles et al. 2023, *abstract*). Another study found no support for the rule (Johnson & Rosenfield 2023, *secondary*). | Keep as a comfort option and make no health claim. The current copy makes none. | Default-on is already decided |
| Whole product | "Better brain" or general cognitive claims | **Must not be made** | Chess training shows little far transfer in well-controlled studies (Sala & Gobet 2017, *abstract*). Deliberate practice explains about a third of the variation in chess skill (Hambrick et al. 2014, *secondary*). Serious solo study was the strongest predictor (Charness et al. 2005, *secondary*). | Promise better chess calculation practice, never cognitive gains or guaranteed rating points. | No |

---

## 3. The five open questions

**1. Reviews repeat the same position: is that calculation or recall?**
Both, and they need different jobs:

- **Repeating the exact position** builds recall of patterns and must-know positions. Pattern-recognition theories of chess skill (Gobet & Simon's template theory, *abstract*) and Hendriks's verdict rehearsal support this. A hold on a repeat is evidence of **retention**, not calculation.
- **Calculation transfer** is tested on a **related unseen position** with the same motif or fault family. Transfer from practice tests to new material is real but smaller than repeating the same material (Pan & Rickard 2018, *secondary*).

Recommendation: keep exact repeats for retention, and add "related-position" reviews scored as transfer. Report the two separately.

**2. Are the gaps and thresholds defensible?**

- 1/3/7/21 days: the first gap is fine. Expanding versus equal gaps is unsettled. The missing piece is long maintenance gaps.
- Step-up at 6 of 8: the 75% bar is defensible from Yusupov, but 8 positions is too few.
- 10 confidence answers: too few per row.
- Under 5 positions per week: a reasonable display rule.

None of these are validated for chess2gm. Each should be versioned and logged so it can be tuned.

**3. Should drills use the assistance modes?**
Yes, but without asking every time:

- Mode measures how much scaffolding **the player** needs (fading, guidance hypothesis, expertise reversal). That does not change with the drill.
- Fixing one mode for all drills would overload weaker players in Strict, or keep crutches on stronger players in Guided.
- The annoyance is a UX problem, not a learning problem.

Recommendation: drills start in one click with the player's current mode, shown as a small chip that can be changed. Ask only when a drill excludes that mode, as the evaluation-bar drill excludes Strict.

**4. Is the rubric valid?**
Partly; corrected in §5.2. Held/not held should stay the primary progress signal because it is the most reliable.

**5. What's missing for long-term improvement toward a target?** Ranked by expected impact:

1. **A target the player sets.** Specific, challenging goals plus feedback raise performance (Locke & Latham 2002, *abstract*). Today there is no target anywhere. Proposal:
   - an optional goal, such as "Strict OTB, 70% held" or "1900 classical";
   - progress shown against it;
   - no streaks or penalties, because autonomy matters (SDT).
2. **Difficulty-aware skill estimate**, so harder sessions don't look like decline.
3. **Transfer reviews** on related unseen positions.
4. **Real-game link.** For the fault families found in training, show whether they become rarer in imported games over time, with a small-sample caveat (Hendriks on variance).
5. **Maintenance reviews** for must-know positions, and longer gaps after 21 days.
6. **Content balance.** Include quiet, equal and false-combination positions, so "there's always a trick" isn't learned.
7. **Measurement plan.** For each threshold and prompt (confidence, reminder, gaps), log version, exposure and outcome so effects can be estimated instead of assumed.

---

## 4. Corrections to my own earlier fixes

- **"Key move considered"** (fixed earlier today) was better than counting candidates, but it gave credit for entering a move without verifying it. Replaced in §5.2.
- **The "pays off" removal** in the session note stays removed. That text claimed an effect. Advising a final check of the opponent's best reply is trainer practice (Tisdall's final inventory) and remains in the Progress calibration note as advice, not a claimed effect.
- **The "quiet move" sentence** was removed earlier because classifying moves from notation alone mislabels moves that threaten something, such as Saavedra's c7.

---

## 5. Follow-up: four concerns, evaluated independently

### 5.1 Is "no checks, captures or promotions pending" a sufficient stopping rule?

**No. The concern is correct, and the rule was neither sufficient nor necessary.**

- *Not sufficient.* Quiet moves decide many lines:
  - Ramesh lists stopping after an attractive idea without checking the best defence, and getting stuck when the continuation is a quiet move (*trainer*).
  - Yusupov's critical defensive branches include quiet moves, intermediate checks and opposition (*trainer*).
  - *Perfect Your Chess* builds in "creeping" quiet moves (*trainer*).
  - In Saavedra, the defence is a stalemate trick, not a capture.
- *Not necessary.* A line can end with a capture still possible when the result is already clear, for example a forced mate or overwhelming material.

The useful criterion is that the final position can be judged reliably.

**Correction made:** the "What did I miss?" answer now names the move the critical line continues with at the point where the player stopped, for example "goes on with 2.Kb5". That is concrete, as Hendriks asks. The rule now reads: "A line is finished when you can judge the result: no check, capture, threat or quiet defence left for either side changes it."

### 5.2 Should simply considering the best move earn credit?

**No. The concern is correct.** Entering a move proves neither that it was checked nor that it was understood. The player may even have rejected it for a wrong reason, which is an evaluation error, not a strength. The grading spec already says candidate coverage means *required applicable items* (`GRADING_AND_TELEMETRY.md`), and unknown or optional evidence must not count as failure.

**Correction made:**

- The slot is now "Required side lines".
- It scores only side lines the position authors, matched move for move in the player's tree, including the answer to the opponent's resource.
- When none are authored, it shows "None set for this position" and the base is out of 9.
- No current fixture authors one, so authoring them belongs to rubric work (T-010/T-011).

### 5.3 Track repeats separately instead of excluding them?

**Yes. The concern is correct.**

- Excluding repeats from the first-exposure rate is right, because memory inflates them.
- Hiding repeats discards the retention signal that spaced review exists to produce.

**Correction made:** the Reviews card now shows "Positions you'd seen before held 6 of 16", labelled as kept apart from first exposures. Both measures are shown and never pooled.

### 5.4 Is the 5-position cut-off statistically defensible?

**No, as a statistical rule. Yes, as an honest display heuristic. The concern is correct to ask for it to stay provisional.**

- 95% Wilson intervals stay wide well past 5 (*reasoning*):
  - 3 of 5 gives about 23–88%;
  - 6 of 10 gives about 31–83%.
- No fixed count makes a weekly percentage reliable. The cut-off only flags the worst cases.

**Correction made:**

- The threshold now lives in `js/learning.js` as `FEW_POSITIONS`, beside the other thresholds that file already labels as uncalibrated prototype choices.
- Today and Progress both read it from there.
- The UI keeps the counts visible.

The proper fix is the difficulty-aware estimate with an uncertainty band (§3, item 2), which replaces the cut-off rather than tuning it.

## 6. Sources

**Project extractions** (read in this review; source PDFs not re-read):

- `hendriks_design_and_coaching_rules.md`
- `pedagogical_rule_specifications_gm_jonathan_tisdall.md`
- `pedagogical_rule_specifications_gm_jacob_aagaard.md`
- `yusupov_pedagogical_specifications_comp_2_comp_5.md`
- `perfect_your_chess_drill_mode_specifications.md`
- `skinnerian_mechanics_state_audit_extraction.md`

**Research** (checked via abstract or secondary summary as marked above):

- Brunmair & Richter (2019), [interleaving meta-analysis](https://www.psychologie.uni-wuerzburg.de/fileadmin/06020400/2019/Brunmair_Richter_in_press__2019_META-ANALYSIS_OF_INTERLEAVED_LEARNING.pdf)
- Butterfield & Metcalfe (2001), hypercorrection, via [Metcalfe review](https://pmc.ncbi.nlm.nih.gov/articles/PMC4036076)
- Cepeda et al. (2008), [temporal ridgeline](https://digitalcommons.usf.edu/psy_facpub/1766/)
- Charness et al. (2005), deliberate practice in chess, via [Burgoyne et al. 2019](https://englelab.gatech.edu/articles/2019/Burgoyne_et_al_2019_AJP.pdf)
- Double & Birney (2019), [confidence-rating reactivity](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC6557865/)
- Dunlosky & Rawson (2012), overconfidence, via [Koriat 2012 commentary](https://newiipdm.haifa.ac.il/wp-content/uploads/2015/05/2012-Koriat-LI.pdf)
- Gobet (1997), [template theory and search](https://dc2.philarchive.org/rec/GOBAPT)
- Hambrick et al. (2014), [Facing facts about deliberate practice](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4101876/)
- Johnson & Rosenfield (2023), via [news summary](https://glance.eyesoneyecare.com/stories/2023-01-25/20-20-20-rule-may-not-actually-help-digital-eye-strain/)
- Karpicke & Roediger (2007), [expanding vs. equal retrieval](https://profiles.wustl.edu/en/publications/expanding-retrieval-practice-promotes-short-term-retention-but-eq/)
- Locke & Latham (2002), [goal-setting theory](https://goal-lab.psych.umn.edu/orgpsych/2020/readings/5.%20Motivation/Locke%20&%20Latham%20(2002).pdf)
- Pan & Rickard (2018), transfer of test-enhanced learning, [notes](https://notes.andymatuschak.org/zC1oBp6yE72b7YHzaJZmjXf)
- Ryan, Rigby & Przybylski (2006), [motivational pull of video games](https://acuresearchbank.acu.edu.au/item/8q128/the-motivational-pull-of-video-games-a-self-determination-theory-approach)
- Sala & Gobet (2017), [Does far transfer exist?](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC5724589/)
- Salmoni, Schmidt & Walter (1984), guidance hypothesis, via [later reviews](https://pmc.ncbi.nlm.nih.gov/articles/PMC1780106)
- Shea & Morgan (1979), [contextual interference](https://Www.Gwern.net/doc/psychology/spaced-repetition/1979-shea.pdf)
- Sinha & Kapur (2021), productive failure, DOI 10.3102/00346543211019105, via [summary](https://evidencebasedliving.human.cornell.edu/blog/to-better-learn-students-must-first-fail)
- Soderstrom & Bjork (2015), [Learning versus performance](https://pubmed.ncbi.nlm.nih.gov/25910388/)
- Sweller, Ayres, Kalyuga & Chandler (2003), [expertise reversal](https://ro.uow.edu.au/edupapers/136)
- Talens-Estarelles et al. (2023), [20-20-20 rule](https://research.aston.ac.uk/en/publications/the-effects-of-breaks-on-digital-eye-strain-dry-eye-and-binocular/)
