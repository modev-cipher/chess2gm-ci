# Content plan

Status: started 2026-12-25 with the owner's go-ahead. It says what training content chess2gm makes, in which order, and how each exercise is checked. Rules it follows are in [product decisions](PRODUCT_DECISIONS.md) (2026-12-23 section), [curriculum](CURRICULUM.md) and [exercise model](EXERCISE_MODEL.md). Going online is outside this plan.

## 1. Goal

Help an ambitious club player reach a title, and a titled player reach the next one. Two abilities matter most: throwing out bad moves quickly, and calculating long lines without missing the opponent's best reply. The player must meet them without warning, as in a game.

## 2. What we measured

Points are winning chance lost per player in one game (0 to 100 for each move, losses under 2 ignored).

| Players | Player-games | Points lost per game | In big mistakes (20+) | In small ones (2 to 10) | From an equal position | While already winning |
| --- | --- | --- | --- | --- | --- | --- |
| Under 1400 | 527 | 149 | 62 % | 21 % | 49 % | 43 % |
| 1400 to 1800 | 434 | 127 | 52 % | 26 % | 55 % | 35 % |
| 1800 to 2200 | 193 | 111 | 44 % | 32 % | 59 % | 31 % |
| Title level (60 championship and Olympiad games) | 120 | 52 | 7 % | 74 % | 80 % | 12 % |

- Club players need to stop big mistakes and to finish won games.
- Title players rarely make big mistakes. We searched 141 of their small slips again, deeper: 50 were real and 91 were search noise. So the 52 and the 74 % are probably too high. In 41 of the 50 real slips the better move was quiet: no capture, check or promotion. Tactics puzzles alone do not train that.
- The middlegame holds 67 % to 78 % of the loss in every group.
- Limits: the first three rows are online rapid games with Lichess evaluations; the last is slow over-the-board chess with our own short Stockfish search, and it mixes masters of different strength. Compare the pattern, not the exact numbers. The numbers do not say which exercise improves a player; no one has measured that for our exercises.

## 3. What already exists

- The app: the surprise mix, multi-move lines on the server, positions where several moves are right, play-out against an engine, lessons, the PRO lock and the import checks.
- The content: 15 exercises and 1 lesson. This is the gap.
- 6,217,718 Lichess puzzles (CC0). 430,966 pass our filters for reliable ratings, and 300 of 300 sampled ones passed our engine check. Those filters start at rating 1600, so the easy level needs a lower range with its own check.
- 40 books with permission. A tested finder for puzzles in games, still a prototype.

### How this plan was investigated

- **Rules.** Consistent with the 2026-12-23 decisions. One limit must change for hard quiet moves (section 5).
- **Reuse.** Existing import checks, mix, line play and Lichess filter; only the finder and the book reader are new.
- **Prior art.** Lichess finds puzzles by following a line while one move is clearly best. That drops quiet moves, failing sacrifices and "mate or free piece", so it covers kinds 1 and 3 well and the others only partly.
- **Evidence.** The measurements above, and earlier finder tests on 100 games: 137 puzzles, about 29 seconds a game on one core, only 3 of kind 2.
- **Rejected.** Leaving the finder until after launch (kinds 2, 4, 5, 6 and 7 need it); dropping the sacrifice kind (judging sacrifices is a main goal); starting with thousands of puzzles (quantity is not the problem).

## 4. The eight kinds of exercise

| Kind | What it trains | Source | Format in the app |
| --- | --- | --- | --- |
| 1. One look | Seeing a free piece or a short mate when not looking for it | Games, Lichess puzzles | One move |
| 2. Do not be greedy | Finding mate or a bigger gain when a free piece is offered | Games, Lichess puzzles | One move, with "a better move exists" |
| 3. Long calculation | Lines of 3 to 8 moves, with the opponent's best defence | Lichess puzzles, tactics books | Multi-move line |
| 4. Does the sacrifice work? | Judging a sacrifice: half work, half fail | Games, books | Line if it works; several right moves if it fails |
| 5. Quiet move | Improving the position when nothing is forced | Games, positional books | Several right moves |
| 6. Defend | Finding the move that holds, before it is too late | Games | One move or line |
| 7. Win a won game | Keeping the advantage to the end | Games | The critical move in the mix; the full play-out as its own session |
| 8. Endgame | Exact positions, then changed versions where the rule stops working | Exact endgame results, endgame books | Play-out, as its own session |

