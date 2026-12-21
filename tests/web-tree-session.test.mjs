import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";

import {
  TREE_LIMITS,
  createTreeState,
  reduceTreeState,
  toDraftSnapshot,
  toSubmittedSnapshot,
} from "../apps/web/src/features/capture/tree.state.ts";
import {
  PRE_COMMIT_REMINDER_TEXT,
  cancelCommitReminder,
  confirmCommitReminder,
  createActiveClock,
  createCommitState,
  createDraftSyncState,
  executeCommit,
  initiateCommit,
  invalidatePendingCommitOnEdit,
  isModeChangeLocked,
  loadSessionDraft,
  pauseActiveClock,
  persistDraft,
  readActiveElapsedMs,
  requestLinkedModeChange,
  resumeActiveClock,
  shouldShowPreCommitReminder,
} from "../apps/web/src/features/session/session.state.ts";
import { MemoryLocalRepository } from "../apps/web/src/platform/local.ts";
import { FixtureApiAdapter } from "../apps/web/src/platform/api.fixture.ts";
import {
  TrainingSnapshotSchema,
  parseSnapshotJson,
} from "../packages/contracts/src/index.ts";

const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const AFTER_E4_FEN =
  "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
const AFTER_E4_E5_FEN =
  "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
const AFTER_D4_FEN =
  "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq - 0 1";

function walkFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory()
      ? walkFiles(`${dir}/${entry.name}`)
      : [`${dir}/${entry.name}`],
  );
}

test("tree.state: randomized sequence of 240 actions always produces a valid TrainingSnapshot", () => {
  const movesPool = [
    "e2e4",
    "d2d4",
    "c2c4",
    "g1f3",
    "e7e5",
    "d7d5",
    "c7c5",
    "b8c6",
    "f1c4",
    "f1b5",
    "a7a6",
    "g8f6",
  ];
  const evalPool = ["+-", "+/-", "=", "-/+", "-+", "UNCLEAR", null];
  const validFenPool = [START_FEN, AFTER_E4_FEN, AFTER_E4_E5_FEN, AFTER_D4_FEN];

  let seed = 424242;
  const nextInt = (max) => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed % max;
  };

  for (const mode of ["STANDARD", "STRICT_OTB"]) {
    let state = createTreeState({
      treeId: `tree-${mode}`,
      runId: `run-${mode}`,
      positionId: "pos-1",
      mode,
      rootFen: START_FEN,
    });
    assert.doesNotThrow(() =>
      TrainingSnapshotSchema.parse(toDraftSnapshot(state)),
    );

    for (let step = 0; step < 240; step++) {
      const nodeIds = Object.keys(state.nodes);
      const nonRootIds = nodeIds.filter((id) => id !== "root");
      const plyOneIds = nodeIds.filter((id) => state.nodes[id].ply === 1);
      const op = nextInt(7);

      if (op <= 1 || nonRootIds.length === 0) {
        const current = state.nodes[state.currentId];
        const move = movesPool[nextInt(movesPool.length)];
        const makeIllegal = mode === "STRICT_OTB" && nextInt(4) === 0;
        const legality = !current.strictlyLegal
          ? {
              strictlyLegal: false,
              strictFen: null,
              firstCorruptionPly: current.firstCorruptionPly,
              corruption: "INHERITED",
            }
          : makeIllegal
            ? {
                strictlyLegal: false,
                strictFen: null,
                firstCorruptionPly: current.ply + 1,
                corruption: "GHOST_ORIGIN",
              }
            : {
                strictlyLegal: true,
                strictFen: validFenPool[nextInt(validFenPool.length)],
                firstCorruptionPly: null,
                corruption: null,
              };

        state = reduceTreeState(state, {
          type: "APPEND",
          move,
          input: mode === "STRICT_OTB" ? "ORIGIN_TARGET_TAP" : "DRAG",
          enteredAtMs: (step + 1) * 50,
          legality,
        });
      } else if (op === 2) {
        const target = nodeIds[nextInt(nodeIds.length)];
        state = reduceTreeState(state, { type: "FORK_AT", nodeId: target });
      } else if (op === 3) {
        const target = nodeIds[nextInt(nodeIds.length)];
        state = reduceTreeState(state, { type: "SWITCH", nodeId: target });
      } else if (op === 4) {
        const target = nodeIds[nextInt(nodeIds.length)];
        const declaredEval = evalPool[nextInt(evalPool.length)];
        state = reduceTreeState(state, {
          type: "DECLARE",
          nodeId: target,
          declaredEval,
        });
      } else if (op === 5 && plyOneIds.length > 0) {
        const candidateId = plyOneIds[nextInt(plyOneIds.length)];
        state = reduceTreeState(state, {
          type: "MARK_CANDIDATE",
          nodeId: candidateId,
        });
        state = reduceTreeState(state, {
          type: "COMMIT_CANDIDATE",
          nodeId: nextInt(5) === 0 ? null : candidateId,
        });
      } else if (nonRootIds.length > 0) {
        const target = nonRootIds[nextInt(nonRootIds.length)];
        state = reduceTreeState(state, { type: "PRUNE", nodeId: target });
      }

      const draft = toDraftSnapshot(state, (step + 1) * 100);
      assert.doesNotThrow(
        () => TrainingSnapshotSchema.parse(draft),
        `Invalid snapshot at step ${step} in mode ${mode}`,
      );
      assert.deepEqual(
        state.candidateIds,
        state.nodes.root.children,
        "candidateIds must stay synced with root.children",
      );
    }
  }
});

