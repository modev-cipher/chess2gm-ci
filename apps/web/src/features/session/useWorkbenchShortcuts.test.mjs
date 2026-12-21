import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { registerHooks } from "node:module";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

registerHooks({
  resolve(specifier, context, nextResolve) {
    try {
      return nextResolve(specifier, context);
    } catch (err) {
      if (
        (specifier.startsWith("./") || specifier.startsWith("../")) &&
        context.parentURL &&
        !specifier.endsWith(".ts") &&
        !specifier.endsWith(".js")
      ) {
        const candidateUrl = new URL(`${specifier}.ts`, context.parentURL);
        if (existsSync(fileURLToPath(candidateUrl))) {
          return nextResolve(candidateUrl.href, context);
        }
      }
      throw err;
    }
  },
});

const { ASSISTANCE_MODES } = await import("../../lib/format.ts");
const { buildCollapsedCandidateSummary } =
  await import("../capture/treeMicroscope.ts");
const { createInitialTreeState, treeReducer } =
  await import("../capture/treeState.ts");
const { assistanceSpec } = await import("../capture/visualPolicy.ts");
const { countRemovedPlies, formatPruneUndoLabel, resolveWorkbenchShortcut } =
  await import("./useWorkbenchShortcuts.ts");

const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const UNMASKED_MODE = ASSISTANCE_MODES.find(
  (m) => !assistanceSpec(m).visual.maskNotation,
);
const MASKED_MODE = ASSISTANCE_MODES.find(
  (m) => assistanceSpec(m).visual.maskNotation,
);

function buildSampleTree(mode) {
  let state = createInitialTreeState({
    runId: "run-1",
    positionId: "pos-1",
    mode,
    drill: "MIXED",
    rootFen: START_FEN,
    history: { startFen: START_FEN, moves: [], completeness: "COMPLETE" },
  });
  state = treeReducer(state, {
    type: "APPEND",
    parentId: "root",
    uci: "g1f3",
    san: "Nf3",
    input: "DRAG",
    strictlyLegal: true,
    strictFen: START_FEN,
    firstCorruptionPly: null,
    corruption: null,
    enteredAtMs: 100,
  });
  const a1 = state.curNodeId;
  state = treeReducer(state, {
    type: "APPEND",
    parentId: a1,
    uci: "d7d5",
    san: "d5",
    input: "DRAG",
    strictlyLegal: true,
    strictFen: START_FEN,
    firstCorruptionPly: null,
    corruption: null,
    enteredAtMs: 200,
  });
  const a2 = state.curNodeId;
  state = treeReducer(state, {
    type: "APPEND",
    parentId: a2,
    uci: "d2d4",
    san: "d4",
    input: "DRAG",
    strictlyLegal: true,
    strictFen: START_FEN,
    firstCorruptionPly: null,
    corruption: null,
    enteredAtMs: 300,
  });
  const a3 = state.curNodeId;
  state = treeReducer(state, {
    type: "DECLARE_EVAL",
    nodeId: a3,
    evalCode: "+/-",
  });

  state = treeReducer(state, {
    type: "APPEND",
    parentId: "root",
    uci: "e2e4",
    san: "e4",
    input: "DRAG",
    strictlyLegal: true,
    strictFen: START_FEN,
    firstCorruptionPly: null,
    corruption: null,
    enteredAtMs: 400,
  });
  const b1 = state.curNodeId;
  state = treeReducer(state, {
    type: "APPEND",
    parentId: b1,
    uci: "e7e5",
    san: "e5",
    input: "DRAG",
    strictlyLegal: true,
    strictFen: START_FEN,
    firstCorruptionPly: null,
    corruption: null,
    enteredAtMs: 500,
  });

  return state;
}

function baseCtx(overrides = {}) {
  const treeState = buildSampleTree(UNMASKED_MODE);
  return {
    target: {
      isEditableInput: false,
      isMenuPopover: false,
      isBoardGrid: false,
    },
    shortcutSheetOpen: false,
    confirmModalOpen: false,
    singleCandReminder: false,
    checkpointMode: false,
    zenMode: false,
    paused: false,
    eyeBreakOpen: false,
    editable: true,
    isClosedPrompt: false,
    commitEnabled: true,
    hasUndoPrune: false,
    currentStage: "ANALYZING",
    seeingPinpointBoard: false,
    replayPly: 0,
    receiptBestLineLength: 0,
    treeState,
    ...overrides,
  };
}

function key(k, mods = {}) {
  return {
    key: k,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...mods,
  };
}

