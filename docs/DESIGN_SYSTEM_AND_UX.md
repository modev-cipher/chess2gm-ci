# Interaction and UX specification

## Confirmed functional direction

The interface must stay comfortable during sustained calculation. Keep the board visible, make mental-origin entry practical, offer compact branching and evaluation interactions, and avoid making notation typing the primary path. Desktop and mobile expose the same learning capabilities. Assistance is governed by [Product decisions](PRODUCT_DECISIONS.md); [User journeys](USER_JOURNEYS.md) owns all feedback timing.

The current visual direction is one wall of lights, described below and explained in the [design review](HORIZON_DESIGN_REVIEW.md). It is a design choice, not a confirmed product rule, and can change without a product decision. Every interaction is usable with sound/haptics disabled.

## Input, accessibility and responsive rules

- Root board pieces stay fixed during mental analysis; all branch hit-testing uses the chosen capture policy, not the visible root sprites.
- Guided/Standard support mental-origin drag and destination-first tap with consistent legal validation. Strict supports blind drag and origin-then-destination tapping with neutral registration feedback only.
- Forking, candidate switching, pruning and leaf evaluation have keyboard-accessible controls; gesture-only actions have visible alternatives. Screen-reader/keyboard workflows need an explicit assisted mode when their information changes the visualization challenge, and telemetry records that assistance.
- Confirm captures/promotions as input identity, without recommending correctness. Avoid gestures that conflict with page/browser navigation. Pointer cancellation and outside-board release do not create moves.
- Respect text zoom, dynamic mobile viewport height, safe-area insets, large text, reduced motion, contrast and focus visibility. Do not clip content or forbid accessibility scrolling to fit a fixed layout. Board visibility and usable controls take precedence over a hard pixel sum.
- Never encode fault/correctness through input sounds in Strict. Sound, haptics, motion and voice have controls and capability fallbacks. Do not rely on browser speech APIs being universally available or local/private.

## Learning-loop presentation

These rules follow the owner's 2026-10-26 [learning-loop confirmations](PRODUCT_DECISIONS.md):

- Every rate shows its count. Below the provisional small-sample threshold, show the count instead of a percentage.
- Show a skill estimate with its uncertainty band, never as a bare number.
- A goal shows its source (fetched with date, or self-reported) and makes no promise.
- When the goal shapes a session, the session says so in plain words and offers a way to switch it off. It never names a position's type.
- Consistency and learning progress are separate sections, with separate copy. A streak figure never appears inside a learning card.
- The weekly streak is drawn in its own unit, weeks.
  - The top bar shows one slot per target day (filled as days are trained). Today does not repeat it.
  - Progress shows one bar per week, filled toward that week's own target, under a weeks-in-a-row figure. There is no weekday grid to decode.
  - The streak is introduced once and never warns, counts down or celebrates loudly.
- Every bar on Progress is read the same way: fuller is better. Green is going well, coral is what to work on, and a word stands beside each. Fewer than five positions show a count and no percentage.
- A gain past the sample minimum may be celebrated once, as a fact: the round mark the player passed, in gold, and the distance to the next one (`lib/milestones.ts`). Nothing is celebrated on a loss or on an unreliable change.
- Progress opens with one summary card: the goal (destination, with its source tag) beside chess2gm's own measures and the next step. Detail sits below.
  - Every summary figure carries a small visual (range bar, trend line or filled share) and a status chip. A chip claims "Up" or "Improving" only past the sample minimum, and uses "Likely" while uncertainty ranges overlap.
  - External ratings and chess2gm estimates never share a chart. Each card is tagged with its source.
  - Approved 2026-11-13, planning detail in [measurement and progress](MEASUREMENT_AND_PROGRESS.md): the summary answers how much the player has improved, in what areas and against what baseline, in the order real games, benchmark tests, training. A change is stated as a number or percentage when it passes that document's reliability check; otherwise the chip reads "No reliable change yet" or "Not enough data". The prototype does not yet show this order.
  - Secondary explanations go in ⓘ tooltips (hover, focus or tap; Escape closes). Counts, ranges and sources stay visible.
- Drill start shows the assistance mode beside the drills; changing it affects that drill only. An excluded mode asks for a choice before starting.

## Mobile composition

