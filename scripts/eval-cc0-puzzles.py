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
import datetime
import hashlib
import io
import json
import math
import os
import pathlib
import queue
import random
import re
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from typing import Callable, Iterator, Optional, Union

ENGINE_LOCK_PATH = pathlib.Path(__file__).resolve().parent.parent / "apps" / "api" / "engine.lock.json"
ENGINE_MANIFEST_DOMAIN = b"chess2gm.evaluator-manifest.v1\n"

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

MULTI_SOLUTION_REASONS = (
    "DUAL_MATE",
    "SECOND_LINE_ALSO_WINNING",
    "INSUFFICIENT_WIN_PROB_GAP",
    "ALTERNATIVE_ALSO_GOOD",
)

# Lichess co-tags mate-in-1 puzzles (e.g. "backRankMate mateIn1"), and they pass without an engine check.
EXCLUDED_THEME = "mateIn1"

# W2.2 launch Tactics motif buckets.
DEFAULT_MOTIF_BUCKETS: dict[str, tuple[str, ...]] = {
    "back-rank-and-mating-nets": ("backRankMate", "mateIn2", "mateIn3", "smotheredMate"),
    "double-attack-and-forks": ("fork", "doubleCheck", "discoveredAttack", "skewer"),
    "deflection-and-decoy": ("deflection", "attraction", "clearance"),
}

DEFAULT_DEPTH = 20
DEFAULT_MULTI_PV = 4
DEFAULT_SAMPLE = 300
DEFAULT_SEED = 42
DEFAULT_PLY_TIMEOUT_SEC = 60.0
AUDIT_SAMPLE_SIZE = 50

FILES = "abcdefgh"
RANKS = "12345678"
UCI_RE = re.compile(r"^[a-h][1-8][a-h][1-8][qrbn]?$")


class EngineTimeoutError(TimeoutError):
    """Raised when a UCI engine search or handshake exceeds its deadline."""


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
                try:
                    analysis = analyze_fn(current_fen, depth, multi_pv)
                except EngineTimeoutError as err:
                    ply_results.append({
                        "plyIndex": idx,
                        "move": mv,
                        "pass": False,
                        "reason": "TIMEOUT",
                        "error": str(err),
                    })
                    return {
                        "pass": False,
                        "reason": "TIMEOUT",
                        "plyIndex": idx,
                        "rootFen": root_fen,
                        "plies": ply_results,
                    }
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
                    solution = next((line for line in ranked if line.uci == mv), None)
                    wp_best = line_win_probability(best)
                    wp_solution = line_win_probability(solution) if solution else None
                    also_good = (
                        wp_best is not None
                        and wp_solution is not None
                        and (
                            wp_solution >= winning_wp_threshold
                            or wp_best - wp_solution < min_wp_gap
                        )
                    )
                    reason = "ALTERNATIVE_ALSO_GOOD" if also_good else "BEST_MOVE_MISMATCH"
                    ply_results.append({
                        "plyIndex": idx,
                        "move": mv,
                        "engineBest": best.uci,
                        "pass": False,
                        "reason": reason,
                        "wpBest": None if wp_best is None else round(wp_best, 4),
                        "wpSolution": None if wp_solution is None else round(wp_solution, 4),
                    })
                    return {
                        "pass": False,
                        "reason": reason,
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
    motif_buckets: Optional[dict[str, tuple[str, ...]]] = None,
) -> tuple[int, int, dict[tuple[str, str], list[dict]]]:
    total = 0
    filtered_count = 0
    rng = random.Random(seed)
    reservoirs: dict[tuple[str, str], list[dict]] = collections.defaultdict(list)
    seen_per_stratum: dict[tuple[str, str], int] = collections.defaultdict(int)
    bucket_tag_sets: Optional[list[tuple[str, set[str]]]] = (
        [(name, set(tags)) for name, tags in sorted(motif_buckets.items())]
        if motif_buckets is not None
        else None
    )
    with open_puzzle_text(path) as stream:
        reader = csv.DictReader(stream)
        for raw in reader:
            total += 1
            parsed = row_passes_filters(raw)
            if parsed is None:
                continue
            if bucket_tag_sets is not None:
                row_theme_set = set(parsed["themes"])
                if EXCLUDED_THEME in row_theme_set:
                    continue
                matched_buckets = [
                    name for name, tag_set in bucket_tag_sets if row_theme_set & tag_set
                ]
                if not matched_buckets:
                    continue
                stratum_label = (
                    matched_buckets[0]
                    if len(matched_buckets) == 1
                    else rng.choice(matched_buckets)
                )
                parsed["motifBucket"] = stratum_label
            elif allowed_themes:
                matched_themes = sorted(t for t in parsed["themes"] if t in allowed_themes)
                if not matched_themes:
                    continue
                stratum_label = (
                    matched_themes[0]
                    if len(matched_themes) == 1
                    else rng.choice(matched_themes)
                )
            else:
                stratum_label = (
                    rng.choice(sorted(parsed["themes"])) if parsed["themes"] else "unthemed"
                )
            filtered_count += 1
            key = (parsed["band"], stratum_label)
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
    motif_buckets: Optional[dict[str, tuple[str, ...]]] = None,
) -> tuple[int, list[dict]]:
    total, _filtered, reservoirs = stream_filtered_reservoirs(
        path,
        sample_size=sample_size,
        seed=seed,
        allowed_themes=allowed_themes,
        motif_buckets=motif_buckets,
    )
    kept: list[dict] = []
    for key in sorted(reservoirs):
        kept.extend(reservoirs[key])
    return total, kept


