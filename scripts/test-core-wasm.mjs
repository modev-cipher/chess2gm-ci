// Pure domain/contract checks in a WASM host; no UI, browser or device claims.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const generated = path.join(root, "packages/chess-domain/generated");
const core = await import(
  pathToFileURL(path.join(generated, "chess_domain.js"))
);
core.initSync({
  module: fs.readFileSync(path.join(generated, "chess_domain_bg.wasm")),
});
const read = (file) =>
  JSON.parse(fs.readFileSync(path.join(root, file), "utf8"));

test("release WASM position keys match the native fixtures", () => {
  for (const { id, fen, key } of read(
    "packages/chess-domain/tests/position-key-cases.json",
  )) {
    if (key === null) {
      assert.throws(
        () => core.positionKey(fen),
        (error) => error === "INVALID_ROOT",
        id,
      );
    } else {
      assert.equal(core.positionKey(fen), key, id);
    }
  }
  const rootFen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const play = (moves) =>
    JSON.parse(core.replayJson(JSON.stringify({ rootFen, moves })))
      .lastLegalFen;
  const first = play(["e2e4", "e7e5", "g1f3", "b8c6"]);
  const second = play(["g1f3", "b8c6", "e2e4", "e7e5"]);
  assert.notEqual(first, second);
  assert.equal(core.positionKey(first), core.positionKey(second));
});

test("release WASM classifies the native legality cases", () => {
  const fixture = read("packages/contracts/fixtures/snapshots-v2.json").find(
    (entry) => entry.id === "submitted",
  );
  const { nodes } = JSON.parse(fixture.input);
  for (const { id, fen, uci, expected } of read(
    "packages/chess-domain/tests/legality-cases.json",
  )) {
    assert.equal(
      JSON.parse(core.classifyIllegal(JSON.stringify({ fen, uci }))),
      expected,
      id,
    );
    nodes.n1.move = uci;
    const history = { startFen: fen, moves: [], completeness: "PARTIAL" };
    const facts = JSON.parse(
      core.deriveLegality(JSON.stringify({ rootFen: fen, history, nodes })),
    );
    assert.equal(facts.n1.corruption, expected, id);
    assert.equal(facts.n1.firstCorruptionPly, expected === null ? null : 1, id);
  }
});

test("release WASM derives legality independently of the versioned capture", () => {
  const fixtures = read("packages/contracts/fixtures/snapshots-v2.json");
  for (const fixture of fixtures.filter((entry) => entry.valid)) {
    const { rootFen, history, nodes } = JSON.parse(fixture.input);
    const result = JSON.parse(
      core.deriveLegality(JSON.stringify({ rootFen, history, nodes })),
    );
    const matches = Object.entries(nodes).every(([id, node]) => {
      const fact = result[id];
      return (
        fact.strictlyLegal === node.strictlyLegal &&
        fact.strictFen === node.strictFen &&
        fact.firstCorruptionPly === node.firstCorruptionPly &&
        fact.corruption === node.corruption
      );
    });
    assert.equal(
      matches,
      fixture.legalityValid ?? fixture.declaredFactsMatch ?? true,
      fixture.id,
    );
  }
  const { rootFen: startFen, nodes: captured } = JSON.parse(
    fixtures.find((entry) => entry.valid).input,
  );
  const rootFen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
  const history = { startFen, moves: ["e2e4"], completeness: "COMPLETE" };
  const node = (nodeId, parentId, ply, move, children) => ({
    ...captured.root,
    nodeId,
    parentId,
    ply,
    move,
    children,
  });
  const nodes = {
    root: node("root", null, 0, null, ["wrong", "reply"]),
    wrong: node("wrong", "root", 1, "b6b5", ["inherited"]),
    inherited: node("inherited", "wrong", 2, "g1f3", []),
    reply: node("reply", "root", 1, "e7e5", []),
  };
  const result = JSON.parse(
    core.deriveLegality(JSON.stringify({ rootFen, history, nodes })),
  );
  assert.equal(result.root.strictFen, rootFen);
  assert.equal(
    result.reply.strictFen,
    "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
  );
  for (const [id, corruption] of [
    ["wrong", "GHOST_ORIGIN"],
    ["inherited", "INHERITED"],
  ]) {
    assert.deepEqual(result[id], {
      strictlyLegal: false,
      strictFen: null,
      firstCorruptionPly: 1,
      corruption,
    });
  }
});

