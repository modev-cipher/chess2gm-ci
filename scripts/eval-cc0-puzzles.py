#!/usr/bin/env python3
"""Evaluate a Lichess CC0 puzzle CSV (.csv or .csv.zst) with Stockfish (T-031-05).

Uses only the Python standard library; supports .csv.zst via `zstandard` when
installed, falling back to the `zstd -dc` subprocess otherwise.
"""
from __future__ import annotations

import argparse
import collections
import contextlib
import csv
import dataclasses
import io
import json
import math
import os
import pathlib
import random
import re
import signal
import subprocess
import sys
import tempfile
from typing import Callable, Iterator, Optional, Union

ENGINE_LOCK_PATH = pathlib.Path(__file__).resolve().parent.parent / "apps" / "api" / "engine.lock.json"

# Noise and calibration thresholds.
MAX_RATING_DEVIATION = 100
MIN_POPULARITY = 75
MIN_NB_PLAYS = 250
BAND_5_RANGE = (1600, 2050)  # [1600, 2050) -> ~1400-1800 training band
BAND_7_RANGE = (2050, 2550)  # [2050, 2550] -> ~1800-2200+ training band

# Win-probability uniqueness thresholds (Lichess sigmoid).
WIN_PROB_SCALE = 0.00368208
MIN_WIN_PROB_GAP = 0.12
WINNING_WP_THRESHOLD = 0.80  # ~+376 cp; second move also winning => ambiguous

DEFAULT_DEPTH = 20
DEFAULT_MULTI_PV = 4
DEFAULT_SAMPLE = 300
DEFAULT_SEED = 42
AUDIT_SAMPLE_SIZE = 50

FILES = "abcdefgh"
RANKS = "12345678"
UCI_RE = re.compile(r"^[a-h][1-8][a-h][1-8][qrbn]?$")


@dataclasses.dataclass(frozen=True)
class EngineLine:
    uci: str
    centipawns: Optional[int] = None
    mate_in: Optional[int] = None


@dataclasses.dataclass(frozen=True)
class EngineAnalysis:
    completed_depth: int
    lines: tuple[EngineLine, ...]


@dataclasses.dataclass(frozen=True)
class Board:
    squares: tuple[str, ...]  # length 64; index = rank * 8 + file, rank 0 = rank 1
    turn: str  # 'w' or 'b'
    castling: str  # subset of "KQkq" or "-"
    ep: str  # "-" or algebraic square like "e3"
    halfmove: int
    fullmove: int

    def to_fen(self) -> str:
        ranks = []
        for r in range(7, -1, -1):
            empty = 0
            parts: list[str] = []
            for f in range(8):
                piece = self.squares[r * 8 + f]
                if not piece:
                    empty += 1
                else:
                    if empty:
                        parts.append(str(empty))
                        empty = 0
                    parts.append(piece)
            if empty:
                parts.append(str(empty))
            ranks.append("".join(parts))
        castling = self.castling or "-"
        return f"{'/'.join(ranks)} {self.turn} {castling} {self.ep} {self.halfmove} {self.fullmove}"


def parse_fen(fen: str) -> Board:
    fields = fen.strip().split()
    if len(fields) != 6:
        raise ValueError(f"Invalid FEN field count: {fen!r}")
    placement, turn, castling, ep, halfmove_s, fullmove_s = fields
    if turn not in ("w", "b"):
        raise ValueError(f"Invalid turn in FEN: {fen!r}")
    rows = placement.split("/")
    if len(rows) != 8:
        raise ValueError(f"Invalid board ranks in FEN: {fen!r}")
    squares = [""] * 64
    for r_idx, row in enumerate(rows):
        rank = 7 - r_idx
        file_idx = 0
        for ch in row:
            if ch.isdigit():
                file_idx += int(ch)
            elif ch in "prnbqkPRNBQK":
                if file_idx >= 8:
                    raise ValueError(f"FEN rank overflow: {fen!r}")
                squares[rank * 8 + file_idx] = ch
                file_idx += 1
            else:
                raise ValueError(f"Invalid FEN piece char {ch!r}: {fen!r}")
        if file_idx != 8:
            raise ValueError(f"FEN rank width mismatch: {fen!r}")
    if castling != "-":
        if any(c not in "KQkq" for c in castling):
            raise ValueError(f"Invalid castling rights in FEN: {fen!r}")
        castling = "".join(c for c in "KQkq" if c in castling) or "-"
    if ep != "-" and (len(ep) != 2 or ep[0] not in FILES or ep[1] not in "36"):
        raise ValueError(f"Invalid en passant square in FEN: {fen!r}")
    return Board(
        squares=tuple(squares),
        turn=turn,
        castling=castling,
        ep=ep,
        halfmove=int(halfmove_s),
        fullmove=int(fullmove_s),
    )


def _sq_index(sq: str) -> int:
    return (int(sq[1]) - 1) * 8 + (ord(sq[0]) - ord("a"))


