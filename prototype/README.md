# chess2gm: design prototype

A design exploration and interactive prototype for a new chess2gm frontend. It is isolated from the application. Nothing in `apps/`, `packages/`, the backend or `docs/` specs was changed, and `npm run verify` does not scan this folder. Product behaviour follows `docs/PRODUCT_DECISIONS.md` and the state machines.

The current design is **Still Board** (v3, approved by the owner on 2026-10-26). Its reasoning, findings and decisions are in [DESIGN_REVIEW_V3.md](DESIGN_REVIEW_V3.md). The earlier **Lit Board** single-page prototype is kept at `lit-board.html` for comparison. The sections from "The direction" onward describe it, and they still describe the Games, Settings, Summary and first-run screens, which Still Board hosts unchanged.

## Run it

```sh
python3 prototype/scripts/serve.py 5199
```

Open http://localhost:5199/. In the Claude desktop app, `preview_start chess2gm-prototype` does the same. The server sends `Cache-Control: no-store` so edits show on reload. Old hash links such as `#/session?p=1` still work: `index.html` forwards them.

Pages:

- `today.html`: one session card and one Start, the mode chosen per session, first attempts, reviews.
- `session.html?p=1`: the workbench (board, candidate tabs, tree rail, one notebook). Position 1 is Saavedra, which shows self-check, pinpoint, the live board (sparring) and the receipt. Add `&mode=GUIDED|STANDARD|STRICT_OTB`, `&timed` for a timed block, `&break` for the eye break, `&drill=<id>` for a drill, `&rail=left` for the left rail placement.
- `drills.html`: the system's picks with their evidence, then every format.
- `progress.html`: the one-glance summary, then the detail; `?goal=lichess|training` shows a goal.
- `games.html`, `settings.html` (`?tab=board|move|train|comfort`), `summary.html`, `start.html`: Lit Board screens in the Still Board app bar.
- `studies/v3/index.html`: the concept hub with principles and specimens.

Developer controls (fail the next check, the last learner payload, jumps between positions) appear in the session menu with `?dev` in the URL or `localStorage['c2gm-dev'] = '1'`. The payload view is how to confirm that the self-check payload is only `{prompt, actions}`.

### Files

| Path | What it is |
|---|---|
| `js/pages/` | One script per Still Board page; `host.js` mounts the kept Lit Board screens. |
| `js/ui/` | Text-size figurines and icons, the app bar and settings bridge, system diagnosis, drill formats, Trace drawings (tree map, rail, attempt sheets). |
| `css/app.css`, `css/shell.css` | Still Board styles; the app bar for the hosted pages. |
| `js/board.js`, `js/tree.js`, `js/audit-fixture.js`, `js/coach.js`, `js/learning.js`, `js/fixtures/` | Shared by both designs: board input, analysis tree, fixture auditor, coach facts, learning rules, fixture data. |
| `js/app.js`, `js/screens/`, `css/base.css`, `css/screens.css`, `css/workbench.css` | The Lit Board app (`lit-board.html`); `js/screens/` also supplies the hosted screens. |

## The direction

A quiet, dark room with one lamp, and the board in the light. For 30–60 minute sessions:

- Luminance is low around the board and highest on the board itself.
- Nothing decorative competes with the squares.
- The analysis lives in one panel beside the light.

**Two voices, consistently colour-coded and never colour-only:**

- **Lamp amber (`--you`)** is the player's own thinking: the current move token, candidate letters, the committed choice and the trace arrows.
- **Chalk blue (`--coach`)** is the discovery voice: self-check, pinpoint, sparring and the breakdown move.
- Neutral ink is used for system facts.
- Evaluations use standard chess symbols (`+−`, `±`, `=`, `∓`, `−+`, `∞`), not red or green.

**Objects borrowed from the tournament hall:**

- A walnut-framed board with coordinates on the frame.
- A Commit button that presses down like a clock plunger. It is the only tactile control, because it is the one decisive act.
- In Strict OTB, plain coordinate notation, so nothing on screen hints at legality.

**The workbench is the centrepiece: one board, one panel, one instruction.**

