import { test, expect } from "@playwright/test";
import fs from "node:fs";
const cases = JSON.parse(
  fs.readFileSync("docs/specification/acceptance-fixtures.json", "utf8"),
).filter((c: { kind: string }) => c.kind === "CHESS");
test("web app talks to the Rust API and keeps the board fixed across mode changes", async ({
  page,
}) => {
  await page.goto("/dev/foundation");
  await expect(
    page.getByRole("heading", { name: /Your next move/ }),
  ).toBeVisible();
  await expect(page.getByRole("status")).toHaveText("Connection available");
  const board = page.getByRole("img");
  const before = await board.innerHTML();
  await page.getByRole("radio", { name: /Strict OTB/ }).check();
  await expect(page.getByRole("radio", { name: /Strict OTB/ })).toBeChecked();
  expect(await board.innerHTML()).toBe(before);
  await page.screenshot({
    path: "test-results/foundation-desktop.png",
    fullPage: true,
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({
    path: "test-results/foundation-mobile.png",
    fullPage: true,
  });
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
});
test("browser WASM worker matches every canonical chess fixture", async ({
  page,
}) => {
  await page.goto("/dev/foundation");
  const outputs = await page.evaluate(async (fixtures) => {
    const worker = new Worker("/src/domain.worker.ts", { type: "module" });
    const request = (requestId: number, payload: string) =>
      new Promise<{ status: string; payload?: string }>((resolve, reject) => {
        const timer = setTimeout(() => {
          worker.terminate();
          reject(new Error("Worker timed out"));
        }, 10000);
        worker.onmessage = (event) => {
          clearTimeout(timer);
          resolve(event.data);
        };
        worker.onerror = () => {
          clearTimeout(timer);
          reject(new Error("Worker failed"));
        };
        worker.postMessage({ requestId, payload });
      });
    try {
      const result = [];
      for (const [i, f] of fixtures.entries()) {
        const r = await request(
          i,
          JSON.stringify({ rootFen: f.rootFen, moves: f.moves }),
        );
        if (r.status !== "ok" || !r.payload) throw new Error("Replay failed");
        result.push(JSON.parse(r.payload));
      }
      return result;
    } finally {
      worker.terminate();
    }
  }, cases);
  for (const [i, f] of cases.entries()) {
    const got = outputs[i];
    expect(got.firstIllegalPly, f.id).toBe(f.expected.firstIllegalPly);
    for (const [square, piece] of Object.entries(f.expected.pieceAt ?? {}))
      expect(got.pieces[square] ?? null, f.id).toBe(piece);
    if (f.expected.checkmate) expect(got.terminal, f.id).toBe("CHECKMATE");
    if (f.expected.stalemate) expect(got.terminal, f.id).toBe("STALEMATE");
    expect(got.legalFens.length, f.id).toBe(
      got.firstIllegalPly ?? f.moves.length + 1,
    );
  }
});

test("connection failures remain explicit without breaking the local layout", async ({
  page,
}) => {
  await page.route("**/api/health/live", (route) =>
    route.fulfill({
      status: 503,
      contentType: "application/json",
      body: JSON.stringify({
        status: "unavailable",
        service: "chess2gm-api",
        apiVersion: "1",
      }),
    }),
  );
  await page.goto("/dev/foundation");
  await expect(page.getByRole("status")).toHaveText("Connection unavailable");
  await page.getByRole("radio", { name: /Guided/ }).check();
  await expect(page.getByRole("radio", { name: /Guided/ })).toBeChecked();
});

test("browser WASM worker reports stable replay error codes", async ({
  page,
}) => {
  await page.goto("/dev/foundation");
  const codes = await page.evaluate(async () => {
    const worker = new Worker("/src/domain.worker.ts", { type: "module" });
    const request = (requestId: number, payload: string) =>
      new Promise<{ status: string; code?: string }>((resolve, reject) => {
        const timer = setTimeout(
          () => reject(new Error("Worker timed out")),
          10000,
        );
        worker.onmessage = (event) => {
          clearTimeout(timer);
          resolve(event.data);
        };
        worker.postMessage({ requestId, payload });
      });
    try {
      return [
        await request(1, "{}"),
        await request(2, JSON.stringify({ rootFen: "x", moves: [] })),
        await request(3, " ".repeat(8193)),
      ];
    } finally {
      worker.terminate();
    }
  });
  expect(codes).toEqual([
    { requestId: 1, status: "error", code: "INVALID_REQUEST" },
    { requestId: 2, status: "error", code: "INVALID_ROOT" },
    { requestId: 3, status: "error", code: "INPUT_LIMIT" },
  ]);
});

test("browser WASM shares versioned snapshot acceptance and canonical digests", async ({
  page,
}) => {
  const fixtures = JSON.parse(
    fs.readFileSync("packages/contracts/fixtures/snapshots-v2.json", "utf8"),
  );
  await page.goto("/dev/foundation");
  const results = await page.evaluate(async (corpus) => {
    const worker = new Worker("/src/domain.worker.ts", { type: "module" });
    try {
      const results = [];
      for (const [i, f] of corpus.entries()) {
        const value = await new Promise<{
          status: string;
          payload?: string;
          code?: string;
        }>((resolve, reject) => {
          const timer = setTimeout(
            () => reject(new Error("Snapshot worker timed out")),
            10000,
          );
          worker.onmessage = (e) => {
            clearTimeout(timer);
            resolve(e.data);
          };
          worker.onerror = () => {
            clearTimeout(timer);
            reject(new Error("Snapshot worker failed"));
          };
          worker.postMessage({
            requestId: i,
            operation: "snapshot",
            payload: f.input,
          });
        });
        results.push(value);
      }
      return results;
    } finally {
      worker.terminate();
    }
  }, fixtures);
  for (const [i, f] of fixtures.entries()) {
    const accepted = f.legalityValid ?? f.valid;
    expect(results[i].status === "ok", f.id).toBe(accepted);
    if (f.legalityError) expect(results[i].code, f.id).toBe(f.legalityError);
    if (accepted)
      expect(JSON.parse(results[i].payload!).snapshotSha256, f.id).toBe(
        f.snapshotSha256,
      );
  }
});

test("browser rules preserve counters and distinguish automatic and claimable draws", async ({
  page,
}) => {
  await page.goto("/dev/foundation");
  const results = await page.evaluate(async () => {
    const worker = new Worker("/src/domain.worker.ts", { type: "module" });
    const requests = [
      { rootFen: "4k3/8/8/8/8/8/8/4K3 w - - 0 1", moves: [] },
      { rootFen: "4k3/8/8/8/8/8/8/R3K3 w Q - 99 51", moves: ["a1a2", "e8e7"] },
      { rootFen: "4k3/8/8/8/8/8/8/R3K3 w Q - 150 76", moves: [] },
    ];
    try {
      const values = [];
      for (const [i, payload] of requests.entries()) {
        const value = await new Promise<string>((resolve, reject) => {
          const timer = setTimeout(
            () => reject(new Error("Rules worker timed out")),
            10000,
          );
          worker.onmessage = (e) => {
            clearTimeout(timer);
            if (e.data.status !== "ok") reject(new Error(e.data.code));
            else resolve(e.data.payload);
          };
          worker.postMessage({
            requestId: i,
            payload: JSON.stringify(payload),
          });
        });
        values.push(JSON.parse(value));
      }
      return values;
    } finally {
      worker.terminate();
    }
  });
  expect(results[0].terminal).toBe("DRAW");
  expect(results[1].lastLegalFen.split(" ")[4]).toBe("101");
  expect(results[1].terminal).toBe("NONE");
  expect(results[1].drawState.fiftyMoveClaimAvailable).toBe(true);
  expect(results[2].terminal).toBe("DRAW");
});

test("browser WASM worker serves legalMoves, applyMove, classifyIllegal, and deriveLegality", async ({
  page,
}) => {
  await page.goto("/dev/foundation");
  const result = await page.evaluate(async () => {
    const worker = new Worker("/src/domain.worker.ts", { type: "module" });
    const call = (requestId: number, operation: string, payload: unknown) =>
      new Promise<{ status: string; payload?: string; code?: string }>(
        (resolve, reject) => {
          const timer = setTimeout(
            () => reject(new Error(`${operation} timed out`)),
            10000,
          );
          worker.onmessage = (e) => {
            clearTimeout(timer);
            resolve(e.data);
          };
          worker.onerror = () => {
            clearTimeout(timer);
            reject(new Error(`${operation} failed`));
          };
          worker.postMessage({
            requestId,
            operation,
            payload: JSON.stringify(payload),
          });
        },
      );
    const start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const pin = "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1";
    const check = "k3r3/8/8/8/8/8/8/4K2R w - - 0 1";
    try {
      const legal = await call(1, "legalMoves", { fen: start });
      const applied = await call(2, "applyMove", { fen: start, uci: "e2e4" });
      const corruptions = [];
      for (const [idx, [fen, uci]] of (
        [
          [start, "e2e4"],
          [start, "e3e4"],
          [pin, "e2b2"],
          [start, "f1c4"],
          [check, "h1h2"],
          [start, "e7e5"],
        ] as const
      ).entries()) {
        const res = await call(10 + idx, "classifyIllegal", { fen, uci });
        corruptions.push(
          res.status === "ok" && res.payload
            ? JSON.parse(res.payload).corruption
            : res.code,
        );
      }
      const derived = await call(20, "deriveLegality", {
        rootFen: start,
        history: { startFen: start, moves: [], completeness: "COMPLETE" },
        nodes: {
          root: {
            nodeId: "root",
            parentId: null,
            ply: 0,
            move: null,
            mode: "STRICT_OTB",
            declaredEval: null,
            strictlyLegal: true,
            strictFen: start,
            firstCorruptionPly: null,
            corruption: null,
            children: ["n1"],
            enteredAtMs: 0,
            input: "ROOT",
          },
          n1: {
            nodeId: "n1",
            parentId: "root",
            ply: 1,
            move: "e3e4",
            mode: "STRICT_OTB",
            declaredEval: null,
            strictlyLegal: false,
            strictFen: null,
            firstCorruptionPly: 1,
            corruption: "GHOST_ORIGIN",
            children: ["n2"],
            enteredAtMs: 100,
            input: "DRAG",
          },
          n2: {
            nodeId: "n2",
            parentId: "n1",
            ply: 2,
            move: "e7e5",
            mode: "STRICT_OTB",
            declaredEval: null,
            strictlyLegal: false,
            strictFen: null,
            firstCorruptionPly: 1,
            corruption: "INHERITED",
            children: [],
            enteredAtMs: 200,
            input: "DRAG",
          },
        },
      });
      return {
        legalCount: JSON.parse(legal.payload!).moves.length,
        appliedPiece: JSON.parse(applied.payload!).pieces.e4,
        corruptions,
        derived: JSON.parse(derived.payload!),
      };
    } finally {
      worker.terminate();
    }
  });
  expect(result.legalCount).toBe(20);
  expect(result.appliedPiece).toBe("wp");
  expect(result.corruptions).toEqual([
    null,
    "GHOST_ORIGIN",
    "PIN_BREACH",
    "BLOCKED_RAY",
    "UNRESOLVED_CHECK",
    "ILLEGAL_GEOMETRY",
  ]);
  expect(result.derived.n1.corruption).toBe("GHOST_ORIGIN");
  expect(result.derived.n2.corruption).toBe("INHERITED");
});
