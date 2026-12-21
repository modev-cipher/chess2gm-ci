import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SCRIPT = path.resolve(__dirname, "../scripts/blind-review-sheet.mjs");

function runCli(args) {
  return spawnSync(process.execPath, [SCRIPT, ...args], { encoding: "utf8" });
}

function writeJson(filePath, value) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, JSON.stringify(value, null, 2) + "\n", "utf8");
}

function makeBaseItem(overrides = {}) {
  return {
    itemId: "secret-item-id-alpha",
    pool: "TRAINING",
    skill: "CALCULATION",
    theme: "secret-theme-name",
    depth: "DECISION",
    truthSourceType: "ACCEPT_SET",
    defaultReviewPolicy: "IMMEDIATE",
    interaction: "SINGLE",
    answerKind: "ONE_PLY",
    difficultyBand: 3,
    reviewForm: "EXACT_POSITION",
    mustKnow: false,
    drill: "FIND_THE_WIN",
    position: {
      positionId: "secret-item-id-alpha-pos",
      rootFen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
      history: {
        startFen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        moves: [],
        completeness: "COMPLETE",
      },
    },
    prompt: {
      question: "Pick a sound move and reason.",
      closedAnswer: {
        type: "PLAN",
        options: [
          { id: "opt_a", text: "Option A" },
          { id: "opt_b", text: "Option B" },
          { id: "opt_c", text: "Option C" },
          { id: "opt_d", text: "Option D" },
        ],
      },
      reasons: [
        { id: "r_1", text: "Reason 1" },
        { id: "r_2", text: "Reason 2" },
        { id: "r_3", text: "Reason 3" },
        { id: "r_4", text: "Reason 4" },
      ],
      freeTextReason: false,
    },
    truth: {
      kind: "ACCEPT_SET",
      members: [{ move: "e2e4", level: "FULL", reasonId: "r_1" }],
      explanation: "SECRET_TRUTH_EXPLANATION",
    },
    explanation: "SECRET_TOP_LEVEL_EXPLANATION",
    temptingNonMembers: ["g2g4"],
    source: {
      sourceId: "SECRET_SOURCE_ID",
      rightsTag: "OWN",
      locator: "SECRET_LOCATOR",
    },
    readings: {
      authorKey: ["d2d4", "e2e4"],
    },
    ...overrides,
  };
}

