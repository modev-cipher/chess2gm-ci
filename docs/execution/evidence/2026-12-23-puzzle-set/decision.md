# T-031-05: can the Lichess CC0 puzzles supply our Tactics items?

Status: **accepted by the owner on 2026-12-23** for training items, under the rule below. Nothing has been imported yet.

## What was measured

| Question | Result |
| --- | --- |
| Licence at the source | [database.lichess.org](https://database.lichess.org/) says the exports are released under Creative Commons CC0. Read on 2026-12-23 |
| Export used | 6,217,718 puzzles, server date 2026-12-01, hash in [source.txt](source.txt) |
| Left after our quality filters, rating bands and theme tags | 430,966 |
| Sample | 300 (seed 42): 50 for each of three themes in each of two rating bands |
| Solution confirmed by Stockfish 19 (depth 20, four lines) | 300 of 300 |
| More than one good move | 0 of 300 |
| Difficulty | Band 5: 1600 to 2042, median 1775. Band 7: 2053 to 2543, median 2159.5. These are Lichess puzzle ratings, and both bands lean towards their lower end: 98 of the 150 Band 7 puzzles are in its lowest third |
| Side to move | White 177, Black 123. No theme is above 63% for one side |
| Length | Two to six player moves; no one-move puzzles |

Run: [CI run 51358566866](https://github.com/modev-cipher/chess2gm-ci/actions/runs/51358566866), code at `c58a155`. Details: [report](report.md), [settings](meta.json), [every puzzle](sample-300.json).

The perfect pass rate was checked for a fault in the test itself. All 866 player moves were recorded: Stockfish judged 752 and the other 114 were checkmates. Every puzzle had at least one move judged by the engine. The smallest win-probability gap between the best and second move was 0.167; our limit is 0.12. Lichess already filters for a single good move, so a high rate is expected. With no failures in 300, the true failure rate is probably below about 1% (95% confidence), for puzzles chosen this way.

## Theme tags

Claude read 50 puzzles without seeing the tags, using the position, the solution and a script that listed captures, checks and attacked pieces. The labels were saved before the answer key was opened. This is one AI reading, not a review by a strong human player.

| Theme the sampler assigned | First reading agreed |
| --- | --- |
| Back rank and mating nets | 24 of 24 |
| Double attack and forks | 13 of 15 |
| Deflection and decoy | 5 of 11 |

The 50 were drawn at random from all 300, so the groups differ in size and the small ones are rough.

Claude then looked again at the eight disagreements, this time with the tags visible. This second look was not blind.

| Puzzle | Lichess tag in our theme | First reading | Second look |
| --- | --- | --- | --- |
| TA-007 | attraction | none (pin) | The rook is drawn onto e6, but the lesson is the pin |
| TA-012 | deflection | double attack | The king is driven off the defence of f4; the tag is fair |
| TA-024 | clearance | mating attack | A quiet attacking move; not deflection or decoy as we teach it |
| TA-026 | deflection | double attack | The king is driven off the defence of c4; first reading was wrong |
| TA-039 | attraction | mating attack | The king is drawn to f7, but the lesson is the attack on g7 |
| TA-049 | attraction, and also fork | double attack | Both are fair |
| TA-011 | discoveredAttack | deflection or decoy | The rook opens the bishop's line; first reading was wrong |
| TA-043 | fork | none | The rook does fork king and bishop; first reading missed it |

So the tags are mostly defensible, but they name **an** idea in the puzzle, not the **main** one. A tag alone cannot choose which lesson a puzzle belongs to.

- `clearance` does not belong in the deflection theme. It is the only matching tag for 20 of that theme's 100 puzzles.
- `mateIn2` and `mateIn3` describe length, not a pattern. Agreement on "ends in mate" does not prove a back-rank or mating-net lesson.
- 52 of the 300 puzzles match more than one theme. The sampler picked one at random.
- True back-rank mates are rare: 3 of 300, plus one smothered mate.

## Accepted rule

Accept the set for **training items only**, under these conditions:

1. Rating deviation at most 100, popularity at least 75, at least 250 plays. Lichess rating 1600 to 2049 for Band 5 and 2050 to 2550 for Band 7, with some Band 7 puzzles from the upper part. No `mateIn1` or `oneMove` tag.
2. Stockfish 19 confirms every player move at depth 20 with four lines, using the same limits as this run.
3. Every imported puzzle is read on a board and given one main theme. Tags only help to find candidates. A puzzle may contain several ideas.
4. `clearance` is not used to find deflection puzzles. Back-rank mates are searched for by their own tag.
5. No puzzle ID or position appears twice, in any theme.
6. Each item keeps its Lichess puzzle ID, the export date and the CC0 source, and is never described as unseen.

Each Tactics theme still needs our own positions where the tactic does **not** work, so CC0 puzzles never fill a whole theme.

Benchmark items stay our own work. These puzzles are public, so a player may already have solved them.

## Not tested

- No strong human player has reviewed the 50 theme readings.
- Whether solving these puzzles improves players.
- Whether Lichess puzzle ratings match our players' game ratings.
- Tags outside the three themes, and puzzles outside the filters above.
