import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  mkdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import {
  buildNotices,
  checkNotices,
  collectNotices,
  parseCargoPackageId,
  parseCliArgs,
  validateLicenseExpression,
} from "../scripts/build-notices.mjs";

function writeFixtureRepo(overrides = {}) {
  const dir = mkdtempSync(join(tmpdir(), "chess2gm-notices-"));
  mkdirSync(join(dir, "apps/api"), { recursive: true });
  mkdirSync(join(dir, "apps/web/public/boards"), { recursive: true });
  mkdirSync(join(dir, "apps/web/src/styles"), { recursive: true });

  const packageLock = overrides.packageLock ?? {
    name: "fixture",
    lockfileVersion: 3,
    packages: {
      "": {
        name: "fixture",
        workspaces: ["apps/web"],
      },
      "apps/web": {
        name: "@fixture/web",
        version: "0.1.0",
      },
      "node_modules/good-pkg": {
        version: "1.0.0",
        license: "MIT",
      },
    },
  };
  writeFileSync(
    join(dir, "package-lock.json"),
    JSON.stringify(packageLock, null, 2),
  );

  writeFileSync(
    join(dir, "Cargo.toml"),
    '[workspace]\nmembers = ["apps/api"]\n',
  );
  writeFileSync(
    join(dir, "apps/api/Cargo.toml"),
    '[package]\nname = "fixture-api"\nversion = "0.1.0"\n',
  );
  writeFileSync(
    join(dir, "Cargo.lock"),
    [
      "version = 4",
      "",
      "[[package]]",
      'name = "fixture-api"',
      'version = "0.1.0"',
      "",
      "[[package]]",
      'name = "ok-crate"',
      'version = "0.2.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
    ].join("\n"),
  );

  const engineLock = overrides.engineLock ?? {
    engine: "Stockfish",
    version: "19",
    target: "linux-x86-64-universal",
    scope: "SERVER_ONLY",
    license: "GPL-3.0-or-later",
    binary: { sha256: "abc", bytes: 10 },
    network: { name: "nn.nnue", sha256: "def", bytes: 20 },
  };
  writeFileSync(
    join(dir, "apps/api/engine.lock.json"),
    JSON.stringify(engineLock, null, 2),
  );

  writeFileSync(join(dir, "apps/web/public/boards/test.svg"), "<svg></svg>\n");
  writeFileSync(
    join(dir, "apps/web/public/ASSETS.md"),
    [
      "# Assets",
      "",
      "| File | Origin | License |",
      "| --- | --- | --- |",
      "| `boards/test.svg` | Original fixture | Original fixture artwork |",
      "",
    ].join("\n"),
  );
  writeFileSync(join(dir, "apps/web/src/styles/tokens.css"), ":root {}\n");

  return dir;
}

test("validateLicenseExpression enforces client allowlist and server-only engine scope", () => {
  for (const lic of ["MIT", "Apache-2.0", "BSD-3-Clause", "MPL-2.0", "0BSD"]) {
    const res = validateLicenseExpression(lic, { scope: "client" });
    assert.equal(res.valid, true);
    assert.equal(res.allowed, true, lic);
  }

  for (const lic of [
    "AGPL-3.0-only",
    "Proprietary",
    "GPL-3.0-only",
    "GPL-3.0-or-later",
  ]) {
    const res = validateLicenseExpression(lic, { scope: "client" });
    assert.equal(res.valid, true);
    assert.equal(res.allowed, false, `Expected ${lic} rejected on client`);
  }

  const serverEngine = validateLicenseExpression("GPL-3.0-or-later", {
    scope: "server-engine",
  });
  assert.equal(serverEngine.valid, true);
  assert.equal(serverEngine.allowed, true);
});

