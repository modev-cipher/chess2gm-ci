import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { DEMO_POSITIONS, solvesDemoPosition } from "./demoPositions.ts";

const generated = new URL(
  "../../../../packages/chess-domain/generated/",
  import.meta.url,
);
const core = await import(new URL("chess_domain.js", generated));
core.initSync({
  module: fs.readFileSync(
    fileURLToPath(new URL("chess_domain_bg.wasm", generated)),
  ),
});

function replay(rootFen, moves) {
  return JSON.parse(core.replayJson(JSON.stringify({ rootFen, moves })));
}

const FILES = "abcdefgh";
const squares = [...FILES].flatMap((f) =>
  [1, 2, 3, 4, 5, 6, 7, 8].map((r) => `${f}${r}`),
);

function hasLegalMove(fen) {
  return squares.some((from) =>
    squares.some(
      (to) =>
        from !== to &&
        (replay(fen, [`${from}${to}`]).lastLegalFen !== fen ||
          (/[18]$/.test(to) &&
            replay(fen, [`${from}${to}q`]).lastLegalFen !== fen)),
    ),
  );
}

for (const position of Object.values(DEMO_POSITIONS)) {
  test(`${position.id}: every demo answer is legal and leaves no reply`, () => {
    for (const line of position.lines) {
      let fen = position.rootFen;
      for (const move of line) {
        const next = replay(fen, [move]).lastLegalFen;
        assert.notEqual(next, fen, `${move} is illegal in ${fen}`);
        fen = next;
      }
      assert.equal(hasLegalMove(fen), false, `${line.join(" ")} is not mate`);
    }
  });

  test(`${position.id}: stopping short does not count as solved`, () => {
    const [line] = position.lines;
    assert.equal(solvesDemoPosition(position, [line]), true);
    assert.equal(
      solvesDemoPosition(position, [line.slice(0, position.stoppedAfter)]),
      false,
    );
  });
}