- The board is sized to the largest square that fits. The pieces never move during analysis, in any mode. A tag above the board says "Start position · pieces stay put".
- One panel beside the board answers, top to bottom, *what is the board showing and what do I do next?*
  - **Task card.** At the start: "Find White's best move" with a three-step how-to on first entry. Inside a line: "In your head · After 10.Bg5+ · Black to move", with what to do next and how deep you are. It turns into the checkpoint question when you check the board in your head.
  - **Your lines.** One block per first move with Lichess-style inline variations, and a "Play this" / "✓ Your move" control, so choosing what you'd play is explicit.
  - **Your verdict.** Six buttons that name the side ("White winning" … "Unclear"), plus Checkpoint/Anchor, Note, Delete and a ••• menu for rarer tools.
  - **Footer.** Step back and forward, and the single decisive action: "Submit · play B Qd8+". The reminder and confirmation open above it.
- Guided numbers the arrows of the line you're picturing (your moves amber, replies chalk) at mid-shaft, off the pieces. The opponent's previous move is a neutral blue-grey highlight, shown only at the start position and explained above the board ("Black just played 12…Rd8"), so it can't be mistaken for your own analysis.
- In sparring the board becomes visibly live: a blue frame, the label "Live board — pieces move", and ✓/✗ badges.

This replaced an earlier three-column layout. It showed the line in three places and nine tools at once, used "better" twice without naming a side, and put the last-move highlight in the same amber as your analysis. The new panel follows Lichess puzzles (one "Your turn" instruction) and Lichess Learn (one goal per stage).

**Today: two cards side by side, then the positions in a row (owner direction, 2026-10-25):**

- **Session card (left):** date, "Today's session", three figures (positions, minutes, reviews), and a plan strip with one segment per position, sized by its minutes. The next position is amber, done positions fill in, and the review is hatched. Below it: Start session (44 px, deliberately smaller than before) and the current mode.
- **Progress card (right), read left to right:** the first-attempt share over your last 20 with a six-week trend, then "How they ended" as one stacked bar with a counted legend, and a footer with this week, reviews today and reviews waiting. "See all" opens Progress. Below 10 first attempts in a mode it shows a count and outcome dots instead of a percentage. Only first exposures count, and Progress uses the same rule for its headline figures.
- **Positions:** four veiled cards in one row, each with a hidden mini board, its number, side to move, "New position" or "Review" and its minutes. No category such as "Rook endgame" is shown before finishing.
- Two columns of position cards below 1100 px; the cards stack below 900 px and on phones, with the session card first.
- Today carries nothing else: no games nudge, no footnotes.

**App-wide (same pass):**

- Labels are sentence case at 13 px (no uppercase mono eyebrows).
- Pages use a 1440 px container with 16–56 px side padding, so wide screens are used. Body text keeps its own measure (`.lede` max 58ch).
- No "Prototype" chip, footnote or label is shown. Developer controls (the workbench panel, simulated import errors, fixture notes) appear only with `?dev` in the URL or `localStorage['c2gm-dev'] = '1'`.

**Start dialog: choose the mode while watching it (`js/screens/today-demo.js`):**

- Start session (or Resume) opens a dialog: the assistance modes as three described options, the step-up suggestion when it applies, and Start/Not yet. Beside them, a film shows the chosen mode at work; changing the mode switches the film:
  - Guided → Réti–Tartakower: two candidates, a verified checkpoint, then commit. Sound on the first attempt.
  - Standard → Lasker–Thomas: the one-line reminder, a pinpoint, then the board goes live for the king hunt to mate.
  - Strict OTB → Légal's mate pattern: squares tapped by coordinates, a self-check with no location given, the missed reply found unaided, and Attempt 2 submitted while Attempt 1 is kept.
- On Resume the mode is shown but locked, since a session never changes mode midway.
- The film is the real workbench in miniature, built from the same panel components and scaled like a screenshot, and driven by a cursor. Subtitles are the player's own thoughts; everything the product says appears inside the miniature. Positions never appear in a session (`js/fixtures/demo-scenarios.js`), and each reveals its source only in the result.
- It loops the chosen mode's film. It pauses on hover ("Paused while you look"), when hidden, and with the pause button; ⏮ replays from the start. Under reduced motion it starts paused. It stops when the dialog closes.
- Desktop: film and options side by side, the film sized to the viewport height. Below 900 px: options first, then the film, with Start pinned to the bottom; full screen on phones, where the film uses the portrait miniature.

**Progress: a card grid instead of a report (owner direction, 2026-10-25):**

