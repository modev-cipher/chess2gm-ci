# Stockfish 19 score excerpts

These are local Stockfish 19 UCI outputs recorded with the approved executable and NNUE. The files retain search info and bestmove lines. The mate files retain the final three info lines. The stockfish process used one thread and 16 MiB hash.

| Fixture | Starting position and path | Search limits |
| --- | --- | --- |
| `quiet-black.uci` | Initial position, then `e2e4` | 100,000 nodes or 500 ms |
| `aspiration.uci` | Initial position, then `e2e4` | 5,000,000 nodes or 2,300 ms |
| `mate-positive.uci` | `7k/8/Q4K2/8/8/8/8/8 w - - 0 1` | 100,000 nodes or 500 ms |
| `mate-negative.uci` | Same root, then `f6g6` | 100,000 nodes or 500 ms |
| `mate-black.uci` | `8/8/8/8/8/q4k2/7K/8 w - - 0 1` then `h2h1` | 100,000 nodes or 500 ms |

The fixtures verify the recorded score interpretation. Search timing and move selection can vary across runs.
