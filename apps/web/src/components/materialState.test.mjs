import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { computeMaterialState } from "./materialState.ts";

describe("computeMaterialState", () => {
  it("reports zero captures and even material on the starting position", () => {
    const startFen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const mat = computeMaterialState(startFen);
    assert.deepEqual(mat.w.captured, []);
    assert.deepEqual(mat.b.captured, []);
    assert.equal(mat.w.advantage, 0);
    assert.equal(mat.b.advantage, 0);
    assert.equal(mat.netWhite, 0);
  });

  it("computes captured silhouettes in Q-R-B-N-P order and accurate net advantage", () => {
    // Smothered mate motif: White has Q, N, 2P (14); Black has R, 2P (7) -> White +7
    const fen = "5r1k/6pp/7N/3Q4/8/8/6PP/6K1 w - - 0 1";
    const mat = computeMaterialState(fen);
    assert.equal(mat.w.boardValue, 14);
    assert.equal(mat.b.boardValue, 7);
    assert.equal(mat.w.advantage, 7);
    assert.equal(mat.b.advantage, 0);
    assert.deepEqual(mat.w.captured, [
      "q",
      "r",
      "b",
      "b",
      "n",
      "n",
      "p",
      "p",
      "p",
      "p",
      "p",
      "p",
    ]);
    assert.deepEqual(mat.b.captured, [
      "r",
      "r",
      "b",
      "b",
      "n",
      "p",
      "p",
      "p",
      "p",
      "p",
      "p",
    ]);
  });

  it("handles promotions without negative capture counts while reflecting promoted value", () => {
    // White promoted a pawn -> 2 Queens + 6 Pawns = 24; Black has 1 Queen + 7 Pawns = 16 -> White +8
    const promotedFen = "3qk3/ppppppp1/8/8/8/8/PPPPPP2/3QQ2K w - - 0 40";
    const mat = computeMaterialState(promotedFen);
    assert.equal(mat.w.advantage, 8);
    assert.equal(mat.b.advantage, 0);
    // Black has NOT captured White's queen even though White has 2 queens (clamped at 0)
    assert.equal(mat.b.captured.filter((k) => k === "q").length, 0);
    // White has 6 pawns left (2 missing from 8)
    assert.equal(mat.b.captured.filter((k) => k === "p").length, 2);
  });

  it("handles empty or malformed FEN strings safely", () => {
    const mat = computeMaterialState("");
    assert.deepEqual(mat.w.captured, []);
    assert.deepEqual(mat.b.captured, []);
    assert.equal(mat.netWhite, 0);
  });
});