- Header: "Progress", one short line and the mode tabs on the same row. Each mode is its own data set; only first attempts on new positions enter the rates.
- **First attempts that held:** a large percentage beside six weekly columns (HTML bars, crisp at any width, hover for counts).
- **How they ended:** a ring of the four outcomes with the total in the middle, a counted key, and one figure: the share of misses fixed on your own.
- **Your last N, on a board:** each square of an 8×8 board is one position, oldest at the top left. The square's mark is its outcome, dashed marks are repeats, and the newest square is ringed. Up to 64 positions show at once; it replaces the old dot row.
- **By kind** and **Sure vs. held** stacked beside the board: one bar per row, the percentage and the count. The calibration card shows a progress bar until 10 answers.
- **Reviews (all modes):** four tiles (today, waiting, next 7 days, done) beside the next five, each with four pips for the 1/3/7/21-day steps.
- Below 10 first attempts in a mode (Strict OTB in the fixture) only a count, a bar and that mode's dots are shown, plus Reviews.
- Layout: 12 columns; the board and stack become full width below 1100 px and every card stacks below 760 px.

**Drills: one format at a time (owner direction, 2026-10-25):**

- Drills are the agreed training formats (`docs/PRODUCT_DECISIONS.md`). Each run already records its drill in the backend schema; drill-specific position selection and screens are not built yet.
- Showing all nine at once was the clutter problem, so the page shows one drill in full and lists the rest quietly:
  - **Left, the selected drill:** a drawn visual of the format, its group, title, one line, three facts (time, what you submit, whether it counts) and Start drill.
  - **Right, the picker:** Everyday, Situations, Time and Assisted, each drill as a small icon, its name and minutes. Choosing one swaps the left card; nothing navigates. The choice is remembered in this browser.
- Start drill begins at once in the current assistance mode, shown as a chip beside the button; the chip opens a menu to change it for that drill only; the default mode in Settings is unchanged. The Evaluation bar drill excludes Strict OTB (Strict OTB never shows engine help): with Strict selected, Start asks you to choose Guided or Standard instead of picking one (owner decision, 2026-10-26).
- In the prototype, Mixed opens its own five-position plan (`MIXED_PLAN` in `js/fixtures/positions.js`): three positions with no hidden win beside Opera and Réti. It replaces the in-memory session plan, as the first-run flow does, so Today then shows that plan. Every other drill opens the session positions.
- Voice input is not listed: it is an input method for later, not a drill.
- Below 1200 px the two cards stack; below 600 px the picker is a single column.

**Games: aligned with the other pages (owner direction, 2026-10-25):**

- Header "Games" with one line, like Progress and Drills.
- Before an import: the import form on the left; on the right three numbered steps side by side, each with a board (a moment, your thinking first, the same workbench). The long explanation became one line per step.
- After an import: "5 games imported · 4 moments to calculate", then one wide row per game: opponent and details on the left, the result in the middle, its critical moments on the right.
- Below 1100 px the moments drop under each game; below 700 px the steps become a list with small boards.

**Coach layer and glossary (owner request, 2026-10-25):**

- `js/coach.js` builds *fact records* from the audit, the engine table and the session record, and phrases them with templates. In production the same records are the only input an optional language model may rephrase (`TECH_STACK.md`, "Language formatting"); the templates remain the fallback. No language model is called in the prototype, and none decides legality or evaluation.
- Everything here appears only after a position is resolved, so the discovery order is unchanged.
- **Receipt → Coach note:** two sentences on what happened (e.g. "c7 was the right idea, but your line missed a reply (at 6.c8=Q)"), with "Based on N checked facts" listing each fact and its source (Attempt 1, Audit fx-1, Engine table, Session record, Your answer).
- **Receipt → Why?:** fixed questions, never free text: why the best move is best, what about your move, what you missed (or whether the move was the only one), and why Attempt 1 counts. Each answer names its sources.
- **Summary → Coach note:** replaces "Worth noticing" with one note from the session's records (held count, fault kinds, repairs made alone, "Sure" against held), with its facts behind a disclosure.
- **Glossary (`js/glossary.js`):** jargon is a dotted-underline button that opens a short definition. Used for Attempt 1, self-check, verdict symbols, checkpoint/anchor, rubric, held, Sure vs. held, review, first exposure, Assisted and Coach note. Esc or a click elsewhere closes it.
- Large engine scores read as words ("White winning", "equality", "mate for Black"); smaller ones keep the number.

**Settings (owner direction, 2026-10-25):**