The type is never shown before the answer. Easy, normal, hard and "just a sound move" keep the owner's shares (55, 15, 10 and 20 %). Inside them, the level decides which kinds come most. This table is our starting choice, not a measured result. Endgame play-outs are separate sessions at every level, because the mix serves single positions only.

| Level | Most of the training | Less of it |
| --- | --- | --- |
| Easy | 1, 2, 7 | 3, 4, 5, 6 |
| Medium | 3, 4, 6, 7 | 1, 2, 5 |
| Hard | 3, 4, 5, 6 | 1, 2, 7 |

## 5. Checks for every exercise

1. Legal position with the right side to move.
2. Stockfish at the stored depth, then a deeper second search. If the answer changes, the exercise is dropped.
3. For lines, the opponent's replies are checked as deeply as the player's moves.
4. A failing sacrifice must lose at least 12 points against its best answer, and another move must keep the position. The refutation is stored, so the explanation can show it.
5. Quiet moves: no forcing win and no strong threat in the position; an unclear position is dropped. Today a move losing up to 5 points counts as fully right (`SOUND_FULL_MAX_LOSS`). That accepts many of the slips title players make, so hard quiet moves need a stricter limit: 2 points for full, 5 for partial, only where a deeper search confirms the gap.
6. Positions with seven pieces or fewer wait for exact endgame results; two engine searches can agree on a wrong draw.
7. Book boards: two different readings and an image matcher agree on all 64 squares, side to move, board direction, castling, en passant and exercise number. Then Stockfish checks the book's answer, then the owner looks at 50 random pairs per book.
8. No duplicate position, no player name, no game link.

When a check is unsure, the exercise is dropped. We have far more positions than we need.

## 6. Order of work

| Step | What is made | Done when |
| --- | --- | --- |
| 1. First 200 | 25 each of kinds 1, 2, 3, 4, 6 and 7, and 50 quiet moves. Kinds 1 and 3 start from Lichess puzzles; the finder is rebuilt in Rust for the others | A deeper search changes no answer; the owner solves 5 of each kind on a simple private page, and any kind with 2 or more poor ones is reworked |
| 2. First tactics book | One Yusupov book, tactical chapters | 50 held-back boards with zero reading errors |
| 3. First lessons | 12 lessons, two per skill, each with a clear example and one where the idea fails | Every move checked by the engine; the owner reads all 12 |
| 4. First positional book | *Grandmaster Preparation: Positional Play*, for kind 5 | Same checks as step 2, and the book's move agrees with the engine |
| 5. Exact endgames | Endgame results for up to five pieces, then *100 Endgames You Must Know* | Every result is exact |
| 6. Grow to 2,000 | More of the kinds that worked in step 1 | Two or three players above 2200 have tried the hard ones; the release minimum in curriculum section 7 is met, counting FREE and PRO apart |
| 7. After launch | Live pool from players' games, openings, more books, grandmaster games | Each has its own plan |

Step 1 tests whether we can make good exercises of each kind. It cannot show that they improve a player. 2,000, split evenly over three levels, lasts one player about two months at 20 a day. Quantity is easy to add later; kinds 4 to 7 are the hard part, so they are tested first.

The board screen comes after step 1, so it is designed around real exercises. Explanations come after it.

## 7. Risks

- **Nobody at title level has tested it.** The owner can judge club level only. Two or three players above 2200 must try the hard exercises before we call them title training.
- **Levels are guesses at first.** Lichess puzzles come with ratings; our own do not, so they start as easy, medium or hard and are corrected from results.
- **Quiet moves are the hardest to check.** If fewer than half of the 50 survive, we rely on the positional book for that kind.
- **Book content reaching the public CI mirror.** Book exercises live in a folder excluded from the mirror, with a check that stops the push.

## 8. Owner decisions

- 2026-12-25: the owner confirmed that permission for grandmaster games, including championship and Olympiad games from Chess.com, was arranged before the project started. Their positions may become exercises, for PRO accounts and the training pool only, like every grandmaster game.
- 2026-12-25: ask the owner for two or three testers above 2200 when step 6 is reached.
- 2026-12-25: after solving a few samples from the first 200, the owner approved their level and ideas and does not need to solve five of each kind. Still open from step 1: only 5 of the 25 sacrifice exercises fail, about half were planned, and none is rated 2200 or higher.
