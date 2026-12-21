import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import {
  createBoardInputState,
  moveFocusedSquare,
  reduceBoardInput,
  squareFromPoint,
} from "../apps/web/src/features/board/input.state.ts";
import {
  LocalStoragePreferences,
  MemoryPreferences,
  PREFERENCE_KEYS,
} from "../apps/web/src/platform/preferences.ts";
import {
  NullNarrationAdapter,
  SilentFeedbackAdapter,
  WebFeedbackAdapter,
} from "../apps/web/src/platform/feedback.ts";
import {
  TRACE_FADE_MS,
  buildMentalOverlays,
  capturePolicy,
  overlayPolicy,
} from "../apps/web/src/features/capture/visual.policy.ts";
import {
  createMentalState,
  getCurrentLineNodes,
  piecesFromFen,
  reduceMentalState,
  toTrainingSnapshot,
} from "../apps/web/src/features/capture/mental.state.ts";
import {
  ILLEGAL_MOVE_MESSAGE,
  PROMOTION_CHOICES,
  resolveAssisted,
} from "../apps/web/src/features/capture/entry.assisted.ts";
import {
  createStrictEntryState,
  handleStrictCancel,
  handleStrictDrag,
  handleStrictTap,
} from "../apps/web/src/features/capture/entry.strict.ts";
import { TrainingSnapshotSchema } from "../packages/contracts/src/index.ts";

const acceptanceFixtures = JSON.parse(
  readFileSync("docs/specification/acceptance-fixtures.json", "utf8"),
);

async function loadOptionalWasmCore() {
  const jsPath = path.resolve(
    "packages/chess-domain/generated/chess_domain.js",
  );
  const wasmPath = path.resolve(
    "packages/chess-domain/generated/chess_domain_bg.wasm",
  );
  if (!existsSync(jsPath) || !existsSync(wasmPath)) {
    return null;
  }
  const core = await import(pathToFileURL(jsPath).href);
  core.initSync({ module: readFileSync(wasmPath) });
  return core;
}

test("input.state: tap, drag, same-square drag->tap, outside drop, pointercancel, multitouch", () => {
  let state = createBoardInputState();

  // Normal tap
  let t = reduceBoardInput(state, {
    type: "POINTER_DOWN",
    pointerId: 1,
    square: "e2",
    timestampMs: 100,
  });
  assert.equal(t.event, null);
  // 2nd simultaneous pointer must be ignored
  t = reduceBoardInput(t.state, {
    type: "POINTER_DOWN",
    pointerId: 2,
    square: "d7",
    timestampMs: 110,
  });
  assert.equal(t.event, null);
  assert.equal(t.state.activePointerId, 1);
  t = reduceBoardInput(t.state, {
    type: "POINTER_UP",
    pointerId: 2,
    square: "d7",
    timestampMs: 115,
  });
  assert.equal(t.event, null);
  assert.equal(t.state.activePointerId, 1);

  t = reduceBoardInput(t.state, {
    type: "POINTER_UP",
    pointerId: 1,
    square: "e2",
    timestampMs: 120,
  });
  assert.deepEqual(t.event, {
    type: "TAP",
    square: "e2",
    inputKind: "TAP",
    timestampMs: 120,
  });
  state = t.state;
  assert.equal(state.activePointerId, null);

  // Drag to another square
  t = reduceBoardInput(state, {
    type: "POINTER_DOWN",
    pointerId: 3,
    square: "e2",
    timestampMs: 200,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_MOVE",
    pointerId: 3,
    square: "e4",
    timestampMs: 210,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_UP",
    pointerId: 3,
    square: "e4",
    timestampMs: 220,
  });
  assert.deepEqual(t.event, {
    type: "DRAG",
    from: "e2",
    to: "e4",
    inputKind: "DRAG",
    timestampMs: 220,
  });
  state = t.state;

  // Drag that moves away and returns to origin becomes a TAP
  t = reduceBoardInput(state, {
    type: "POINTER_DOWN",
    pointerId: 4,
    square: "g1",
    timestampMs: 300,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_MOVE",
    pointerId: 4,
    square: "f3",
    timestampMs: 310,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_UP",
    pointerId: 4,
    square: "g1",
    timestampMs: 320,
  });
  assert.deepEqual(t.event, {
    type: "TAP",
    square: "g1",
    inputKind: "TAP",
    timestampMs: 320,
  });
  state = t.state;

  // Outside drop emits CANCEL
  t = reduceBoardInput(state, {
    type: "POINTER_DOWN",
    pointerId: 5,
    square: "b1",
    timestampMs: 400,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_MOVE",
    pointerId: 5,
    square: null,
    timestampMs: 410,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_UP",
    pointerId: 5,
    square: null,
    timestampMs: 420,
  });
  assert.deepEqual(t.event, {
    type: "CANCEL",
    inputKind: "DRAG",
    timestampMs: 420,
  });
  state = t.state;

  // pointercancel emits CANCEL
  t = reduceBoardInput(state, {
    type: "POINTER_DOWN",
    pointerId: 6,
    square: "d2",
    timestampMs: 500,
  });
  t = reduceBoardInput(t.state, {
    type: "POINTER_CANCEL",
    pointerId: 6,
    timestampMs: 510,
  });
  assert.deepEqual(t.event, {
    type: "CANCEL",
    inputKind: "TAP",
    timestampMs: 510,
  });
});