- Header "Settings" only. The four sections (Board & pieces, Moving pieces, Training, Comfort) are tabs: one renders at a time, arrow keys move between them, and `#/settings?tab=board|move|train|comfort` opens one directly. The last tab is remembered in this browser.
- No cards: rows divided by hairlines, with selectable picture tiles as the only chrome.
- **Board** is now a board type: Flat, Wood or Dark wood. Wood types are textured per square (`assets/boards/wood.svg`, `ebony.svg`, generated by `scripts/boards/build.mjs`) and apply to the workbench, mini boards and previews. The flat colours (Walnut, Slate, Green) apply to Flat; picking one switches to Flat.
- **Pieces:** Hall, Club and Book, each shown on a strip of squares. A live preview board beside the options shows board, pieces, coordinates and notation together.
- Theme (System, Night, Day) moved to Comfort, since it changes the whole app rather than the board.
- The other settings have small drawings: theme swatches, coordinate placement, figurine vs. letter notation, the three move-input methods, what each mode shows on the board, session length as blocks with minutes, and icons plus a 20-minute timeline for eye breaks.
- Below 1180 px the tabs become a top strip; below 900 px the preview moves above the options.

**Learning features (owner decisions, 2026-10-25; see [UX_VALIDATION.md](UX_VALIDATION.md) §5 for every state):**

- An optional "How sure are you?" on the confirm sheet, reflected on the receipt and the Summary.
- Eye-break reminders between positions after 20 minutes, on by default (Settings → Comfort).
- Progress → "Sure vs. held", per mode, shown from 10 answers; each row shows its percentage only from 5 answers.
- A step-up suggestion in the start dialog and on the Summary after 9 of the last 12 first attempts held. It never switches mode by itself, and "Not now" snoozes it for 12 positions.
- Spaced review after 1, 3, 7 and 21 days for first attempts that didn't hold. One review per session. Reviews are tracked apart from first exposures, with a Reviews card on Progress. In the prototype session, position 4 is a review.

**Learning loop (owner decisions, 2026-10-26; reasoning in [LEARNING_REVIEW.md](LEARNING_REVIEW.md)):**

Every number below is a provisional prototype value (`js/learning.js`, docs OQ-13), not a calibrated one.

- **Goals.**
  - Settings → Training → Goal sets an optional goal:
    - an online rating (Lichess or Chess.com, by time control), read from the imported username's fixture profile with its fetch date;
    - a FIDE rating or an official FIDE title (CM, FM, IM, GM, WCM, WFM, WIM, WGM), both self-reported and labelled as such;
    - a training goal (a mode and a held percentage).
  - Progress opens with a goal card: now, start, target and source, plus "Tracking only; no rating or title is promised."
  - **Goal weighting.** When "Let my goal shape daily positions" is on, Today's session card says so in one line, with a link to change it. It never names a position's type.
- **Estimated level.** A Glicko-1 style estimate per mode weighs each first attempt by the position's difficulty.
  - It's shown with a 95% band and a note comparing recent and early position difficulty, so a harder queue doesn't read as decline.
  - Fixture difficulties are invented test values.
- **Difficulty suggestion.**
  - **Setting:** Settings → Training → Position difficulty (Easier / Matched / Harder) is never changed automatically.
  - **Suggestion:** Progress suggests harder or easier positions when the last 12 first attempts are credibly outside a middle band. The test is a Wilson interval above 60% or below 40% held; try the Guided tab to see it.
- **Reviews.** The Reviews card reports three measures apart from first exposures and from each other:
  - **Retention:** the same position again.
  - **Transfer:** related positions not seen before, unlabelled.
  - **Long-term:** must-know and kept positions.

  Positions that hold through 21 days move to long-term review at 60 and 120 days. Lucena and Réti are marked must-know.
- **Keeping positions.** After a correctly solved position, the receipt offers "Keep for long-term review". Must-know positions say they'll come back.
- **Rubric.** The fourth slot scores only side lines a position authors, matched move for move including the answer. With none authored it shows "None set for this position" and scores out of 9.
- **Sample sizes.** Every rate shows its count. Weekly bars, "By kind", review measures and calibration rows switch from a percentage to a count below 5 positions.
- **Realistic mixed training.** The Mixed drill says some positions have no trick, and its plan now has three positions without a hidden win: a quiet prophylactic move, an equal position where many moves hold, and a sacrifice that fails. Their root scores and receipt alternatives come from one local Stockfish run (see Positions below).

### How the direction was chosen

