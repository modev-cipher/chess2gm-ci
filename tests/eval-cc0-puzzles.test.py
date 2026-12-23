#!/usr/bin/env python3
"""Unit tests for scripts/eval-cc0-puzzles.py."""
from __future__ import annotations

import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT_PATH = pathlib.Path(__file__).resolve().parent.parent / "scripts" / "eval-cc0-puzzles.py"
SPEC = importlib.util.spec_from_file_location("eval_cc0_puzzles", SCRIPT_PATH)
assert SPEC is not None and SPEC.loader is not None
mod = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = mod
SPEC.loader.exec_module(mod)


class EvalCc0PuzzlesTest(unittest.TestCase):
    def test_moves_zero_application_en_passant_castling_and_promotion(self) -> None:
        # Applying Moves[0] flips turn and updates halfmove/fullmove cleanly.
        start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        after_e4 = mod.apply_uci(start_fen, "e2e4")
        self.assertEqual(
            after_e4,
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
        )

        # Castling moves king and rook and strips castling rights.
        castle_fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"
        self.assertEqual(
            mod.apply_uci(castle_fen, "e1g1"),
            "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1",
        )

        # En passant removes captured pawn.
        ep_fen = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"
        self.assertEqual(
            mod.apply_uci(ep_fen, "e5d6"),
            "4k3/8/3P4/8/8/8/8/4K3 b - - 0 1",
        )

        # Promotion places promoted piece.
        promo_fen = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1"
        self.assertEqual(
            mod.apply_uci(promo_fen, "a7a8q"),
            "Q3k3/8/8/8/8/8/8/4K3 b - - 0 1",
        )

        # Illegal setup move is rejected.
        with self.assertRaises(ValueError):
            mod.apply_uci(start_fen, "e2e5")

    def test_mate_in_one_accepts_any_legal_checkmate(self) -> None:
        # Use a position where Moves[0] sets up mate-in-1 with two mating moves (d1d8 and e2e8).
        setup_fen = "6k1/5ppp/8/8/8/8/4RPPP/3R2K1 b - - 0 1"

        def prefer_other_mate(fen: str, depth: int, multi_pv: int) -> mod.EngineAnalysis:
            return mod.EngineAnalysis(
                completed_depth=depth,
                lines=(
                    mod.EngineLine(uci="e2e8", mate_in=1),
                    mod.EngineLine(uci="d1d8", mate_in=1),
                ),
            )

        # Moves[0] = g8h8 (illegal? no, h8 is free); White plays d1d8# (engine preferred e2e8#).
        result = mod.verify_puzzle_lines(
            setup_fen,
            ["g8h8", "d1d8"],
            prefer_other_mate,
            depth=20,
            multi_pv=4,
        )
        self.assertTrue(result["pass"], result)
        self.assertEqual(result["plies"][0]["reason"], "MATE_IN_1_ACCEPTED")

    def test_win_probability_uniqueness_logic(self) -> None:
        # +850 vs +700 has raw gap 150 >= 100, but win-prob gap is tiny AND second is winning -> FAIL.
        a_high_cp = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", centipawns=850),
                mod.EngineLine(uci="d2d4", centipawns=700),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_high_cp, min_depth=20)
        self.assertFalse(ok)
        self.assertEqual(reason, "SECOND_LINE_ALSO_WINNING")

        # +900 vs +450 has wp_gap ~0.125 >= 0.12, yet second move (+450) is still winning -> FAIL.
        a_both_winning = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", centipawns=900),
                mod.EngineLine(uci="d2d4", centipawns=450),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_both_winning, min_depth=20)
        self.assertFalse(ok)
        self.assertEqual(reason, "SECOND_LINE_ALSO_WINNING")

        # +250 vs +10 has wp gap ~0.21 >= 0.12 and second < winning threshold -> PASS.
        a_unique = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", centipawns=250),
                mod.EngineLine(uci="d2d4", centipawns=10),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_unique, min_depth=20)
        self.assertTrue(ok)
        self.assertEqual(reason, "UNIQUE_WIN_PROB")

        # Mate in 3 vs +120 -> PASS.
        a_unique_mate = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", mate_in=3),
                mod.EngineLine(uci="d2d4", centipawns=120),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_unique_mate, min_depth=20)
        self.assertTrue(ok)
        self.assertEqual(reason, "UNIQUE_MATE")

        # Mate in 3 vs Mate in 4 -> FAIL (dual mate).
        a_dual_mate = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", mate_in=3),
                mod.EngineLine(uci="d2d4", mate_in=4),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_dual_mate, min_depth=20)
        self.assertFalse(ok)
        self.assertEqual(reason, "DUAL_MATE")

        # Mate in 3 vs non-mate +700 -> FAIL (second line also winning).
        a_mate_vs_winning = mod.EngineAnalysis(
            completed_depth=20,
            lines=(
                mod.EngineLine(uci="e2e4", mate_in=3),
                mod.EngineLine(uci="d2d4", centipawns=700),
            ),
        )
        ok, reason, _ = mod.check_multipv_uniqueness(a_mate_vs_winning, min_depth=20)
        self.assertFalse(ok)
        self.assertEqual(reason, "SECOND_LINE_ALSO_WINNING")

    def test_verify_all_player_plies_checks_ply_3(self) -> None:
        start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        # Moves: [0]=e2e4 (setup), [1]=e7e5 (player ply 1), [2]=g1f3 (opp), [3]=b8c6 (player ply 2).
        calls: list[str] = []

        def fake_engine(fen: str, depth: int, multi_pv: int) -> mod.EngineAnalysis:
            calls.append(fen)
            if len(calls) == 1:
                return mod.EngineAnalysis(
                    completed_depth=20,
                    lines=(
                        mod.EngineLine(uci="e7e5", centipawns=250),
                        mod.EngineLine(uci="c7c5", centipawns=0),
                    ),
                )
            return mod.EngineAnalysis(
                completed_depth=20,
                lines=(
                    mod.EngineLine(uci="g8f6", centipawns=250),
                    mod.EngineLine(uci="b8c6", centipawns=100),
                ),
            )

        res = mod.verify_puzzle_lines(
            start_fen,
            ["e2e4", "e7e5", "g1f3", "b8c6"],
            fake_engine,
            depth=20,
            multi_pv=4,
        )
        self.assertFalse(res["pass"])
        self.assertEqual(res["reason"], "BEST_MOVE_MISMATCH")
        self.assertEqual(res["plyIndex"], 3)
        self.assertEqual(len(calls), 2)

    def test_mismatch_separates_equally_good_solutions_from_wrong_ones(self) -> None:
        start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"

        def verify(*lines: tuple[str, int]) -> dict:
            analysis = mod.EngineAnalysis(
                completed_depth=20,
                lines=tuple(mod.EngineLine(uci=u, centipawns=cp) for u, cp in lines),
            )
            return mod.verify_puzzle_lines(start_fen, ["e2e4", "e7e5"], lambda *_: analysis)

        near_tie = verify(("c7c5", 60), ("e7e5", 50))
        both_winning = verify(("c7c5", 1500), ("e7e5", 500))
        clearly_worse = verify(("c7c5", 500), ("e7e5", 0))
        not_listed = verify(("c7c5", 60), ("d7d5", 50))
        self.assertEqual(
            [r["reason"] for r in (near_tie, both_winning, clearly_worse, not_listed)],
            [
                "ALTERNATIVE_ALSO_GOOD",
                "ALTERNATIVE_ALSO_GOOD",
                "BEST_MOVE_MISMATCH",
                "BEST_MOVE_MISMATCH",
            ],
        )

    def test_band_and_noise_filtering_and_blind_audit(self) -> None:
        base = {
            "PuzzleId": "p1",
            "FEN": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "Moves": "e2e4 e7e5",
            "Rating": "1750",
            "RatingDeviation": "80",
            "Popularity": "90",
            "NbPlays": "500",
            "Themes": "fork endgame",
            "GameUrl": "https://lichess.org/secret",
        }
        kept5 = mod.row_passes_filters(base)
        self.assertIsNotNone(kept5)
        self.assertEqual(kept5["band"], "BAND_5")

        kept7 = mod.row_passes_filters({**base, "Rating": "2050"})
        self.assertIsNotNone(kept7)
        self.assertEqual(kept7["band"], "BAND_7")

        # Noise filter rejections.
        self.assertIsNone(mod.row_passes_filters({**base, "RatingDeviation": "101"}))
        self.assertIsNone(mod.row_passes_filters({**base, "Popularity": "74"}))
        self.assertIsNone(mod.row_passes_filters({**base, "NbPlays": "249"}))
        self.assertIsNone(mod.row_passes_filters({**base, "Rating": "1599"}))
        self.assertIsNone(mod.row_passes_filters({**base, "Rating": "2551"}))

        # Blind theme audit shows moves[1:] while stripping moves[0], puzzleId, themes, and GameUrl.
        md, audit_map = mod.build_theme_audit(
            [
                {
                    "puzzleId": "p1",
                    "rootFen": "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
                    "themes": ["fork"],
                    "moves": ["e2e4", "e7e5"],
                    "gameUrl": "https://lichess.org/secret",
                }
            ],
            seed=42,
            count=50,
        )
        self.assertIn("TA-001", md)
        self.assertIn("e7e5", md)
        self.assertNotIn("e2e4", md)
        self.assertNotIn("p1", md)
        self.assertNotIn("fork", md)
        self.assertNotIn("lichess.org", md)
        self.assertEqual(audit_map, {"TA-001": "p1"})

    def test_zst_reading_via_zstd_fallback(self) -> None:
        if shutil.which("zstd") is None:
            self.skipTest("zstd binary unavailable")
        csv_body = (
            "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n"
            "pz1,rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1,e2e4 e7e5,1800,70,95,400,fork,https://lichess.org/x,\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            csv_path = pathlib.Path(tmp) / "puzzles.csv"
            zst_path = pathlib.Path(tmp) / "puzzles.csv.zst"
            csv_path.write_text(csv_body, encoding="utf-8")
            subprocess.run(["zstd", "-q", str(csv_path), "-o", str(zst_path)], check=True)
            total, kept = mod.iter_filtered_rows(zst_path)
            self.assertEqual(total, 1)
            self.assertEqual(len(kept), 1)
            self.assertEqual(kept[0]["puzzleId"], "pz1")

            out_dir = pathlib.Path(tmp) / "out"
            rc = mod.main([
                "--input", str(zst_path),
                "--out-dir", str(out_dir),
                "--dry-run",
                "--sample", "10",
                "--seed", "7",
                "--download-date", "2026-12-02",
            ])
            self.assertEqual(rc, 0)
            self.assertTrue((out_dir / "report.md").is_file())
            self.assertTrue((out_dir / "sample-300.json").is_file())
            self.assertTrue((out_dir / "theme-audit-50.md").is_file())
            self.assertTrue((out_dir / "theme-audit-50-map.json").is_file())
            self.assertTrue((out_dir / "meta.json").is_file())
            audit_md = (out_dir / "theme-audit-50.md").read_text(encoding="utf-8")
            self.assertIn("TA-001", audit_md)
            self.assertIn("e7e5", audit_md)
            self.assertNotIn("e2e4", audit_md)
            self.assertNotIn("pz1", audit_md)
            self.assertNotIn("fork", audit_md)
            audit_map = json.loads((out_dir / "theme-audit-50-map.json").read_text(encoding="utf-8"))
            self.assertEqual(audit_map, {"TA-001": "pz1"})
            meta = json.loads((out_dir / "meta.json").read_text(encoding="utf-8"))
            self.assertEqual(meta["input"]["downloadDate"], "2026-12-02")
            self.assertEqual(meta["input"]["sha256"], mod.sha256_file(zst_path))
            self.assertEqual(len(meta["engineLock"]["manifestSha256"]), 64)
            self.assertEqual(
                set(meta["params"]["motifBuckets"].keys()),
                set(mod.DEFAULT_MOTIF_BUCKETS.keys()),
            )

    def test_mate_zero_treated_as_losing(self) -> None:
        mated = mod.EngineLine(uci="e2e4", mate_in=0)
        self.assertEqual(mod.line_win_probability(mated), 0.0)
        self.assertEqual(mod._sort_key(mated), -100_000)

    def test_parse_uci_info_rejects_string_bounds_and_scoreless_lines(self) -> None:
        self.assertIsNone(mod.parse_uci_info("info string depth 20 score cp 100 pv e2e4"))
        self.assertIsNone(mod.parse_uci_info("info depth 20 multipv 1 score cp 120 lowerbound pv e2e4"))
        self.assertIsNone(mod.parse_uci_info("info depth 20 multipv 1 score cp 120 upperbound pv e2e4"))
        self.assertIsNone(mod.parse_uci_info("info depth 20 multipv 1 pv e2e4"))
        parsed = mod.parse_uci_info("info depth 20 multipv 2 score cp 185 nodes 12345 pv d2d4 d7d5")
        self.assertEqual(parsed, (20, 2, mod.EngineLine(uci="d2d4", centipawns=185, mate_in=None)))

    def test_only_legal_move_ply_skips_engine(self) -> None:
        # After 1...Re1+, White king on g1 has only one legal move: g1h2.
        setup_fen = "4k3/8/8/8/8/8/4rPP1/6K1 b - - 0 1"
        called = False

        def must_not_run(fen: str, depth: int, multi_pv: int) -> mod.EngineAnalysis:
            nonlocal called
            called = True
            raise AssertionError("analyze_fn should not be called on 1-legal-move ply")

        res = mod.verify_puzzle_lines(setup_fen, ["e2e1", "g1h2"], must_not_run, depth=20, multi_pv=4)
        self.assertFalse(called)
        self.assertTrue(res["pass"], res)
        self.assertEqual(res["plies"][0]["reason"], "ONLY_LEGAL_MOVE")

    def test_uci_engine_sends_pinned_options_isready_and_handles_stderr(self) -> None:
        fake_engine_code = """#!/usr/bin/env python3
import sys
log_path = sys.argv[1] if len(sys.argv) > 1 else None
cmds = []
for raw in sys.stdin:
    line = raw.strip()
    cmds.append(line)
    if line == "uci":
        sys.stderr.write("x" * 70000 + "\\n")
        sys.stderr.flush()
        print("uciok", flush=True)
    elif line == "isready":
        print("readyok", flush=True)
    elif line.startswith("go "):
        print("info depth 20 multipv 1 score cp 250 pv e7e5", flush=True)
        print("info depth 20 multipv 2 score cp 0 pv c7c5", flush=True)
        print("info depth 20 multipv 1 pv e7e5", flush=True)
        print("bestmove e7e5", flush=True)
    elif line == "quit":
        break
with open("ENGINE_LOG_PATH", "w", encoding="utf-8") as fh:
    fh.write("\\n".join(cmds) + "\\n")
"""
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = pathlib.Path(tmp)
            log_file = tmp_dir / "cmds.log"
            script = tmp_dir / "fake-sf.py"
            script.write_text(fake_engine_code.replace("ENGINE_LOG_PATH", str(log_file)), encoding="utf-8")
            script.chmod(0o755)
            nnue = tmp_dir / "nn-1a298aa575a0.nnue"
            nnue.write_bytes(b"stub")

            with mod.UciEngine(str(script), multi_pv=2) as eng:
                analysis = eng.analyze(
                    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
                    depth=20,
                    multi_pv=2,
                )
            self.assertEqual(analysis.completed_depth, 20)
            self.assertEqual(len(analysis.lines), 2)
            self.assertEqual(analysis.lines[0].centipawns, 250)

            logged = log_file.read_text(encoding="utf-8").splitlines()
            self.assertIn("setoption name Threads value 1", logged)
            self.assertIn("setoption name Hash value 16", logged)
            self.assertIn("setoption name MultiPV value 2", logged)
            self.assertIn("setoption name UCI_Chess960 value false", logged)
            self.assertIn("setoption name UCI_ShowWDL value false", logged)
            self.assertIn(f"setoption name EvalFile value {nnue.resolve()}", logged)
            ug_idx = logged.index("ucinewgame")
            self.assertEqual(logged[ug_idx + 1], "isready")

            # Failing engine prints captured stderr in RuntimeError.
            bad_script = tmp_dir / "bad-sf.py"
            bad_script.write_text(
                "#!/usr/bin/env python3\nimport sys\nsys.stderr.write('BOOM_STDERR\\n')\nsys.exit(1)\n",
                encoding="utf-8",
            )
            bad_script.chmod(0o755)
            with self.assertRaises(RuntimeError) as ctx:
                mod.UciEngine(str(bad_script), multi_pv=2)
            self.assertIn("BOOM_STDERR", str(ctx.exception))

    def test_balanced_band_sampling_reservoir_cap_and_themes_filter(self) -> None:
        # 20 themes in BAND_5 (5 items each) vs 2 themes in BAND_7 (50 items each); sample=20 must be 10/10.
        rows: list[dict] = []
        for t in range(20):
            for i in range(5):
                rows.append({
                    "puzzleId": f"b5_{t}_{i}",
                    "band": "BAND_5",
                    "themes": [f"theme5_{t}"],
                })
        for t in range(2):
            for i in range(50):
                rows.append({
                    "puzzleId": f"b7_{t}_{i}",
                    "band": "BAND_7",
                    "themes": [f"theme7_{t}"],
                })
        sampled = mod.stratified_sample(rows, sample_size=20, seed=42)
        self.assertEqual(len(sampled), 20)
        b5 = sum(1 for r in sampled if r["band"] == "BAND_5")
        b7 = sum(1 for r in sampled if r["band"] == "BAND_7")
        self.assertEqual(b5, 10)
        self.assertEqual(b7, 10)

        # Reservoir streaming caps each stratum at sample_size and honors allowed_themes.
        header = "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n"
        lines = [header]
        for i in range(30):
            theme = "fork" if i < 20 else "pin"
            lines.append(
                f"pz{i},rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1,e2e4 e7e5,1800,70,95,400,{theme},https://lichess.org/x,\n"
            )
        with tempfile.TemporaryDirectory() as tmp:
            csv_path = pathlib.Path(tmp) / "puzzles.csv"
            csv_path.write_text("".join(lines), encoding="utf-8")
            total, filtered_count, reservoirs = mod.stream_filtered_reservoirs(
                csv_path, sample_size=5, seed=7, allowed_themes={"fork"}
            )
            self.assertEqual(total, 30)
            self.assertEqual(filtered_count, 20)
            self.assertEqual(list(reservoirs.keys()), [("BAND_5", "fork")])
            self.assertEqual(len(reservoirs[("BAND_5", "fork")]), 5)

    def test_corrupt_zst_surfaces_error(self) -> None:
        if shutil.which("zstd") is None:
            self.skipTest("zstd binary unavailable")
        with tempfile.TemporaryDirectory() as tmp:
            bad_zst = pathlib.Path(tmp) / "corrupt.csv.zst"
            bad_zst.write_bytes(b"\x28\xb5\x2f\xfd\x00\x00\x00corrupt_payload")
            with self.assertRaises(Exception):
                with mod.open_puzzle_text(bad_zst) as fh:
                    fh.read()

    def test_three_bucket_motif_sampling_drops_mate_in_1_and_breaks_ties_deterministically(self) -> None:
        header = "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n"
        fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        lines = [header]
        # Lichess co-tags mate-in-1 with bucket tags, so the tag itself must exclude the row.
        for i, tags in enumerate(["mateIn1", "backRankMate mateIn1 oneMove", "doubleCheck mateIn1"] * 4):
            lines.append(f"m1_{i},{fen},e2e4 e7e5,1800,70,95,400,{tags},https://lichess.org/m1,\n")
        # Balanced rows across the 3 buckets and both bands.
        bucket_tags = [
            ("mate", "mateIn2"),
            ("fork", "fork"),
            ("defl", "deflection"),
        ]
        for tag_prefix, theme in bucket_tags:
            for band_prefix, rating in (("b5", 1800), ("b7", 2200)):
                for i in range(10):
                    lines.append(
                        f"{tag_prefix}_{band_prefix}_{i},{fen},e2e4 e7e5,{rating},70,95,400,{theme},https://lichess.org/x,\n"
                    )
        with tempfile.TemporaryDirectory() as tmp:
            csv_path = pathlib.Path(tmp) / "puzzles.csv"
            csv_path.write_text("".join(lines), encoding="utf-8")
            total, filtered, reservoirs = mod.stream_filtered_reservoirs(
                csv_path,
                sample_size=30,
                seed=42,
                motif_buckets=mod.DEFAULT_MOTIF_BUCKETS,
            )
            self.assertEqual(total, 72)
            self.assertEqual(filtered, 60)
            sampled = mod.stratified_sample(reservoirs, sample_size=30, seed=42)
            self.assertEqual(len(sampled), 30)
            self.assertTrue(all(not r["puzzleId"].startswith("m1_") for r in sampled))
            counts: dict[tuple[str, str], int] = {}
            for r in sampled:
                key = (r["band"], r["motifBucket"])
                counts[key] = counts.get(key, 0) + 1
            for band in ("BAND_5", "BAND_7"):
                for bucket in mod.DEFAULT_MOTIF_BUCKETS:
                    self.assertEqual(counts.get((band, bucket)), 5)

            # Multi-bucket tie-breaking must split across both buckets deterministically (no alphabetical collapse).
            tie_lines = [header]
            for i in range(40):
                tie_lines.append(
                    f"tie_{i},{fen},e2e4 e7e5,1800,70,95,400,attraction fork,https://lichess.org/t,\n"
                )
            tie_path = pathlib.Path(tmp) / "ties.csv"
            tie_path.write_text("".join(tie_lines), encoding="utf-8")
            _, _, res1 = mod.stream_filtered_reservoirs(
                tie_path, sample_size=40, seed=99, motif_buckets=mod.DEFAULT_MOTIF_BUCKETS
            )
            _, _, res2 = mod.stream_filtered_reservoirs(
                tie_path, sample_size=40, seed=99, motif_buckets=mod.DEFAULT_MOTIF_BUCKETS
            )
            self.assertIn(("BAND_5", "deflection-and-decoy"), res1)
            self.assertIn(("BAND_5", "double-attack-and-forks"), res1)
            self.assertGreater(len(res1[("BAND_5", "deflection-and-decoy")]), 0)
            self.assertGreater(len(res1[("BAND_5", "double-attack-and-forks")]), 0)
            ids1 = {k: [r["puzzleId"] for r in v] for k, v in res1.items()}
            ids2 = {k: [r["puzzleId"] for r in v] for k, v in res2.items()}
            self.assertEqual(ids1, ids2)

    def test_report_rating_spread_and_combined_multi_solution_rate(self) -> None:
        records = [
            {"band": "BAND_5", "rating": 1650, "motifBucket": "double-attack-and-forks", "verification": {"pass": True, "reason": "PASS"}},
            {"band": "BAND_5", "rating": 1850, "motifBucket": "double-attack-and-forks", "verification": {"pass": False, "reason": "DUAL_MATE"}},
            {"band": "BAND_7", "rating": 2100, "motifBucket": "deflection-and-decoy", "verification": {"pass": False, "reason": "SECOND_LINE_ALSO_WINNING"}},
            {"band": "BAND_7", "rating": 2400, "motifBucket": "deflection-and-decoy", "verification": {"pass": False, "reason": "INSUFFICIENT_WIN_PROB_GAP"}},
            {"band": "BAND_7", "rating": 2500, "motifBucket": "back-rank-and-mating-nets", "verification": {"pass": False, "reason": "TIMEOUT"}},
        ]
        md = mod.build_report_markdown(100, 50, records, seed=42, depth=20, multi_pv=4, dry_run=False)
        self.assertIn("Rating spread (overall): min 1650 / p50 2100 / max 2500", md)
        self.assertIn("Rating spread (Band 5): min 1650 / p50 1750 / max 1850", md)
        self.assertIn("Rating spread (Band 7): min 2100 / p50 2400 / max 2500", md)
        self.assertIn("Combined multi-solution rate (DUAL_MATE + SECOND_LINE_ALSO_WINNING + INSUFFICIENT_WIN_PROB_GAP + ALTERNATIVE_ALSO_GOOD): 3 / 5 (60.0%)", md)
        self.assertIn("## Breakdown by Motif Bucket", md)
        self.assertIn("| TIMEOUT | 1 |", md)

    def test_uci_engine_per_ply_timeout_kills_respawns_and_recovers(self) -> None:
        hanging_engine_code = """#!/usr/bin/env python3
import os, sys, time
pid_log = "PID_LOG_PATH"
with open(pid_log, "a", encoding="utf-8") as fh:
    fh.write(f"{os.getpid()}\\n")
current_fen = ""
for raw in sys.stdin:
    line = raw.strip()
    if line == "uci":
        print("uciok", flush=True)
    elif line == "isready":
        print("readyok", flush=True)
    elif line.startswith("position fen "):
        current_fen = line[len("position fen "):]
    elif line.startswith("go "):
        if "4P3" in current_fen:
            time.sleep(5.0)
            print("bestmove e7e5", flush=True)
        else:
            print("info depth 20 multipv 1 score cp 250 pv d7d5", flush=True)
            print("info depth 20 multipv 2 score cp 0 pv g8f6", flush=True)
            print("bestmove d7d5", flush=True)
    elif line == "quit":
        break
"""
        start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = pathlib.Path(tmp)
            pid_log = tmp_dir / "pids.log"
            script = tmp_dir / "hang-sf.py"
            script.write_text(hanging_engine_code.replace("PID_LOG_PATH", str(pid_log)), encoding="utf-8")
            script.chmod(0o755)

            with mod.UciEngine(str(script), multi_pv=2, startup_timeout=5.0) as eng:
                # Puzzle 1 triggers hang after setup e2e4 -> TIMEOUT and clean respawn.
                res1 = mod.verify_puzzle_lines(
                    start_fen,
                    ["e2e4", "e7e5"],
                    lambda fen, d, mpv: eng.analyze(fen, d, mpv, timeout=0.25),
                    depth=20,
                    multi_pv=2,
                )
                self.assertFalse(res1["pass"])
                self.assertEqual(res1["reason"], "TIMEOUT")
                self.assertEqual(eng.restart_count, 1)

                # Puzzle 2 (setup d2d4 -> reply d7d5) succeeds cleanly on the respawned engine.
                res2 = mod.verify_puzzle_lines(
                    start_fen,
                    ["d2d4", "d7d5"],
                    lambda fen, d, mpv: eng.analyze(fen, d, mpv, timeout=2.0),
                    depth=20,
                    multi_pv=2,
                )
                self.assertTrue(res2["pass"], res2)
                self.assertEqual(res2["reason"], "PASS")

            pids = pid_log.read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(pids), 2)
            self.assertNotEqual(pids[0], pids[1])

    def test_checkpoint_resume_and_parameter_mismatch_refusal(self) -> None:
        fake_engine_code = """#!/usr/bin/env python3
import sys
eval_log = "EVAL_LOG_PATH"
current_fen = ""
for raw in sys.stdin:
    line = raw.strip()
    if line == "uci":
        print("uciok", flush=True)
    elif line == "isready":
        print("readyok", flush=True)
    elif line.startswith("position fen "):
        current_fen = line[len("position fen "):]
    elif line.startswith("go "):
        with open(eval_log, "a", encoding="utf-8") as fh:
            fh.write(current_fen + "\\n")
        mv = "e7e5" if "4P3" in current_fen else "d7d5"
        print(f"info depth 20 multipv 1 score cp 260 pv {mv}", flush=True)
        print("info depth 20 multipv 2 score cp 0 pv c7c5", flush=True)
        print(f"bestmove {mv}", flush=True)
    elif line == "quit":
        break
"""
        start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        csv_body = (
            "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n"
            f"pz1,{start_fen},e2e4 e7e5,1800,70,95,400,fork,https://lichess.org/1,\n"
            f"pz2,{start_fen},d2d4 d7d5,2200,70,95,400,deflection,https://lichess.org/2,\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = pathlib.Path(tmp)
            csv_path = tmp_dir / "puzzles.csv"
            csv_path.write_text(csv_body, encoding="utf-8")
            eval_log = tmp_dir / "evals.log"
            script = tmp_dir / "fake-sf.py"
            script.write_text(fake_engine_code.replace("EVAL_LOG_PATH", str(eval_log)), encoding="utf-8")
            script.chmod(0o755)
            out_dir = tmp_dir / "out"

            old_env = os.environ.get("CHESS2GM_ENGINE_PATH")
            os.environ["CHESS2GM_ENGINE_PATH"] = str(script)
            try:
                # First run evaluates both puzzles and writes checkpoint.jsonl.
                rc1 = mod.main([
                    "--input", str(csv_path),
                    "--out-dir", str(out_dir),
                    "--sample", "2",
                    "--seed", "42",
                    "--depth", "20",
                    "--multipv", "2",
                ])
                self.assertEqual(rc1, 0)
                self.assertEqual(len(eval_log.read_text(encoding="utf-8").splitlines()), 2)

                # Simulate crash after puzzle 1 by keeping header + 1st result + truncated trailing line.
                cp_path = out_dir / "checkpoint.jsonl"
                cp_lines = cp_path.read_text(encoding="utf-8").splitlines()
                cp_path.write_text(cp_lines[0] + "\n" + cp_lines[1] + "\n{\"type\": \"result\", \"trun", encoding="utf-8")
                eval_log.unlink()

                # Resume with identical parameters must only evaluate the remaining 1 puzzle.
                rc2 = mod.main([
                    "--input", str(csv_path),
                    "--out-dir", str(out_dir),
                    "--sample", "2",
                    "--seed", "42",
                    "--depth", "20",
                    "--multipv", "2",
                ])
                self.assertEqual(rc2, 0)
                self.assertEqual(len(eval_log.read_text(encoding="utf-8").splitlines()), 1)

                # Mismatched seed must refuse to resume with exit code 2.
                rc3 = mod.main([
                    "--input", str(csv_path),
                    "--out-dir", str(out_dir),
                    "--sample", "2",
                    "--seed", "99",
                    "--depth", "20",
                    "--multipv", "2",
                ])
                self.assertEqual(rc3, 2)
            finally:
                if old_env is None:
                    os.environ.pop("CHESS2GM_ENGINE_PATH", None)
                else:
                    os.environ["CHESS2GM_ENGINE_PATH"] = old_env


if __name__ == "__main__":
    unittest.main()