test("release WASM enforces the shared capture acceptance and digest corpus", () => {
  for (const fixture of read("packages/contracts/fixtures/snapshots-v2.json")) {
    if (!(fixture.legalityValid ?? fixture.valid)) {
      if (fixture.legalityError) {
        assert.throws(
          () => core.validateSnapshotJson(fixture.input),
          (error) => error === fixture.legalityError,
          fixture.id,
        );
      } else {
        assert.throws(
          () => core.validateSnapshotJson(fixture.input),
          fixture.id,
        );
      }
      continue;
    }
    const result = JSON.parse(core.validateSnapshotJson(fixture.input));
    assert.equal(result.snapshotSha256, fixture.snapshotSha256, fixture.id);
  }
});
test("release WASM enforces raw and canonical snapshot limits", () => {
  const fixture = read("packages/contracts/fixtures/snapshots-v2.json").find(
    ({ id }) => id === "submitted",
  );
  const atLimit = fixture.input.padEnd(2_097_152);
  assert.equal(
    JSON.parse(core.validateSnapshotJson(atLimit)).snapshotSha256,
    fixture.snapshotSha256,
  );
  assert.throws(
    () => core.validateSnapshotJson(atLimit + " "),
    (error) => error === "INPUT_LIMIT",
  );
  const expanding = '{"numbers":[' + "1e15,".repeat(139_999) + "1e15]}";
  assert.throws(
    () => core.validateSnapshotJson(expanding),
    (error) => error === "INPUT_LIMIT",
  );
});
test("release WASM replays every preserved legal/illegal chess fixture", () => {
  for (const fixture of read(
    "docs/specification/acceptance-fixtures.json",
  ).filter((x) => x.kind === "CHESS")) {
    const result = JSON.parse(
      core.replayJson(
        JSON.stringify({ rootFen: fixture.rootFen, moves: fixture.moves }),
      ),
    );
    assert.equal(
      result.firstIllegalPly,
      fixture.expected.firstIllegalPly,
      fixture.id,
    );
    if (fixture.expected.checkmate) assert.equal(result.terminal, "CHECKMATE");
    if (fixture.expected.stalemate) assert.equal(result.terminal, "STALEMATE");
    for (const [square, piece] of Object.entries(
      fixture.expected.pieceAt ?? {},
    ))
      assert.equal(result.pieces[square] ?? null, piece);
  }
});
test("release WASM preserves exact counters, automatic draws and complete history", () => {
  const counter = JSON.parse(
    core.replayJson(
      JSON.stringify({
        rootFen: "4k3/8/8/8/8/8/8/R3K3 w Q - 99 51",
        moves: ["a1a2", "e8e7"],
      }),
    ),
  );
  assert.equal(counter.lastLegalFen.split(" ")[4], "101");
  assert.equal(counter.terminal, "NONE");
  assert.equal(counter.drawState.fiftyMoveClaimAvailable, true);
  const dead = JSON.parse(
    core.replayJson(
      JSON.stringify({ rootFen: "4k3/8/8/8/8/8/8/4K3 w - - 0 1", moves: [] }),
    ),
  );
  assert.equal(dead.terminal, "DRAW");
  const start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const moves = ["g1f3", "g8f6", "f3g1", "f6g8"];
  const rootFen = JSON.parse(
    core.replayJson(JSON.stringify({ rootFen: start, moves })),
  ).lastLegalFen;
  const history = JSON.parse(
    core.replayHistoryJson(
      JSON.stringify({
        rootFen,
        moves,
        history: { startFen: start, moves, completeness: "COMPLETE" },
      }),
    ),
  );
  assert.equal(history.drawState.repetitionCount, 3);
  assert.equal(history.drawState.historyComplete, true);
});

