# Lichess CC0 Puzzle Evaluation Report

- Total CSV rows scanned: 6217718
- Rows passing noise/band filters (RD <= 100, Pop >= 75, Plays >= 250): 430966
- Sample size: 300 (seed=42)
- Band counts in sample: Band 5 = 150, Band 7 = 150
- Rating spread (overall): min 1600 / p50 2047.5 / max 2543
- Rating spread (Band 5): min 1600 / p50 1775 / max 2042
- Rating spread (Band 7): min 2053 / p50 2159.5 / max 2543
- Engine config: depth=20, MultiPV=4, minWinProbGap=0.12, winningWpThreshold=0.8, dryRun=False
- Passed: 300 / 300
- Combined multi-solution rate (DUAL_MATE + SECOND_LINE_ALSO_WINNING + INSUFFICIENT_WIN_PROB_GAP + ALTERNATIVE_ALSO_GOOD): 0 / 300 (0.0%)

## Breakdown by Motif Bucket

| Motif Bucket | Band 5 | Band 7 | Total | Passed |
| --- | --- | --- | --- | --- |
| back-rank-and-mating-nets | 50 | 50 | 100 | 100 |
| deflection-and-decoy | 50 | 50 | 100 | 100 |
| double-attack-and-forks | 50 | 50 | 100 | 100 |

## Breakdown by Lichess Tag

A puzzle can carry several tags, so rows overlap.

| Tag | Band 5 | Band 7 | Passed |
| --- | --- | --- | --- |
| attraction | 29 | 30 | 59 |
| backRankMate | 2 | 1 | 3 |
| clearance | 18 | 7 | 25 |
| deflection | 19 | 27 | 46 |
| discoveredAttack | 20 | 22 | 42 |
| doubleCheck | 2 | 1 | 3 |
| fork | 38 | 37 | 75 |
| mateIn2 | 31 | 19 | 50 |
| mateIn3 | 23 | 33 | 56 |
| skewer | 10 | 6 | 16 |
| smotheredMate | 1 | 0 | 1 |

## Breakdown by Reason

| Reason | Count |
| --- | --- |
| PASS | 300 |