test("validateLicenseExpression evaluates compound OR, AND, parens, and legacy slashes", () => {
  const orOk = validateLicenseExpression("MIT OR GPL-3.0-only");
  assert.equal(orOk.valid, true);
  assert.equal(orOk.allowed, true);

  const andBad = validateLicenseExpression("MIT AND AGPL-3.0-only");
  assert.equal(andBad.valid, true);
  assert.equal(andBad.allowed, false);

  const nestedOk = validateLicenseExpression(
    "(MIT OR Apache-2.0) AND Unicode-3.0",
  );
  assert.equal(nestedOk.valid, true);
  assert.equal(nestedOk.allowed, true);

  const nestedOrOk = validateLicenseExpression(
    "(MIT OR AGPL-3.0-only) AND BSD-3-Clause",
  );
  assert.equal(nestedOrOk.valid, true);
  assert.equal(nestedOrOk.allowed, true);

  const slashOk = validateLicenseExpression("MIT/Apache-2.0");
  assert.equal(slashOk.valid, true);
  assert.equal(slashOk.allowed, true);
  assert.equal(slashOk.normalizedFromLegacySlash, true);

  const slashPrecedenceBad = validateLicenseExpression(
    "AGPL-3.0-only AND GPL-3.0-only/MIT",
  );
  assert.equal(slashPrecedenceBad.valid, true);
  assert.equal(slashPrecedenceBad.allowed, false);

  const llvmExceptionOk = validateLicenseExpression(
    "Apache-2.0 WITH LLVM-exception",
  );
  assert.equal(llvmExceptionOk.valid, true);
  assert.equal(llvmExceptionOk.allowed, true);

  const gplWithLlvmBad = validateLicenseExpression(
    "GPL-3.0-only WITH LLVM-exception",
  );
  assert.equal(gplWithLlvmBad.valid, true);
  assert.equal(gplWithLlvmBad.allowed, false);

  const unknownException = validateLicenseExpression(
    "Apache-2.0 WITH GCC-exception-3.1",
  );
  assert.equal(unknownException.valid, true);
  assert.equal(unknownException.allowed, false);

  for (const malformed of [
    "",
    "MIT OR",
    "(MIT",
    "MIT GPL-3.0-only",
    "MIT or Apache-2.0",
  ]) {
    const res = validateLicenseExpression(malformed);
    assert.equal(res.valid, false, `Expected malformed: ${malformed}`);
    assert.equal(res.allowed, false, `Expected rejected: ${malformed}`);
  }
});