test("release WASM legalMovesJson, applyMoveJson, classifyIllegalJson, and deriveLegalityJson match native behavior", () => {
  const perftCases = [
    [
      "startpos",
      "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
      20,
    ],
    [
      "kiwipete",
      "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
      48,
    ],
    ["position-3", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 14],
    [
      "position-4",
      "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
      6,
    ],
    [
      "position-5",
      "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
      44,
    ],
  ];
  for (const [name, fen, expectedCount] of perftCases) {
    const result = JSON.parse(core.legalMovesJson(JSON.stringify({ fen })));
    assert.equal(result.moves.length, expectedCount, name);
  }

  const promoFen = "7k/P7/8/8/8/8/8/4K3 w - - 0 1";
  const promoMoves = JSON.parse(
    core.legalMovesJson(JSON.stringify({ fen: promoFen })),
  ).moves;
  assert.equal(promoMoves.includes("a7a8"), false);
  assert.equal(promoMoves.includes("a7a8q"), true);
  assert.throws(
    () => core.applyMoveJson(JSON.stringify({ fen: promoFen, uci: "a7a8" })),
    (error) => error === "INVALID_REQUEST",
  );
  const promoted = JSON.parse(
    core.applyMoveJson(JSON.stringify({ fen: promoFen, uci: "a7a8q" })),
  );
  assert.equal(promoted.pieces.a8, "wq");
  assert.equal(promoted.pieces.a7, undefined);
  assert.equal(promoted.terminal, "NONE");

  const epFen = "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2";
  const epMoves = JSON.parse(
    core.legalMovesJson(JSON.stringify({ fen: epFen })),
  ).moves;
  assert.equal(epMoves.includes("e5d6"), true);
  const epApplied = JSON.parse(
    core.applyMoveJson(JSON.stringify({ fen: epFen, uci: "e5d6" })),
  );
  assert.equal(epApplied.pieces.d6, "wp");
  assert.equal(epApplied.pieces.d5, undefined);
  assert.equal(epApplied.fen.split(" ")[4], "0");

  const castleOkFen = "k7/8/8/8/8/8/8/4K2R w K - 0 1";
  const castleOkMoves = JSON.parse(
    core.legalMovesJson(JSON.stringify({ fen: castleOkFen })),
  ).moves;
  assert.equal(castleOkMoves.includes("e1g1"), true);
  assert.equal(castleOkMoves.includes("e1h1"), false);
  const castleApplied = JSON.parse(
    core.applyMoveJson(JSON.stringify({ fen: castleOkFen, uci: "e1g1" })),
  );
  assert.equal(castleApplied.pieces.g1, "wk");
  assert.equal(castleApplied.pieces.f1, "wr");
  assert.throws(
    () => core.applyMoveJson(JSON.stringify({ fen: castleOkFen, uci: "e1h1" })),
    (error) => error === "INVALID_REQUEST",
  );

  const castleCheckFen = "k4r2/8/8/8/8/8/8/4K2R w K - 0 1";
  const castleCheckMoves = JSON.parse(
    core.legalMovesJson(JSON.stringify({ fen: castleCheckFen })),
  ).moves;
  assert.equal(castleCheckMoves.includes("e1g1"), false);
  assert.throws(
    () =>
      core.applyMoveJson(JSON.stringify({ fen: castleCheckFen, uci: "e1g1" })),
    (error) => error === "INVALID_REQUEST",
  );

  const pinFen = "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1";
  const pinMoves = JSON.parse(
    core.legalMovesJson(JSON.stringify({ fen: pinFen })),
  ).moves;
  assert.equal(pinMoves.includes("e2e3"), true);
  assert.equal(pinMoves.includes("e2b2"), false);
  assert.doesNotThrow(() =>
    core.applyMoveJson(JSON.stringify({ fen: pinFen, uci: "e2e3" })),
  );
  assert.throws(
    () => core.applyMoveJson(JSON.stringify({ fen: pinFen, uci: "e2b2" })),
    (error) => error === "INVALID_REQUEST",
  );

  assert.throws(
    () => core.legalMovesJson(JSON.stringify({ fen: "not a fen" })),
    (error) => error === "INVALID_ROOT",
  );
  assert.throws(
    () => core.applyMoveJson(JSON.stringify({ fen: "not a fen", uci: "e2e4" })),
    (error) => error === "INVALID_ROOT",
  );

  const start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  for (const [fen, uci, expected] of [
    [start, "e2e4", null],
    [start, "e3e4", "GHOST_ORIGIN"],
    [pinFen, "e2b2", "PIN_BREACH"],
    [start, "f1c4", "BLOCKED_RAY"],
    ["k3r3/8/8/8/8/8/8/4K2R w - - 0 1", "h1h2", "UNRESOLVED_CHECK"],
    [start, "e7e5", "ILLEGAL_GEOMETRY"],
  ]) {
    assert.deepEqual(
      JSON.parse(core.classifyIllegalJson(JSON.stringify({ fen, uci }))),
      { corruption: expected },
      `${uci} classifyIllegalJson`,
    );
  }

  const fixture = read("packages/contracts/fixtures/snapshots-v2.json").find(
    (entry) => entry.id === "submitted",
  );
  const { nodes: templateNodes } = JSON.parse(fixture.input);
  const nodes = {
    root: { ...templateNodes.root, children: ["n1"] },
    n1: { ...templateNodes.n1, move: "e3e4", children: ["n2"] },
    n2: {
      ...templateNodes.n1,
      nodeId: "n2",
      parentId: "n1",
      ply: 2,
      move: "e7e5",
      children: [],
    },
  };
  const derived = JSON.parse(
    core.deriveLegalityJson(
      JSON.stringify({
        rootFen: start,
        history: { startFen: start, moves: [], completeness: "COMPLETE" },
        nodes,
      }),
    ),
  );
  assert.equal(derived.n1.corruption, "GHOST_ORIGIN");
  assert.equal(derived.n2.corruption, "INHERITED");
});