def _sq_name(idx: int) -> str:
    return f"{FILES[idx % 8]}{idx // 8 + 1}"


def _is_side_piece(piece: str, side: str) -> bool:
    return bool(piece) and (piece.isupper() if side == "w" else piece.islower())


def _enemy(side: str) -> str:
    return "b" if side == "w" else "w"


def is_square_attacked(board: Board, target: int, by_side: str) -> bool:
    tr, tf = divmod(target, 8)
    sq = board.squares

    # Pawn attacks
    pawn = "P" if by_side == "w" else "p"
    pr = tr - 1 if by_side == "w" else tr + 1
    if 0 <= pr < 8:
        for df in (-1, 1):
            pf = tf + df
            if 0 <= pf < 8 and sq[pr * 8 + pf] == pawn:
                return True

    # Knight attacks
    knight = "N" if by_side == "w" else "n"
    for dr, df in ((-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)):
        r, f = tr + dr, tf + df
        if 0 <= r < 8 and 0 <= f < 8 and sq[r * 8 + f] == knight:
            return True

    # King attacks
    king = "K" if by_side == "w" else "k"
    for dr in (-1, 0, 1):
        for df in (-1, 0, 1):
            if dr == 0 and df == 0:
                continue
            r, f = tr + dr, tf + df
            if 0 <= r < 8 and 0 <= f < 8 and sq[r * 8 + f] == king:
                return True

    # Diagonal sliders (bishop/queen)
    bishops = ("B", "Q") if by_side == "w" else ("b", "q")
    for dr, df in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
        r, f = tr + dr, tf + df
        while 0 <= r < 8 and 0 <= f < 8:
            p = sq[r * 8 + f]
            if p:
                if p in bishops:
                    return True
                break
            r += dr
            f += df

    # Orthogonal sliders (rook/queen)
    rooks = ("R", "Q") if by_side == "w" else ("r", "q")
    for dr, df in ((-1, 0), (1, 0), (0, -1), (0, 1)):
        r, f = tr + dr, tf + df
        while 0 <= r < 8 and 0 <= f < 8:
            p = sq[r * 8 + f]
            if p:
                if p in rooks:
                    return True
                break
            r += dr
            f += df

    return False


def is_in_check(board: Board, side: str) -> bool:
    king = "K" if side == "w" else "k"
    try:
        king_idx = board.squares.index(king)
    except ValueError:
        return False
    return is_square_attacked(board, king_idx, _enemy(side))