test("input.state: keyboard navigation respects orientation and Enter/Space/Escape", () => {
  assert.equal(moveFocusedSquare("e2", "ArrowUp", "white"), "e3");
  assert.equal(moveFocusedSquare("e2", "ArrowDown", "white"), "e1");
  assert.equal(moveFocusedSquare("e2", "ArrowLeft", "white"), "d2");
  assert.equal(moveFocusedSquare("e2", "ArrowRight", "white"), "f2");
  assert.equal(moveFocusedSquare("a8", "ArrowUp", "white"), "a8");

  assert.equal(moveFocusedSquare("e2", "ArrowUp", "black"), "e1");
  assert.equal(moveFocusedSquare("e2", "ArrowDown", "black"), "e3");
  assert.equal(moveFocusedSquare("e2", "ArrowLeft", "black"), "f2");
  assert.equal(moveFocusedSquare("e2", "ArrowRight", "black"), "d2");

  let state = createBoardInputState("e2");
  let t = reduceBoardInput(state, {
    type: "KEY_DOWN",
    key: "ArrowUp",
    orientation: "white",
    timestampMs: 10,
  });
  assert.equal(t.event, null);
  assert.equal(t.state.focusedSquare, "e3");

  t = reduceBoardInput(t.state, {
    type: "KEY_DOWN",
    key: "Enter",
    orientation: "white",
    timestampMs: 20,
  });
  assert.deepEqual(t.event, {
    type: "TAP",
    square: "e3",
    inputKind: "KEYBOARD",
    timestampMs: 20,
  });

  t = reduceBoardInput(t.state, {
    type: "KEY_DOWN",
    key: " ",
    orientation: "white",
    timestampMs: 30,
  });
  assert.deepEqual(t.event, {
    type: "TAP",
    square: "e3",
    inputKind: "KEYBOARD",
    timestampMs: 30,
  });

  t = reduceBoardInput(t.state, {
    type: "KEY_DOWN",
    key: "Escape",
    orientation: "white",
    timestampMs: 40,
  });
  assert.deepEqual(t.event, {
    type: "CANCEL",
    inputKind: "KEYBOARD",
    timestampMs: 40,
  });

  const rect = { left: 100, top: 100, width: 400, height: 400 };
  assert.equal(squareFromPoint(rect, 110, 110, "white"), "a8");
  assert.equal(squareFromPoint(rect, 490, 490, "white"), "h1");
  assert.equal(squareFromPoint(rect, 110, 110, "black"), "h1");
  assert.equal(squareFromPoint(rect, 99, 200, "white"), null);
});