test("release WASM sanLineJson formats SAN lines and enforces boundaries", () => {
  const start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
  const scholars = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: start,
        moves: ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"],
      }),
    ),
  );
  assert.equal(scholars.firstIllegalPly, null);
  assert.deepEqual(
    scholars.moves.map((m) => m.san),
    ["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"],
  );
  assert.equal(scholars.moves[6].check, true);
  assert.equal(scholars.moves[6].checkmate, true);

  const castlingCheck = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "5k2/8/8/8/8/8/8/4K2R w K - 0 1",
        moves: ["e1g1"],
      }),
    ),
  );
  assert.equal(castlingCheck.moves[0].san, "O-O+");
  assert.equal(castlingCheck.moves[0].check, true);
  assert.equal(castlingCheck.moves[0].checkmate, false);

  const disambig = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "2k5/8/8/8/4Q2Q/8/8/K6Q w - - 0 1",
        moves: ["h4e1"],
      }),
    ),
  );
  assert.equal(disambig.moves[0].san, "Qh4e1");

  const fileDisambig = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "4k3/8/8/8/8/8/4K3/R6R w - - 0 1",
        moves: ["a1d1"],
      }),
    ),
  );
  assert.equal(fileDisambig.moves[0].san, "Rad1");

  const rankDisambig = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "4k3/R7/8/8/8/8/8/R3K3 w - - 0 1",
        moves: ["a1a4"],
      }),
    ),
  );
  assert.equal(rankDisambig.moves[0].san, "R1a4");

  const epAndPromo = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
        moves: ["e5d6"],
      }),
    ),
  );
  assert.equal(epAndPromo.moves[0].san, "exd6");

  const promoCheck = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: "3k4/1P6/8/8/8/8/8/4K3 w - - 0 1",
        moves: ["b7b8q"],
      }),
    ),
  );
  assert.equal(promoCheck.moves[0].san, "b8=Q+");

  const illegal = JSON.parse(
    core.sanLineJson(
      JSON.stringify({
        fen: start,
        moves: ["e2e4", "e2e4"],
      }),
    ),
  );
  assert.equal(illegal.moves.length, 1);
  assert.equal(illegal.firstIllegalPly, 2);

  assert.throws(
    () =>
      core.sanLineJson(
        JSON.stringify({
          fen: "8/8/8/8/8/8/8/K6k w - - 0 1",
          moves: [],
          extra: 1,
        }),
      ),
    (error) => error === "INVALID_REQUEST",
  );

  assert.throws(
    () => core.sanLineJson(" ".repeat(8193)),
    (error) => error === "INPUT_LIMIT",
  );
});
