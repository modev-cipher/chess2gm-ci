# Approved Stockfish server artifact

The approved pin is the official Stockfish 19 Linux x86-64 universal release. Its archive digest matched the release metadata. On the local Linux x86-64 host the extracted executable returned `uciok` and `readyok`. The NNUE exported by the executable had the same SHA-256 as the independent upstream NNUE download. The [artifact record](artifact.json) contains the exact hashes, byte lengths and source offer. [Official release](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19)

Set `CHESS2GM_ENGINE_PATH` to the extracted executable and place the pinned NNUE file beside it. Startup hashes both files and registers their evaluator descriptor in PostgreSQL. `GET /api/health/ready` reports file verification in `X-Chess2GM-Audit-Engine`. The existing health JSON and database readiness status retain their meaning. A missing or mismatched file leaves evaluation workers disabled and the API serving. Production UCI execution is tracked separately.

Stockfish's release archive includes its GPL version 3 license text, notices and source. Keep the exact upstream archive and corresponding source material together with the verified NNUE. The source-offer procedure applies if a server image is distributed. Client distribution remains a separate decision. [Upstream terms and distribution contents](https://github.com/official-stockfish/Stockfish/blob/sf_19/README.md#terms-of-use)

The owner approved this exact server artifact on 2026-11-19. The fixed search options and limits in the [engine lock](../../../../apps/api/engine.lock.json) are provisional until the capacity run.