describe("Wave 2a keyboard shortcut controller & Microscope folding", () => {
  it("enforces strict Escape priority chain", () => {
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({
          shortcutSheetOpen: true,
          confirmModalOpen: true,
          checkpointMode: true,
          zenMode: true,
        }),
      ),
      { type: "CLOSE_SHORTCUT_SHEET" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({
          confirmModalOpen: true,
          singleCandReminder: true,
          checkpointMode: true,
          zenMode: true,
        }),
      ),
      { type: "CLOSE_CONFIRM_MODAL" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({
          singleCandReminder: true,
          checkpointMode: true,
          zenMode: true,
        }),
      ),
      { type: "DISMISS_REMINDER" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({ checkpointMode: true, zenMode: true }),
      ),
      { type: "EXIT_CHECKPOINT" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(key("Escape"), baseCtx({ zenMode: true })),
      { type: "EXIT_ZEN" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({
          currentStage: "RECEIPT",
          editable: false,
          replayPly: 3,
          receiptBestLineLength: 5,
        }),
      ),
      { type: "INSPECT_RETURN_ROOT" },
    );
  });

  it("ignores keystrokes inside inputs and menu popovers except Escape", () => {
    const inputTarget = {
      isEditableInput: true,
      isMenuPopover: false,
      isBoardGrid: false,
    };
    assert.deepEqual(
      resolveWorkbenchShortcut(key("z"), baseCtx({ target: inputTarget })),
      { type: "NONE" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(key("f"), baseCtx({ target: inputTarget })),
      { type: "NONE" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Escape"),
        baseCtx({ target: inputTarget, zenMode: true }),
      ),
      { type: "EXIT_ZEN" },
    );
  });

  it("never hijacks Tab and supports [ / ] and 1-9 candidate cycling", () => {
    const ctx = baseCtx();
    assert.deepEqual(resolveWorkbenchShortcut(key("Tab"), ctx), {
      type: "NONE",
    });
    assert.deepEqual(
      resolveWorkbenchShortcut(key("Tab", { shiftKey: true }), ctx),
      { type: "NONE" },
    );
    assert.deepEqual(resolveWorkbenchShortcut(key("["), ctx), {
      type: "SWITCH_NODE",
      nodeId: ctx.treeState.candidateIds[0],
    });
    assert.deepEqual(resolveWorkbenchShortcut(key("1"), ctx), {
      type: "SWITCH_NODE",
      nodeId: ctx.treeState.candidateIds[0],
    });
    assert.deepEqual(resolveWorkbenchShortcut(key("2"), ctx), {
      type: "SWITCH_NODE",
      nodeId: ctx.treeState.candidateIds[1],
    });
  });

  it("enforces leaf-only Backspace prune and Cmd/Ctrl+Z undo-prune", () => {
    const tree = buildSampleTree(UNMASKED_MODE);
    assert.deepEqual(
      resolveWorkbenchShortcut(key("Backspace"), baseCtx({ treeState: tree })),
      { type: "PRUNE_LEAF", nodeId: tree.curNodeId },
    );

    const nonLeafTree = treeReducer(tree, {
      type: "SWITCH",
      nodeId: tree.candidateIds[1],
    });
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("Backspace"),
        baseCtx({ treeState: nonLeafTree }),
      ),
      { type: "NONE" },
    );

    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("z", { metaKey: true }),
        baseCtx({ hasUndoPrune: true }),
      ),
      { type: "UNDO_PRUNE" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(
        key("z", { ctrlKey: true }),
        baseCtx({ hasUndoPrune: false }),
      ),
      { type: "NONE" },
    );
  });

  it("supports Cmd/Ctrl+Enter commit, Z Zen toggle, F Flip toggle, and ? shortcuts sheet", () => {
    assert.deepEqual(
      resolveWorkbenchShortcut(key("Enter", { metaKey: true }), baseCtx()),
      { type: "COMMIT" },
    );
    assert.deepEqual(
      resolveWorkbenchShortcut(key("Enter", { ctrlKey: true }), baseCtx()),
      { type: "COMMIT" },
    );
    assert.deepEqual(resolveWorkbenchShortcut(key("z"), baseCtx()), {
      type: "TOGGLE_ZEN",
    });
    assert.deepEqual(resolveWorkbenchShortcut(key("f"), baseCtx()), {
      type: "TOGGLE_FLIP",
    });
    assert.deepEqual(resolveWorkbenchShortcut(key("?"), baseCtx()), {
      type: "TOGGLE_SHORTCUT_SHEET",
    });
  });

  it("masks notation in undo-prune labels and Microscope summaries when policy masks notation", () => {
    assert.ok(UNMASKED_MODE, "expected an unmasked assistance mode");
    assert.ok(MASKED_MODE, "expected a masked assistance mode");

    const standardTree = buildSampleTree(UNMASKED_MODE);
    const stdSpec = assistanceSpec(standardTree.mode);
    const stdCandA = standardTree.candidateIds[0];
    assert.equal(countRemovedPlies(standardTree.nodes, stdCandA), 3);

    const stdLabel = formatPruneUndoLabel({
      state: standardTree,
      nodeId: stdCandA,
      plyCount: 3,
      notationStyle: "letters",
    });
    assert.equal(stdLabel, "Removed 1.Nf3 … (3 plies)");

    const stdSummary = buildCollapsedCandidateSummary({
      tag: "A",
      nodes: standardTree.nodes,
      candId: stdCandA,
      notationFormat: stdSpec.notationFormat,
      notationStyle: "figurine",
      maskNotation: stdSpec.visual.maskNotation,
    });
    assert.equal(stdSummary.moveText, "♘f3");
    assert.equal(stdSummary.plyText, "3 plies");
    assert.equal(stdSummary.verdictGlyph, "±");

    const strictTree = buildSampleTree(MASKED_MODE);
    const strictSpec = assistanceSpec(strictTree.mode);
    const strictCandA = strictTree.candidateIds[0];
    assert.equal(strictSpec.visual.maskNotation, true);

    const strictUndoLabel = formatPruneUndoLabel({
      state: strictTree,
      nodeId: strictCandA,
      plyCount: 3,
      notationStyle: "figurine",
    });
    assert.equal(strictUndoLabel, "Removed 3 plies");
    assert.ok(!/[a-h][1-8]|Nf3|♘/.test(strictUndoLabel));

    const strictSummary = buildCollapsedCandidateSummary({
      tag: "A",
      nodes: strictTree.nodes,
      candId: strictCandA,
      notationFormat: strictSpec.notationFormat,
      notationStyle: "figurine",
      maskNotation: strictSpec.visual.maskNotation,
    });
    assert.equal(strictSummary.moveText, null);
    assert.equal(strictSummary.verdictGlyph, null);
    assert.equal(strictSummary.plyText, "3 plies");
  });
});