test("tree.state: duplicate move switches without duplicating, and pruning committed branch clears commitment and moves pointer to parent", () => {
  let state = createTreeState({
    treeId: "t-1",
    runId: "r-1",
    positionId: "p-1",
    mode: "GUIDED",
    rootFen: START_FEN,
  });

  state = reduceTreeState(state, {
    type: "APPEND",
    move: "e2e4",
    input: "DRAG",
    enteredAtMs: 100,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  const e4Id = state.currentId;

  state = reduceTreeState(state, {
    type: "APPEND",
    move: "e7e5",
    input: "DRAG",
    enteredAtMs: 200,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_E5_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  const e5Id = state.currentId;

  // Fork back to root and add d2d4
  state = reduceTreeState(state, { type: "FORK_AT", nodeId: "root" });
  state = reduceTreeState(state, {
    type: "APPEND",
    move: "d2d4",
    input: "DRAG",
    enteredAtMs: 300,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_D4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  const d4Id = state.currentId;

  // Fork back to root and append e2e4 again -> switches to existing e4Id
  state = reduceTreeState(state, { type: "FORK_AT", nodeId: "root" });
  state = reduceTreeState(state, {
    type: "APPEND",
    move: "e2e4",
    input: "DRAG",
    enteredAtMs: 400,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  assert.equal(state.currentId, e4Id);
  assert.equal(state.nodes.root.children.length, 2);

  // Mark & commit e4Id, switch down to e5Id, then prune e4Id
  state = reduceTreeState(state, { type: "MARK_CANDIDATE", nodeId: e4Id });
  state = reduceTreeState(state, { type: "COMMIT_CANDIDATE", nodeId: e4Id });
  state = reduceTreeState(state, { type: "SWITCH", nodeId: e5Id });
  assert.equal(state.committedNodeId, e4Id);
  assert.equal(state.currentId, e5Id);

  state = reduceTreeState(state, { type: "PRUNE", nodeId: e4Id });
  assert.equal(state.committedNodeId, null);
  assert.equal(state.currentId, "root");
  assert.equal(state.nodes[e4Id], undefined);
  assert.equal(state.nodes[e5Id], undefined);
  assert.deepEqual(state.candidateIds, [d4Id]);
  assert.deepEqual(state.lineIds, ["root"]);
  assert.doesNotThrow(() =>
    TrainingSnapshotSchema.parse(toDraftSnapshot(state)),
  );

  // Refuses pruning root without mutating
  const pruneRoot = reduceTreeState(state, { type: "PRUNE", nodeId: "root" });
  assert.equal(pruneRoot.lastRefusal?.code, "CANNOT_PRUNE_ROOT");
  assert.equal(Object.keys(pruneRoot.nodes).length, 2);
});

test("tree.state: enforces TREE_LIMITS (children, depth, total nodes) with typed refusals and no truncation", () => {
  // 1. Children limit (256)
  let childState = createTreeState({
    treeId: "t-children",
    runId: "r-children",
    positionId: "p-1",
    mode: "STRICT_OTB",
    rootFen: START_FEN,
  });
  const squares = [];
  for (const f of "abcdefgh") {
    for (const r of "12345678") squares.push(`${f}${r}`);
  }
  const uniqueMoves = [];
  for (const from of squares) {
    for (const to of squares) {
      if (from !== to) uniqueMoves.push(`${from}${to}`);
      if (uniqueMoves.length >= 260) break;
    }
    if (uniqueMoves.length >= 260) break;
  }

  for (let i = 0; i < TREE_LIMITS.maxChildren; i++) {
    childState = reduceTreeState(childState, {
      type: "FORK_AT",
      nodeId: "root",
    });
    childState = reduceTreeState(childState, {
      type: "APPEND",
      move: uniqueMoves[i],
      input: "DRAG",
      enteredAtMs: i,
      legality: {
        strictlyLegal: false,
        strictFen: null,
        firstCorruptionPly: 1,
        corruption: "GHOST_ORIGIN",
      },
    });
    assert.equal(childState.lastRefusal, null);
  }
  assert.equal(childState.nodes.root.children.length, TREE_LIMITS.maxChildren);

  childState = reduceTreeState(childState, { type: "FORK_AT", nodeId: "root" });
  const overChildren = reduceTreeState(childState, {
    type: "APPEND",
    move: uniqueMoves[256],
    input: "DRAG",
    enteredAtMs: 999,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 1,
      corruption: "GHOST_ORIGIN",
    },
  });
  assert.equal(overChildren.lastRefusal?.code, "CHILDREN_LIMIT");
  assert.equal(
    overChildren.nodes.root.children.length,
    TREE_LIMITS.maxChildren,
  );

  // Duplicate move at maxChildren still switches cleanly
  const switchExisting = reduceTreeState(overChildren, {
    type: "APPEND",
    move: uniqueMoves[0],
    input: "DRAG",
    enteredAtMs: 1000,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 1,
      corruption: "GHOST_ORIGIN",
    },
  });
  assert.equal(switchExisting.lastRefusal, null);
  assert.equal(switchExisting.currentId, "n1");

  // 2. Depth limit (256)
  let depthState = createTreeState({
    treeId: "t-depth",
    runId: "r-depth",
    positionId: "p-1",
    mode: "STRICT_OTB",
    rootFen: START_FEN,
  });
  for (let ply = 1; ply <= TREE_LIMITS.treeDepth; ply++) {
    depthState = reduceTreeState(depthState, {
      type: "APPEND",
      move: ply % 2 === 1 ? "e2e4" : "e7e5",
      input: "DRAG",
      enteredAtMs: ply,
      legality: {
        strictlyLegal: false,
        strictFen: null,
        firstCorruptionPly: 1,
        corruption: ply === 1 ? "GHOST_ORIGIN" : "INHERITED",
      },
    });
  }
  assert.equal(
    depthState.nodes[depthState.currentId].ply,
    TREE_LIMITS.treeDepth,
  );
  const overDepth = reduceTreeState(depthState, {
    type: "APPEND",
    move: "g1f3",
    input: "DRAG",
    enteredAtMs: 500,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 1,
      corruption: "INHERITED",
    },
  });
  assert.equal(overDepth.lastRefusal?.code, "DEPTH_LIMIT");
  assert.equal(Object.keys(overDepth.nodes).length, TREE_LIMITS.treeDepth + 1);

  // 3. Total node limit (4096)
  let fullState = createTreeState({
    treeId: "t-full",
    runId: "r-full",
    positionId: "p-1",
    mode: "STRICT_OTB",
    rootFen: START_FEN,
  });
  let branchIdx = 0;
  while (Object.keys(fullState.nodes).length < TREE_LIMITS.treeNodes) {
    fullState = reduceTreeState(fullState, { type: "FORK_AT", nodeId: "root" });
    const branchMove = uniqueMoves[branchIdx++];
    fullState = reduceTreeState(fullState, {
      type: "APPEND",
      move: branchMove,
      input: "DRAG",
      enteredAtMs: branchIdx,
      legality: {
        strictlyLegal: false,
        strictFen: null,
        firstCorruptionPly: 1,
        corruption: "GHOST_ORIGIN",
      },
    });
    for (
      let d = 2;
      d <= TREE_LIMITS.treeDepth &&
      Object.keys(fullState.nodes).length < TREE_LIMITS.treeNodes;
      d++
    ) {
      fullState = reduceTreeState(fullState, {
        type: "APPEND",
        move: d % 2 === 0 ? "e7e5" : "e2e4",
        input: "DRAG",
        enteredAtMs: d,
        legality: {
          strictlyLegal: false,
          strictFen: null,
          firstCorruptionPly: 1,
          corruption: "INHERITED",
        },
      });
    }
  }
  assert.equal(Object.keys(fullState.nodes).length, TREE_LIMITS.treeNodes);
  assert.doesNotThrow(() =>
    TrainingSnapshotSchema.parse(toDraftSnapshot(fullState)),
  );

  fullState = reduceTreeState(fullState, { type: "FORK_AT", nodeId: "root" });
  const overNodes = reduceTreeState(fullState, {
    type: "APPEND",
    move: uniqueMoves[branchIdx],
    input: "DRAG",
    enteredAtMs: 9999,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 1,
      corruption: "GHOST_ORIGIN",
    },
  });
  assert.equal(overNodes.lastRefusal?.code, "NODE_LIMIT");
  assert.equal(Object.keys(overNodes.nodes).length, TREE_LIMITS.treeNodes);
});

test("tree.state: DECLARE verdicts (including UNCLEAR vs = and null) round-trip through RESTORE with safe nextSequence", () => {
  let state = createTreeState({
    treeId: "t-eval",
    runId: "r-eval",
    positionId: "p-1",
    mode: "GUIDED",
    rootFen: START_FEN,
  });

  state = reduceTreeState(state, {
    type: "APPEND",
    nodeId: "n42",
    move: "e2e4",
    input: "DRAG",
    enteredAtMs: 100,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  state = reduceTreeState(state, {
    type: "DECLARE",
    nodeId: "n42",
    declaredEval: "UNCLEAR",
  });
  assert.equal(state.nodes.n42.declaredEval, "UNCLEAR");
  assert.notEqual(state.nodes.n42.declaredEval, "=");

  state = reduceTreeState(state, {
    type: "APPEND",
    move: "e7e5",
    input: "DRAG",
    enteredAtMs: 200,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_E5_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  assert.equal(state.currentId, "n43");

  state = reduceTreeState(state, {
    type: "DECLARE",
    nodeId: "n43",
    declaredEval: "=",
  });
  // Clear to null
  state = reduceTreeState(state, {
    type: "DECLARE",
    nodeId: "n43",
    declaredEval: null,
  });
  assert.equal(state.nodes.n43.declaredEval, null);

  state = reduceTreeState(state, {
    type: "DECLARE",
    nodeId: "n43",
    declaredEval: "+-",
  });
  state = reduceTreeState(state, { type: "COMMIT_CANDIDATE", nodeId: "n42" });

  // Non-ply-1 commit is refused
  const badCommit = reduceTreeState(state, {
    type: "COMMIT_CANDIDATE",
    nodeId: "n43",
  });
  assert.equal(badCommit.lastRefusal?.code, "NOT_ROOT_CHILD");

  const savedJson = JSON.stringify(toDraftSnapshot(state, 1500));
  const fresh = createTreeState({
    treeId: "t-empty",
    runId: "r-empty",
    positionId: "p-0",
    mode: "STANDARD",
    rootFen: START_FEN,
  });

  // Invalid snapshot is refused without corrupting state
  const badRestore = reduceTreeState(fresh, {
    type: "RESTORE",
    snapshot: { bogus: true },
  });
  assert.equal(badRestore.lastRefusal?.code, "INVALID_SNAPSHOT");
  assert.equal(badRestore.treeId, "t-empty");

  const restored = reduceTreeState(fresh, {
    type: "RESTORE",
    snapshot: parseSnapshotJson(savedJson),
    focusNodeId: "n43",
  });
  assert.equal(restored.lastRefusal, null);
  assert.equal(restored.currentId, "n43");
  assert.equal(restored.nodes.n42.declaredEval, "UNCLEAR");
  assert.equal(restored.nodes.n43.declaredEval, "+-");
  assert.equal(restored.committedNodeId, "n42");
  assert.equal(restored.nextSequence, 44);

  const submitted = toSubmittedSnapshot(restored, 2000);
  assert.equal(submitted.lifecycle, "SUBMITTED");
  assert.equal(submitted.elapsedMs, 2000);
});

test("policy audit: no file under apps/web/src/features compares mode strings directly", () => {
  const modeComparison =
    /(?:===|!==|==|!=)\s*["'](?:GUIDED|STANDARD|STRICT_OTB)["']|["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*(?:===|!==|==|!=)|case\s+["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*:/;
  const files = walkFiles("apps/web/src/features").filter(
    (file) => file.endsWith(".ts") || file.endsWith(".tsx"),
  );
  assert.ok(files.length > 0);
  for (const file of files) {
    const content = readFileSync(file, "utf8");
    assert.equal(
      modeComparison.test(content),
      false,
      `Direct mode string comparison found in ${file}`,
    );
  }
});

test("session.state: pre-commit reminder follows AssistancePolicy (Guided/Standard once, Strict never)", () => {
  assert.equal(
    shouldShowPreCommitReminder({
      mode: "GUIDED",
      candidateCount: 1,
      reminderShownForRun: false,
    }),
    true,
  );
  assert.equal(
    shouldShowPreCommitReminder({
      mode: "STANDARD",
      candidateCount: 1,
      reminderShownForRun: false,
    }),
    true,
  );
  assert.equal(
    shouldShowPreCommitReminder({
      mode: "STANDARD",
      candidateCount: 1,
      reminderShownForRun: true,
    }),
    false,
  );
  assert.equal(
    shouldShowPreCommitReminder({
      mode: "STANDARD",
      candidateCount: 2,
      reminderShownForRun: false,
    }),
    false,
  );
  assert.equal(
    shouldShowPreCommitReminder({
      mode: "STRICT_OTB",
      candidateCount: 1,
      reminderShownForRun: false,
    }),
    false,
  );

  // Standard single-candidate flow: prompt once, keep analysing, then second commit submits immediately
  let stdCommit = createCommitState();
  const first = initiateCommit(stdCommit, {
    mode: "STANDARD",
    candidateCount: 1,
    committedNodeId: "n1",
  });
  assert.equal(first.shouldSubmitNow, false);
  assert.equal(first.state.status, "REMINDER");
  assert.equal(first.state.reminderShownForRun, true);
  assert.equal(
    PRE_COMMIT_REMINDER_TEXT,
    "Have you checked the opponent's best reply?",
  );

  stdCommit = cancelCommitReminder(first.state);
  assert.equal(stdCommit.status, "IDLE");
  assert.equal(stdCommit.reminderShownForRun, true);

  const second = initiateCommit(stdCommit, {
    mode: "STANDARD",
    candidateCount: 1,
    committedNodeId: "n1",
  });
  assert.equal(second.shouldSubmitNow, true);

  // Confirm reminder path
  const confirmed = confirmCommitReminder(first.state);
  assert.equal(confirmed.status, "IDLE");
  assert.equal(confirmed.reminderShownForRun, true);

  // Strict single-candidate flow: submits immediately without reminder
  const strictCommit = initiateCommit(createCommitState(), {
    mode: "STRICT_OTB",
    candidateCount: 1,
    committedNodeId: "n1",
  });
  assert.equal(strictCommit.shouldSubmitNow, true);
  assert.equal(strictCommit.state.status, "IDLE");
});

test("session.state: commit retry reuses idempotencyKey, handles 503/409/offline, and preserves local drafts", async () => {
  const api = new FixtureApiAdapter();
  const localRepo = new MemoryLocalRepository();
  await api.ensureSession();

  const started = await api.startRun({
    commandKey: "cmd-start-1",
    positionId: "pos-1",
    exerciseVersionId: null,
    mode: "STRICT_OTB",
    drill: "MIXED",
    linkedRunId: null,
  });
  assert.equal(started.ok, true);
  const runId = started.data.runId;

  let tree = createTreeState({
    treeId: `tree-${runId}`,
    runId,
    positionId: "pos-1",
    mode: "STRICT_OTB",
    rootFen: START_FEN,
  });
  assert.equal(isModeChangeLocked(tree.nodes), false);

  tree = reduceTreeState(tree, {
    type: "APPEND",
    move: "e2e4",
    input: "ORIGIN_TARGET_TAP",
    enteredAtMs: 100,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  tree = reduceTreeState(tree, { type: "COMMIT_CANDIDATE", nodeId: "n1" });
  assert.equal(isModeChangeLocked(tree.nodes), true);

  // Offline save keeps draft locally in MemoryLocalRepository
  api.failNext("saveDraft", {
    code: "NETWORK_ERROR",
    retryable: true,
    status: 0,
  });
  let sync = createDraftSyncState();
  sync = await persistDraft({
    runId,
    snapshotJson: JSON.stringify(toDraftSnapshot(tree, 500)),
    syncState: sync,
    api,
    localRepo,
    commandKey: "cmd-save-offline",
    nowMs: 1000,
  });
  assert.equal(sync.status, "OFFLINE_LOCAL");
  assert.equal(sync.unsent, true);
  const unsentList = await localRepo.listUnsent();
  assert.equal(unsentList.ok, true);
  assert.equal(unsentList.value.length, 1);

  // Online save succeeds and marks sent
  sync = await persistDraft({
    runId,
    snapshotJson: JSON.stringify(toDraftSnapshot(tree, 600)),
    syncState: sync,
    api,
    localRepo,
    commandKey: "cmd-save-online",
    nowMs: 1100,
  });
  assert.equal(sync.status, "SAVED");
  assert.equal(sync.unsent, false);
  assert.equal(sync.revision, 1);

  const loaded = await loadSessionDraft({ runId, api, localRepo });
  assert.ok(loaded);
  assert.equal(loaded.snapshot.committedNodeId, "n1");

  // Dropped response after mutation (status 0) -> RETRYABLE_ERROR retains exact idempotencyKey
  api.failNext(
    "commitSubmission",
    { code: "NETWORK_ERROR", retryable: true, status: 0 },
    { afterMutation: true },
  );

  let commitState = createCommitState();
  let seq = 1;
  commitState = await executeCommit({
    runId,
    treeState: tree,
    elapsedMs: 1200,
    commitState,
    api,
    generateId: (prefix) => `${prefix}-${seq++}`,
  });
  assert.equal(commitState.status, "RETRYABLE_ERROR");
  const savedKey = commitState.pendingIdempotencyKey;
  const savedSubId = commitState.pendingSubmissionId;
  assert.ok(savedKey);
  assert.ok(savedSubId);

  // Second failure (503) still keeps the exact same idempotencyKey
  api.failNext("commitSubmission", {
    code: "ADMISSION_UNAVAILABLE",
    retryable: true,
    status: 503,
  });
  commitState = await executeCommit({
    runId,
    treeState: tree,
    elapsedMs: 1500,
    commitState,
    api,
    generateId: (prefix) => `${prefix}-${seq++}`,
  });
  assert.equal(commitState.status, "RETRYABLE_ERROR");
  assert.equal(commitState.pendingIdempotencyKey, savedKey);
  assert.equal(commitState.pendingSubmissionId, savedSubId);

  // Retry succeeds via idempotent replay -> duplicate: true, attemptIndex: 1
  commitState = await executeCommit({
    runId,
    treeState: tree,
    elapsedMs: 1600,
    commitState,
    api,
    generateId: (prefix) => `${prefix}-${seq++}`,
  });
  assert.equal(commitState.status, "RECEIVED");
  assert.equal(commitState.receivedResult?.attemptIndex, 1);
  assert.equal(commitState.receivedResult?.duplicate, true);
  assert.equal(commitState.receivedResult?.submissionId, savedSubId);

  // Stale 409 STALE_SUBMISSION keeps draft & reports STALE_CONFLICT
  const staleCheck = await executeCommit({
    runId,
    treeState: tree,
    elapsedMs: 1700,
    commitState: createCommitState(null),
    api,
  });
  assert.equal(staleCheck.status, "STALE_CONFLICT");

  // Edit invalidation resets retryable keys
  const invalidated = invalidatePendingCommitOnEdit({
    ...createCommitState(),
    status: "RETRYABLE_ERROR",
    pendingIdempotencyKey: "k1",
    pendingSubmissionId: "s1",
    pendingSnapshotJson: "{}",
  });
  assert.equal(invalidated.status, "IDLE");
  assert.equal(invalidated.pendingIdempotencyKey, null);

  // Linked mode change preserves old draft & links runId
  const linked = await requestLinkedModeChange({
    currentRunId: runId,
    positionId: "pos-1",
    targetMode: "GUIDED",
    drill: "MIXED",
    api,
  });
  assert.equal(linked.ok, true);
  assert.notEqual(linked.data.runId, runId);
  assert.equal(linked.data.mode, "GUIDED");

  // Active clock tracks active visible intervals only
  let clock = createActiveClock(100, 1000);
  clock = pauseActiveClock(clock, 1500);
  assert.equal(readActiveElapsedMs(clock, 5000), 600);
  clock = resumeActiveClock(clock, 6000);
  assert.equal(readActiveElapsedMs(clock, 6400), 1000);
});

test("session.state: draft save retry after lost response reuses commandKey without forking, and local storage errors surface", async () => {
  const api = new FixtureApiAdapter({
    positions: { "pos-retry": { rootFen: START_FEN } },
  });
  await api.ensureSession();
  const started = await api.startRun({
    commandKey: "cmd-start-retry",
    positionId: "pos-retry",
    exerciseVersionId: null,
    mode: "STANDARD",
    drill: "MIXED",
    linkedRunId: null,
  });
  assert.equal(started.ok, true);
  const runId = started.data.runId;

  let tree = createTreeState({
    treeId: `tree-${runId}`,
    runId,
    positionId: "pos-retry",
    mode: "STANDARD",
    rootFen: START_FEN,
  });
  tree = reduceTreeState(tree, {
    type: "APPEND",
    move: "e2e4",
    input: "ORIGIN_TARGET_TAP",
    enteredAtMs: 50,
    legality: {
      strictlyLegal: true,
      strictFen: AFTER_E4_FEN,
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  const snapshotJson = JSON.stringify(toDraftSnapshot(tree, 120));

  // 1. Simulated dropped response after server saved rev 1 -> retry reuses exact commandKey, no fork
  const localRepo = new MemoryLocalRepository();
  api.failNext(
    "saveDraft",
    { code: "NETWORK_ERROR", retryable: true, status: 0 },
    { afterMutation: true },
  );
  let sync = createDraftSyncState();
  sync = await persistDraft({
    runId,
    snapshotJson,
    syncState: sync,
    api,
    localRepo,
    nowMs: 1000,
  });
  assert.equal(sync.status, "OFFLINE_LOCAL");
  assert.equal(sync.unsent, true);
  assert.ok(sync.pendingCommandKey);
  const initialKey = sync.pendingCommandKey;

  // Retry without specifying commandKey: persistDraft must reuse pendingCommandKey
  sync = await persistDraft({
    runId,
    snapshotJson,
    syncState: sync,
    api,
    localRepo,
    nowMs: 1200,
  });
  assert.equal(sync.status, "SAVED");
  assert.equal(sync.revision, 1);
  assert.equal(sync.forkedFromDraftId, null);
  assert.equal(sync.pendingCommandKey, null);
  assert.equal(initialKey.startsWith("cmd-draft-"), true);

  // 2. Local storage quota/unavailable failure surfaces localStorageError and never claims OFFLINE_LOCAL
  const failingLocal = {
    async getDraft() {
      return { ok: false, code: "STORAGE_UNAVAILABLE", message: "blocked" };
    },
    async putDraft() {
      return { ok: false, code: "QUOTA_EXCEEDED", message: "quota full" };
    },
    async markSent() {
      return { ok: false, code: "QUOTA_EXCEEDED", message: "quota full" };
    },
    async deleteDraft() {
      return { ok: false, code: "STORAGE_UNAVAILABLE", message: "blocked" };
    },
    async listUnsent() {
      return { ok: false, code: "STORAGE_UNAVAILABLE", message: "blocked" };
    },
  };

  api.failNext("saveDraft", {
    code: "NETWORK_ERROR",
    retryable: true,
    status: 0,
  });
  const failedSync = await persistDraft({
    runId,
    snapshotJson,
    syncState: sync,
    api,
    localRepo: failingLocal,
    nowMs: 1500,
  });
  assert.equal(failedSync.localStorageError, "QUOTA_EXCEEDED");
  assert.equal(failedSync.status, "ERROR");
  assert.equal(failedSync.unsent, true);
});