test("buildNotices rejects disallowed client npm licenses and does not write output", () => {
  for (const badLicense of ["AGPL-3.0-only", "Proprietary", "GPL-3.0-only"]) {
    const dir = writeFixtureRepo({
      packageLock: {
        name: "fixture",
        lockfileVersion: 3,
        packages: {
          "": { name: "fixture", workspaces: ["apps/web"] },
          "apps/web": { name: "@fixture/web", version: "0.1.0" },
          "node_modules/disallowed-pkg": {
            version: "1.0.0",
            license: badLicense,
          },
        },
      },
    });
    try {
      const result = buildNotices({
        rootDir: dir,
        cargoMetadata: {
          packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
        },
      });
      assert.equal(result.ok, false, `Expected failure for ${badLicense}`);
      assert.match(result.errors.join("\n"), /disallowed-pkg/);
      assert.equal(existsSync(join(dir, "NOTICES.md")), false);
      assert.equal(
        existsSync(join(dir, "apps/web/public/notices.json")),
        false,
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

test("collectNotices rejects missing non-workspace npm license, disallowed Cargo crate, and client-scoped GPL engine", () => {
  const dir = writeFixtureRepo({
    packageLock: {
      name: "fixture",
      lockfileVersion: 3,
      packages: {
        "": { name: "fixture", workspaces: ["apps/web"] },
        "apps/web": { name: "@fixture/web", version: "0.1.0" },
        "node_modules/unlicensed-pkg": { version: "1.0.0" },
      },
    },
    engineLock: {
      engine: "Stockfish",
      version: "19",
      scope: "CLIENT",
      license: "GPL-3.0-or-later",
      binary: { sha256: "abc", bytes: 10 },
      network: { name: "nn.nnue", sha256: "def", bytes: 20 },
    },
  });
  try {
    const manifest = collectNotices({
      rootDir: dir,
      cargoMetadata: {
        packages: [
          { name: "ok-crate", version: "0.2.0", license: "AGPL-3.0-only" },
        ],
      },
    });
    assert.equal(manifest.validation.ok, false);
    const joined = manifest.validation.errors.join("\n");
    assert.match(joined, /unlicensed-pkg/);
    assert.match(joined, /ok-crate/);
    assert.match(joined, /engine Stockfish/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("collectNotices reports absent optional lock files without crashing", () => {
  const dir = writeFixtureRepo();
  try {
    const manifest = collectNotices({
      rootDir: dir,
      cargoMetadata: {
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(
      manifest.validation.ok,
      true,
      manifest.validation.errors.join("; "),
    );
    const byId = new Map(manifest.optionalArtifacts.map((a) => [a.id, a]));
    assert.equal(byId.get("tablebase")?.status, "ABSENT");
    assert.equal(byId.get("human-model")?.status, "ABSENT");
    assert.equal(manifest.summary.absentOptionalLocks, 2);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("checkNotices passes across different host Cargo subsets and rejects host-specific disallowed licenses", () => {
  const dir = writeFixtureRepo();
  writeFileSync(
    join(dir, "Cargo.lock"),
    [
      "version = 4",
      "",
      "[[package]]",
      'name = "fixture-api"',
      'version = "0.1.0"',
      "",
      "[[package]]",
      'name = "linux-only-crate"',
      'version = "0.1.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
      "[[package]]",
      'name = "macos-only-crate"',
      'version = "0.1.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
      "[[package]]",
      'name = "shared-crate"',
      'version = "0.2.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
    ].join("\n"),
  );
  try {
    // Generate notices on simulated macOS host (resolves shared + macos-only; linux-only is UNRESOLVED_OFFLINE)
    const macBuild = buildNotices({
      rootDir: dir,
      cargoMetadata: {
        mode: "offline-host-filtered",
        target: "aarch64-apple-darwin",
        note: "Cargo.lock omits SPDX license strings; licenses were resolved offline for available local-cache crates. Remaining crates are marked UNRESOLVED_OFFLINE until resolved in a full multi-target release environment.",
        packages: [
          { name: "shared-crate", version: "0.2.0", license: "MIT" },
          {
            name: "macos-only-crate",
            version: "0.1.0",
            license: "BSD-3-Clause",
          },
        ],
      },
    });
    assert.equal(macBuild.ok, true, macBuild.errors.join("; "));
    assert.equal(macBuild.manifest.cargo.resolution.target, null);

    // Check notices on simulated Linux host (resolves shared + linux-only; macos-only is UNRESOLVED_OFFLINE)
    const linuxCheckOk = checkNotices({
      rootDir: dir,
      cargoMetadata: {
        mode: "offline-host-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          { name: "shared-crate", version: "0.2.0", license: "MIT" },
          { name: "linux-only-crate", version: "0.1.0", license: "Apache-2.0" },
        ],
      },
    });
    assert.equal(linuxCheckOk.ok, true, linuxCheckOk.errors.join("; "));

    // Check notices FAILS on simulated Linux host if previously UNRESOLVED_OFFLINE crate has a disallowed license
    const linuxCheckBad = checkNotices({
      rootDir: dir,
      cargoMetadata: {
        mode: "offline-host-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          { name: "shared-crate", version: "0.2.0", license: "MIT" },
          {
            name: "linux-only-crate",
            version: "0.1.0",
            license: "GPL-3.0-only",
          },
        ],
      },
    });
    assert.equal(linuxCheckBad.ok, false);
    assert.match(linuxCheckBad.errors.join("\n"), /linux-only-crate/);
    assert.match(linuxCheckBad.errors.join("\n"), /GPL-3\.0-only/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("collectNotices rejects external font CDN URLs in @font-face", () => {
  const dir = writeFixtureRepo();
  writeFileSync(
    join(dir, "apps/web/src/styles/tokens.css"),
    [
      "@font-face {",
      '  font-family: "Remote Font";',
      '  src: url("https://fonts.gstatic.com/s/remote/v1/font.woff2") format("woff2");',
      "}",
      ":root {}",
      "",
    ].join("\n"),
  );
  try {
    const manifest = collectNotices({
      rootDir: dir,
      cargoMetadata: {
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(manifest.validation.ok, false);
    assert.match(manifest.validation.errors.join("\n"), /fonts\.gstatic\.com/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("strict target mode passes when target crates resolve and non-target crates stay unresolved, and fails on unresolved, missing, or disallowed target crates", () => {
  const dir = writeFixtureRepo();
  writeFileSync(
    join(dir, "Cargo.lock"),
    [
      "version = 4",
      "",
      "[[package]]",
      'name = "fixture-api"',
      'version = "0.1.0"',
      "",
      "[[package]]",
      'name = "linux-only-crate"',
      'version = "0.1.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
      "[[package]]",
      'name = "windows-only-crate"',
      'version = "0.1.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
      "[[package]]",
      'name = "shared-crate"',
      'version = "0.2.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
    ].join("\n"),
  );
  try {
    const baseBuild = buildNotices({
      rootDir: dir,
      cargoMetadata: {
        mode: "offline-host-filtered",
        packages: [{ name: "shared-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(baseBuild.ok, true, baseBuild.errors.join("; "));

    // PASS: all x86_64-unknown-linux-gnu graph crates resolved and allowlisted; windows-only stays UNRESOLVED_OFFLINE.
    const strictPass = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          {
            id: "path+file:///fixture/apps/api#fixture-api@0.1.0",
            name: "fixture-api",
            version: "0.1.0",
            source: null,
            license: null,
          },
          {
            id: "registry+https://github.com/rust-lang/crates.io-index#shared-crate@0.2.0",
            name: "shared-crate",
            version: "0.2.0",
            source: "registry+https://github.com/rust-lang/crates.io-index",
            license: "MIT",
          },
          {
            id: "registry+https://github.com/rust-lang/crates.io-index#linux-only-crate@0.1.0",
            name: "linux-only-crate",
            version: "0.1.0",
            source: "registry+https://github.com/rust-lang/crates.io-index",
            license: "Apache-2.0",
          },
        ],
        resolve: {
          nodes: [
            { id: "path+file:///fixture/apps/api#fixture-api@0.1.0" },
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#shared-crate@0.2.0",
            },
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#linux-only-crate@0.1.0",
            },
          ],
        },
      },
    });
    assert.equal(strictPass.ok, true, strictPass.errors.join("; "));

    // FAIL: target-graph crate is unresolved (missing from resolved packages).
    const strictUnresolved = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          {
            id: "registry+https://github.com/rust-lang/crates.io-index#shared-crate@0.2.0",
            name: "shared-crate",
            version: "0.2.0",
            source: "registry+https://github.com/rust-lang/crates.io-index",
            license: "MIT",
          },
        ],
        resolve: {
          nodes: [
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#shared-crate@0.2.0",
            },
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#linux-only-crate@0.1.0",
            },
          ],
        },
      },
    });
    assert.equal(strictUnresolved.ok, false);
    assert.match(
      strictUnresolved.errors.join("\n"),
      /linux-only-crate@0\.1\.0.*UNRESOLVED_OFFLINE/,
    );

    // FAIL: target-graph crate has disallowed license.
    const strictDisallowed = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        targetCrates: ["shared-crate@0.2.0", "linux-only-crate@0.1.0"],
        packages: [
          { name: "shared-crate", version: "0.2.0", license: "MIT" },
          {
            name: "linux-only-crate",
            version: "0.1.0",
            license: "GPL-3.0-only",
          },
        ],
      },
    });
    assert.equal(strictDisallowed.ok, false);
    assert.match(
      strictDisallowed.errors.join("\n"),
      /linux-only-crate@0\.1\.0.*DISALLOWED_LICENSE.*GPL-3\.0-only/,
    );

    // FAIL: target-graph crate has missing license.
    const strictMissing = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        targetCrates: ["shared-crate@0.2.0", "linux-only-crate@0.1.0"],
        packages: [
          { name: "shared-crate", version: "0.2.0", license: "MIT" },
          { name: "linux-only-crate", version: "0.1.0", license: null },
        ],
      },
    });
    assert.equal(strictMissing.ok, false);
    assert.match(
      strictMissing.errors.join("\n"),
      /linux-only-crate@0\.1\.0.*MISSING_LICENSE/,
    );

    // FAIL: missing resolved graph in strict mode never silently passes.
    const strictNoGraph = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [{ name: "shared-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(strictNoGraph.ok, false);
    assert.match(strictNoGraph.errors.join("\n"), /resolved target graph/);

    // FAIL: strict build mode does not mask unresolved target crate using stale notices.json cache.
    const strictStaleCache = buildNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        targetCrates: ["shared-crate@0.2.0", "linux-only-crate@0.1.0"],
        packages: [
          {
            name: "linux-only-crate",
            version: "0.1.0",
            license: "Apache-2.0",
          },
        ],
      },
    });
    assert.equal(strictStaleCache.ok, false);
    assert.match(
      strictStaleCache.errors.join("\n"),
      /shared-crate@0\.2\.0.*UNRESOLVED_OFFLINE/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("unrecorded self-hosted font license is non-fatal by default and fatal with failUnrecordedFonts", () => {
  const dir = writeFixtureRepo();
  mkdirSync(join(dir, "apps/web/public/fonts"), { recursive: true });
  writeFileSync(
    join(dir, "apps/web/public/fonts/sample.woff2"),
    Buffer.from("wOF2test"),
  );
  try {
    const defaultResult = collectNotices({
      rootDir: dir,
      cargoMetadata: {
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(defaultResult.validation.ok, true);
    assert.equal(defaultResult.summary.unrecordedFontLicenses, 1);

    const strictFontResult = collectNotices({
      rootDir: dir,
      failUnrecordedFonts: true,
      cargoMetadata: {
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(strictFontResult.validation.ok, false);
    assert.match(
      strictFontResult.validation.errors.join("\n"),
      /sample\.woff2.*LICENSE_UNRECORDED/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parseCargoPackageId supports PkgId 2.0 #<version> fallback and strict mode rejects unparseable or unmatched target crates", () => {
  assert.equal(
    parseCargoPackageId(
      "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.219",
    ),
    "serde@1.0.219",
  );
  assert.equal(
    parseCargoPackageId("path+file:///repo/crates/linux-only-crate#0.1.0"),
    "linux-only-crate@0.1.0",
  );
  assert.equal(
    parseCargoPackageId(
      "git+https://github.com/org/linux-only-crate.git?rev=deadbeef#0.1.0",
    ),
    "linux-only-crate@0.1.0",
  );
  assert.equal(
    parseCargoPackageId(
      "serde 1.0.219 (registry+https://github.com/rust-lang/crates.io-index)",
    ),
    "serde@1.0.219",
  );
  assert.equal(parseCargoPackageId("unparseable-node-id"), null);

  const dir = writeFixtureRepo();
  writeFileSync(
    join(dir, "Cargo.lock"),
    [
      "version = 4",
      "",
      "[[package]]",
      'name = "fixture-api"',
      'version = "0.1.0"',
      "",
      "[[package]]",
      'name = "linux-only-crate"',
      'version = "0.1.0"',
      'source = "git+https://github.com/org/linux-only-crate.git?rev=deadbeef"',
      "",
      "[[package]]",
      'name = "ok-crate"',
      'version = "0.2.0"',
      'source = "registry+https://github.com/rust-lang/crates.io-index"',
      "",
    ].join("\n"),
  );
  try {
    const baseBuild = buildNotices({
      rootDir: dir,
      cargoMetadata: {
        mode: "offline-host-filtered",
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(baseBuild.ok, true, baseBuild.errors.join("; "));

    // PkgId 2.0 #<version> resolves against Cargo.lock and triggers UNRESOLVED_OFFLINE when missing from metadata.packages.
    const pkgId2Unresolved = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          {
            id: "registry+https://github.com/rust-lang/crates.io-index#ok-crate@0.2.0",
            name: "ok-crate",
            version: "0.2.0",
            source: "registry+https://github.com/rust-lang/crates.io-index",
            license: "MIT",
          },
        ],
        resolve: {
          nodes: [
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#ok-crate@0.2.0",
            },
            {
              id: "git+https://github.com/org/linux-only-crate.git?rev=deadbeef#0.1.0",
            },
          ],
        },
      },
    });
    assert.equal(pkgId2Unresolved.ok, false);
    assert.match(
      pkgId2Unresolved.errors.join("\n"),
      /linux-only-crate@0\.1\.0.*UNRESOLVED_OFFLINE/,
    );

    // Unparseable resolve.nodes ID fails in strict mode.
    const badNodeId = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        packages: [
          {
            id: "registry+https://github.com/rust-lang/crates.io-index#ok-crate@0.2.0",
            name: "ok-crate",
            version: "0.2.0",
            source: "registry+https://github.com/rust-lang/crates.io-index",
            license: "MIT",
          },
        ],
        resolve: {
          nodes: [
            {
              id: "registry+https://github.com/rust-lang/crates.io-index#ok-crate@0.2.0",
            },
            { id: "not-a-valid-pkgid" },
          ],
        },
      },
    });
    assert.equal(badNodeId.ok, false);
    assert.match(
      badNodeId.errors.join("\n"),
      /unable to parse resolve\.nodes package id "not-a-valid-pkgid"/,
    );

    // Unmatched non-workspace crate in targetCrateSet fails in strict mode.
    const unmatchedTarget = checkNotices({
      rootDir: dir,
      strict: true,
      target: "x86_64-unknown-linux-gnu",
      cargoMetadata: {
        mode: "target-filtered",
        target: "x86_64-unknown-linux-gnu",
        targetCrates: ["ok-crate@0.2.0", "ghost-crate@9.9.9"],
        packages: [{ name: "ok-crate", version: "0.2.0", license: "MIT" }],
      },
    });
    assert.equal(unmatchedTarget.ok, false);
    assert.match(
      unmatchedTarget.errors.join("\n"),
      /ghost-crate@9\.9\.9.*not found in Cargo\.lock/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("parseCliArgs rejects invalid --target values and --strict without --check", () => {
  assert.throws(() => parseCliArgs(["--target=-foo"]), /valid target triple/);
  assert.throws(() => parseCliArgs(["--target="]), /valid target triple/);
  assert.throws(
    () => parseCliArgs(["--target", "-foo"]),
    /valid target triple/,
  );
  assert.throws(() => parseCliArgs(["--target"]), /valid target triple/);
  assert.throws(() => parseCliArgs(["--strict"]), /--strict requires --check/);
  assert.throws(
    () => parseCliArgs(["--strict", "--target=x86_64-unknown-linux-gnu"]),
    /--strict requires --check/,
  );

  const ok = parseCliArgs([
    "--check",
    "--strict",
    "--target=x86_64-unknown-linux-gnu",
  ]);
  assert.equal(ok.checkOnly, true);
  assert.equal(ok.strict, true);
  assert.equal(ok.target, "x86_64-unknown-linux-gnu");
});

test("checked-in NOTICES.md and apps/web/public/notices.json pass build-notices --check", () => {
  const out = execFileSync(
    process.execPath,
    [resolve("scripts/build-notices.mjs"), "--check"],
    { encoding: "utf8" },
  );
  assert.match(out, /Notices verified:/);
});
