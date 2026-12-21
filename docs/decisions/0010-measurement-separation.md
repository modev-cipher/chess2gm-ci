# ADR 0010: Separate training results, benchmarks and real-game improvement

**Status:** Confirmed by the owner on 2026-11-13. Reliability criteria and all thresholds are provisional.

## Context

Performance during training is a poor guide to learning, and repeated positions measure memory as well as skill. The owner required that the dashboard first answer how much the player has improved, in what areas and against what baseline, and that training performance stay distinct from demonstrated improvement in real games. See [product decisions](../PRODUCT_DECISIONS.md).

## Decision / proposal

- Three kinds of result are reported apart and never merged into one number: real games, benchmark tests on held-out positions, and training.
- The dashboard shows them in that order. The player's own baseline is the default comparison; comparison with other players is off by default.
- Numbers and percentages of change are shown when they pass a stated reliability check. Otherwise the dashboard says no reliable change yet.
- Benchmark positions are never used in training.
- Game analysis reports computed facts. Situation types drive training only after validation. Cognitive causes are not inferred from game moves; a re-analysed position is additional evidence, not proof.
- Per-skill estimates are displayed only when shown to be reliable and to add information beyond the overall estimate.

## Consequences and verification

[Measurement and progress](../MEASUREMENT_AND_PROGRESS.md) defines the measures, checks and display rules. This extends the confirmed separation of consistency from learning progress and the sample-size rules; it replaces none of them. A benchmark counts as evidence of improvement only after it is shown to track rating among chess2gm players. No improvement claim follows from this ADR.