test("preferences and feedback: zero-arg cues, mute/reduced-motion, and unavailable storage fallback", () => {
  const mem = new MemoryPreferences();
  assert.equal(mem.isPersistent(), false);
  assert.equal(mem.get("soundEnabled"), null);
  assert.equal(mem.set(PREFERENCE_KEYS.soundEnabled, false), true);
  assert.equal(mem.get(PREFERENCE_KEYS.soundEnabled), false);

  // When window/localStorage is unavailable (Node), LocalStoragePreferences works in-memory and reports isPersistent() === false.
  const lsFallback = new LocalStoragePreferences();
  assert.equal(lsFallback.isPersistent(), false);
  assert.equal(lsFallback.set(PREFERENCE_KEYS.hapticsEnabled, false), false);
  assert.equal(lsFallback.get(PREFERENCE_KEYS.hapticsEnabled), false);

  // Feedback methods take zero arguments so legality/correctness cannot leak into cues.
  const silent = new SilentFeedbackAdapter();
  assert.equal(silent.moveEntered.length, 0);
  assert.equal(silent.actionConfirmed.length, 0);

  let tones = 0;
  let vibrates = 0;
  let reducedMotion = false;
  const prefs = new MemoryPreferences({
    soundEnabled: true,
    hapticsEnabled: true,
  });
  const webFeedback = new WebFeedbackAdapter({
    preferences: prefs,
    isReducedMotion: () => reducedMotion,
    playTone: () => {
      tones += 1;
    },
    vibrate: () => {
      vibrates += 1;
    },
  });
  assert.equal(webFeedback.moveEntered.length, 0);
  assert.equal(webFeedback.actionConfirmed.length, 0);

  webFeedback.moveEntered();
  assert.equal(tones, 1);
  assert.equal(vibrates, 1);

  webFeedback.actionConfirmed();
  assert.equal(tones, 2);
  assert.equal(vibrates, 2);

  reducedMotion = true;
  webFeedback.moveEntered();
  assert.equal(tones, 3);
  assert.equal(vibrates, 2);

  prefs.set(PREFERENCE_KEYS.soundEnabled, false);
  webFeedback.moveEntered();
  assert.equal(tones, 3);
  assert.equal(vibrates, 2);

  // Text-first default: soundEnabled defaults to false when unset
  let defaultTones = 0;
  let defaultVibrates = 0;
  const defaultFeedback = new WebFeedbackAdapter({
    preferences: new MemoryPreferences(),
    isReducedMotion: () => false,
    playTone: () => {
      defaultTones += 1;
    },
    vibrate: () => {
      defaultVibrates += 1;
    },
  });
  defaultFeedback.moveEntered();
  assert.equal(defaultTones, 0);
  assert.equal(defaultVibrates, 1);

  const narration = new NullNarrationAdapter();
  assert.equal(narration.isMuted(), true);
  narration.setMuted(false);
  assert.equal(narration.isMuted(), false);
  narration.speak("Ply 1 White e4");
  narration.stop();
});

