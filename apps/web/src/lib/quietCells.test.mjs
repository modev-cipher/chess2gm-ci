import assert from "node:assert/strict";
import test from "node:test";
import { fadeToward, quietCells } from "./quietCells.ts";

const COLUMNS = 40;
const ROWS = 30;
const SPACING = 10;
const word = { left: 150, top: 120, right: 250, bottom: 140 };

function shineAt(cells, x, y) {
  return cells[Math.floor(y / SPACING) * COLUMNS + Math.floor(x / SPACING)];
}

test("no dot shines behind a word or right beside it", () => {
  const cells = quietCells([word], COLUMNS, ROWS, SPACING);
  for (let x = 145; x <= 255; x += 5) {
    for (let y = 115; y <= 145; y += 5) {
      assert.equal(shineAt(cells, x, y), 0, `dot at ${x}, ${y}`);
    }
  }
});

test("dots come back gradually and are untouched further away", () => {
  const cells = quietCells([word], COLUMNS, ROWS, SPACING);
  const outward = [265, 275, 285, 295, 305].map((x) => shineAt(cells, x, 130));
  assert.deepEqual(
    outward,
    [...outward].sort((a, b) => a - b),
  );
  assert.ok(outward[1] > 0 && outward[1] < 255);
  assert.equal(shineAt(cells, 345, 130), 255);
  assert.equal(shineAt(cells, 15, 15), 255);
});

test("words side by side or off the screen never brighten a dot or go out of range", () => {
  const cells = quietCells(
    [
      word,
      { left: 260, top: 120, right: 300, bottom: 140 },
      { left: -500, top: -500, right: -400, bottom: -450 },
      { left: 380, top: 280, right: 900, bottom: 900 },
    ],
    COLUMNS,
    ROWS,
    SPACING,
  );
  assert.equal(cells.length, COLUMNS * ROWS);
  assert.equal(shineAt(cells, 255, 130), 0);
  assert.equal(shineAt(cells, 395, 295), 0);
});

test("every dot finishes its fade, in both directions and at any speed", () => {
  for (const step of [0.01, 0.2, 0.5]) {
    for (const [from, goal] of [
      [0, 255],
      [255, 0],
      [120, 124],
      [124, 120],
      [7, 7],
    ]) {
      let shine = from;
      let steps = 0;
      while (shine !== goal && steps < 300) {
        shine = fadeToward(shine, goal, step);
        steps += 1;
      }
      assert.equal(shine, goal, `${from} to ${goal} at ${step}`);
    }
  }
});