test("export strips secrets, filenames, and shuffles options/reasons deterministically", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "c2gm-blind-export-"));
  try {
    const itemsDir = path.join(tmp, "items");
    const outSheet = path.join(tmp, "out/sheet.json");
    const outMd = path.join(tmp, "out/sheet.md");
    const outMap = path.join(tmp, "out/map.json");

    writeJson(path.join(itemsDir, "secret-filename-one.json"), makeBaseItem());
    writeJson(
      path.join(itemsDir, "secret-filename-two.json"),
      makeBaseItem({
        itemId: "secret-item-id-beta",
        position: {
          positionId: "secret-item-id-beta-pos",
          rootFen: "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1",
          history: {
            startFen: "4k3/8/8/8/8/8/3Q4/4K3 w - - 0 1",
            moves: [],
            completeness: "COMPLETE",
          },
        },
        truthSourceType: "KEYED_ANSWER",
        answerKind: "CLOSED_ANSWER",
        readings: { authorKey: { band: "WHITE_BETTER" } },
      }),
    );
    // Should be skipped: non-OWN, already has independent, PREPARED_SOLUTION.
    writeJson(
      path.join(itemsDir, "skip-cc0.json"),
      makeBaseItem({
        itemId: "skip-cc0",
        source: { sourceId: "cc0", rightsTag: "CC0", locator: "x" },
      }),
    );
    writeJson(
      path.join(itemsDir, "skip-reviewed.json"),
      makeBaseItem({
        itemId: "skip-reviewed",
        readings: {
          authorKey: ["e2e4"],
          independent: {
            route: "SECOND_REVIEWER",
            reviewer: "Prior",
            key: ["e2e4"],
          },
        },
      }),
    );
    writeJson(
      path.join(itemsDir, "skip-prepared.json"),
      makeBaseItem({
        itemId: "skip-prepared",
        truthSourceType: "PREPARED_SOLUTION",
      }),
    );

    const res = runCli([
      "export",
      "--dir",
      itemsDir,
      "--out",
      outSheet,
      "--md",
      outMd,
      "--map",
      outMap,
      "--seed",
      "deterministic-seed-42",
    ]);
    assert.equal(res.status, 0, res.stderr);

    const sheetRaw = fs.readFileSync(outSheet, "utf8");
    const mdRaw = fs.readFileSync(outMd, "utf8");
    const mapRaw = fs.readFileSync(outMap, "utf8");
    const sheet = JSON.parse(sheetRaw);
    const map = JSON.parse(mapRaw);

    assert.equal(sheet.entries.length, 2);
    assert.deepEqual(
      sheet.entries.map((e) => e.blindId),
      ["BR-001", "BR-002"],
    );
    assert.equal(Object.keys(map.entries).length, 2);

    for (const secret of [
      "secret-item-id-alpha",
      "secret-item-id-beta",
      "secret-filename-one",
      "secret-filename-two",
      "secret-theme-name",
      "SECRET_TRUTH_EXPLANATION",
      "SECRET_TOP_LEVEL_EXPLANATION",
      "SECRET_SOURCE_ID",
      "SECRET_LOCATOR",
      "authorKey",
      "temptingNonMembers",
      "positionId",
      "WHITE_BETTER",
      "d2d4",
      "e2e4",
      "g2g4",
      "skip-cc0",
      "skip-reviewed",
    ]) {
      assert.equal(
        sheetRaw.includes(secret),
        false,
        `sheet.json leaked ${secret}`,
      );
      assert.equal(mdRaw.includes(secret), false, `sheet.md leaked ${secret}`);
    }

    // Verify options and reasons were actually shuffled from original order on at least one entry.
    const originalOptOrder = ["opt_a", "opt_b", "opt_c", "opt_d"];
    const originalReasonOrder = ["r_1", "r_2", "r_3", "r_4"];
    const optShuffled = sheet.entries.some(
      (e) =>
        JSON.stringify(e.prompt.closedAnswer.options.map((o) => o.id)) !==
        JSON.stringify(originalOptOrder),
    );
    const reasonShuffled = sheet.entries.some(
      (e) =>
        JSON.stringify(e.prompt.reasons.map((r) => r.id)) !==
        JSON.stringify(originalReasonOrder),
    );
    assert.equal(optShuffled, true, "expected options to be shuffled");
    assert.equal(reasonShuffled, true, "expected reasons to be shuffled");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("export fails fast on non-canonical authorKey and writes no partial outputs", () => {
  const cases = [
    ["unsorted-moves", ["e2e4", "d2d4"]],
    ["uppercase-uci", ["D2D4", "E2E4"]],
    ["duplicate-moves", ["d2d4", "d2d4"]],
    ["lowercase-band", { band: "white_better" }],
    ["uppercase-square", { square: "E4" }],
  ];
  for (const [label, badKey] of cases) {
    const tmp = fs.mkdtempSync(
      path.join(os.tmpdir(), `c2gm-blind-bad-${label}-`),
    );
    try {
      const itemsDir = path.join(tmp, "items");
      const outSheet = path.join(tmp, "sheet.json");
      const outMd = path.join(tmp, "sheet.md");
      const outMap = path.join(tmp, "map.json");
      writeJson(
        path.join(itemsDir, "bad.json"),
        makeBaseItem({ readings: { authorKey: badKey } }),
      );

      const res = runCli([
        "export",
        "--dir",
        itemsDir,
        "--out",
        outSheet,
        "--md",
        outMd,
        "--map",
        outMap,
      ]);
      assert.notEqual(res.status, 0, `${label} should fail`);
      assert.equal(
        fs.existsSync(outSheet),
        false,
        `${label} must not emit sheet.json`,
      );
      assert.equal(
        fs.existsSync(outMd),
        false,
        `${label} must not emit sheet.md`,
      );
      assert.equal(
        fs.existsSync(outMap),
        false,
        `${label} must not emit map.json`,
      );
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  }
});

test("apply canonicalizes reviewer answers, preserves authorKey, and reports exact Check M1 counts", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "c2gm-blind-apply-"));
  try {
    const itemsDir = path.join(tmp, "items");
    const outSheet = path.join(tmp, "sheet.json");
    const outMd = path.join(tmp, "sheet.md");
    const outMap = path.join(tmp, "map.json");

    const f1 = path.join(itemsDir, "one.json");
    const f2 = path.join(itemsDir, "two.json");
    const f3 = path.join(itemsDir, "three.json");
    writeJson(
      f1,
      makeBaseItem({
        itemId: "item-1",
        readings: { authorKey: ["d2d4", "e2e4"] },
      }),
    );
    writeJson(
      f2,
      makeBaseItem({
        itemId: "item-2",
        truthSourceType: "KEYED_ANSWER",
        answerKind: "CLOSED_ANSWER",
        readings: { authorKey: { band: "WHITE_BETTER" } },
      }),
    );
    writeJson(
      f3,
      makeBaseItem({
        itemId: "item-3",
        truthSourceType: "RUBRIC",
        answerKind: "TREE",
        readings: { authorKey: { accepted: ["d2d4", "e2e4"], type: "PLAN" } },
      }),
    );

    const exp = runCli([
      "export",
      "--dir",
      itemsDir,
      "--out",
      outSheet,
      "--md",
      outMd,
      "--map",
      outMap,
      "--seed",
      "s1",
    ]);
    assert.equal(exp.status, 0, exp.stderr);

    const sheet = JSON.parse(fs.readFileSync(outSheet, "utf8"));
    const map = JSON.parse(fs.readFileSync(outMap, "utf8"));
    const blindFor = (id) =>
      Object.entries(map.entries).find(([, v]) => v.itemId === id)[0];

    const answers = {
      [blindFor("item-1")]: [" E2E4 ", "d2d4"], // agrees after canonicalization
      [blindFor("item-2")]: { band: " white_better " }, // agrees after canonicalization
      [blindFor("item-3")]: { type: "plan", accepted: ["e2e4"] }, // disagrees
    };
    sheet.entries.forEach((e) => {
      e.answer = answers[e.blindId];
    });
    fs.writeFileSync(outSheet, JSON.stringify(sheet, null, 2) + "\n", "utf8");

    // Duplicate blindId or prototype-property blindId is rejected before mutation.
    const dupSheet = path.join(tmp, "dup-sheet.json");
    fs.writeFileSync(
      dupSheet,
      JSON.stringify(
        { version: 1, entries: [sheet.entries[0], sheet.entries[0]] },
        null,
        2,
      ),
      "utf8",
    );
    const dupRes = runCli([
      "apply",
      "--sheet",
      dupSheet,
      "--map",
      outMap,
      "--reviewer",
      "IM Second Reviewer",
    ]);
    assert.notEqual(dupRes.status, 0);
    assert.match(dupRes.stderr, /Duplicate blindId/);

    const protoSheet = path.join(tmp, "proto-sheet.json");
    fs.writeFileSync(
      protoSheet,
      JSON.stringify(
        { version: 1, entries: [{ blindId: "toString", answer: ["e2e4"] }] },
        null,
        2,
      ),
      "utf8",
    );
    const protoRes = runCli([
      "apply",
      "--sheet",
      protoSheet,
      "--map",
      outMap,
      "--reviewer",
      "IM Second Reviewer",
    ]);
    assert.notEqual(protoRes.status, 0);
    assert.match(protoRes.stderr, /Unknown blindId/);

    const app = runCli([
      "apply",
      "--sheet",
      outSheet,
      "--map",
      outMap,
      "--reviewer",
      "IM Second Reviewer",
    ]);
    assert.equal(app.status, 0, app.stderr);
    const summary = JSON.parse(app.stdout);
    assert.deepEqual(summary, {
      total: 3,
      agreed: 2,
      disagreed: 1,
      disagreedBlindIds: [blindFor("item-3")],
    });

    const item1 = JSON.parse(fs.readFileSync(f1, "utf8"));
    assert.deepEqual(item1.readings.authorKey, ["d2d4", "e2e4"]);
    assert.deepEqual(item1.readings.independent, {
      route: "SECOND_REVIEWER",
      reviewer: "IM Second Reviewer",
      key: ["d2d4", "e2e4"],
    });

    const item2 = JSON.parse(fs.readFileSync(f2, "utf8"));
    assert.deepEqual(item2.readings.authorKey, { band: "WHITE_BETTER" });
    assert.deepEqual(item2.readings.independent, {
      route: "SECOND_REVIEWER",
      reviewer: "IM Second Reviewer",
      key: { band: "WHITE_BETTER" },
    });

    const item3 = JSON.parse(fs.readFileSync(f3, "utf8"));
    assert.deepEqual(item3.readings.authorKey, {
      accepted: ["d2d4", "e2e4"],
      type: "PLAN",
    });
    assert.deepEqual(item3.readings.independent, {
      route: "SECOND_REVIEWER",
      reviewer: "IM Second Reviewer",
      key: { accepted: ["e2e4"], type: "PLAN" },
    });

    // Re-applying refuses to overwrite existing readings.independent.
    const dup = runCli([
      "apply",
      "--sheet",
      outSheet,
      "--map",
      outMap,
      "--reviewer",
      "Another",
    ]);
    assert.notEqual(dup.status, 0);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
