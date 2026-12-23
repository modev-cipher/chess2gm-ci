# Horizon: design review and rebuild (2026-12-22)

> The latest direction is the [sixth pass](#sixth-pass-one-frame-for-every-page-2026-12-23), with the [seventh](#seventh-pass-a-character-of-its-own-2026-12-23) for the landing page. Earlier passes are kept for their reasoning; where they differ, the latest one wins.

Scope: every signed-in screen, the landing page and the workbench of the Still Board shell in `apps/web`. The legacy shell (`?fixture=1`, `?shell=legacy`, `/dev/*`) was left alone. No product rule, contract or API changed.

## The idea

Every player has a horizon: the move where calculation stops. That is what chess2gm trains, and a lit horizon is already Torkiv's signature. The product now has one shape for it, a single arc, and the shape always means the same thing: how far you have come along something, and where it ends for now.

| Place | What the arc shows |
|---|---|
| Landing | A real line you can drag through. It turns blue one move past "Your horizon". |
| Today | The session, across the full width of the window. Positions sit on the arc and it turns gold behind you as you finish them. Pro players pick a session length on the same arc. |
| Games | The positions waiting from your own games. |
| Workbench | The line you are calculating, one mark per move. |
| Receipt | One road that forks where your line and the checked line part. |
| Progress | Your rating between its baseline and your goal, with the likely range drawn on it. |
| Session complete | The finished arc, each mark opening its receipt. |

Two colours carry meaning everywhere. **Gold is only ever the player's own thinking. Blue is only ever the product acting or speaking.** A player can tell whose idea they are looking at without reading a label.

## Investigation

1. **Project contracts.** [Product decisions](PRODUCT_DECISIONS.md), [design rules](DESIGN_SYSTEM_AND_UX.md) and [journeys](USER_JOURNEYS.md) bound the work: no location before pinpointing, no hints in Strict, the receipt only after resolution, no depth shown as improvement, consistency kept apart from learning. The design rules leave palette, type, shape and motion open, so nothing here overrides a specification.
2. **Reuse.** Boards, pieces, receipts, preferences and capture logic were kept. One arc helper in `components/Horizon.tsx` draws every horizon. Literata and Geist come from Torkiv's own sites with their licences.
3. **Prior art.** Sources are listed under Research.
4. **Root cause and checks.** 88 baseline captures were taken across screens, sizes and themes before any change. Each defect below was reproduced in the running app, then checked again after the fix.
5. **Design.** Rulings are listed below with the reason for each.

## What the review found

| # | Finding | Now |
|---|---|---|
| 1 | Nothing tied the product to Torkiv | Torkiv's typefaces, blue, and lit horizon |
| 2 | 42 font sizes, 33 corner radii and 11 weights in the shell's styles | 8 text steps, 5 radii and 3 weights as tokens; a few exceptions remain inside board artwork |
| 3 | Amber meant "you", "primary button", "selected", "goal" and "focus" at once | Gold means the player's thinking only |
| 4 | Training days used the same green as "Improving" | Consistency is neutral |
| 5 | The default Wood board never showed its wood | Fixed in `tokens.css` |
| 6 | Frame coordinates drifted away from their squares | Fixed in `board.css` |
| 7 | An undefined colour removed the halo behind arrows | Arrows have a dark casing and stay readable on every board |
| 8 | The workbench sat left with an empty column beside it | Board and notebook are one centred pair |
| 9 | A receipt could say "Clean" beside an amber "Diverged" | A line that held up is never marked as a fault |
| 10 | Today gave every card the same weight | One session, then quiet supporting facts |
| 11 | On a phone, Start session sat behind the tab bar | It is visible on the first screen at 390 × 844 |
| 12 | "Import games to start" did nothing for players who already had games | It opens Games |
| 13 | The username placeholder was drawn as a second box | Fixed in `cohesion.css` |
| 14 | 14.5px inputs made iPhones zoom in on focus | Every text input is 17px |
| 15 | Openings showed raw positions and `g1f3` | Moves read `Nf3`; the raw position is behind "Start from another position" |
| 16 | Archive showed `HTTP_ERROR` | It says what happened and what to do |
| 17 | The session summary printed "1 1 week" | "1 week in a row" |
| 18 | The interface font had no licence file | Removed. All six font files now ship with their licence |
| 19 | No page icon | The horizon mark, later replaced by the knight |
| 20 | On a phone, a long Plan value was squeezed to one letter per line | It reads "Included" |
| 21 | The sign-in and guest sheets showed raw browser buttons, because button styles stopped at the page and sheets open outside it | Sheets use the shared buttons, and a browser test guards them |
| 22 | For a brand-new account, Today asked for an import twice and crushed the mode description into a narrow column | One message and one button above an empty horizon |
| 23 | Local test sign-in failed at `localhost:5173` and showed `ORIGIN_FORBIDDEN` | `npm run local` accepts both local addresses, and request errors read as plain sentences |

## Rulings

| Ruling | Reason |
|---|---|
| The board follows where you play: chess2gm, like Chess.com, like Lichess, or tournament vinyl | Strong players read familiar boards in chunks, so the first minute should not be spent relearning colours |
| Only colours and coordinate placement are matched; every piece stays our own artwork | Comfort without copying anyone's assets |
| The theme follows the device until the player chooses | Dark was forced on everyone; reading research favours dark text on light for many people, and the choice is theirs |
| Dark is deep navy and light is cool grey, never pure black or white | Less glare in long sessions |
| Literata for headings, moves and large figures; Geist for the interface | A book voice for chess, a quiet one for controls |
| The likely range is always drawn on Progress | Uncertainty hidden behind a hover is easy to miss |
| The landing page opens with a line to play through instead of a claim | The product is understood by feeling the missed move |
| The landing line plays once, stops when touched, and does not play with reduced motion | One moment of motion, under the player's control |
| Words a club player uses: "moves" for "plies", "the lines part" for "diverged", "checked line" for "verified critical" | Nobody should need our vocabulary to read their own game |
| No streak warnings, no confetti, no comparison with other players | Calm is part of the product, and broken streaks push people away |

## Research

- Dark text on light helps reading: [Piepenbrock and others](https://docserv.uni-duesseldorf.de/servlets/DerivateServlet/Derivate-31413). [Other results](https://pmc.ncbi.nlm.nih.gov/articles/PMC5213401/table/T0002) are mixed, which is why both themes are kept equal.
- Expert players take in more of a familiar board at a glance: [Reingold and others](https://www.cs.umb.edu/~marc/pubs/reingold_et_al_psysci2001.pdf).
- Interesting but irrelevant detail reduces learning: [summary of the seductive-details research](https://www.sciencedaily.com/releases/2020/03/200319103223.htm). This is why the workbench has the least decoration.
- Effort rises as a visible goal gets closer: [Kivetz and others](https://business.columbia.edu/sites/default/files-efs/pubfiles/1200/goalgradient.pdf). This supports the session arc.
- Broken streaks discourage people: [INSEAD](https://knowledge.insead.edu/marketing/consumer-streaks-are-motivating-key-keeping-them-alive).

These support the choices. None of them measures chess2gm. Whether the redesign helps players calculate better is untested, and the Chess.com-like and Lichess-like colours were matched by eye from general knowledge, not taken from either site's published values.

## Second pass: controls and words (2026-12-22)

The owner's verdict on the first pass was that the controls still felt cheap and generic and there was too much text. That was right: the first pass restyled screens and left ordinary parts in them. This pass went in the order user experience, research, then components.

**What was wrong**

| Finding | Now |
|---|---|
| One outlined pill did four jobs: switch a view, pick a mode, fill a form, filter a list | One control per job (table below) |
| Quick Review said "nothing due" four times on one screen | One line |
| Today repeated the week (already in the top bar), reviews (already in Quick Review) and past receipts (already Archive) | Removed |
| The mode picker sat open on five screens although people rarely change it | It lives beside Start (shown in full again since the sixth pass, in one line) |
| The arc was boxed inside an outlined card | It runs the width of the window and the page is built around it |
| Import asked for the site first, and its button looked disabled | One field that also accepts a pasted Lichess or Chess.com profile link and picks the site itself |
| Weekly goal had both an "Off" option and a pause switch that did the same thing | Seven pips and one switch |
| "Start short warm-up" offered reviews when none were due | Removed |

**Which control to use** (`components/Controls.tsx`, `styles/controls.css`)

| Job | Control |
|---|---|
| Start the next thing | `StartButton`, at the foot of the first panel |
| Choose how much help | `ModeChoice` above a start button, `ModeMenu` in the session bar, `ModeTiles` where choosing is the point |
| List anything | `ListRow` in a `Panel` |
| Show a figure | `Meter`: fuller is better |
| Change what the page shows | `ViewSwitch` or `Tabs`: plain words, with a line under the current one |
| Pick one short value | `Choice`: a sliding thumb in a borderless track |
| Turn something on or off | `Switch` |
| Set a number of days | `PipPicker` |
| Bring games | `ImportField` |
| Type something | One text box: 46px tall, 13px corners, an outline; a button beside it is the same height |

**What measuring found.** The owner then spotted "Username" cut off in the landing page's import field: it adapted to the page's width, not its own. `tests/browser/components.spec.ts` now measures 20 screens at six widths for cut-off words, controls wider than their container, sideways scrolling and text boxes with their own shape. Putting the bug back makes it fail. It also led to these fixes: the top bar spilled off the page at tablet width, the workbench notebook was 19px wider than its panel at 1024px, text boxes came in four shapes, and workbench icons shrank to 34px on phones.

**Lichess and Chess.com marks.** Lichess allows its logo ["only … to refer to lichess.org"](https://github.com/lichess-org/lila/blob/master/COPYING.md). Chess.com's [user agreement](https://www.chess.com/legal/user-agreement) forbids using its trademarks without prior permission, and its [brand page](https://www.chess.com/article/view/chess-com-brand-resources) offers files for content without mentioning apps. Using one real logo beside a plain name would look uneven, so both sites are marked with our own small board in the colours their players know. If Chess.com gives written permission, both logos can replace them in `SiteBoard`. This is a reading of the published terms, not legal advice.

**Sources:** a switch is for one setting that takes effect at once ([Nielsen Norman Group](https://www.nngroup.com/articles/toggle-switch-guidelines/)); a segmented control is for closely related choices ([Apple](https://developer.apple.com/design/human-interface-guidelines/segmented-controls)); supporting parts should recede and structure should be "felt, not seen" ([Linear](https://linear.app/now/behind-the-latest-design-refresh)); a sensible time control is already chosen and one button starts the game ([Chess.com](https://support.chess.com/en/articles/8584509-how-do-time-controls-work-on-chess-com)); people read about a fifth of the words on a page ([Nielsen Norman Group](https://www.nngroup.com/articles/how-little-do-users-read/)).

**Trade-off:** `Choice` and buttons no longer have an outline. Their text keeps its contrast and forced-colours mode draws an outline, but the filled shape alone is below 3:1 against the page.

**Wording to confirm:** Today says "Deep session" where [product decisions](PRODUCT_DECISIONS.md) call the mode "Deep Workbench".

## Third pass: less theme, more chess (2026-12-22)

The owner's verdict on the second pass: the persona is right but overfitted, and the horizon is a good idea executed badly. Both were true. This section replaces every earlier statement in this document about "one arc".

| Finding | Now |
|---|---|
| One glowing curve was the hero of Today, Games, Progress and Session complete, and a small arc marked every tab. It read as a space app and told the player nothing | The arc is gone from tabs, Games and Progress; the horizon returned in a new form in the fourth pass |
| "Horizon" means the move where calculation stops, but it was drawn as a landscape | It is a dashed mark in the line of moves: seen on one side, missed on the other. See the fourth pass for where it appears |
| Positions were numbered dots | They are boards in the player's own colours: finished ones show the position, the rest stay face down |
| The receipt drew the same comparison twice, as a graph and as two rows of moves | Two aligned rows, with the horizon running through both |
| Today, Games and Session complete had their own centred layout | They start with a title on the left, like every other page |
| Archive put an outlined, coloured tag and "Open receipt" on every row | Plain words and one arrow |
| The opening editor showed raw positions and `g1f3` | It reads "Move 2, White to play" and `Nf3`, like the Openings tab |
| **Bug:** for Pro players, Continue on Today built a new plan and dropped the half-finished session | It resumes where the player stopped |
| **Bug:** an old receipt opened during a session offered "Next position", which logged the old board as the current one and skipped a position | It offers "Back to Today" and leaves the session alone |

**Demo data.** A local build can show every screen filled in: account menu, sign-in sheet or an empty Today. `src/dev/demo.ts` answers the API inside the browser, so nothing reaches the server or the database, and no position is marked as verified there. Its answers are forced mates from well-known games, checked by the rules of chess in `demoPositions.test.mjs`. Ratings, games and rates are invented. A badge marks the mode, and production builds do not contain it. Play-out, unseen tests and imports are not part of it.

## Fourth pass: the horizon, done properly (2026-12-22)

The third pass removed too much. The owner's point was that the horizon is the right idea, overused and badly drawn, not that it should go. torkiv.com shows how it works:

| On torkiv.com | In the first two passes here | Now |
|---|---|---|
| Once, on the home page; every other section is plain | On four screens and every tab | Three moments: arrive, start, finish |
| Wider than the window, a one-pixel edge, two layers of dawn, real darkness below | At most 168px tall, with one blurred stroke | The same construction as torkiv.com |
| The introduction stands under it | Buttons were fixed to the curve | Boards and the one action stand under it |
| The company's words light up as they are read | Nothing changed | The light follows the next board, grows with each finished one, and breaks on the landing page when the line goes past what the player saw |

The landing page puts the example around the board: "You saw" on one side, "Past your horizon" on the other, dim until reached. Text over the light was measured against the rendered pixels in both themes at 1440px and 390px, and is at least 4.5:1.

## Fifth pass: one wall of lights, and motion checked frame by frame (2026-12-22)

The owner's correction: torkiv.com was never about the horizon alone. Look at the whole site, how it moves, how its parts are linked, learn from the sites designers praise most, and fix every choppy transition.

**What torkiv.com is made of.** Recorded frame by frame: the header builds itself from small lights, product links dissolve the page into lights that spell the next page's name, product pictures stand on a blue field of dots, headings arrive as dots and fill in, one highlight glides between menu items, and a step list drives the figure above it. The dissolve uses an 8×8 matrix, the size of a chessboard. That is the link this product was missing.

**What the frames showed here.** Every scene was recorded at up to 60 frames a second, and the share of the change carried by its biggest single frame was measured.

| Scene | Before | After |
|---|---|---|
| Opening the app | White flash, signed-out page, then the real page | The real page rises out of the dark once |
| Today to a position | A loading box, then the board, in two cuts | The next board grows into the real one, about 70 frames |
| Tab to tab | One or two frames | One cross-over; the tab mark and its light travel |
| Commit | A blurred window in, then out, then a new panel, all cuts | One small sheet grows from the button; a gold ring leaves the board |
| Menus, sheets, tips | Appeared and vanished | Grow from what opened them, and can be reversed |
| Replaying a line | Pieces jumped | Pieces glide |

**Defects found on the way and fixed:** the white flash in the dark theme; the signed-out page shown to signed-in players while loading; the commit button spilling out of its panel; two confirmations in a row; "Checking your analysis" written three times; the board dropping 8px on the first move; arrows that waited most of a second before appearing; the old stage flashing back after a second attempt; Back losing the scroll position; text nudging as fonts arrived.

**Two traps in the first version of this pass, both found by looking at frames.** The browser paints a named layer above the page behind it, which hid the page during a switch. And while a switch runs, the browser sends every press to a picture of the page, so quick presses were lost for up to 450 ms; they are now caught and passed on.

**Sources.** Emil Kowalski, [Great animations](https://emilkowal.ski/ui/great-animations): quick, purposeful, interruptible, none for the keyboard. Rauno Freiberg, [Invisible details of interaction design](https://rauno.me/craft/interaction-design): spatial consistency, and less motion the more often something happens. Vercel, [Web interface guidelines](https://vercel.com/design/guidelines): show nothing for short waits, anchor motion to its origin, restore scroll. Linear, [A calmer interface](https://linear.app/now/behind-the-latest-design-refresh): "Don't compete for attention you haven't earned." These are the views of respected practitioners, not controlled studies.

**Eye comfort, after the owner's test.** Resting the mouse on the headline made it hard to read. The first contrast check had missed this, because it compared the text with the *average* brightness behind it, and the trouble was the pattern: dots up to 3.75 times brighter than the ground between them, behind 152 pieces of text. The wall now keeps its dots away from words and controls, the light under the mouse is weaker, and all dots are softer. Eleven pieces of text still have a ground that varies by more than a quarter, at most 1.44 times, on the smooth glow and on sheets rather than on dots.

**Measured.** 3,010 text samples over 13 screens, two themes and two sizes, with the pointer's light resting on the words: all at least 4.5:1, or 3:1 for large text. At rest the wall draws nothing. With the pointer moving at double pixel density it held 60 frames a second on the development Mac. Without a graphics chip the wall becomes a still gradient.

## The logo (2026-12-22)

The owner asked for a mark in the spirit of txtCaster and Nexuq. The arc and dot it replaces shared nothing with them. Ten first sketches were compared at 16 to 130 pixels in both themes: a C that a knight's move turns into a G, two moves around a square, a c2 monogram, and a 2 that is a knight. The G was tidy but could be any company's. The knight won because it says chess at a glance and is already a letter of the name. Its first version had two equal slopes meeting at a point and read as a house with a lit window, so the crown behind the ear was flattened. The rules are in the [interaction and UX specification](DESIGN_SYSTEM_AND_UX.md). A short web search found no other mark that joins a knight with a 2; that is not a trademark clearance.

## Not covered

- The measurements of light, contrast and frame rate were made by hand in Chromium with a real graphics chip. The automatic tests run without one, so they check behaviour, not the light itself.

- No session with real players has been run.
- Most states were reviewed with sample data. A new, empty account was also checked against the real local server. No position was solved on it, because the local Mac setup has no verified engine and therefore no playable positions.
- The Tauri mobile shell was not opened.
- The second pass ran the live end-to-end test against the real server with its scripted stand-in engine.
- The legacy shell keeps its old look apart from its font.

## Sixth pass: one frame for every page (2026-12-23)

The owner found every page except Settings badly laid out: a menu that ran off the bottom of Today, numbers drawn in dots where positions should be, drill pictures nobody could read, and a session menu that covered the page. On Progress they asked for colours that are easier to tell apart, less to work out, and a real reward for doing well.

### What Settings did right, and the others did not

Settings has columns that fill the width, real boards as pictures, and a live board beside the choices. The other pages were one tall column of abstract dots, with the action below the fold and nothing to the right.

| Finding | Now |
|---|---|
| Each page had its own shape, title height and gaps | Two shapes: a **table** (board left, choices right) and a **sheet** (wide column, narrow column that stays in view). One head line, one width, and the top bar's contents line up with both |
| At a 1000 × 568 window the start button of Today, and the whole panel of a session, were below the fold | Board and next action are on the first screen; a browser test holds this at two sizes |
| Unopened positions were numbers drawn in 64 dots | A plain numbered step. The big board shows the pieces in their starting places, which every player reads as "ready" |
| Drill pictures were glyphs made of dots | A close-up of a real position with the one move that explains the drill. Resting on a drill plays the position out on the big board |
| Archive said "Mixed analysis, 17 Dec" and nothing else | The outcome comes first, and resting on a row puts its position and first move on the board |
| Five kinds of list row, four kinds of card | `ListRow` and `Panel` |
| The mode menu was one design on Today and another in a session | `ModeChoice` shows all three modes wherever there is room. The session bar has a small `ModeMenu` that never outgrows the window |
| The repertoire had two editors with the same functions | One, in Drills. `/drills/repertoire` opens it |
| "Missed 43%" bars, where longer is worse, stood beside "held 60%" bars, where longer is better | Every bar on Progress is read the same way: fuller is better |

### Progress

- **Three colours, three meanings.** Green is going well, coral is what to work on, grey needs nothing. A word always stands beside green and coral. `npm run check:contrast` now measures these colours against the panel and against each bar's track.
- **Too little to judge is said, not drawn.** Fewer than five positions show their count, the word "Early" and an empty bar.
- **The reward is a fact.** The road from baseline to goal has a mark every 50 points. A mark passed is stamped in the player's gold and named: "You passed 1550". The next one is always near: "24 points to 1600". Close to the end only the goal is left, because [near steps help at the start and the whole goal helps at the end](https://www.gsb.stanford.edu/index%2Ephp/faculty-research/publications/planning-multiple-shopping-goals-marketplace), and [effort rises as a goal gets closer](https://business.columbia.edu/faculty/research/goal-gradient-hypothesis-resurrected-purchase-acceleration-illusionary-goal).
- **It is played out once.** The first time a gain is seen, the number climbs, the mark is stamped and a ring of gold light leaves the card. After that it simply stands there. A gain is only claimed when the [reliability rule](MEASUREMENT_AND_PROGRESS.md) allows it, and a loss is stated without a scene.

### Rulings

| Ruling | Reason |
|---|---|
| The board you play on is always left; a board that previews a setting is right | Chess.com, Lichess and our own session already put the board left. Settings and Start show the result of a choice |
| The board keeps its place and size from page to page, and pieces walk to the next position | Nothing has to be found again, and a new position is seen being built |
| A position that has not been started is never shown, only counted | Seeing it early would spoil the first attempt and count it as seen |
| A lesson's board appears when the lesson is opened, not when the pointer passes | The server records a lesson's boards as seen when it is fetched |
| The wall of lights stays in the background only | It is the family's look. It does not carry information any more |

### Research

- A [supporting pane](https://developer.android.com/develop/adaptive-apps/guides/canonical-layouts) beside the main content, about 70 to 30, falling to one column on small screens.
- [Labels stay visible, and icons need meaning people already know](https://www.nngroup.com/articles/icon-usability/). Players know pieces and arrows; they did not know our glyphs.
- [A menu is limited to the space that is left](https://radix-ui.com/primitives/docs/components/popover), and [aligned edges carry hierarchy better than decoration](https://linear.app/now/how-we-redesigned-the-linear-ui).

### Checked

Text contrast was measured on nine pages, in both themes, at 1000 × 568 and 390 × 844: 1,320 pieces of text, none below 4.5:1 (3:1 for large text). Page changes, the drill preview and the Progress reward were recorded and read frame by frame in Chromium. Example positions were replayed through the product's own rules: the mate is mate, and the defensive example has one legal move. Safari, Firefox and real phones were not tested.

## Seventh pass: a character of its own (2026-12-23)

The owner likes the landing page but found that it reads as a copy of torkiv.com. Side by side, the two share the header, the centred serif headline, the blue light and the curved horizon, and none of those is about chess. The ruling is to keep all of them, because they say "a Torkiv product", and to add the least that could only belong to chess2gm.

| Ruling | Reason |
|---|---|
| The logo's knight stands on the horizon as a whole piece, with the same ear, cut corners and gold eye | The logo's own shape is a 2. Alone on the horizon it reads as a number, and mirrored as an S |
| It stands on the side the line has reached and jumps the board to change side | A knight is the only piece that jumps. The jump shows the headline: from the line you saw to the one you did not |
| It lands, then turns to look back at the board | It is the one playful moment on the page |
| In the dark theme it is a silhouette against the light; in the light theme it is the logo's blue | Each stands out from its sky without a new colour |
| The dots behind every screen stand on the pale squares of a chessboard | The family's light, on our own ground. Half as many dots is also calmer |
| No knight on Session complete or any working screen | The board and panels cover the horizon there, and a mascot beside a calculation would distract |

The jump was read frame by frame in Chromium, in both directions, called back in the air and with reduced motion. That last check found that the reduced-motion rules cancelled durations but not delays; they now cancel both. Safari, Firefox and real phones were not tested. Without a graphics chip there is no horizon, so the knight is not shown either.

## Before merging: an independent review (2026-12-23)

A separate review of the logic, the product rules and 44 screenshots found faults that the passes above had missed. Each was checked in the code before it was changed.

| Finding | Now |
|---|---|
| Progress showed a rating without its likely range or its game counts, against the design rules and this document | The range is a labelled bracket over the road, and the games and baseline are written under the figure |
| The fonts shipped without their licence texts | Both texts ship with the web app and are linked from the About page |
| A finished position reopened in another tab could still advance a new session | It is checked against the session as it stands when the button is pressed |
| Reloading a page lost the player's place, and leaving a page early could remember the wrong one | Places are kept for each visit and survive a reload |
| Quick review no longer said what kinds of review were due | It says how many are the same, related or kept |
| On phones, rows showed through and under the bottom bar, and tab rows ended without a sign that they go on | The bar is solid and the rows fade at the edge |
| Openings asked for `e2e4` | It takes `Nf3`, and still takes the old form |

Kept as they are: the mode filter on Progress is a filter over results, so it stays a line of tabs and not the picker that starts a session; the workbench keeps "White to move" above a board that does not move.
