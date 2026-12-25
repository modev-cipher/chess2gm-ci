import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  parseSeedReport,
  readCredentials,
  resolveEnginePath,
  validateSeedOutcome,
} from "../scripts/local.mjs";

test("resolveEnginePath resolves CHESS2GM_ENGINE_PATH and linux/x64 vs darwin/arm64", () => {
  const existing = new Set([
    "/custom/stockfish",
    "/repo/.local-tools/stockfish-19/stockfish-linux-x86-64-universal",
    "/repo/.local-tools/stockfish-19/stockfish-macos-m1-apple-silicon",
  ]);
  const exists = (candidate) => existing.has(candidate);

  const override = resolveEnginePath({
    env: { CHESS2GM_ENGINE_PATH: "/custom/stockfish" },
    platform: "darwin",
    arch: "arm64",
    exists,
    rootDir: "/repo",
  });
  assert.equal(override.enginePath, "/custom/stockfish");
  assert.equal(override.explicit, true);
  assert.equal(override.supportedByLock, false);
  assert.match(override.warning, /engine\.lock\.json/);

  assert.throws(
    () =>
      resolveEnginePath({
        env: { CHESS2GM_ENGINE_PATH: "/missing/stockfish" },
        platform: "linux",
        arch: "x64",
        exists,
        rootDir: "/repo",
      }),
    /does not exist/,
  );

  const linux = resolveEnginePath({
    env: {},
    platform: "linux",
    arch: "x64",
    exists,
    rootDir: "/repo",
  });
  assert.equal(
    linux.enginePath,
    "/repo/.local-tools/stockfish-19/stockfish-linux-x86-64-universal",
  );
  assert.equal(linux.supportedByLock, true);
  assert.equal(linux.warning, null);

  const mac = resolveEnginePath({
    env: {},
    platform: "darwin",
    arch: "arm64",
    exists,
    rootDir: "/repo",
  });
  assert.equal(
    mac.enginePath,
    "/repo/.local-tools/stockfish-19/stockfish-macos-m1-apple-silicon",
  );
  assert.equal(mac.supportedByLock, false);
  assert.match(mac.warning, /darwin\/arm64/);
});

test("readCredentials creates on ENOENT and refuses corrupt local-db.json", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "c2gm-local-test-"));
  try {
    const file = path.join(dir, "local-db.json");
    const created = readCredentials(file, dir);
    assert.equal(typeof created.password, "string");
    assert.ok(created.password.length >= 32);
    assert.deepEqual(readCredentials(file, dir), created);

    fs.writeFileSync(file, "{corrupt json");
    assert.throws(() => readCredentials(file, dir), /Corrupt local DB/);

    fs.writeFileSync(file, JSON.stringify({ password: "" }));
    assert.throws(() => readCredentials(file, dir), /Invalid local DB/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("parseSeedReport and validateSeedOutcome reject malformed or failing seed runs", () => {
  assert.throws(() => parseSeedReport("not-json", "boom"), /Invalid JSON/);
  assert.throws(
    () => parseSeedReport(JSON.stringify({ playable: 0 }), ""),
    /Unexpected seed report/,
  );

  const valid = parseSeedReport(
    JSON.stringify({
      playable: 2,
      items: [
        { itemId: "a", status: "ADMITTED" },
        { itemId: "b", status: "CURRENT" },
      ],
    }),
  );
  assert.doesNotThrow(() => validateSeedOutcome({ status: 0 }, valid));

  assert.throws(
    () => validateSeedOutcome({ status: 1, stderr: "err" }, valid),
    /exited with status 1/,
  );

  const failed = parseSeedReport(
    JSON.stringify({
      playable: 0,
      items: [
        { itemId: "a", status: "VERIFICATION_FAILED", reason: "FAIL" },
        { itemId: "b", status: "NOT_ADMITTED", reason: "REFUSED" },
      ],
    }),
  );
  assert.throws(
    () => validateSeedOutcome({ status: 0 }, failed),
    /a:VERIFICATION_FAILED\(FAIL\), b:NOT_ADMITTED\(REFUSED\)/,
  );
});
