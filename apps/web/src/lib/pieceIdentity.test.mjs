import assert from "node:assert/strict";
import test from "node:test";
import { trackPieces } from "./pieceIdentity.ts";

function board(pieces) {
  return new Map(Object.entries(pieces));
}

function start(pieces) {
  let n = 0;
  return trackPieces([], board(pieces), () => `p${n++}`);
}

const nameAt = (placed, square) =>
  placed.find((p) => p.square === square)?.id ?? null;

test("a moved piece keeps its name and the rest stay where they are", () => {
  const before = start({ d3: "wQ", e8: "bK", a2: "wP" });
  const after = trackPieces(
    before,
    board({ d8: "wQ", e8: "bK", a2: "wP" }),
    () => "new",
  );
  assert.equal(nameAt(after, "d8"), nameAt(before, "d3"));
  assert.equal(nameAt(after, "e8"), nameAt(before, "e8"));
  assert.equal(after.length, 3);
});

test("a capture keeps the capturing piece's name and drops the captured one", () => {
  const before = start({ d8: "wQ", e8: "bK" });
  const after = trackPieces(before, board({ d8: "bK" }), () => "new");
  assert.deepEqual(after, [
    { id: nameAt(before, "e8"), code: "bK", square: "d8" },
  ]);
});

test("castling moves both the king and the rook", () => {
  const before = start({ e1: "wK", h1: "wR", a1: "wR" });
  const after = trackPieces(
    before,
    board({ g1: "wK", f1: "wR", a1: "wR" }),
    () => "new",
  );
  assert.equal(nameAt(after, "g1"), nameAt(before, "e1"));
  assert.equal(nameAt(after, "f1"), nameAt(before, "h1"));
  assert.equal(nameAt(after, "a1"), nameAt(before, "a1"));
});

test("a promoted pawn arrives as a new piece", () => {
  const before = start({ e7: "wP", a8: "bK" });
  const after = trackPieces(
    before,
    board({ e8: "wQ", a8: "bK" }),
    () => "queen",
  );
  assert.equal(nameAt(after, "e8"), "queen");
  assert.equal(after.length, 2);
});
