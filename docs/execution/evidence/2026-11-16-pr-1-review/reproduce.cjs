const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const root = path.resolve(__dirname, "../../../..");
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
const { Chess } = require(path.join(root, "docs/node_modules/chess.js"));
const slices = new Map();

for (const name of fs.readdirSync(path.join(root, "docs/execution/slices")).sort()) {
  if (!/^T-\d{3}\.md$/.test(name)) continue;
  const file = "docs/execution/slices/" + name;
  for (const part of read(file).split(/^### /m).slice(1)) {
    const id = /^(T-\d{3}-\d{2})/.exec(part)?.[1];
    const dependencyLine = /^- \*\*Depends on:\*\* (.+)$/m.exec(part)?.[1];
    assert(id && dependencyLine, "Malformed task in " + file);
    assert(!slices.has(id), "Duplicate task " + id);
    slices.set(id, [...dependencyLine.matchAll(/T-\d{3}-\d{2}/g)].map((m) => m[0]));
  }
}

function ancestors(id, graph, stack = new Set()) {
  assert(graph.has(id), "Unknown task " + id);
  assert(!stack.has(id), "Cycle at " + id);
  const result = new Set();
  const nextStack = new Set(stack).add(id);
  for (const dependency of graph.get(id)) {
    result.add(dependency);
    for (const earlier of ancestors(dependency, graph, nextStack)) result.add(earlier);
  }
  return result;
}

const missingEdges = [
  { consumer: "T-011-02", producer: "T-010-01", artifact: "shared Facts type" },
  { consumer: "T-028-07", producer: "T-028-06", artifact: "engine play-out opponent" },
  { consumer: "T-037-07", producer: "T-037-06", artifact: "export registry" },
].map((edge) => ({
  ...edge,
  producerIsDeclaredAncestor: ancestors(edge.consumer, slices).has(edge.producer),
}));

const proposedGraph = new Map([...slices].map(([id, deps]) => [id, [...deps]]));
for (const edge of missingEdges) proposedGraph.get(edge.consumer).push(edge.producer);
for (const id of proposedGraph.keys()) ancestors(id, proposedGraph);

function prescribedFlatCounts(rows) {
  return {
    decision_counts: {
      FULL: rows.filter((row) => row.decision === "FULL").length,
      NOT_YET: rows.filter((row) => row.decision === "NOT_YET").length,
    },
    first_exposure_n: rows.filter((row) => row.exposure === "FIRST").length,
    repeat_n: rows.filter((row) => row.exposure === "REPEAT").length,
    not_assessed_n: 0,
  };
}

const exposureHistoryA = [
  { exposure: "FIRST", difficulty: 3, decision: "FULL" },
  { exposure: "REPEAT", difficulty: 3, decision: "NOT_YET" },
];
const exposureHistoryB = [
  { exposure: "FIRST", difficulty: 3, decision: "NOT_YET" },
  { exposure: "REPEAT", difficulty: 3, decision: "FULL" },
];
const easyHistory = [
  { exposure: "FIRST", difficulty: 1, decision: "FULL" },
  { exposure: "FIRST", difficulty: 1, decision: "NOT_YET" },
];
const hardHistory = [
  { exposure: "FIRST", difficulty: 5, decision: "FULL" },
  { exposure: "FIRST", difficulty: 5, decision: "NOT_YET" },
];
assert.deepEqual(prescribedFlatCounts(exposureHistoryA), prescribedFlatCounts(exposureHistoryB));
assert.deepEqual(prescribedFlatCounts(easyHistory), prescribedFlatCounts(hardHistory));

function normalizedPositionKey(fen) {
  const board = new Chess(fen);
  const fields = board.fen().split(" ");
  if (!board.moves({ verbose: true }).some((move) => move.flags.includes("e"))) fields[3] = "-";
  return fields.slice(0, 4).join(" ");
}

const example = new Chess();
const exampleRoot = example.fen();
const contrasting = new Chess();
contrasting.move("d4");
const contrastingRoot = contrasting.fen();
const registeredRootKeys = new Set([
  normalizedPositionKey(exampleRoot),
  normalizedPositionKey(contrastingRoot),
]);
const displayedPositions = ["e4", "e5", "Nf3"].map((move) => {
  example.move(move);
  const fen = example.fen();
  const positionKey = normalizedPositionKey(fen);
  return { move, fen, positionKey, registeredByRootOnlyModel: registeredRootKeys.has(positionKey) };
});
assert(displayedPositions.every((position) => !position.registeredByRootOnlyModel));

const sourceFiles = [
  "docs/PRODUCT_DECISIONS.md",
  "docs/EXERCISE_MODEL.md",
  "docs/GRADING_AND_TELEMETRY.md",
  "docs/MEASUREMENT_AND_PROGRESS.md",
  "docs/execution/slices/README.md",
  ...["002", "010", "011", "015", "016", "025", "026", "028", "029", "030", "031", "032", "037"].map(
    (number) => "docs/execution/slices/T-" + number + ".md",
  ),
  "apps/api/migrations/0001_backend_core.sql",
  "docs/verification/consistency.test.cjs",
];
const changedReviewedFiles = execFileSync(
  "git",
  ["diff", "HEAD", "--name-only", "--", ...sourceFiles],
  { cwd: root, encoding: "utf8" },
).trim();

const observations = {
  reviewedHead: execFileSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" }).trim(),
  reviewedBase: "668fb7566fe9c0448dede541c0752828d2bd70fc",
  scope: "SOURCE_TRACE_AND_ISOLATED_LOGICAL_COUNTEREXAMPLES",
  node: process.version,
  taskCount: slices.size,
  changedReviewedFiles: changedReviewedFiles ? changedReviewedFiles.split("\n") : [],
  missingEdges,
  proposedEdgesAreAcyclic: true,
  exposureCounterexample: {
    historyA: exposureHistoryA,
    historyB: exposureHistoryB,
    sameFlatProjection: true,
    flatProjection: prescribedFlatCounts(exposureHistoryA),
    firstExposureSuccessesA: 1,
    firstExposureSuccessesB: 0,
  },
  difficultyCounterexample: {
    easyHistory,
    hardHistory,
    sameFlatProjection: true,
    flatProjection: prescribedFlatCounts(easyHistory),
  },
  lessonStepperCounterexample: {
    exampleRoot,
    contrastingRoot,
    registeredRootKeys: [...registeredRootKeys],
    displayedPositions,
    interpretation: "Root-only registration misses legal intermediate boards; this does not execute a future SQL trigger.",
  },
  applicationChecksRun: false,
  postgresChecksRun: false,
  engineChecksRun: false,
  deviceChecksRun: false,
  sourceHashes: Object.fromEntries(
    sourceFiles.map((file) => [
      file,
      crypto.createHash("sha256").update(fs.readFileSync(path.join(root, file))).digest("hex"),
    ]),
  ),
};
process.stdout.write(JSON.stringify(observations, null, 2) + "\n");