Three full-fidelity studies of the same mid-analysis state are in `studies/`:

| Study | Verdict |
|---|---|
| A. Clock & Scoresheet: cool paper, ballpoint ink | Tidy, but it reads like a generic productivity app. The scoresheet competed with the board. |
| B. Tournament hall, quiet: dark room, lamp-lit board | Best atmosphere and long-session comfort. The board clearly dominates. |
| C. Board in the round: analysis arranged around the board | Best composition: candidates left, coach right, line under the board. |

The final design is B's light and material with C's composition. Concept A was the original working hypothesis. It was dropped after it was rendered.

### Responsive behaviour

| Width | Layout |
|---|---|
| ≥ 1100 px | Board stage plus a 360–430 px panel. Board as large as the height allows (checked at 1280×800, 1440×900 and 1920×1080). |
| 900–1099 px | Same, with a 340 px panel. |
| < 900 px | Full-width board, then the task card, lines and verdict. The footer (step buttons and Submit) is fixed at the bottom. Confirmations open above it (checked at 834×1194 and 390×844, light and dark). |

The full flow was exercised on a 390×844 phone viewport, with no horizontal overflow on any route:

- **Clean path:** record a line → single-candidate reminder → confirm → audit → INITIAL_SUCCESS → receipt.
- **Flawed path:** Saavedra 6.c8=Q → self-check → pinpoint → sparring (stalemate demo) → c8=R, Kb3 → ASSISTED_CORRECTION.

## Research and what was borrowed

- **Lichess (analysis board, puzzles, Learn, TV):**
  - Puzzles: one "Your turn" instruction at a time. This shaped the task card.
  - Learn: one goal per stage. This shaped the single next-step line.
  - TV: a live mini board that shows the product without asking anything. This led to the Today film.
  - Inline variations in the move list.
  - Keyboard conventions: ←/→ step, ↑/↓ or Home/End jump to start or end, Shift+↑/↓ switch sibling.
  - Right-drag arrows and right-click circles. These are disabled in Strict OTB.
  - A board with nothing competing with it.
- **Chess.com (logged-in analysis, Game Review, Board & Pieces settings):**
  - Player and context strips beside the board.
  - Chunky, tactile primary buttons.
  - The friendly coach-bubble tone.
  - Material balance and last-move highlight.
  - The structure of the Board & Pieces settings page.
  - Board themes that feel close to both sites (Club green, Slate).
- **Over the board:** the clock press as the single decisive act, coordinates on the frame, and coordinate notation for Strict OTB.
- **Dribbble and bestdesignsonx:**
  - Chess shots there are mostly marketing renders (isometric 3D boards, gradients, mascots). They were an anti-reference.
  - The useful lessons came from non-chess work:
    - Calm reading apps: a dim, warm surround led by type.
    - Instrument-like attention-training apps: one hot accent.
    - Habit dot-grids that show history as texture. Progress now lays them on a chessboard.

## What is real and what is fixture

| Area | In the prototype | Production equivalent |
|---|---|---|
| Move legality | Vendored chess.js 1.4.0 (BSD-2), a stand-in | Rust ChessDomain port |
| Strict OTB recording | Shadow-mailbox recording with corruption tracking (`GHOST_ORIGIN`, `ILLEGAL_GEOMETRY`, `INHERITED`) in `js/tree.js` | Same contract, server-side |
| Audit | Scripted fixture rules per position (`js/audit-fixture.js`): key line, traps, depth, leaf evaluation | Engine workers |
| Root-move scores | Precomputed with local Stockfish 18, MultiPV over every legal move: depth 18 for the four session positions, depth 22 for the three Mixed positions (`js/fixtures/root-scores.js`, command in its header) | Live engine |
| "Played by people" | Always shown as *unavailable*. No data was invented. | Human-move model, when available |
| History, progress, imported games | Seeded synthetic data (`js/fixtures/history.js`), labelled on screen, including synthetic confidence answers and review state | User data |
| Calibration, step-up, review schedule | Rules and thresholds in `js/learning.js` (prototype choices, uncalibrated) | Server-side policy |
| Games import | Streamed fixture, with demo `RATE_LIMIT` and `UNAVAILABLE` errors. No network requests. | Platform APIs |
| Settings | `localStorage`, this browser only | Account settings |
| Start-dialog film | Scripted cursor and steps on curated positions; evaluations checked once with local Stockfish 18 | Same script, or recorded real sessions with consent |

Positions:

