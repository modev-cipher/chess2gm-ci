# Interaction and UX specification

## Confirmed functional direction

The interface must stay comfortable during sustained calculation. Keep the board visible, make mental-origin entry practical, offer compact branching and evaluation interactions, and avoid making notation typing the primary path. Desktop and mobile expose the same learning capabilities. Assistance is governed by [Product decisions](PRODUCT_DECISIONS.md); [User journeys](USER_JOURNEYS.md) owns all feedback timing.

Visual design (palette, typography, shape, layout, motion, sound and haptic character) is open. No visual direction is prescribed here. Every interaction is usable with sound/haptics disabled.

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
  - Today shows one slot per target day (filled as days are trained) and weeks in a row.
  - Progress shows one bar per week, filled toward that week's own target, under a weeks-in-a-row figure. There is no weekday grid to decode.
  - The streak is introduced once and never warns, counts down or celebrates loudly.
- Progress opens with one summary card: the goal (destination, with its source tag) beside chess2gm's own measures and the next step. Detail sits below.
  - Every summary figure carries a small visual (range bar, trend line or filled share) and a status chip. A chip claims "Up" or "Improving" only past the sample minimum, and uses "Likely" while uncertainty ranges overlap.
  - External ratings and chess2gm estimates never share a chart. Each card is tagged with its source.
  - Approved 2026-11-13, planning detail in [measurement and progress](MEASUREMENT_AND_PROGRESS.md): the summary answers how much the player has improved, in what areas and against what baseline, in the order real games, benchmark tests, training. A change is stated as a number or percentage when it passes that document's reliability check; otherwise the chip reads "No reliable change yet" or "Not enough data". The prototype does not yet show this order.
  - Secondary explanations go in ⓘ tooltips (hover, focus or tap; Escape closes). Counts, ranges and sources stay visible.
- Drill start shows the assistance mode as a chip; changing it affects that drill only. An excluded mode asks for a choice before starting.

## Mobile composition

Keep sibling-branch selection and candidate switching available on portrait mobile without shrinking the board merely to fit a tree diagram. On mobile viewports (`<768px`), pin the full-width 1:1 chessboard rigidly beneath the 44px header (`position: sticky`) so bottom-sheet scrolling never shifts the board, provide `>=48×48px` thumb-zone buttons with `>=8px` spacing, and persist per-move drafts in IndexedDB so app switches never reset active work. Dynamic browser chrome, safe areas, keyboard and text zoom can leave less space; adapt or collapse secondary content and permit accessible scrolling instead of clipping controls.

## Study themes & workbench ergonomics (2026-12-11)

- **Dual-theme parity:** Dark Study Mode uses slate surfaces (`#14171C` desk, `#1C2028` sheet, `#E2E6EC` primary ink—avoiding pure `#000`/`#FFF` halation) paired with Light Study Mode. Interactive control borders maintain `>=3:1` contrast (WCAG 1.4.11); semantic feedback tokens are dual-encoded (icon/text + color); numeric moves, clocks, ratings, and deltas use `tabular-nums`; all motion respects `prefers-reduced-motion`.
- **Visual assistance spectrum:** Guided shows a sliding 2-ply ghost arrow window (older ply faded) plus legal targets for the logical mental cursor; Standard shows a 600ms transient confirmation arrow plus a slim Mental-Cursor Confirmation Pill (displaying algebraic SAN when available) beneath the board; Strict OTB keeps the root board silent with zero arrows/piece clues and masks move notation until Commit.
- **Input & keyboard ergonomics:** Promotions show a compact inline `Q/R/B/N` selector anchored on the promotion square (never silent auto-queening). Candidate Move Cards support focus folding (Microscope toggle) and named-side leaf verdict chips (`+-`, `+/-`, `=`, `-/+`, `-+`, `UNCLEAR`/`∞`). Keyboard shortcuts cover `Alt+←/→` (and `Tab`/`Shift+Tab` inside tree focus) branch cycling (never bare `Shift` taps), `Backspace` single-ply undo, `Z` Zen Mode, `Cmd/Ctrl+Enter` Commit, `M` Audio Mute (default OFF), and `?` shortcut sheet.
- **Sideline dimming & hint safety:** Viewing a sideline off the root/mainline dims board squares to ~60% with a clear `Return to Root (Esc)` pill. Touch/mobile hint reveals require a 450ms press-and-hold radial fill (desktop supports deliberate `H`).

## Operational and accessibility states

Distinguish model download/initialization from audit progress; both preserve the visible draft. Empty personal queues offer curated practice. A failed import or worker offers retry/continue-later without treating an operational error as a chess fault. A restored session resumes its actual durable review stage. Self-check error/progress labels do not reveal scores, motifs, candidate omissions or fault locations. Every gesture has a named keyboard/touch alternative; sound/haptic preferences survive reload without being required for completion.