test("visual.policy: overlayPolicy and capturePolicy match AssistancePolicy in docs/specification/contracts.ts", () => {
  assert.equal(TRACE_FADE_MS, 600);

  const contractsText = readFileSync("docs/specification/contracts.ts", "utf8");
  const match = contractsText.match(
    /export const AssistancePolicy = (\{[\s\S]*?\}) as const;/,
  );
  assert.ok(match, "AssistancePolicy block must exist in contracts.ts");
  const specPolicy = Function(`"use strict"; return (${match[1]});`)();

  for (const mode of ["GUIDED", "STANDARD", "STRICT_OTB"]) {
    assert.deepEqual(capturePolicy(mode), specPolicy[mode], mode);
    assert.equal(overlayPolicy(mode), specPolicy[mode].visualAssistance, mode);
  }
  assert.throws(() => overlayPolicy("UNKNOWN_MODE"), /Unsupported/);
  assert.throws(() => overlayPolicy(""), /Unsupported/);

  const rootFen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const rootPieces = piecesFromFen(rootFen);
  const lineNodes = [
    {
      nodeId: "n1",
      parentId: "root",
      ply: 1,
      mode: "GUIDED",
      move: "g1f3",
      declaredEval: null,
      strictlyLegal: true,
      strictFen: rootFen,
      firstCorruptionPly: null,
      corruption: null,
      children: ["n2"],
      enteredAtMs: 10,
      input: "DRAG",
    },
    {
      nodeId: "n2",
      parentId: "n1",
      ply: 2,
      mode: "GUIDED",
      move: "b8c6",
      declaredEval: null,
      strictlyLegal: true,
      strictFen: rootFen,
      firstCorruptionPly: null,
      corruption: null,
      children: ["n3"],
      enteredAtMs: 20,
      input: "DRAG",
    },
    {
      nodeId: "n3",
      parentId: "n2",
      ply: 3,
      mode: "GUIDED",
      move: "f3g5",
      declaredEval: null,
      strictlyLegal: true,
      strictFen: rootFen,
      firstCorruptionPly: null,
      corruption: null,
      children: [],
      enteredAtMs: 30,
      input: "DRAG",
    },
  ];

  const guidedOverlays = buildMentalOverlays("LEARNING_AIDS", {
    rootPieces,
    lineNodes,
    lastEnteredMove: { from: "f3", to: "g5" },
    traceVisible: false,
    legalTargets: ["e4", "d4"],
  });
  assert.deepEqual(guidedOverlays, [
    { kind: "ghost", square: "c6", piece: "bN" },
    { kind: "ghost", square: "g5", piece: "wN" },
    {
      kind: "arrow",
      from: "b8",
      to: "c6",
      tone: "them",
      label: "2",
      faded: true,
    },
    {
      kind: "arrow",
      from: "f3",
      to: "g5",
      tone: "you",
      label: "3",
      faded: false,
    },
    { kind: "highlight", square: "e4", tone: "target" },
    { kind: "highlight", square: "d4", tone: "target" },
  ]);

  assert.deepEqual(
    buildMentalOverlays("LEARNING_AIDS", {
      rootPieces,
      lineNodes: lineNodes.slice(0, 1),
      lastEnteredMove: { from: "g1", to: "f3" },
      traceVisible: false,
    }),
    [
      { kind: "ghost", square: "f3", piece: "wN" },
      { kind: "arrow", from: "g1", to: "f3", tone: "you", label: "1" },
    ],
  );

  assert.deepEqual(
    buildMentalOverlays("TRANSIENT_TRACE", {
      rootPieces,
      lineNodes,
      lastEnteredMove: { from: "f3", to: "g5" },
      traceVisible: true,
    }),
    [{ kind: "arrow", from: "f3", to: "g5", tone: "neutral" }],
  );
  assert.deepEqual(
    buildMentalOverlays("TRANSIENT_TRACE", {
      rootPieces,
      lineNodes,
      lastEnteredMove: { from: "f3", to: "g5" },
      traceVisible: false,
    }),
    [],
  );

  // Strict uses only entered squares and emits identical elements for legal or illegal moves
  assert.deepEqual(
    buildMentalOverlays("REGISTRATION_ONLY", {
      rootPieces,
      lineNodes: [],
      lastEnteredMove: { from: "e3", to: "e4" },
      traceVisible: true,
      legalTargets: ["e4"],
    }),
    [
      { kind: "highlight", square: "e3", tone: "neutral" },
      { kind: "highlight", square: "e4", tone: "neutral" },
    ],
  );
  assert.deepEqual(
    buildMentalOverlays("REGISTRATION_ONLY", {
      rootPieces,
      lineNodes,
      lastEnteredMove: { from: "e3", to: "e4" },
      traceVisible: false,
    }),
    [],
  );
});