Keep sibling-branch selection and candidate switching available on portrait mobile without shrinking the board merely to fit a tree diagram. On mobile viewports (`<768px`), pin the full-width 1:1 chessboard rigidly beneath the 44px header (`position: sticky`) so bottom-sheet scrolling never shifts the board, provide `>=48×48px` thumb-zone buttons with `>=8px` spacing, and persist per-move drafts in IndexedDB so app switches never reset active work. Dynamic browser chrome, safe areas, keyboard and text zoom can leave less space; adapt or collapse secondary content and permit accessible scrolling instead of clipping controls.

## Visual language: one wall of lights (2026-12-22)

- **The wall is the background.** The blue light and the horizon are the Torkiv family look. The ground of every screen is that light, seen through small dots (`lib/light.ts`). It carries no information: positions, drills and figures are never drawn in dots.
- **The dots are a chessboard.** They stand only on its pale squares, five dots to a side. This is chess2gm's own; torkiv.com does not have it.
- **The knight lives on the horizon.** The logo's knight, drawn as a whole piece (`HorizonKnight`), stands on the landing horizon only. It waits on the side the player saw and jumps the board when the line goes past them. It never appears on a working screen, speaks, or carries information the words do not.
- **Light points at something.** It hangs from the current tab, stands behind the board, settles on what the pointer or keyboard focus is on, and leaves the board as a ring when the player commits. Markup steers it: `data-lamp`, `data-lit`, `data-crest`, `data-hush`.
- **Light parts around words.** Dots are as thick as a letter's strokes, so none may shine behind text or a control. The wall finds the words itself and fades its dots out around them (`lib/quietCells.ts`); nothing needs marking. Average contrast is not enough to judge text on a pattern: also check how even the ground behind it is.
- **Quiet while calculating.** On a screen marked `data-hush` the pointer has no light and the wall is almost dark. It comes back after the commit.
- **The horizon is two moments:** arriving (landing) and finishing (Session complete). It is the same light, risen (`components/Horizon.tsx` marks where). In a receipt it is the dashed gold mark between the last move seen and the first one missed.
- **Surfaces.** A `Panel` stands on the wall, `ListRow`s lie in a panel, and a tile starts a row. There is no other card or row. Text on the open wall uses `--ink` or `--ink-2`; `--ink-3` is stepped up to `--ink-2` there by `light.css`.

### Layout