- Morphy's Opera Game (1858).
- Saavedra study.
- Réti's king study.
- A Lucena conversion.

Mixed drill only (scored 2026-10-26 with `/usr/bin/stockfish`, Stockfish 18, `go depth 22`, MultiPV over all legal moves; game moves replayed from move 1 with chess.js):

| Position | Source | What it trains | Engine |
|---|---|---|---|
| `fischer72` | Fischer vs Spassky, World Championship, Reykjavik 1972, game 6, before 25.b3 | Quiet prophylaxis: 25.b3 takes the pawn off the file Black’s rook is aimed at. 19 moves keep the edge; the captures lose. | b3 +2.62; Bxe6 −3.06; Qxh6+ −5.75 |
| `kasparov99` | Kasparov vs Topalov, Wijk aan Zee 1999, before 17.g3 | Equal position, practical choice: no move wins and 13 moves hold; the forcing tries lose a pawn or more. | Qe3 +0.36; game move g3 +0.23; e5 −1.81; Bxb5 −2.18 |
| `colle` | Colle System main line after 7…O-O (standard opening position) | False combination: 8.Bxh7+? fails to 8…Nxh7, and 8…Kxh7 9.Ng5+ Kg8 also holds. A quiet move is best. | dxc5 +0.10; Qe2 +0.01; Bxh7+ −3.91 |

Orientation shows only side to move, the previous move and material; context and source appear after resolution. The audit accepts any root move scoring at least `acceptScore` (150, −40 and −50 cp), so equal positions accept every move that keeps the balance.

Every fixture line is replayed by `scripts/validate-fixtures.mjs`.

## Checks

```sh
node prototype/scripts/validate-fixtures.mjs   # every fixture and demo line is legal; receipt SAN matches chess.js; Saavedra c8=Q ends in stalemate; demo never reuses a session position
node prototype/scripts/contrast.mjs            # WCAG contrast of key token pairs in both themes, plus a dark-theme comfort ceiling (39/39 pass)
```

`scripts/drive.js` is a test driver: it dispatches real PointerEvents to the board. The app does not load it. To use it, run `await import('/scripts/drive.js')` in the console and then `T.line(['c6c7', …])`.

[UX_VALIDATION.md](UX_VALIDATION.md) records a full-screen audit (contrast, type sizes, target sizes, token drift), the eye-comfort decisions, and how each design choice maps to learning research, with its strength and gaps.

These checks are **not** done:

- No screen-reader pass with a real assistive technology. Live-region announcements and ARIA roles exist but have only been read, not heard.
- No forced-colors or high-contrast mode pass.
- No usability testing with players.
- No claim that the comfort or cognitive reasoning is a measured effect. It is design rationale.

## Licences and open questions

- **chess.js** is BSD-2. Its licence is in `js/vendor/chess.js.LICENSE`.
- **Fonts:** Hanken Grotesk and DM Mono, from Google Fonts (SIL OFL).
- **Pieces:** three sets, all original drawings made for chess2gm, so the prototype ships no third-party piece artwork. Each set's twelve pieces come from one geometry source, so white and black match exactly.
  - **Hall** (`assets/pieces/hall/`, `scripts/hall/build.mjs`): Staunton-style with a domed foot shared by every piece and light ring lines on the black pieces. `studies/hall-preview.html` shows it at 100, 64, 40 and 28 px.
  - **Club** and **Book** (`assets/pieces/club/`, `assets/pieces/book/`, `scripts/pieces/build.mjs`): Club is chunky with soft vertical shading on a low base; Book follows the look of printed diagrams, with solid black pieces and light inner lines. They aim for the familiarity of popular sets without copying any.
- **Board textures** (`assets/boards/`) are generated by `scripts/boards/build.mjs` from SVG noise, with no photographs or third-party images.
- **Open design questions:**
  - Should Standard mode keep the 1.15 s fading trace, or go to no trace at all?
  - Is the verdict grid on phones comfortable for one-thumb use? It needs testing on real devices.
  - Is the start-dialog film readable enough at phone width, or should phones get a shorter cut?
  - Should the start dialog appear before every session, or only until the player has seen each mode's film once?
- **Learning features still open** (see UX_VALIDATION.md §5):
  - The review cap per session.
  - Whether a step-down suggestion should exist at all.
  - The thresholds (10 answers, 6 of 8, gaps of 1, 3, 7 and 21 days), which are uncalibrated.