def _load_engine_lock(lock_path: pathlib.Path = ENGINE_LOCK_PATH) -> dict:
    return json.loads(lock_path.read_text(encoding="utf-8"))


def sha256_file(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def compute_engine_manifest_sha256(lock: dict) -> str:
    canonical = json.dumps(
        lock, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")
    return hashlib.sha256(ENGINE_MANIFEST_DOMAIN + canonical).hexdigest()


def normalize_motif_buckets(
    motif_buckets: Optional[dict[str, tuple[str, ...]]],
) -> Optional[dict[str, list[str]]]:
    if motif_buckets is None:
        return None
    return {name: list(tags) for name, tags in sorted(motif_buckets.items())}


def _stdout_reader_loop(
    stream: io.TextIOBase,
    out_queue: "queue.Queue[Optional[str]]",
) -> None:
    try:
        for line in stream:
            out_queue.put(line)
    except Exception:
        pass
    finally:
        out_queue.put(None)


class UciEngine:
    def __init__(
        self,
        engine_path: str,
        multi_pv: int = DEFAULT_MULTI_PV,
        lock_path: pathlib.Path = ENGINE_LOCK_PATH,
        startup_timeout: Optional[float] = 30.0,
    ) -> None:
        self._engine_path = engine_path
        self._multi_pv = multi_pv
        self._lock_path = lock_path
        self._startup_timeout = startup_timeout
        self._proc: Optional[subprocess.Popen[str]] = None
        self._stderr_file: Optional[io.BufferedRandom] = None
        self._stdout_queue: "queue.Queue[Optional[str]]" = queue.Queue()
        self._reader_thread: Optional[threading.Thread] = None
        self.restart_count = 0
        self._start()

    def _start(self) -> None:
        lock = _load_engine_lock(self._lock_path)
        budget = lock["budget"]
        uci_opts = lock["uci"]
        network_name = lock["network"]["name"]
        sibling_nnue = pathlib.Path(self._engine_path).resolve().parent / network_name
        eval_file = str(sibling_nnue) if sibling_nnue.is_file() else network_name

        self._stderr_file = tempfile.TemporaryFile(mode="w+b")
        self._stdout_queue = queue.Queue()
        try:
            self._proc = subprocess.Popen(
                [self._engine_path],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=self._stderr_file,
                text=True,
                bufsize=1,
            )
        except Exception:
            self._stderr_file.close()
            self._stderr_file = None
            raise

        assert self._proc.stdout is not None
        self._reader_thread = threading.Thread(
            target=_stdout_reader_loop,
            args=(self._proc.stdout, self._stdout_queue),
            daemon=True,
        )
        self._reader_thread.start()

        try:
            deadline = (
                None
                if self._startup_timeout is None
                else time.monotonic() + self._startup_timeout
            )
            self._send("uci")
            self._wait_for("uciok", deadline=deadline)
            self._send(f"setoption name Threads value {budget['threads']}")
            self._send(f"setoption name Hash value {budget['hashMiB']}")
            self._send(f"setoption name MultiPV value {self._multi_pv}")
            self._send(f"setoption name UCI_Chess960 value {'true' if uci_opts['UCI_Chess960'] else 'false'}")
            self._send(f"setoption name UCI_ShowWDL value {'true' if uci_opts['UCI_ShowWDL'] else 'false'}")
            self._send(f"setoption name EvalFile value {eval_file}")
            self._send("isready")
            self._wait_for("readyok", deadline=deadline)
        except Exception as err:
            stderr_text = self._read_stderr()
            self.close(force=True)
            if stderr_text:
                raise RuntimeError(f"{err}\nEngine stderr:\n{stderr_text}") from err
            raise

    def restart(self) -> None:
        self.close(force=True)
        self.restart_count += 1
        self._start()

    def _read_stderr(self) -> str:
        if self._stderr_file is None:
            return ""
        try:
            self._stderr_file.flush()
            self._stderr_file.seek(0)
            return self._stderr_file.read().decode("utf-8", errors="replace").strip()
        except Exception:
            return ""

    def _send(self, cmd: str) -> None:
        assert self._proc is not None and self._proc.stdin is not None
        self._proc.stdin.write(cmd + "\n")
        self._proc.stdin.flush()

    def _readline(self, deadline: Optional[float]) -> Optional[str]:
        if deadline is None:
            return self._stdout_queue.get()
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise EngineTimeoutError("UCI engine timed out waiting for output")
        try:
            return self._stdout_queue.get(timeout=remaining)
        except queue.Empty as err:
            raise EngineTimeoutError("UCI engine timed out waiting for output") from err

    def _wait_for(self, token: str, deadline: Optional[float] = None) -> None:
        while True:
            line = self._readline(deadline)
            if line is None:
                raise RuntimeError(f"Engine exited before emitting {token}")
            if line.strip() == token:
                return

    def analyze(
        self,
        fen: str,
        depth: int,
        multi_pv: int,
        timeout: Optional[float] = None,
    ) -> EngineAnalysis:
        deadline = None if timeout is None else time.monotonic() + timeout
        by_depth: dict[int, dict[int, EngineLine]] = collections.defaultdict(dict)
        try:
            self._send("ucinewgame")
            self._send("isready")
            self._wait_for("readyok", deadline=deadline)
            self._send(f"position fen {fen}")
            self._send(f"go depth {depth}")
            while True:
                raw = self._readline(deadline)
                if raw is None:
                    raise RuntimeError("Engine exited before emitting bestmove")
                line = raw.strip()
                if line.startswith("bestmove"):
                    break
                parsed = parse_uci_info(line)
                if parsed is not None:
                    d, mpv_idx, engine_line = parsed
                    by_depth[d][mpv_idx] = engine_line
        except EngineTimeoutError:
            self.restart()
            raise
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

    def close(self, force: bool = False) -> None:
        proc = self._proc
        self._proc = None
        if proc is not None:
            if proc.poll() is None:
                if force:
                    proc.kill()
                    proc.wait(timeout=5)
                else:
                    try:
                        if proc.stdin is not None:
                            proc.stdin.write("quit\n")
                            proc.stdin.flush()
                        proc.wait(timeout=5)
                    except Exception:
                        proc.kill()
                        proc.wait(timeout=5)
            for stream in (proc.stdin, proc.stdout):
                if stream is not None:
                    try:
                        stream.close()
                    except Exception:
                        pass
        if self._stderr_file is not None:
            try:
                self._stderr_file.close()
            except Exception:
                pass
            self._stderr_file = None
        if self._reader_thread is not None and self._reader_thread.is_alive():
            self._reader_thread.join(timeout=1.0)
        self._reader_thread = None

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


def build_theme_audit(
    records: list[dict],
    seed: int,
    count: int = AUDIT_SAMPLE_SIZE,
) -> tuple[str, dict[str, str]]:
    """Emit blind theme-audit markdown (rootFen + moves[1:]) and TA-### -> puzzleId map."""
    rng = random.Random(seed + 1)
    indices = list(range(len(records)))
    rng.shuffle(indices)
    picked = indices[: min(count, len(indices))]
    lines = [
        "# Blind Theme Audit (50-puzzle sample)",
        "",
        "Assign theme labels strictly from the root FEN and UCI solution line without looking up Lichess tags.",
        "",
        "| Audit ID | Root FEN | Solution Moves (UCI) | Reviewer Theme | Notes |",
        "| --- | --- | --- | --- | --- |",
    ]
    audit_map: dict[str, str] = {}
    for i, rec_idx in enumerate(picked, start=1):
        rec = records[rec_idx]
        audit_id = f"TA-{i:03d}"
        audit_map[audit_id] = str(rec.get("puzzleId") or "")
        root_fen = rec.get("rootFen") or ""
        solution_moves = " ".join(rec.get("moves", [])[1:])
        lines.append(f"| {audit_id} | `{root_fen}` | `{solution_moves}` |  |  |")
    return "\n".join(lines) + "\n", audit_map


def build_theme_audit_markdown(
    records: list[dict],
    seed: int,
    count: int = AUDIT_SAMPLE_SIZE,
) -> str:
    md, _audit_map = build_theme_audit(records, seed=seed, count=count)
    return md


def _format_rating_spread(ratings: list[int]) -> str:
    if not ratings:
        return "n/a"
    p50 = statistics.median(ratings)
    p50_str = f"{int(p50)}" if float(p50).is_integer() else f"{p50:.1f}"
    return f"min {min(ratings)} / p50 {p50_str} / max {max(ratings)}"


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
    n = len(sample_records)
    multi_sol = sum(by_reason.get(reason, 0) for reason in MULTI_SOLUTION_REASONS)
    multi_sol_pct = (100.0 * multi_sol / n) if n else 0.0

    all_ratings = [int(r["rating"]) for r in sample_records if "rating" in r]
    b5_ratings = [int(r["rating"]) for r in sample_records if r.get("band") == "BAND_5" and "rating" in r]
    b7_ratings = [int(r["rating"]) for r in sample_records if r.get("band") == "BAND_7" and "rating" in r]

    lines = [
        "# Lichess CC0 Puzzle Evaluation Report",
        "",
        f"- Total CSV rows scanned: {total_rows}",
        f"- Rows passing noise/band filters (RD <= {MAX_RATING_DEVIATION}, Pop >= {MIN_POPULARITY}, Plays >= {MIN_NB_PLAYS}): {filtered_rows}",
        f"- Sample size: {n} (seed={seed})",
        f"- Band counts in sample: Band 5 = {by_band.get('BAND_5', 0)}, Band 7 = {by_band.get('BAND_7', 0)}",
        f"- Rating spread (overall): {_format_rating_spread(all_ratings)}",
        f"- Rating spread (Band 5): {_format_rating_spread(b5_ratings)}",
        f"- Rating spread (Band 7): {_format_rating_spread(b7_ratings)}",
        f"- Engine config: depth={depth}, MultiPV={multi_pv}, minWinProbGap={MIN_WIN_PROB_GAP}, winningWpThreshold={WINNING_WP_THRESHOLD}, dryRun={dry_run}",
        f"- Passed: {passed} / {n}",
        f"- Combined multi-solution rate ({' + '.join(MULTI_SOLUTION_REASONS)}): {multi_sol} / {n} ({multi_sol_pct:.1f}%)",
    ]

    bucket_names = sorted({r["motifBucket"] for r in sample_records if r.get("motifBucket")})
    if bucket_names:
        lines.extend([
            "",
            "## Breakdown by Motif Bucket",
            "",
            "| Motif Bucket | Band 5 | Band 7 | Total | Passed |",
            "| --- | --- | --- | --- | --- |",
        ])
        for bname in bucket_names:
            b_recs = [r for r in sample_records if r.get("motifBucket") == bname]
            b5_c = sum(1 for r in b_recs if r.get("band") == "BAND_5")
            b7_c = sum(1 for r in b_recs if r.get("band") == "BAND_7")
            b_pass = sum(1 for r in b_recs if r["verification"]["pass"])
            lines.append(f"| {bname} | {b5_c} | {b7_c} | {len(b_recs)} | {b_pass} |")

        lines.extend([
            "",
            "## Breakdown by Lichess Tag",
            "",
            "A puzzle can carry several tags, so rows overlap.",
            "",
            "| Tag | Band 5 | Band 7 | Passed |",
            "| --- | --- | --- | --- |",
        ])
        for tag in sorted({t for tags in DEFAULT_MOTIF_BUCKETS.values() for t in tags}):
            t_recs = [r for r in sample_records if tag in r.get("themes", [])]
            t5 = sum(1 for r in t_recs if r["band"] == "BAND_5")
            t_pass = sum(1 for r in t_recs if r["verification"]["pass"])
            lines.append(f"| {tag} | {t5} | {len(t_recs) - t5} | {t_pass} |")

    lines.extend([
        "",
        "## Breakdown by Reason",
        "",
        "| Reason | Count |",
        "| --- | --- |",
    ])
    for reason, count in sorted(by_reason.items()):
        lines.append(f"| {reason} | {count} |")
    return "\n".join(lines) + "\n"


def build_run_fingerprint(
    input_sha256: str,
    engine_manifest_sha256: str,
    sample: int,
    seed: int,
    depth: int,
    multi_pv: int,
    allowed_themes: Optional[set[str]],
    motif_buckets: Optional[dict[str, tuple[str, ...]]],
) -> dict:
    return {
        "inputSha256": input_sha256,
        "engineManifestSha256": engine_manifest_sha256,
        "sample": sample,
        "seed": seed,
        "depth": depth,
        "multipv": multi_pv,
        "allowedThemes": sorted(allowed_themes) if allowed_themes else None,
        "motifBuckets": normalize_motif_buckets(motif_buckets),
    }


def load_checkpoint(
    checkpoint_path: pathlib.Path,
    expected_fingerprint: dict,
) -> dict[str, dict]:
    if not checkpoint_path.is_file() or checkpoint_path.stat().st_size == 0:
        return {}
    raw_lines = checkpoint_path.read_text(encoding="utf-8").splitlines()
    non_empty = [line for line in raw_lines if line.strip()]
    if not non_empty:
        return {}
    try:
        header = json.loads(non_empty[0])
    except json.JSONDecodeError as err:
        raise ValueError(f"Corrupt checkpoint header in {checkpoint_path}: {err}") from err
    if not isinstance(header, dict) or header.get("type") != "header" or "fingerprint" not in header:
        raise ValueError(f"Missing checkpoint header in {checkpoint_path}")
    actual_fp = header["fingerprint"]
    if actual_fp != expected_fingerprint:
        mismatched = sorted(
            k
            for k in set(expected_fingerprint) | set(actual_fp if isinstance(actual_fp, dict) else {})
            if (actual_fp.get(k) if isinstance(actual_fp, dict) else None) != expected_fingerprint.get(k)
        )
        raise ValueError(
            f"Checkpoint parameter mismatch in {checkpoint_path} (keys: {', '.join(mismatched)}); "
            "use a fresh --out-dir or pass --fresh to overwrite"
        )
    completed: dict[str, dict] = {}
    for idx, raw_line in enumerate(non_empty[1:], start=2):
        try:
            obj = json.loads(raw_line)
        except json.JSONDecodeError:
            if idx == len(non_empty):
                print(
                    f"Warning: ignoring truncated trailing checkpoint line {idx} in {checkpoint_path}",
                    file=sys.stderr,
                    flush=True,
                )
                break
            raise ValueError(f"Corrupt checkpoint line {idx} in {checkpoint_path}")
        if isinstance(obj, dict) and obj.get("type") == "result":
            pid = obj.get("puzzleId")
            rec = obj.get("record")
            if isinstance(pid, str) and isinstance(rec, dict):
                completed[pid] = rec
    return completed


def init_checkpoint(checkpoint_path: pathlib.Path, fingerprint: dict) -> None:
    if checkpoint_path.is_file() and checkpoint_path.stat().st_size > 0:
        return
    checkpoint_path.parent.mkdir(parents=True, exist_ok=True)
    header_line = json.dumps({"type": "header", "fingerprint": fingerprint}, sort_keys=True) + "\n"
    with checkpoint_path.open("w", encoding="utf-8") as fh:
        fh.write(header_line)
        fh.flush()
        os.fsync(fh.fileno())


def append_checkpoint_result(checkpoint_path: pathlib.Path, puzzle_id: str, record: dict) -> None:
    line = json.dumps({"type": "result", "puzzleId": puzzle_id, "record": record}) + "\n"
    with checkpoint_path.open("a", encoding="utf-8") as fh:
        fh.write(line)
        fh.flush()
        os.fsync(fh.fileno())


def parse_motif_buckets_arg(
    buckets_arg: Optional[str],
    allowed_themes: Optional[set[str]],
) -> Optional[dict[str, tuple[str, ...]]]:
    if buckets_arg is None:
        return None if allowed_themes else DEFAULT_MOTIF_BUCKETS
    stripped = buckets_arg.strip()
    if stripped.lower() == "none":
        return None
    if stripped.lower() == "default":
        return DEFAULT_MOTIF_BUCKETS
    candidate_path = pathlib.Path(stripped)
    raw = (
        json.loads(candidate_path.read_text(encoding="utf-8"))
        if candidate_path.is_file()
        else json.loads(stripped)
    )
    if not isinstance(raw, dict) or not raw:
        raise ValueError("--buckets must be 'default', 'none', or a non-empty JSON object")
    out: dict[str, tuple[str, ...]] = {}
    for name, tags in raw.items():
        if not isinstance(name, str) or not isinstance(tags, list) or not all(isinstance(t, str) and t for t in tags):
            raise ValueError(f"Invalid bucket entry for {name!r}")
        out[name] = tuple(tags)
    return out


def build_meta_json(
    input_path: pathlib.Path,
    input_sha256: str,
    download_date: Optional[str],
    lock_path: pathlib.Path,
    lock: dict,
    engine_lock_file_sha256: str,
    engine_manifest_sha256: str,
    sample: int,
    seed: int,
    depth: int,
    multi_pv: int,
    ply_timeout: float,
    dry_run: bool,
    allowed_themes: Optional[set[str]],
    motif_buckets: Optional[dict[str, tuple[str, ...]]],
    total_rows: int,
    filtered_rows: int,
    results: list[dict],
    engine_restarts: int = 0,
) -> dict:
    by_reason = collections.Counter(r["verification"]["reason"] for r in results)
    passed = sum(1 for r in results if r["verification"]["pass"])
    multi_sol = sum(by_reason.get(reason, 0) for reason in MULTI_SOLUTION_REASONS)
    mtime_utc = datetime.datetime.fromtimestamp(
        input_path.stat().st_mtime, tz=datetime.timezone.utc
    ).strftime("%Y-%m-%dT%H:%M:%SZ")
    repo_root = pathlib.Path(__file__).resolve().parent.parent
    try:
        rel_lock_path = str(lock_path.resolve().relative_to(repo_root))
    except ValueError:
        rel_lock_path = lock_path.name
    return {
        "schemaVersion": 1,
        "generatedAtUtc": datetime.datetime.now(tz=datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "engineLock": {
            "path": rel_lock_path,
            "fileSha256": engine_lock_file_sha256,
            "manifestSha256": engine_manifest_sha256,
            "engine": lock.get("engine"),
            "version": lock.get("version"),
            "target": lock.get("target"),
            "binarySha256": lock.get("binary", {}).get("sha256"),
            "networkName": lock.get("network", {}).get("name"),
            "networkSha256": lock.get("network", {}).get("sha256"),
            "threads": lock.get("budget", {}).get("threads"),
            "hashMiB": lock.get("budget", {}).get("hashMiB"),
        },
        "input": {
            "path": str(input_path),
            "filename": input_path.name,
            "sha256": input_sha256,
            "downloadDate": download_date,
            "mtimeUtc": mtime_utc,
        },
        "params": {
            "sample": sample,
            "seed": seed,
            "depth": depth,
            "multipv": multi_pv,
            "plyTimeoutSec": ply_timeout,
            "dryRun": dry_run,
            "allowedThemes": sorted(allowed_themes) if allowed_themes else None,
            "motifBuckets": normalize_motif_buckets(motif_buckets),
        },
        "counts": {
            "totalRowsScanned": total_rows,
            "filteredRows": filtered_rows,
            "sampledRows": len(results),
            "passedRows": passed,
            "multiSolutionRows": multi_sol,
            "timeoutRows": by_reason.get("TIMEOUT", 0),
            "engineRestarts": engine_restarts,
        },
    }


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=pathlib.Path, help="Path to Lichess puzzle .csv or .csv.zst")
    parser.add_argument("--out-dir", default=pathlib.Path("test-results/cc0-eval"), type=pathlib.Path)
    parser.add_argument("--sample", default=DEFAULT_SAMPLE, type=int)
    parser.add_argument("--seed", default=DEFAULT_SEED, type=int)
    parser.add_argument("--depth", default=DEFAULT_DEPTH, type=int)
    parser.add_argument("--multipv", default=DEFAULT_MULTI_PV, type=int)
    parser.add_argument("--themes", default="", help="Optional comma-separated Lichess theme allowlist")
    parser.add_argument(
        "--buckets",
        default=None,
        help="Motif bucket map: 'default' (3 W2.2 buckets, mateIn1 rows excluded), 'none', or JSON path/object",
    )
    parser.add_argument(
        "--ply-timeout",
        default=DEFAULT_PLY_TIMEOUT_SEC,
        type=float,
        help="Per-ply UCI search timeout in seconds (engine killed & respawned on timeout)",
    )
    parser.add_argument(
        "--download-date",
        default=None,
        help="Observed Lichess puzzle export/download date (YYYY-MM-DD) recorded in meta.json",
    )
    parser.add_argument(
        "--fresh",
        action="store_true",
        help="Remove any existing checkpoint.jsonl in --out-dir instead of resuming",
    )
    parser.add_argument("--dry-run", action="store_true", help="Filter/sample and apply Moves[0] without running engine")
    args = parser.parse_args(argv)

    if args.sample < 1 or args.depth < 1 or args.multipv < 1 or args.ply_timeout <= 0:
        print("sample, depth, multipv must be >= 1 and ply-timeout must be > 0", file=sys.stderr)
        return 2
    if not args.input.is_file():
        print(f"Input file not found: {args.input}", file=sys.stderr)
        return 2

    engine_path = os.environ.get("CHESS2GM_ENGINE_PATH", "").strip()
    if not args.dry_run and not engine_path:
        print("CHESS2GM_ENGINE_PATH is required unless --dry-run is set", file=sys.stderr)
        return 2

    allowed_themes = {t.strip() for t in args.themes.split(",") if t.strip()} or None
    try:
        motif_buckets = parse_motif_buckets_arg(args.buckets, allowed_themes)
    except (ValueError, json.JSONDecodeError) as err:
        print(f"Invalid --buckets argument: {err}", file=sys.stderr)
        return 2

    lock = _load_engine_lock(ENGINE_LOCK_PATH)
    engine_lock_file_sha256 = sha256_file(ENGINE_LOCK_PATH)
    engine_manifest_sha256 = compute_engine_manifest_sha256(lock)
    input_sha256 = sha256_file(args.input)

    checkpoint_path = args.out_dir / "checkpoint.jsonl"
    fingerprint = build_run_fingerprint(
        input_sha256=input_sha256,
        engine_manifest_sha256=engine_manifest_sha256,
        sample=args.sample,
        seed=args.seed,
        depth=args.depth,
        multi_pv=args.multipv,
        allowed_themes=allowed_themes,
        motif_buckets=motif_buckets,
    )

    completed_by_id: dict[str, dict] = {}
    if not args.dry_run:
        if args.fresh and checkpoint_path.is_file():
            checkpoint_path.unlink()
        try:
            completed_by_id = load_checkpoint(checkpoint_path, fingerprint)
        except ValueError as err:
            print(str(err), file=sys.stderr)
            return 2

    total_rows, filtered_count, reservoirs = stream_filtered_reservoirs(
        args.input,
        sample_size=args.sample,
        seed=args.seed,
        allowed_themes=allowed_themes,
        motif_buckets=motif_buckets,
    )
    sampled = stratified_sample(reservoirs, args.sample, args.seed)
    results: list[dict] = []
    engine_restarts = 0
    total_sampled = len(sampled)

    if args.dry_run:
        for idx, row in enumerate(sampled, start=1):
            t0 = time.monotonic()
            try:
                root_fen = apply_uci(row["originalFen"], row["moves"][0])
                ver = {"pass": False, "reason": "DRY_RUN_SKIPPED_ENGINE", "rootFen": root_fen, "plies": []}
            except ValueError as err:
                root_fen = None
                ver = {"pass": False, "reason": "ILLEGAL_SETUP_MOVE", "error": str(err), "rootFen": None, "plies": []}
            rec = {
                **row,
                "rootFen": root_fen,
                "playerMoves": row["moves"][1::2],
                "verification": ver,
            }
            results.append(rec)
            print(
                f"[{idx}/{total_sampled}] {row['puzzleId']} {ver['reason']} ({time.monotonic() - t0:.2f}s)",
                file=sys.stderr,
                flush=True,
            )
    else:
        init_checkpoint(checkpoint_path, fingerprint)
        with UciEngine(engine_path, multi_pv=args.multipv) as engine:
            for idx, row in enumerate(sampled, start=1):
                pid = row["puzzleId"]
                if pid in completed_by_id:
                    rec = completed_by_id[pid]
                    results.append(rec)
                    reason = rec.get("verification", {}).get("reason", "UNKNOWN")
                    print(
                        f"[{idx}/{total_sampled}] {pid} {reason} (cached)",
                        file=sys.stderr,
                        flush=True,
                    )
                    continue
                t0 = time.monotonic()
                ver = verify_puzzle_lines(
                    row["originalFen"],
                    row["moves"],
                    lambda fen, d, mpv: engine.analyze(fen, d, mpv, timeout=args.ply_timeout),
                    depth=args.depth,
                    multi_pv=args.multipv,
                )
                rec = {
                    **row,
                    "rootFen": ver["rootFen"],
                    "playerMoves": row["moves"][1::2],
                    "verification": ver,
                }
                append_checkpoint_result(checkpoint_path, pid, rec)
                results.append(rec)
                print(
                    f"[{idx}/{total_sampled}] {pid} {ver['reason']} ({time.monotonic() - t0:.1f}s)",
                    file=sys.stderr,
                    flush=True,
                )
            engine_restarts = engine.restart_count

    args.out_dir.mkdir(parents=True, exist_ok=True)
    (args.out_dir / "sample-300.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
    (args.out_dir / "report.md").write_text(
        build_report_markdown(total_rows, filtered_count, results, args.seed, args.depth, args.multipv, args.dry_run),
        encoding="utf-8",
    )
    audit_md, audit_map = build_theme_audit(results, args.seed, AUDIT_SAMPLE_SIZE)
    (args.out_dir / "theme-audit-50.md").write_text(audit_md, encoding="utf-8")
    (args.out_dir / "theme-audit-50-map.json").write_text(
        json.dumps(audit_map, indent=2) + "\n",
        encoding="utf-8",
    )
    meta = build_meta_json(
        input_path=args.input,
        input_sha256=input_sha256,
        download_date=args.download_date,
        lock_path=ENGINE_LOCK_PATH,
        lock=lock,
        engine_lock_file_sha256=engine_lock_file_sha256,
        engine_manifest_sha256=engine_manifest_sha256,
        sample=args.sample,
        seed=args.seed,
        depth=args.depth,
        multi_pv=args.multipv,
        ply_timeout=args.ply_timeout,
        dry_run=args.dry_run,
        allowed_themes=allowed_themes,
        motif_buckets=motif_buckets,
        total_rows=total_rows,
        filtered_rows=filtered_count,
        results=results,
        engine_restarts=engine_restarts,
    )
    (args.out_dir / "meta.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