One frame for every page (`components/Layout.tsx`, `styles/layout.css`), explained in the [sixth pass](HORIZON_DESIGN_REVIEW.md#sixth-pass-one-frame-for-every-page-2026-12-23).

- **One head line** (`PageHead`): the page's name, what it can show, one tool. Always in the same place.
- **Table** (`TableLayout`): the board on the left and what you can do on the right, as on Chess.com, on Lichess and in a session. Today, Drills, Archive and Session complete.
- **Sheet** (`SheetLayout`): a wide column to read and a narrow one that stays in view. Games, Progress and Plan.
- **One board.** `TableBoard` keeps its place and size from page to page, and its pieces walk to the next position. With nothing to show it holds the starting position. A position that has not been started is never shown.
- **The next action is on the first screen** at 1000 × 568 and larger. The mode and the start button close the first panel, on the board's lower edge.
- **One column below 820px.** What to do comes first, and a board that only repeats the list is left out.
- **Pictures are real chess.** `Scene` is a close-up of a position on the player's own board. A picture of an idea shows the one move that explains it, and the move must be legal.
- **Corners are concentric:** panel 20, control 13, tile 10.

### Logo

- **The 2 is a knight.** The mark is the 2 of chess2gm drawn as a knight's head, by the same rules as the txtCaster and Nexuq marks: one stroke, whole-number points, only 45° and 90° turns, no curves, no gradient. Its size, 82 by 90, is txtCaster's.
- **The eye is the player's gold.** It is the small fixed square the sibling marks share, and what chess2gm trains: seeing the line. Under the pointer it looks down the open line between head and neck. It has no other motion.
- **Inside the word, not beside it.** Where the name is written, the mark is its 2 (`components/Wordmark.tsx`). The mark stands alone only in the session bar and in icons.
- **Files.** `docs/brand/` holds the mark and the lockup with its letters as outlines. `apps/web/public/favicon.svg` and `apple-touch-icon.png` serve the web. The phone icons are generated from `apps/mobile/app-icon.json` with `tauri icon`.

### Motion

- **Three speeds:** `--t-answer` for a press or hover, `--t-move` for something changing place, `--t-arrive` for rare moments. What a player does many times a minute is fast or instant; what is rare may take its time. Keys never wait for an animation.
- **Screens change in one move.** `swapScreen` keeps the old screen until the next one has its data and pieces (at most 260 ms), then crosses over once. `swapPart` does the same for the element marked `data-part`. Do not show a loading box for a wait shorter than that.
- **Things travel.** The tab mark slides to the next tab, the table's board becomes the board you play on, and a piece that changes square glides there (`lib/pieceIdentity.ts`).
- **Overlays use `Pop` or `Veil`** (`components/Presence.tsx`), so they grow from what opened them, leave as they came and can be reversed half way.
- **Never deaf.** A press during a move ends it and reaches the control underneath. With motion off, everything changes at once.
- **Animate `transform`, `opacity`, `scale` and `translate`.** Never `transition: all`.

### Everything else

- **Two meanings.** Gold (`--you`) is only the player's own thinking: moves, lines, verdicts, finished positions, their rating. Blue (`--accent`, `--action`, `--coach`) is only the product acting or speaking: buttons, links, focus, the checked line. Selected controls are blue. Consistency uses the neutral `--habit`.
- **Type.** Literata for headings, moves and large figures; Geist for everything else. Use the `--fs-*` steps, the `--r-*` radii and weights 400, 500 and 600.
- **Boards.** A player picks the board they already know, in Start, Settings or on the landing page. New boards need state colours and arrows that stay readable on both square colours.
- **Words.** Say "moves", not "plies". Say where "the lines part". Join facts with commas or sentences, never with middle dots. Do not show raw positions, coordinates of moves or error codes to players.
- **Theme.** Follows the device until the player chooses one.
- **One control per job.** Use the shared set in `components/Controls.tsx`; the table in the [design review](HORIZON_DESIGN_REVIEW.md) says which one. Do not add a new pill, toggle or tab style.
- **One thing to do.** A training screen has one title, one list and one start button. The mode sits with the start button. Anything already visible elsewhere on the page is left out.
- **Say it once.** At most one short supporting line per heading or setting, and only when the label is not enough.
- **Structure felt, not seen.** Separate with space and tone. Outlines are for text fields, focus and the selected picture.

## Study themes & workbench ergonomics (2026-12-11)

- **Dual-theme parity:** Dark uses navy surfaces (`#0A0F1A` ground, `#111827` surface, `#DBE1EC` primary ink) and Light uses cool greys (`#ECEEF3` ground, `#F7F8FA` surface, `#141A26` primary ink), so neither theme uses pure black or white behind text. Text-field borders maintain `>=3:1` contrast (WCAG 1.4.11); borderless controls rely on their text contrast and gain an outline in forced-colours mode; semantic feedback tokens are dual-encoded (icon/text + color); numeric moves, clocks, ratings, and deltas use `tabular-nums`; all motion respects `prefers-reduced-motion`.
- **Visual assistance spectrum:** Guided shows a sliding 2-ply ghost arrow window (older ply faded) plus legal targets for the logical mental cursor; Standard shows a 600ms transient confirmation arrow plus a slim Mental-Cursor Confirmation Pill (displaying algebraic SAN when available) beneath the board; Strict OTB keeps the root board silent with zero arrows/piece clues and masks move notation until Commit.
- **Input & keyboard ergonomics:** Promotions show a compact inline `Q/R/B/N` selector anchored on the promotion square (never silent auto-queening). Candidate Move Cards support focus folding (Microscope toggle) and named-side leaf verdict chips (`+-`, `+/-`, `=`, `-/+`, `-+`, `UNCLEAR`/`∞`). Keyboard shortcuts cover `Alt+←/→` (and `Tab`/`Shift+Tab` inside tree focus) branch cycling (never bare `Shift` taps), `Backspace` single-ply undo, `Z` Zen Mode, `Cmd/Ctrl+Enter` Commit, `M` Audio Mute (default OFF), and `?` shortcut sheet.
- **Sideline dimming & hint safety:** Viewing a sideline off the root/mainline dims board squares to ~60% with a clear `Back to the position (Esc)` pill. Touch/mobile hint reveals require a 450ms press-and-hold radial fill (desktop supports deliberate `H`).

## Operational and accessibility states

Distinguish model download/initialization from audit progress; both preserve the visible draft. Empty personal queues offer curated practice. A failed import or worker offers retry/continue-later without treating an operational error as a chess fault. A restored session resumes its actual durable review stage. Self-check error/progress labels do not reveal scores, motifs, candidate omissions or fault locations. Every gesture has a named keyboard/touch alternative; sound/haptic preferences survive reload without being required for completion.
