# Design review of the "Lit Board" v2 prototype, and the v3 "Still Board" direction

Reviewed 2026-10-26 on branch `design/trace` (commit 23856e7). Method: every route rendered with Playwright at 1440×900 and 390×844, the Saavedra flaw path played through to self-check, and the source read against `docs/PRODUCT_DECISIONS.md`, `docs/USER_JOURNEYS.md`, `docs/DESIGN_SYSTEM_AND_UX.md`, `UX_VALIDATION.md` and `LEARNING_REVIEW.md`. No page errors were logged. Nothing here was tested with players; the psychology notes are design reasoning, not measured effects.

## Verdict

The learning loop is sound, and v2 keeps it intact: Attempt 1 is immutable, self-check shows no location, receipt last, positions are veiled. The weaknesses are in what the screens reward and how hard they are to read during long calculation. Four findings contradict confirmed rules (#2–#5), one is in tension with them (#1); the rest are legibility, hierarchy and consistency.

## Findings

Severity: **High** contradicts a confirmed decision or risks a wrong chess reading. **Medium** costs attention or trust. **Low** is polish.

| # | Sev | Finding | Evidence | Fix (v3) |
|---|---|---|---|---|
| 1 | High | **Tree size is presented as improvement.** Today says "Your trees grew 1.9×" with "+2.5 moves deep"; Progress tags "Moves deep 5.2" as **Improving** and leads "How you calculate" with bigger trees. | `today.js` `gains()`; Progress summary tile. Tree depth and width are approved learning-progress measures (decisions, 2026-10-26), but scoring them as gains conflicts with rubric credit coming only from verified required lines and with the learning review's "don't score how many candidates a player enters". It invites padding lines. | v3 shows tree shape as a *description* under Learning progress, with no "Improving" chip. **Owner question:** keep it descriptive, or report depth only for lines that held? |
| 2 | High | **Notation figurines are unreadable.** At 13–16 px the king, rook and queen look the same ("2.♔b5" reads as a rook move; "c8=♕" reads as a rook). | `util.js fig()` masks the full Staunton board SVGs at text size. Crops in the review shots. A calculation app must not make the line ambiguous. | New silhouette figurines drawn for text sizes: cross, crown balls, battlements, mitre slit, horse head (`js/ui/glyphs.js`, checked at 13/16/20 px). |
| 3 | High | **Verdict bar is symbols only.** `+− ± = ∓ −+ ∞` with no words; `±` and `∓` differ by one flipped stroke at 15 px. | Workbench verdict row. Decisions require named-side verdicts and keep UNCLEAR separate. | A labelled balance: White disc on the left, Black on the right, five steps with symbol **and** words, Unclear set apart (`.vscale`). |
| 4 | High | **Standard draws a persistent last-move arrow.** The matrix says Standard gets a "minimal *transient* trace". | `workbench.js` render: Standard pushes the current move's arrow on every render. Today copy repeats "Last move drawn". README lists the trace as an open question, but the code already chose "persistent". | **Owner decision:** follow the matrix. v3 flashes each new or visited move for about 1.2 s, then nothing persists. |
| 5 | High | **Today's focus can prime a trick.** "Don't stop while a capture or check is left", drawn with a capture marker, sits above the session. | The training review already says a session focus label can reveal the answer before analysis. | **Owner decision:** no habit picker; chess2gm diagnoses. v3 removes the pre-session focus, gives a session-level reason only, and shows each position's selection reason and recurring-pattern link after it is resolved. Patterns with counts live on Progress. |
| 6 | Medium | **Streak intro opens over the page on load** and covers the session; on phones it covers Start. The first thing Today teaches is the streak, not training. | Screenshots `today-1440`, `ph-today`. | Introduce the streak on the between-positions screen after the first finished position ("Today counts"), where it first means something. |
| 7 | Medium | **Three columns, two mostly empty.** Lines panel and "Now" panel are ~70% empty at start; the line is shown twice (Lines list and strip under the board); verdict is under the board while Submit is in the right column, so the eye crosses three zones per move. | `session_p_1`, `wb-midline` shots. | Two zones: board + one notebook. The notebook holds where-am-I, lines (paired, inline variations), the verdict for this position, and Submit. The strip under the board is removed, giving the board the height. |
| 8 | Medium | **One move per row** in Lines: 11 plies take 11 rows. | `wb-midline`. | Lichess-style flowing text, numbered once, variations indented. |
| 9 | Medium | **A running clock in untimed sessions.** `00:09` ticks in the bar of every position. | Workbench bar. Time pressure works against the deep, calm calculation the product trains. Timed blocks and 3/6/9 still need clocks. | **Owner decision:** hidden by default, the player can show it, timed drills unchanged. v3 remembers the choice; timed blocks always show the shared clock and hold feedback until the block ends. |
| 10 | Medium | **Elo-like level.** "Estimated level 1404 ±122" reads as a rating and will be compared with the player's real 1900 or 1200. | Progress summary. Decisions keep external ratings and chess2gm estimates apart; the number format undoes that. | **Owner decision:** a ladder is fine if it keeps skill information and uncertainty. v3 shows level and 95% range on 12 steps, an earlier ladder to compare, "Likely" only when ranges separate, the queue's difficulty, and the estimate itself behind a disclosure. |
| 11 | Medium | **Conflicting counts on Today:** "1 review" chip and "4 reviews waiting" chip. Seven chips compete above the fold. | `today-1440`. | One line: "1 review in this session · 4 waiting for later sessions". Header keeps only the week dots. |
| 12 | Medium | **Loss framing.** Progress "HOLDING YOU BACK" in red; "Missing their best reply" bar in red. | Progress summary and What to work on. | "Next skill", neutral ink, counts before and after. |
| 13 | Medium | **"Show the solution" doesn't say it ends the position.** | Self-check card. Journeys require an explicit "End this position and view the solution" recording GIVEN_UP. | Label "End this position and see the solution". |
| 14 | Low | **Phone workbench scrolls sideways**: document width 422 px on a 390 px viewport after three moves. Source not isolated (not the drag ghost). | Playwright measurement. | Cause in v3 was the board glow (`::before` at −12%) widening the page; v3 drops it on phones. v2's own cause was not isolated. |
| 15 | Low | **Inconsistent page shell.** Content starts at 56 px (Drills, Games, Settings), 112 px (Progress) and 140 px (Today); Progress uses uppercase eyebrows ("GOAL", "NEXT", "CHESS2GM") against the sentence-case rule. | Screenshots. README "App-wide" rules. | One `--page` container and gutter; sentence case everywhere. |
| 16 | Low | **Flame icon on the streak.** A gamified loss symbol for a feature defined as quiet. | Today header, Progress Consistency. | Week dots only. |
| 17 | Low | **Cards nested in cards** (Today mode tiles inside the session card; Progress tiles inside the summary card) add borders without hierarchy. | Screenshots. | One surface level (`.card` never nests). |
| 18 | Low | **Submit with no verdict passes silently.** The rubric gives evaluation 2 of 9 points, but the confirm sheet only says "no verdict". | `wb-confirm2`. | **Owner decision:** yes, neutral and spoiler-free, per mode. v3 lists where each line ends and its verdict or "No verdict at the end" with a Go there link; never blocks. Strict shows counts only. |

## User stories checked

| Journey (USER_JOURNEYS.md) | v2 status |
|---|---|
| Orientation without spoilers | Met. Material shown, no category. |
| Fixed root, branches, evaluations | Met; verdict legibility (#3) and notation (#2) weaken it. |
| Mode matrix | Met except Standard trace (#4). |
| Commit → immutable Attempt 1 → self-check without location | Met ("Attempt 1 filed, unchanged"). |
| Explicit give-up | Partly (#13). |
| Receipt after resolution | Met. |
| Consistency apart from learning | Met. Tree size is scored as a gain inside learning progress (#1). |
| Goal without promise | Met. |
| Rates with sample size | Met. |
| Mixed training implies no trick | At risk (#5). |

## Psychology and eye comfort, applied

- **One focal object.** Attention narrows under load; every bordered panel and chip around the board is a competing target. v3 keeps one companion column and adds *focus dim*: while the player works on the board, the bar and notebook drop to 42% opacity and return on hover or focus. Design reasoning; not measured.
- **Measure what you want more of.** Showing depth and width as gains rewards longer trees, not sounder ones (#1).
- **Diagnosis without priming.** The system names a recurring pattern only where it can't bias the next search: after a position is resolved, in the receipt, and on Progress with its counts.
- **Time pressure** narrows search; a ticking clock is a cost with no learning purpose outside timed drills (#9).
- **Legibility over ornament.** Detailed piece art belongs on the board; text needs glyphs built for its size (#2). Words beside symbols remove a recall step (#3).
- **Eye comfort.** Keep the existing token decisions (no pure white, 12 px minimum, System theme default, breaks between positions). v3 moves the eye-break into a calm between-positions screen with an optional 20-second look-away timer that never blocks.

## v3 "Still Board": what is built

Approved by the owner and applied to the prototype on 26 October: the pages below now live at the prototype root and the scripts in `js/pages/` and `js/ui/` (see "Applied to the prototype" at the end). The concept hub stays at `prototype/studies/v3/index.html`. Server: `python3 prototype/scripts/serve.py 5199`.

| File | What it is |
|---|---|
| `index.html` | Concept hub: links, principles, figurine and verdict specimens, decisions applied. |
| `session.html`, `session.js` | Two-zone workbench with a map of the player's own tree and, in the receipt, attempts filed as stacked sheets; drill formats via `?drill=`; on the real `Board`, `AnalysisTree` and fixture auditor: analysis in all three modes, single-candidate reminder, confirm sheet with the neutral verdict summary and optional confidence, self-check without location, pinpoint, stronger hint, Attempt 2+, give-up, receipt, between-positions screen with eye break and the one-time streak note, pause that hides the board, optional clock, timed block with deferred feedback, Strict line hiding with recorded looks, focus dim, keyboard navigation. |
| `today.html`, `today.js` | One session card and one Start; mode per session; step-up suggestion; first attempts with likely ranges; reviews. Week dots appear only after the streak has been introduced. |
| `progress.html`, `progress.js` | A one-glance summary on top (goal or level, headline, three indicators, next focus), then three learning questions, the level ladder, the system's patterns, tree shape as description, calibration; consistency apart. |
| `drills.html`, `drills.js`, `drill-kinds.js` | Drill formats, the system's picks with their counts, one-click start with a per-drill mode chip. |
| `trace.js` | Tree map and attempt-sheet drawings. |
| `diagnosis.js` | Recurring patterns from verified receipts (last 20 against the 20 before). Thresholds are provisional. |
| `js/ui/glyphs.js`, `js/ui/common.js`, `css/app.css` | Figurines, icons, the shared settings store and app bar, styles. |

**Checks run (2026-10-26).**

- Scripted flows in Chromium at 1440×900 and 390×844, dark and light: the Saavedra flaw path to receipt and between screen; Strict and Guided input; timed block deferral; eye break. No page errors.
- No horizontal scroll at 390 px.
- Contrast and size scan of every visible text element on the four v3 pages' first state, both themes, both widths: no text under WCAG AA or under 12 px. The scanner was checked against a planted failure. Sheets and receipts were reviewed in screenshots, not scanned.
- `npm --prefix docs run verify`: 33/33.

**Not built, kept as v2:** sparring, checkpoints and anchors, the start-dialog film, Games, Settings and the session summary. No screen-reader, forced-colors or player testing was done.

## Follow-up round: Trace merge, Progress summary, Drills (26 October)

Built on the owner's request and approval. Checks: the four earlier flows rerun, plus question, 3·6·9, evaluation-bar and Next move flows at both widths; the contrast and size scan extended to Drills and four drill sessions (no failures); fixtures legal; `contrast.mjs` 0 failures; docs verify 33/33. A phone bug was found and fixed: moving a piece scrolled the page away from the board once the notebook grew taller than the screen.

**Why these shapes.**

- *Tree map and attempt sheets.* The v2 Trace drawings are the clearest picture of the two things the product asks a player to trust: their own tree, and that Attempt 1 is never rewritten. The map sits above the lines and is clickable; the sheets sit beside the receipt's timeline and say the same thing twice, once as a picture and once in words.
- *One-glance summary.* The goal pane answers "where am I against my goal" with its source; with no goal set it shows the ladder level rather than a number that looks like a rating. The headline only says "likely" when ranges separate. Tree size stays out of it (finding #1).
- *Drills.* Recommendation first, so the system does the diagnosis; every format below, so the player keeps control. Counts are shown beside each pick, and the page says they come from receipts, not self-ratings.

**Design proposals in this round (not confirmed decisions).**

| Proposal | Where |
|---|---|
| Up to two picks: patterns seen at least 3 times in the last 20 first attempts in the default mode, most frequent first; Mixed when none qualifies. Thresholds are provisional, like the rest of `diagnosis.js`. | `drills.js` |
| Next move judges the root decision (and board tracking) only; lines are optional and the score shows only "Your move". No single-candidate reminder, since one move is the task. | `session.js` `assess` |
| The 3·6·9 note at each mark is the move the player would play at that moment (their chosen first move); with none, "No move yet". Notes stop at the first submission and appear in the receipt, ungraded. | `session.js` `checkpoint` |
| Question drill: the answer and its proving line are both required (approved policy); a wrong answer gets the existing stalemate question at pinpoint, a missing proof gets its own question. The tested move is named in text only, never drawn or marked as "your move", and the receipt shows no best-move arrow for it. | `session.js` `QUESTION` |
| Evaluation bar: a horizontal White-to-Black strip above the board, reading the fixture's root-move table, labelled with the move it belongs to. A sound first attempt is recorded as `INITIAL_ASSISTED_SUCCESS`; any later repair as assisted. | `session.js` `renderEval` |
| Resource hunt uses Réti, Clean conversion uses Lucena, Find the win uses the Opera Game and Saavedra. These are fixture stand-ins, not authored drill content. | `drill-kinds.js` |

## Notebook declutter (26 October, owner feedback)

The owner found the notebook cluttered and missed the v2 "new line" control. In the self-check state it stacked seven blocks, and the lines being edited got the least space. Changes (approved, with the owner's three conditions):

- **Candidate tabs above the board** with `+ New line` (Home): each tab shows the first move and the verdict at the end of that line. The ✓ appears only on a move pinned with "Play X". In Strict OTB, tabs show letters only while lines are hidden.
- **A verdict on any move, shown in context.** The full balance opens by itself at the end of a line and on moves that already carry a verdict. Elsewhere it is one "Add a verdict here" row; once opened, it stays open while the player moves around, until they press Hide.
- **Self-check folds, guidance stays.** The full card shows first and says it will fold. After the first edit it becomes a banner with the same three checks in one sentence, the help button, and "Full checklist" to reopen it. Giving up stays in the full card.
- **Footer icons** for Note and Delete; the position header is two lines; the attempt list left the coach cards (the receipt has it).

**Tree rail, adopted on the right (owner approved).** The tree is drawn upright in the space between the board and the notebook. The rail is never allowed to shrink the board: the board measured the same with and without it (752 px at 1440×900, 620 px at 1366×768, 652 px at 1280×800), and it is drawn from about 1150 px wide up, using the side space and the column gap. Narrower windows and phones keep the map in the notebook instead. `?rail=left` still shows the left placement. The comparison shots are in `studies/v3/review/`. The footer now compacts itself in a narrow notebook (a container query), after the rail check showed Submit running 5 px past the notebook edge at 1180 px.

Checks: the earlier desktop flows plus the drill flows rerun with no page errors; phone at 390 and 360 px with no sideways scroll, after fixing a 20 px overflow from the new footer icons; contrast scan clean (first state of each page; the tabs reuse tokens that already pass).

## Open question for the owner

1. Tree depth and width are approved learning-progress measures. Should Progress keep showing them as a description (v3), or report depth only for lines that held so the figure can't be raised by padding?

## Applied to the prototype (26 October, owner approval)

The owner approved the design and asked for it in the prototype itself.

- **Pages.** `today.html`, `session.html`, `drills.html` and `progress.html` are the v3 screens. `index.html` sends old links (`#/today`, `#/session?p=1`, `#/settings?tab=train`…) to them. Scripts: `js/pages/` for the pages, `js/ui/` for figurines, the app bar, diagnosis, drill formats and the Trace drawings; styles in `css/app.css`.
- **Kept screens.** v3 never redesigned Games, Settings, Summary or the first run. They keep their Lit Board layouts inside the v3 app bar (`games.html`, `settings.html`, `summary.html`, `start.html`, hosted by `js/pages/host.js`). Their content still loads the Lit Board stylesheets, because both sheets define `btn`, `card`, `chip`, `page` and other shared names. `css/shell.css` gives them the v3 bar.
- **One settings store.** Theme, board, pieces, default mode, clock and the streak note all live in the existing `c2gm-proto-settings`, so Settings changes apply to every page.
- **Restored in the session.** The confirmed specification needs these and the v3 study had left them out:
  - Socratic sparring after the pinpoint ("Play it out on a live board", step 4 of the discovery order).
  - Checkpoints by mode: Guided verified at once; Standard anchors assessed after submission, reported in the receipt; none in Strict OTB.
  - "Try as first move" for the player's own move deeper in a line.
  - Material at the start position.
- **Also carried over:** the receipt's coach note with "Why?" and its checked facts, glossary terms, and `?dev` controls in the session menu: fail the next check (a neutral operational message with a retry), the last learner payload, and jumps between positions. Session results are stored with the fields Summary reads.
- **Archived, not deleted:** the Lit Board single-page prototype stays at `lit-board.html`. The start-dialog film still plays there. In v3 the mode is chosen on the Today card, and a v3 version of the film has not been designed.

Checks are listed in `docs/execution/PROGRESS.md`.