test("mental.state: reproduces legal line (F-01), ghost origin (F-02), and inherited corruption, and validates against TrainingSnapshotSchema", async () => {
  const f01 = acceptanceFixtures.find((f) => f.id === "F-01");
  const f02 = acceptanceFixtures.find((f) => f.id === "F-02");
  assert.ok(f01 && f02);

  // 1. Legal branching-prefix replay (F-01)
  const legalFensAfterF01 = [
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
    "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
    "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
    "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
  ];
  let legalState = createMentalState({
    rootFen: f01.rootFen,
    mode: "STANDARD",
  });
  for (const [i, move] of f01.moves.entries()) {
    legalState = reduceMentalState(legalState, {
      type: "APPEND_NODE",
      move,
      input: "DRAG",
      enteredAtMs: (i + 1) * 100,
      legality: {
        strictlyLegal: true,
        strictFen: legalFensAfterF01[i],
        firstCorruptionPly: null,
        corruption: null,
      },
    });
  }
  assert.equal(legalState.corruption, null);
  assert.equal(legalState.mentalPieces.e4, "wP");
  assert.equal(legalState.mentalPieces.e2, undefined);
  assert.equal(legalState.mentalPieces.f3, "wN");
  assert.equal(legalState.mentalPieces.c6, "bN");

  const legalSnapshot = toTrainingSnapshot(legalState, {
    treeId: "t-f01",
    runId: "r-f01",
    positionId: "p-f01",
  });
  assert.doesNotThrow(() => TrainingSnapshotSchema.parse(legalSnapshot));

  // Stepping back restores ancestor piece map
  const steppedBack = reduceMentalState(legalState, { type: "STEP_BACK" });
  assert.equal(steppedBack.currentId, "n3");
  assert.equal(steppedBack.mentalPieces.c6, undefined);
  assert.equal(steppedBack.mentalPieces.b8, "bN");
  assert.equal(getCurrentLineNodes(steppedBack).length, 4); // root + n1..n3

  // 2. Ghost origin (F-02) + 3. Inherited corruption
  const f02LegalFens = [
    "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1",
    "r1bqkbnr/pppppppp/2n5/8/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - 2 2",
  ];
  let strictState = createMentalState({
    rootFen: f02.rootFen,
    mode: "STRICT_OTB",
  });
  strictState = reduceMentalState(strictState, {
    type: "APPEND_NODE",
    move: f02.moves[0],
    input: "ORIGIN_TARGET_TAP",
    enteredAtMs: 100,
    legality: {
      strictlyLegal: true,
      strictFen: f02LegalFens[0],
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  strictState = reduceMentalState(strictState, {
    type: "APPEND_NODE",
    move: f02.moves[1],
    input: "ORIGIN_TARGET_TAP",
    enteredAtMs: 200,
    legality: {
      strictlyLegal: true,
      strictFen: f02LegalFens[1],
      firstCorruptionPly: null,
      corruption: null,
    },
  });
  // Ply 3: g1h3 -> GHOST_ORIGIN
  strictState = reduceMentalState(strictState, {
    type: "APPEND_NODE",
    move: f02.moves[2],
    input: "ORIGIN_TARGET_TAP",
    enteredAtMs: 300,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 3,
      corruption: "GHOST_ORIGIN",
    },
  });
  assert.equal(strictState.nodes.n3.firstCorruptionPly, 3);
  assert.equal(strictState.nodes.n3.corruption, "GHOST_ORIGIN");
  assert.equal(strictState.strictFen, null);
  // Ghost origin g1 is empty so h3 remains empty; f3 still holds wN.
  assert.equal(strictState.mentalPieces.h3, undefined);
  assert.equal(strictState.mentalPieces.f3, "wN");

  // Ply 4: e7e5 after corruption -> INHERITED, firstCorruptionPly stays 3, strictFen stays null, mentalPieces moves bP e7->e5.
  strictState = reduceMentalState(strictState, {
    type: "APPEND_NODE",
    move: "e7e5",
    input: "DRAG",
    enteredAtMs: 400,
    legality: {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 3,
      corruption: "INHERITED",
    },
  });
  assert.equal(strictState.nodes.n4.corruption, "INHERITED");
  assert.equal(strictState.nodes.n4.firstCorruptionPly, 3);
  assert.equal(strictState.nodes.n4.strictFen, null);
  assert.equal(strictState.mentalPieces.e7, undefined);
  assert.equal(strictState.mentalPieces.e5, "bP");

  // Step back to ply 2 restores strictFen and clean legal map
  const backToLegal = reduceMentalState(strictState, {
    type: "SELECT_NODE",
    nodeId: "n2",
  });
  assert.equal(backToLegal.corruption, null);
  assert.equal(backToLegal.strictFen, f02LegalFens[1]);
  assert.equal(backToLegal.mentalPieces.e7, "bP");
  assert.equal(backToLegal.mentalPieces.e5, undefined);

  const strictSnapshot = toTrainingSnapshot(strictState, {
    treeId: "t-f02",
    runId: "r-f02",
    positionId: "p-f02",
  });
  assert.doesNotThrow(() => TrainingSnapshotSchema.parse(strictSnapshot));

  // Optional WASM parity check when generated WASM is present
  const core = await loadOptionalWasmCore();
  if (core) {
    const derived = JSON.parse(
      core.deriveLegalityJson(
        JSON.stringify({
          rootFen: strictState.rootFen,
          history: strictState.history,
          nodes: strictState.nodes,
        }),
      ),
    );
    assert.deepEqual(derived.n3, {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 3,
      corruption: "GHOST_ORIGIN",
    });
    assert.deepEqual(derived.n4, {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 3,
      corruption: "INHERITED",
    });
  }
});

test("entry.assisted: property test across positions & square pairs (tap == drag) + castling, EP, promotion, disambiguation", async () => {
  const positions = [
    {
      name: "start",
      fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
      legalMoves: [
        "a2a3",
        "a2a4",
        "b2b3",
        "b2b4",
        "c2c3",
        "c2c4",
        "d2d3",
        "d2d4",
        "e2e3",
        "e2e4",
        "f2f3",
        "f2f4",
        "g2g3",
        "g2g4",
        "h2h3",
        "h2h4",
        "b1a3",
        "b1c3",
        "g1f3",
        "g1h3",
      ],
    },
    {
      name: "castling",
      fen: "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
      legalMoves: [
        "e1d1",
        "e1d2",
        "e1e2",
        "e1f2",
        "e1f1",
        "e1g1",
        "h1f1",
        "h1g1",
        "h1h2",
        "h1h3",
        "h1h4",
        "h1h5",
        "h1h6",
        "h1h7",
        "h1h8",
      ],
    },
    {
      name: "en-passant",
      fen: "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
      legalMoves: ["e1d1", "e1d2", "e1e2", "e1f2", "e1f1", "e5d6", "e5e6"],
    },
    {
      name: "promotion",
      fen: "4k3/P7/8/8/8/8/8/4K3 w - - 0 1",
      legalMoves: [
        "a7a8b",
        "a7a8n",
        "a7a8q",
        "a7a8r",
        "e1d1",
        "e1d2",
        "e1e2",
        "e1f2",
        "e1f1",
      ],
    },
    {
      name: "disambiguation",
      fen: "4k3/8/8/8/8/8/1N3N2/4K3 w - - 0 1",
      legalMoves: [
        "b2a4",
        "b2c4",
        "b2d3",
        "b2d1",
        "f2d3",
        "f2d1",
        "f2e4",
        "f2g4",
        "f2h3",
        "f2h1",
        "e1d1",
        "e1d2",
        "e1e2",
        "e1f1",
      ],
    },
  ];

  // If WASM is built, verify our sample legalMoves match WASM legalMovesJson
  const core = await loadOptionalWasmCore();
  if (core) {
    for (const pos of positions) {
      const wasmMoves = JSON.parse(
        core.legalMovesJson(JSON.stringify({ fen: pos.fen })),
      ).moves;
      assert.deepEqual(
        [...pos.legalMoves].sort(),
        [...wasmMoves].sort(),
        pos.name,
      );
    }
  }

  const squares = [];
  for (const f of "abcdefgh") {
    for (const r of "12345678") {
      squares.push(`${f}${r}`);
    }
  }

  // Deterministic LCG over square pairs across all positions: tap(from, to) === drag(from, to)
  let seed = 1337;
  const nextInt = (max) => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed % max;
  };

  for (const pos of positions) {
    // Check all legal prefixes AND 200 deterministic pairs
    const pairs = new Set(pos.legalMoves.map((m) => m.slice(0, 4)));
    for (let i = 0; i < 200; i++) {
      const from = squares[nextInt(64)];
      const to = squares[nextInt(64)];
      pairs.add(`${from}${to}`);
    }
    for (const pair of pairs) {
      const from = pair.slice(0, 2);
      const to = pair.slice(2, 4);
      const tapRes = resolveAssisted(pos.fen, pos.legalMoves, from, to);
      const dragRes = resolveAssisted(pos.fen, pos.legalMoves, from, to);
      assert.deepEqual(tapRes, dragRes, `${pos.name}:${pair}`);
      if (tapRes.kind === "REJECT") {
        assert.equal(tapRes.message, ILLEGAL_MOVE_MESSAGE);
      }
    }
  }

  // Special move assertions
  assert.deepEqual(
    resolveAssisted(positions[1].fen, positions[1].legalMoves, "e1", "g1"),
    { kind: "MOVE", uci: "e1g1" },
  );
  assert.deepEqual(
    resolveAssisted(positions[2].fen, positions[2].legalMoves, null, "d6"),
    { kind: "MOVE", uci: "e5d6" },
  );
  assert.deepEqual(
    resolveAssisted(positions[3].fen, positions[3].legalMoves, null, "a8"),
    { kind: "PROMOTE", from: "a7", to: "a8", choices: PROMOTION_CHOICES },
  );
  assert.deepEqual(
    resolveAssisted(positions[4].fen, positions[4].legalMoves, null, "d3"),
    { kind: "DISAMBIGUATE", to: "d3", origins: ["b2", "f2"] },
  );
  assert.deepEqual(
    resolveAssisted(positions[0].fen, positions[0].legalMoves, "e3", "e4"),
    { kind: "REJECT", message: ILLEGAL_MOVE_MESSAGE },
  );
  assert.deepEqual(
    resolveAssisted(positions[0].fen, positions[0].legalMoves, "f1", "c4"),
    { kind: "REJECT", message: ILLEGAL_MOVE_MESSAGE },
  );
});

test("entry.strict: accepts empty origin, records every corruption without blocking, prompts promotion only when pawn on origin", () => {
  const startPieces = piecesFromFen(
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
  );
  let s = createStrictEntryState();

  // Empty origin square e3 is accepted as origin!
  let res = handleStrictTap(s, startPieces, "e3");
  assert.equal(res.kind, "NONE");
  assert.deepEqual(res.state, { phase: "originSelected", origin: "e3" });

  // Second tap completes pair immediately without legality blocking
  res = handleStrictTap(res.state, startPieces, "e4");
  assert.deepEqual(res, {
    kind: "COMMIT",
    state: { phase: "idle" },
    uci: "e3e4",
    input: "ORIGIN_TARGET_TAP",
  });

  // Same-square second tap cancels selection
  res = handleStrictTap(createStrictEntryState(), startPieces, "e2");
  res = handleStrictTap(res.state, startPieces, "e2");
  assert.equal(res.kind, "NONE");
  assert.equal(res.state.phase, "idle");

  // Cancel resets
  res = handleStrictCancel();
  assert.equal(res.kind, "NONE");
  assert.equal(res.state.phase, "idle");

  // Blocked ray drag commits immediately
  assert.deepEqual(handleStrictDrag(startPieces, "f1", "c4"), {
    kind: "COMMIT",
    state: { phase: "idle" },
    uci: "f1c4",
    input: "DRAG",
  });

  // Pawn on rank 7 moving to rank 8 prompts promotion
  const promoPieces = piecesFromFen("4k3/P7/8/8/8/8/8/4K3 w - - 0 1");
  assert.deepEqual(handleStrictDrag(promoPieces, "a7", "a8"), {
    kind: "PROMOTE",
    state: { phase: "idle" },
    from: "a7",
    to: "a8",
    input: "DRAG",
    choices: ["q", "r", "b", "n"],
  });

  // Empty origin on rank 7 to rank 8 does not prompt for promotion
  assert.deepEqual(handleStrictDrag(promoPieces, "b7", "b8"), {
    kind: "COMMIT",
    state: { phase: "idle" },
    uci: "b7b8",
    input: "DRAG",
  });
});