def _apply_unchecked(board: Board, uci: str) -> Board:
    src = _sq_index(uci[0:2])
    dst = _sq_index(uci[2:4])
    promo = uci[4] if len(uci) == 5 else ""
    sq = list(board.squares)
    piece = sq[src]
    captured = sq[dst]
    sr, sf = divmod(src, 8)
    dr, df = divmod(dst, 8)

    sq[src] = ""
    ep = "-"

    # En passant capture
    if piece.lower() == "p" and board.ep != "-" and dst == _sq_index(board.ep) and not captured:
        cap_sq = sr * 8 + df
        captured = sq[cap_sq]
        sq[cap_sq] = ""

    # Double pawn push sets en passant target square
    if piece.lower() == "p" and abs(dr - sr) == 2:
        ep = _sq_name(((sr + dr) // 2) * 8 + sf)

    # Castling rook movement
    if piece.lower() == "k" and abs(df - sf) == 2:
        if df == 6:
            sq[dr * 8 + 5] = sq[dr * 8 + 7]
            sq[dr * 8 + 7] = ""
        elif df == 2:
            sq[dr * 8 + 3] = sq[dr * 8 + 0]
            sq[dr * 8 + 0] = ""

    if promo:
        placed = promo.upper() if board.turn == "w" else promo.lower()
    else:
        placed = piece
    sq[dst] = placed

    # Castling rights updates
    castling_set = set("" if board.castling == "-" else board.castling)
    if piece == "K":
        castling_set.discard("K")
        castling_set.discard("Q")
    elif piece == "k":
        castling_set.discard("k")
        castling_set.discard("q")
    for corner, right in ((0, "Q"), (7, "K"), (56, "q"), (63, "k")):
        if src == corner or dst == corner:
            castling_set.discard(right)
    castling = "".join(c for c in "KQkq" if c in castling_set) or "-"

    halfmove = 0 if (piece.lower() == "p" or captured) else board.halfmove + 1
    fullmove = board.fullmove + (1 if board.turn == "b" else 0)
    return Board(
        squares=tuple(sq),
        turn=_enemy(board.turn),
        castling=castling,
        ep=ep,
        halfmove=halfmove,
        fullmove=fullmove,
    )


def _pseudo_legal_moves(board: Board) -> list[str]:
    side = board.turn
    enemy = _enemy(side)
    sq = board.squares
    moves: list[str] = []

    for src in range(64):
        piece = sq[src]
        if not _is_side_piece(piece, side):
            continue
        r, f = divmod(src, 8)
        src_s = _sq_name(src)
        kind = piece.lower()

        if kind == "p":
            step = 1 if side == "w" else -1
            start_rank = 1 if side == "w" else 6
            promo_rank = 7 if side == "w" else 0
            nr = r + step
            if 0 <= nr < 8:
                one = nr * 8 + f
                if not sq[one]:
                    dst_s = _sq_name(one)
                    if nr == promo_rank:
                        moves.extend(f"{src_s}{dst_s}{p}" for p in "qrbn")
                    else:
                        moves.append(f"{src_s}{dst_s}")
                        if r == start_rank:
                            two = (r + 2 * step) * 8 + f
                            if not sq[two]:
                                moves.append(f"{src_s}{_sq_name(two)}")
                ep_idx = _sq_index(board.ep) if board.ep != "-" else -1
                for df in (-1, 1):
                    nf = f + df
                    if 0 <= nf < 8:
                        cap = nr * 8 + nf
                        if _is_side_piece(sq[cap], enemy) or cap == ep_idx:
                            dst_s = _sq_name(cap)
                            if nr == promo_rank:
                                moves.extend(f"{src_s}{dst_s}{p}" for p in "qrbn")
                            else:
                                moves.append(f"{src_s}{dst_s}")

        elif kind == "n":
            for dr, df in ((-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)):
                nr, nf = r + dr, f + df
                if 0 <= nr < 8 and 0 <= nf < 8:
                    dst = nr * 8 + nf
                    if not _is_side_piece(sq[dst], side):
                        moves.append(f"{src_s}{_sq_name(dst)}")

        elif kind in ("b", "r", "q"):
            dirs = []
            if kind in ("b", "q"):
                dirs.extend(((-1, -1), (-1, 1), (1, -1), (1, 1)))
            if kind in ("r", "q"):
                dirs.extend(((-1, 0), (1, 0), (0, -1), (0, 1)))
            for dr, df in dirs:
                nr, nf = r + dr, f + df
                while 0 <= nr < 8 and 0 <= nf < 8:
                    dst = nr * 8 + nf
                    target = sq[dst]
                    if not target:
                        moves.append(f"{src_s}{_sq_name(dst)}")
                    else:
                        if _is_side_piece(target, enemy):
                            moves.append(f"{src_s}{_sq_name(dst)}")
                        break
                    nr += dr
                    nf += df

        elif kind == "k":
            for dr in (-1, 0, 1):
                for df in (-1, 0, 1):
                    if dr == 0 and df == 0:
                        continue
                    nr, nf = r + dr, f + df
                    if 0 <= nr < 8 and 0 <= nf < 8:
                        dst = nr * 8 + nf
                        if not _is_side_piece(sq[dst], side):
                            moves.append(f"{src_s}{_sq_name(dst)}")
            home_rank = 0 if side == "w" else 7
            if r == home_rank and f == 4 and not is_square_attacked(board, src, enemy):
                k_right = "K" if side == "w" else "k"
                q_right = "Q" if side == "w" else "q"
                if k_right in board.castling:
                    f_sq, g_sq, h_sq = home_rank * 8 + 5, home_rank * 8 + 6, home_rank * 8 + 7
                    rook = "R" if side == "w" else "r"
                    if (
                        sq[h_sq] == rook
                        and not sq[f_sq]
                        and not sq[g_sq]
                        and not is_square_attacked(board, f_sq, enemy)
                        and not is_square_attacked(board, g_sq, enemy)
                    ):
                        moves.append(f"{src_s}{_sq_name(g_sq)}")
                if q_right in board.castling:
                    a_sq = home_rank * 8 + 0
                    b_sq, c_sq, d_sq = home_rank * 8 + 1, home_rank * 8 + 2, home_rank * 8 + 3
                    rook = "R" if side == "w" else "r"
                    if (
                        sq[a_sq] == rook
                        and not sq[b_sq]
                        and not sq[c_sq]
                        and not sq[d_sq]
                        and not is_square_attacked(board, d_sq, enemy)
                        and not is_square_attacked(board, c_sq, enemy)
                    ):
                        moves.append(f"{src_s}{_sq_name(c_sq)}")

    return moves


def legal_moves(board: Board) -> list[str]:
    side = board.turn
    out: list[str] = []
    for mv in _pseudo_legal_moves(board):
        next_board = _apply_unchecked(board, mv)
        if not is_in_check(next_board, side):
            out.append(mv)
    return out


def apply_uci(fen: str, uci: str) -> str:
    mv = uci.strip().lower()
    if not UCI_RE.match(mv):
        raise ValueError(f"Invalid UCI move: {uci!r}")
    board = parse_fen(fen)
    if mv not in legal_moves(board):
        raise ValueError(f"Illegal move {mv!r} in position {fen!r}")
    return _apply_unchecked(board, mv).to_fen()


def is_checkmate(fen: str) -> bool:
    board = parse_fen(fen)
    return is_in_check(board, board.turn) and len(legal_moves(board)) == 0


def win_probability(cp: int) -> float:
    clamped = max(-10000, min(10000, cp))
    return 1.0 / (1.0 + math.exp(-WIN_PROB_SCALE * clamped))


def line_win_probability(line: EngineLine) -> Optional[float]:
    if line.mate_in is not None:
        return 1.0 if line.mate_in > 0 else 0.0
    if line.centipawns is not None:
        return win_probability(line.centipawns)
    return None


def _sort_key(line: EngineLine) -> int:
    if line.mate_in is not None:
        if line.mate_in > 0:
            return 100_000 - min(line.mate_in, 500) * 100
        return -100_000 + min(abs(line.mate_in), 500) * 100
    if line.centipawns is not None:
        return line.centipawns
    return -1_000_000


def check_multipv_uniqueness(
    analysis: EngineAnalysis,
    min_depth: int = DEFAULT_DEPTH,
    min_wp_gap: float = MIN_WIN_PROB_GAP,
    winning_wp_threshold: float = WINNING_WP_THRESHOLD,
) -> tuple[bool, str, dict]:
    if analysis.completed_depth < min_depth or not analysis.lines:
        return False, "DEPTH_NOT_REACHED", {"completedDepth": analysis.completed_depth}

    ranked = sorted(analysis.lines, key=_sort_key, reverse=True)
    best = ranked[0]
    wp_best = line_win_probability(best)
    if wp_best is None:
        return False, "MISSING_ENGINE_SCORE", {"bestMove": best.uci}

    if len(ranked) < 2:
        return True, "ONLY_LEGAL_MOVE", {"bestMove": best.uci, "wpBest": round(wp_best, 4)}

    second = ranked[1]
    wp_second = line_win_probability(second)
    if wp_second is None:
        return False, "MISSING_SECOND_SCORE", {"bestMove": best.uci, "secondMove": second.uci}

    details = {
        "bestMove": best.uci,
        "bestCp": best.centipawns,
        "bestMate": best.mate_in,
        "wpBest": round(wp_best, 4),
        "secondMove": second.uci,
        "secondCp": second.centipawns,
        "secondMate": second.mate_in,
        "wpSecond": round(wp_second, 4),
        "wpGap": round(wp_best - wp_second, 4),
    }

    best_is_mate = best.mate_in is not None and best.mate_in > 0
    second_is_mate = second.mate_in is not None and second.mate_in > 0

    if best_is_mate:
        if second_is_mate:
            return False, "DUAL_MATE", details
        if wp_second >= winning_wp_threshold:
            return False, "SECOND_LINE_ALSO_WINNING", details
        if wp_best - wp_second < min_wp_gap:
            return False, "INSUFFICIENT_WIN_PROB_GAP", details
        return True, "UNIQUE_MATE", details

    if wp_second >= winning_wp_threshold:
        return False, "SECOND_LINE_ALSO_WINNING", details
    if wp_best - wp_second < min_wp_gap:
        return False, "INSUFFICIENT_WIN_PROB_GAP", details
    return True, "UNIQUE_WIN_PROB", details


def verify_puzzle_lines(
    original_fen: str,
    moves: list[str],
    analyze_fn: Callable[[str, int, int], EngineAnalysis],
    depth: int = DEFAULT_DEPTH,
    multi_pv: int = DEFAULT_MULTI_PV,
    min_wp_gap: float = MIN_WIN_PROB_GAP,
    winning_wp_threshold: float = WINNING_WP_THRESHOLD,
) -> dict:
    """Apply Moves[0], then verify ALL player plies (odd indices 1, 3, 5, ...)."""
    if len(moves) < 2:
        return {"pass": False, "reason": "TOO_FEW_MOVES", "rootFen": None, "plies": []}

    try:
        root_fen = apply_uci(original_fen, moves[0])
    except ValueError as err:
        return {"pass": False, "reason": "ILLEGAL_SETUP_MOVE", "error": str(err), "rootFen": None, "plies": []}

    current_fen = root_fen
    ply_results: list[dict] = []

    for idx in range(1, len(moves)):
        mv = moves[idx].strip().lower()
        try:
            next_fen = apply_uci(current_fen, mv)
        except ValueError as err:
            return {
                "pass": False,
                "reason": "ILLEGAL_SOLUTION_MOVE",
                "plyIndex": idx,
                "error": str(err),
                "rootFen": root_fen,
                "plies": ply_results,
            }

        if idx % 2 == 1:
            # Player ply: accept any legal checkmate on mate-in-1.
            if is_checkmate(next_fen):
                ply_results.append({
                    "plyIndex": idx,
                    "move": mv,
                    "pass": True,
                    "reason": "MATE_IN_1_ACCEPTED",
                })
            elif len(legal_moves(parse_fen(current_fen))) == 1:
                ply_results.append({
                    "plyIndex": idx,
                    "move": mv,
                    "pass": True,
                    "reason": "ONLY_LEGAL_MOVE",
                })
            else:
                analysis = analyze_fn(current_fen, depth, multi_pv)
                ranked = sorted(analysis.lines, key=_sort_key, reverse=True)
                if analysis.completed_depth < depth or not ranked:
                    ply_results.append({
                        "plyIndex": idx,
                        "move": mv,
                        "pass": False,
                        "reason": "DEPTH_NOT_REACHED",
                    })
                    return {
                        "pass": False,
                        "reason": "DEPTH_NOT_REACHED",
                        "plyIndex": idx,
                        "rootFen": root_fen,
                        "plies": ply_results,
                    }
                best = ranked[0]
                if best.uci != mv:
                    ply_results.append({
                        "plyIndex": idx,
                        "move": mv,
                        "engineBest": best.uci,
                        "pass": False,
                        "reason": "BEST_MOVE_MISMATCH",
                    })
                    return {
                        "pass": False,
                        "reason": "BEST_MOVE_MISMATCH",
                        "plyIndex": idx,
                        "rootFen": root_fen,
                        "plies": ply_results,
                    }
                ok, reason, details = check_multipv_uniqueness(
                    analysis,
                    min_depth=depth,
                    min_wp_gap=min_wp_gap,
                    winning_wp_threshold=winning_wp_threshold,
                )
                ply_results.append({
                    "plyIndex": idx,
                    "move": mv,
                    "pass": ok,
                    "reason": reason,
                    **details,
                })
                if not ok:
                    return {
                        "pass": False,
                        "reason": reason,
                        "plyIndex": idx,
                        "rootFen": root_fen,
                        "plies": ply_results,
                    }
        current_fen = next_fen

    return {
        "pass": True,
        "reason": "PASS",
        "rootFen": root_fen,
        "plies": ply_results,
    }


def classify_band(rating: int) -> Optional[str]:
    if BAND_5_RANGE[0] <= rating < BAND_5_RANGE[1]:
        return "BAND_5"
    if BAND_7_RANGE[0] <= rating <= BAND_7_RANGE[1]:
        return "BAND_7"
    return None


def row_passes_filters(row: dict) -> Optional[dict]:
    try:
        rating = int(row["Rating"])
        rd = int(row["RatingDeviation"])
        popularity = int(row["Popularity"])
        nb_plays = int(row["NbPlays"])
    except (KeyError, TypeError, ValueError):
        return None
    if rd > MAX_RATING_DEVIATION or popularity < MIN_POPULARITY or nb_plays < MIN_NB_PLAYS:
        return None
    band = classify_band(rating)
    if band is None:
        return None
    moves = [m for m in row.get("Moves", "").strip().split() if m]
    if len(moves) < 2:
        return None
    themes = [t for t in row.get("Themes", "").strip().split() if t]
    return {
        "puzzleId": row.get("PuzzleId", "").strip(),
        "originalFen": row.get("FEN", "").strip(),
        "moves": moves,
        "rating": rating,
        "ratingDeviation": rd,
        "popularity": popularity,
        "nbPlays": nb_plays,
        "themes": themes,
        "gameUrl": row.get("GameUrl", "").strip(),
        "band": band,
    }


def stratified_sample(
    rows_or_strata: Union[list[dict], dict[tuple[str, str], list[dict]]],
    sample_size: int,
    seed: int,
) -> list[dict]:
    rng = random.Random(seed)
    if isinstance(rows_or_strata, dict):
        strata: dict[tuple[str, str], list[dict]] = rows_or_strata
    else:
        strata = collections.defaultdict(list)
        for row in rows_or_strata:
            primary_theme = row["themes"][0] if row["themes"] else "unthemed"
            strata[(row["band"], primary_theme)].append(row)

    band_groups: dict[str, list[tuple[str, list[dict]]]] = collections.defaultdict(list)
    for (band, theme) in sorted(strata):
        items = list(strata[(band, theme)])
        rng.shuffle(items)
        band_groups[band].append((theme, items))

    bands = sorted(band_groups)
    for band in bands:
        rng.shuffle(band_groups[band])

    chosen: list[dict] = []
    cursors: dict[tuple[str, str], int] = collections.defaultdict(int)
    band_theme_pos: dict[str, int] = {band: 0 for band in bands}
    while len(chosen) < sample_size:
        added_any = False
        for band in bands:
            groups = band_groups[band]
            if not groups:
                continue
            start_idx = band_theme_pos[band]
            for offset in range(len(groups)):
                idx = (start_idx + offset) % len(groups)
                theme, items = groups[idx]
                key = (band, theme)
                pos = cursors[key]
                if pos < len(items):
                    chosen.append(items[pos])
                    cursors[key] = pos + 1
                    band_theme_pos[band] = (idx + 1) % len(groups)
                    added_any = True
                    break
            if len(chosen) >= sample_size:
                return chosen
        if not added_any:
            break
    return chosen


@contextlib.contextmanager
def open_puzzle_text(path: pathlib.Path) -> Iterator[io.TextIOBase]:
    if str(path).endswith(".zst"):
        try:
            import zstandard  # type: ignore
        except ImportError:
            proc = subprocess.Popen(
                ["zstd", "-dc", str(path)],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            assert proc.stdout is not None
            text_stream = io.TextIOWrapper(proc.stdout, encoding="utf-8", newline="")
            early_stop = False
            try:
                yield text_stream
            finally:
                if not text_stream.closed:
                    try:
                        early_stop = bool(text_stream.read(1))
                    except (BrokenPipeError, ValueError, OSError):
                        early_stop = False
                try:
                    text_stream.close()
                except BrokenPipeError:
                    pass
                if proc.poll() is None:
                    try:
                        proc.wait(timeout=1)
                    except subprocess.TimeoutExpired:
                        if early_stop:
                            proc.terminate()
                stderr_bytes = proc.stderr.read() if proc.stderr is not None else b""
                if proc.stderr is not None:
                    proc.stderr.close()
                rc = proc.wait()
                acceptable = {0}
                if early_stop:
                    acceptable.update(
                        {
                            -signal.SIGPIPE,
                            128 + signal.SIGPIPE,
                            -signal.SIGTERM,
                            128 + signal.SIGTERM,
                        }
                    )
                if rc not in acceptable:
                    msg = stderr_bytes.decode("utf-8", errors="replace").strip()
                    raise RuntimeError(f"zstd -dc failed (exit {rc}): {msg}")
        else:
            with path.open("rb") as fh:
                dctx = zstandard.ZstdDecompressor()
                with dctx.stream_reader(fh) as reader:
                    with io.TextIOWrapper(reader, encoding="utf-8", newline="") as text_stream:
                        yield text_stream
    else:
        with path.open("r", encoding="utf-8", newline="") as fh:
            yield fh


def stream_filtered_reservoirs(
    path: pathlib.Path,
    sample_size: int = DEFAULT_SAMPLE,
    seed: int = DEFAULT_SEED,
    allowed_themes: Optional[set[str]] = None,
) -> tuple[int, int, dict[tuple[str, str], list[dict]]]:
    total = 0
    filtered_count = 0
    rng = random.Random(seed)
    reservoirs: dict[tuple[str, str], list[dict]] = collections.defaultdict(list)
    seen_per_stratum: dict[tuple[str, str], int] = collections.defaultdict(int)
    with open_puzzle_text(path) as stream:
        reader = csv.DictReader(stream)
        for raw in reader:
            total += 1
            parsed = row_passes_filters(raw)
            if parsed is None:
                continue
            if allowed_themes and not any(t in allowed_themes for t in parsed["themes"]):
                continue
            filtered_count += 1
            primary_theme = parsed["themes"][0] if parsed["themes"] else "unthemed"
            key = (parsed["band"], primary_theme)
            seen_per_stratum[key] += 1
            bucket = reservoirs[key]
            if len(bucket) < sample_size:
                bucket.append(parsed)
            else:
                j = rng.randrange(seen_per_stratum[key])
                if j < sample_size:
                    bucket[j] = parsed
    return total, filtered_count, reservoirs


def iter_filtered_rows(
    path: pathlib.Path,
    sample_size: int = DEFAULT_SAMPLE,
    seed: int = DEFAULT_SEED,
    allowed_themes: Optional[set[str]] = None,
) -> tuple[int, list[dict]]:
    total, _filtered, reservoirs = stream_filtered_reservoirs(
        path, sample_size=sample_size, seed=seed, allowed_themes=allowed_themes
    )
    kept: list[dict] = []
    for key in sorted(reservoirs):
        kept.extend(reservoirs[key])
    return total, kept


def _load_engine_lock(lock_path: pathlib.Path = ENGINE_LOCK_PATH) -> dict:
    return json.loads(lock_path.read_text(encoding="utf-8"))


class UciEngine:
    def __init__(
        self,
        engine_path: str,
        multi_pv: int = DEFAULT_MULTI_PV,
        lock_path: pathlib.Path = ENGINE_LOCK_PATH,
    ) -> None:
        lock = _load_engine_lock(lock_path)
        budget = lock["budget"]
        uci_opts = lock["uci"]
        network_name = lock["network"]["name"]
        sibling_nnue = pathlib.Path(engine_path).resolve().parent / network_name
        eval_file = str(sibling_nnue) if sibling_nnue.is_file() else network_name

        self._stderr_file = tempfile.TemporaryFile(mode="w+b")
        try:
            self._proc = subprocess.Popen(
                [engine_path],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=self._stderr_file,
                text=True,
                bufsize=1,
            )
        except Exception:
            self._stderr_file.close()
            raise

        try:
            self._send("uci")
            self._wait_for("uciok")
            self._send(f"setoption name Threads value {budget['threads']}")
            self._send(f"setoption name Hash value {budget['hashMiB']}")
            self._send(f"setoption name MultiPV value {multi_pv}")
            self._send(f"setoption name UCI_Chess960 value {'true' if uci_opts['UCI_Chess960'] else 'false'}")
            self._send(f"setoption name UCI_ShowWDL value {'true' if uci_opts['UCI_ShowWDL'] else 'false'}")
            self._send(f"setoption name EvalFile value {eval_file}")
            self._send("isready")
            self._wait_for("readyok")
        except Exception as err:
            stderr_text = self._read_stderr()
            self.close()
            if stderr_text:
                raise RuntimeError(f"{err}\nEngine stderr:\n{stderr_text}") from err
            raise

    def _read_stderr(self) -> str:
        try:
            self._stderr_file.flush()
            self._stderr_file.seek(0)
            return self._stderr_file.read().decode("utf-8", errors="replace").strip()
        except Exception:
            return ""

    def _send(self, cmd: str) -> None:
        assert self._proc.stdin is not None
        self._proc.stdin.write(cmd + "\n")
        self._proc.stdin.flush()

    def _wait_for(self, token: str) -> None:
        assert self._proc.stdout is not None
        for line in self._proc.stdout:
            if line.strip() == token:
                return
        raise RuntimeError(f"Engine exited before emitting {token}")

    def analyze(self, fen: str, depth: int, multi_pv: int) -> EngineAnalysis:
        self._send("ucinewgame")
        self._send("isready")
        self._wait_for("readyok")
        self._send(f"position fen {fen}")
        self._send(f"go depth {depth}")
        by_depth: dict[int, dict[int, EngineLine]] = collections.defaultdict(dict)
        assert self._proc.stdout is not None
        for raw in self._proc.stdout:
            line = raw.strip()
            if line.startswith("bestmove"):
                break
            parsed = parse_uci_info(line)
            if parsed is not None:
                d, mpv_idx, engine_line = parsed
                by_depth[d][mpv_idx] = engine_line
        expected = min(len(legal_moves(parse_fen(fen))), multi_pv)
        if expected < 1:
            return EngineAnalysis(completed_depth=0, lines=())
        for d in sorted(by_depth, reverse=True):
            bucket = by_depth[d]
            if len(bucket) >= expected:
                return EngineAnalysis(
                    completed_depth=d,
                    lines=tuple(bucket[k] for k in sorted(bucket)),
                )
        return EngineAnalysis(completed_depth=0, lines=())

    def close(self) -> None:
        if self._proc.poll() is None:
            try:
                self._send("quit")
                self._proc.wait(timeout=5)
            except Exception:
                self._proc.kill()
                self._proc.wait()
        for stream in (self._proc.stdin, self._proc.stdout, self._stderr_file):
            if stream is not None:
                try:
                    stream.close()
                except Exception:
                    pass

    def __enter__(self) -> "UciEngine":
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        self.close()


def parse_uci_info(line: str) -> Optional[tuple[int, int, EngineLine]]:
    if not line.startswith("info "):
        return None
    tokens = line.split()
    if len(tokens) >= 2 and tokens[1] == "string":
        return None
    if "lowerbound" in tokens or "upperbound" in tokens:
        return None
    try:
        d_idx = tokens.index("depth")
        depth = int(tokens[d_idx + 1])
        pv_idx = tokens.index("pv")
        move = tokens[pv_idx + 1]
    except (ValueError, IndexError):
        return None
    mpv = 1
    if "multipv" in tokens:
        try:
            mpv = int(tokens[tokens.index("multipv") + 1])
        except (ValueError, IndexError):
            return None
    cp: Optional[int] = None
    mate: Optional[int] = None
    if "score" in tokens:
        try:
            s_idx = tokens.index("score")
            kind = tokens[s_idx + 1]
            val = int(tokens[s_idx + 2])
            if kind == "cp":
                cp = val
            elif kind == "mate":
                mate = val
        except (ValueError, IndexError):
            return None
    if cp is None and mate is None:
        return None
    return depth, mpv, EngineLine(uci=move, centipawns=cp, mate_in=mate)


def build_theme_audit_markdown(records: list[dict], seed: int, count: int = AUDIT_SAMPLE_SIZE) -> str:
    """Emit a blind theme-audit sheet stripping puzzleId, themes, moves, and GameUrl."""
    rng = random.Random(seed + 1)
    indices = list(range(len(records)))
    rng.shuffle(indices)
    picked = indices[: min(count, len(indices))]
    lines = [
        "# Blind Theme Audit (50-puzzle sample)",
        "",
        "Assign theme labels strictly from the root FEN without looking up solutions or Lichess tags.",
        "",
        "| Audit ID | Root FEN | Reviewer Theme | Notes |",
        "| --- | --- | --- | --- |",
    ]
    for i, rec_idx in enumerate(picked, start=1):
        rec = records[rec_idx]
        root_fen = rec.get("rootFen") or ""
        lines.append(f"| TA-{i:03d} | `{root_fen}` |  |  |")
    return "\n".join(lines) + "\n"


def build_report_markdown(
    total_rows: int,
    filtered_rows: int,
    sample_records: list[dict],
    seed: int,
    depth: int,
    multi_pv: int,
    dry_run: bool,
) -> str:
    by_band = collections.Counter(r["band"] for r in sample_records)
    by_reason = collections.Counter(r["verification"]["reason"] for r in sample_records)
    passed = sum(1 for r in sample_records if r["verification"]["pass"])
    lines = [
        "# Lichess CC0 Puzzle Evaluation Report",
        "",
        f"- Total CSV rows scanned: {total_rows}",
        f"- Rows passing noise/band filters (RD <= {MAX_RATING_DEVIATION}, Pop >= {MIN_POPULARITY}, Plays >= {MIN_NB_PLAYS}): {filtered_rows}",
        f"- Sample size: {len(sample_records)} (seed={seed})",
        f"- Band counts in sample: Band 5 = {by_band.get('BAND_5', 0)}, Band 7 = {by_band.get('BAND_7', 0)}",
        f"- Engine config: depth={depth}, MultiPV={multi_pv}, minWinProbGap={MIN_WIN_PROB_GAP}, winningWpThreshold={WINNING_WP_THRESHOLD}, dryRun={dry_run}",
        f"- Passed: {passed} / {len(sample_records)}",
        "",
        "## Breakdown by Reason",
        "",
        "| Reason | Count |",
        "| --- | --- |",
    ]
    for reason, count in sorted(by_reason.items()):
        lines.append(f"| {reason} | {count} |")
    return "\n".join(lines) + "\n"


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=pathlib.Path, help="Path to Lichess puzzle .csv or .csv.zst")
    parser.add_argument("--out-dir", default=pathlib.Path("test-results/cc0-eval"), type=pathlib.Path)
    parser.add_argument("--sample", default=DEFAULT_SAMPLE, type=int)
    parser.add_argument("--seed", default=DEFAULT_SEED, type=int)
    parser.add_argument("--depth", default=DEFAULT_DEPTH, type=int)
    parser.add_argument("--multipv", default=DEFAULT_MULTI_PV, type=int)
    parser.add_argument("--themes", default="", help="Optional comma-separated Lichess theme allowlist")
    parser.add_argument("--dry-run", action="store_true", help="Filter/sample and apply Moves[0] without running engine")
    args = parser.parse_args(argv)

    if args.sample < 1 or args.depth < 1 or args.multipv < 1:
        print("sample, depth, and multipv must be >= 1", file=sys.stderr)
        return 2
    if not args.input.is_file():
        print(f"Input file not found: {args.input}", file=sys.stderr)
        return 2

    engine_path = os.environ.get("CHESS2GM_ENGINE_PATH", "").strip()
    if not args.dry_run and not engine_path:
        print("CHESS2GM_ENGINE_PATH is required unless --dry-run is set", file=sys.stderr)
        return 2

    allowed_themes = {t.strip() for t in args.themes.split(",") if t.strip()} or None
    total_rows, filtered_count, reservoirs = stream_filtered_reservoirs(
        args.input,
        sample_size=args.sample,
        seed=args.seed,
        allowed_themes=allowed_themes,
    )
    sampled = stratified_sample(reservoirs, args.sample, args.seed)
    results: list[dict] = []

    if args.dry_run:
        for row in sampled:
            try:
                root_fen = apply_uci(row["originalFen"], row["moves"][0])
                ver = {"pass": False, "reason": "DRY_RUN_SKIPPED_ENGINE", "rootFen": root_fen, "plies": []}
            except ValueError as err:
                root_fen = None
                ver = {"pass": False, "reason": "ILLEGAL_SETUP_MOVE", "error": str(err), "rootFen": None, "plies": []}
            results.append({
                **row,
                "rootFen": root_fen,
                "playerMoves": row["moves"][1::2],
                "verification": ver,
            })
    else:
        with UciEngine(engine_path, multi_pv=args.multipv) as engine:
            for row in sampled:
                ver = verify_puzzle_lines(
                    row["originalFen"],
                    row["moves"],
                    engine.analyze,
                    depth=args.depth,
                    multi_pv=args.multipv,
                )
                results.append({
                    **row,
                    "rootFen": ver["rootFen"],
                    "playerMoves": row["moves"][1::2],
                    "verification": ver,
                })

    args.out_dir.mkdir(parents=True, exist_ok=True)
    (args.out_dir / "sample-300.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    (args.out_dir / "report.md").write_text(
        build_report_markdown(total_rows, filtered_count, results, args.seed, args.depth, args.multipv, args.dry_run),
        encoding="utf-8",
    )
    (args.out_dir / "theme-audit-50.md").write_text(
        build_theme_audit_markdown(results, args.seed, AUDIT_SAMPLE_SIZE),
        encoding="utf-8",
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
