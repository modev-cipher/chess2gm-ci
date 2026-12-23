import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, posix, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const NOTICES_MD_REL = "NOTICES.md";
const NOTICES_JSON_REL = "apps/web/public/notices.json";
const ENGINE_LOCK_REL = "apps/api/engine.lock.json";
const ENGINE_ARTIFACT_REL =
  "docs/execution/evidence/2026-11-19-engine/artifact.json";
const OPTIONAL_LOCKS = [
  {
    id: "tablebase",
    label: "Tablebase artifact",
    path: "apps/api/tablebase.lock.json",
  },
  {
    id: "human-model",
    label: "Human-policy model artifact",
    path: "apps/api/human-model.lock.json",
  },
];
const ASSETS_MD_REL = "apps/web/public/ASSETS.md";
const TOKENS_CSS_REL = "apps/web/src/styles/tokens.css";
const PUBLIC_FONTS_REL = "apps/web/public/fonts";
const FONT_EXT_RE = /\.(?:woff2|woff|ttf|otf)$/i;
const FONT_LICENSE_NAMES = ["OFL.txt", "LICENSE", "LICENSE.txt", "LICENSE.md"];
const DEFAULT_CARGO_FEATURES =
  "chess2gm-domain/wasm,chess2gm-domain/pgn,chess2gm-contracts/codegen";
const HOST_FILTERED_NOTE =
  "Cargo.lock omits SPDX license strings; licenses were resolved offline for available local-cache crates. Remaining crates are marked UNRESOLVED_OFFLINE until resolved in a full multi-target release environment.";
const HOST_TRIPLE_RE =
  /\b(?:aarch64|x86_64|i686|armv7|arm64|riscv64)-(?:apple-darwin|unknown-linux-[a-z0-9]+|pc-windows-[a-z0-9]+|linux-android[a-z0-9]*)\b/i;

export const ALLOWED_CLIENT_LICENSES = new Set([
  "MIT",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "Unicode-3.0",
  "Zlib",
  "CC0-1.0",
  "MPL-2.0",
  "Unlicense",
  "BSL-1.0",
  "0BSD",
  "CDLA-Permissive-2.0",
  "OFL-1.1",
]);

export const ALLOWED_SERVER_ENGINE_LICENSES = new Set(["GPL-3.0-or-later"]);

export const ALLOWED_CLIENT_EXCEPTIONS = new Set(["LLVM-exception"]);

const IDENT_RE = /^[A-Za-z0-9.\-+]+$/;
const SLASH_GROUP_RE = /[A-Za-z0-9.\-+]+(?:\s*\/\s*[A-Za-z0-9.\-+]+)+/g;

function toPosixRel(rootDir, absPath) {
  return relative(rootDir, absPath).split("\\").join("/");
}

function sha256AndBytes(absPath) {
  const buf = readFileSync(absPath);
  return {
    bytes: buf.length,
    sha256: createHash("sha256").update(buf).digest("hex"),
  };
}

function readJson(absPath) {
  return JSON.parse(readFileSync(absPath, "utf8"));
}

function normalizeLegacySlash(raw) {
  // Cargo manifests occasionally use historical `/` syntax (e.g. "MIT/Apache-2.0") to mean OR.
  const trimmed = raw.trim();
  let changed = false;
  const normalized = trimmed.replace(SLASH_GROUP_RE, (match) => {
    const parts = match.split(/\s*\/\s*/);
    if (parts.some((p) => p === "AND" || p === "OR" || p === "WITH")) {
      return match;
    }
    changed = true;
    const joined = parts.join(" OR ");
    return match === trimmed ? joined : `(${joined})`;
  });
  return { normalized, changed };
}

function tokenizeSpdx(expr) {
  const tokens = [];
  let i = 0;
  while (i < expr.length) {
    const ch = expr[i];
    if (/\s/.test(ch)) {
      i += 1;
      continue;
    }
    if (ch === "(" || ch === ")") {
      tokens.push({ type: ch, value: ch });
      i += 1;
      continue;
    }
    let j = i;
    while (j < expr.length && !/[\s()]/.test(expr[j])) {
      j += 1;
    }
    const word = expr.slice(i, j);
    if (!IDENT_RE.test(word)) {
      return { ok: false, error: `Invalid SPDX token "${word}"` };
    }
    if (word === "AND" || word === "OR" || word === "WITH") {
      tokens.push({ type: word, value: word });
    } else {
      tokens.push({ type: "IDENT", value: word });
    }
    i = j;
  }
  return { ok: true, tokens };
}

function parseSpdx(tokens) {
  let pos = 0;
  const peek = () => tokens[pos];
  const consume = () => tokens[pos++];

  function parseOr() {
    let left = parseAnd();
    while (peek()?.type === "OR") {
      consume();
      const right = parseAnd();
      left = { type: "OR", left, right };
    }
    return left;
  }

  function parseAnd() {
    let left = parseWith();
    while (peek()?.type === "AND") {
      consume();
      const right = parseWith();
      left = { type: "AND", left, right };
    }
    return left;
  }

  function parseWith() {
    const base = parsePrimary();
    if (peek()?.type === "WITH") {
      consume();
      const exc = consume();
      if (!exc || exc.type !== "IDENT") {
        throw new Error("Expected SPDX exception identifier after WITH");
      }
      if (base.type !== "IDENT") {
        throw new Error("WITH operator requires a single license identifier");
      }
      return { type: "WITH", base: base.value, exception: exc.value };
    }
    return base;
  }

  function parsePrimary() {
    const tok = peek();
    if (!tok) {
      throw new Error("Unexpected end of SPDX license expression");
    }
    if (tok.type === "IDENT") {
      consume();
      return { type: "IDENT", value: tok.value };
    }
    if (tok.type === "(") {
      consume();
      const inner = parseOr();
      const close = consume();
      if (!close || close.type !== ")") {
        throw new Error("Unmatched '(' in SPDX license expression");
      }
      return inner;
    }
    throw new Error(`Unexpected token "${tok.value}" in SPDX expression`);
  }

  const ast = parseOr();
  if (pos !== tokens.length) {
    throw new Error(
      `Unexpected trailing token "${tokens[pos].value}" in SPDX expression`,
    );
  }
  return ast;
}

function collectIdentifiers(node, out) {
  if (node.type === "IDENT") {
    out.push(node.value);
  } else if (node.type === "WITH") {
    out.push(`${node.base} WITH ${node.exception}`);
  } else {
    collectIdentifiers(node.left, out);
    collectIdentifiers(node.right, out);
  }
}

export function validateLicenseExpression(expression, options = {}) {
  const scope = options.scope ?? "client";
  const allowedSet =
    options.allowedLicenses ??
    (scope === "server-engine"
      ? new Set([...ALLOWED_CLIENT_LICENSES, ...ALLOWED_SERVER_ENGINE_LICENSES])
      : ALLOWED_CLIENT_LICENSES);
  const allowedExceptions =
    options.allowedExceptions ?? ALLOWED_CLIENT_EXCEPTIONS;

  if (typeof expression !== "string" || expression.trim().length === 0) {
    return {
      valid: false,
      allowed: false,
      expression: expression ?? null,
      normalized: null,
      normalizedFromLegacySlash: false,
      identifiers: [],
      reason: "Missing license expression",
    };
  }

  const { normalized, changed } = normalizeLegacySlash(expression);
  const lexed = tokenizeSpdx(normalized);
  if (!lexed.ok) {
    return {
      valid: false,
      allowed: false,
      expression,
      normalized,
      normalizedFromLegacySlash: changed,
      identifiers: [],
      reason: lexed.error,
    };
  }

  let ast;
  try {
    ast = parseSpdx(lexed.tokens);
  } catch (err) {
    return {
      valid: false,
      allowed: false,
      expression,
      normalized,
      normalizedFromLegacySlash: changed,
      identifiers: [],
      reason: err instanceof Error ? err.message : String(err),
    };
  }

  const identifiers = [];
  collectIdentifiers(ast, identifiers);

  const disallowed = [];
  function evaluate(node) {
    if (node.type === "IDENT") {
      const ok = allowedSet.has(node.value);
      if (!ok) disallowed.push(node.value);
      return ok;
    }
    if (node.type === "WITH") {
      const ok =
        allowedSet.has(node.base) && allowedExceptions.has(node.exception);
      if (!ok) disallowed.push(`${node.base} WITH ${node.exception}`);
      return ok;
    }
    if (node.type === "OR") {
      const leftOk = evaluate(node.left);
      const rightOk = evaluate(node.right);
      return leftOk || rightOk;
    }
    const leftOk = evaluate(node.left);
    const rightOk = evaluate(node.right);
    return leftOk && rightOk;
  }

  const allowed = evaluate(ast);
  const uniqueDisallowed = [...new Set(disallowed)];
  return {
    valid: true,
    allowed,
    expression,
    normalized,
    normalizedFromLegacySlash: changed,
    identifiers: [...new Set(identifiers)],
    reason: allowed
      ? null
      : `License expression "${expression}" is not permitted for ${scope} scope (disallowed: ${uniqueDisallowed.join(", ")})`,
  };
}

function collectNpmNotices(rootDir, errors) {
  const lockPath = join(rootDir, "package-lock.json");
  if (!existsSync(lockPath)) {
    errors.push("Missing package-lock.json");
    return { firstParty: [], dependencies: [] };
  }

  const lock = readJson(lockPath);
  const packages = lock.packages ?? {};
  const rootMeta = packages[""] ?? {};
  const declaredWorkspaces = new Set(rootMeta.workspaces ?? []);
  const firstParty = [];
  const dependencies = [];

  for (const [key, pkg] of Object.entries(packages)) {
    if (key === "" || pkg.link === true) continue;
    const isWorkspace = declaredWorkspaces.has(key);
    const name = pkg.name ?? key.replace(/^.*node_modules\//, "");
    const version = pkg.version ?? "unknown";
    if (isWorkspace) {
      firstParty.push({
        name,
        version,
        path: key,
        ecosystem: "npm",
        status: "FIRST_PARTY",
        license: pkg.license ?? null,
      });
      continue;
    }

    const license = typeof pkg.license === "string" ? pkg.license : null;
    const check = validateLicenseExpression(license, { scope: "client" });
    const status = check.allowed ? "ALLOWED" : "DISALLOWED";
    if (!check.allowed) {
      errors.push(`npm ${name}@${version} (${key}): ${check.reason}`);
    }
    dependencies.push({
      name,
      version,
      path: key,
      license,
      dev: Boolean(pkg.dev),
      optional: Boolean(pkg.optional),
      status,
      error: check.reason,
    });
  }

  firstParty.sort((a, b) => a.name.localeCompare(b.name));
  dependencies.sort(
    (a, b) =>
      a.name.localeCompare(b.name) ||
      a.version.localeCompare(b.version) ||
      a.path.localeCompare(b.path),
  );
  return { firstParty, dependencies };
}

function unescapeTomlString(raw) {
  return raw.replace(/\\(["\\nrt])/g, (_m, ch) => {
    if (ch === "n") return "\n";
    if (ch === "r") return "\r";
    if (ch === "t") return "\t";
    return ch;
  });
}

function parseCargoLock(text) {
  const blocks = text.split(/^\[\[package\]\]\s*$/m).slice(1);
  const packages = [];
  for (const block of blocks) {
    const nameMatch = block.match(/^name\s*=\s*"((?:\\.|[^"\\])*)"/m);
    const versionMatch = block.match(/^version\s*=\s*"((?:\\.|[^"\\])*)"/m);
    const sourceMatch = block.match(/^source\s*=\s*"((?:\\.|[^"\\])*)"/m);
    if (!nameMatch || !versionMatch) continue;
    packages.push({
      name: unescapeTomlString(nameMatch[1]),
      version: unescapeTomlString(versionMatch[1]),
      source: sourceMatch ? unescapeTomlString(sourceMatch[1]) : null,
    });
  }
  return packages;
}

function parseWorkspaceMembers(rootDir) {
  const manifestPath = join(rootDir, "Cargo.toml");
  if (!existsSync(manifestPath)) return new Set();
  const text = readFileSync(manifestPath, "utf8");
  const membersMatch = text.match(/^\s*members\s*=\s*\[([\s\S]*?)\]/m);
  if (!membersMatch) return new Set();
  const names = new Set();
  for (const match of membersMatch[1].matchAll(/"((?:\\.|[^"\\])*)"/g)) {
    const memberManifest = join(
      rootDir,
      unescapeTomlString(match[1]),
      "Cargo.toml",
    );
    if (!existsSync(memberManifest)) continue;
    const memberText = readFileSync(memberManifest, "utf8");
    const nameMatch = memberText.match(/^name\s*=\s*"((?:\\.|[^"\\])*)"/m);
    if (nameMatch) names.add(unescapeTomlString(nameMatch[1]));
  }
  return names;
}

function detectHostTarget() {
  try {
    const output = execFileSync("rustc", ["-vV"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
    const hostLine = output.match(/^host:\s*(\S+)\s*$/m);
    return hostLine ? hostLine[1] : null;
  } catch {
    return null;
  }
}

function cargoMetadataArgs(workspaceNames, target, offline) {
  const hasDefaultFeatureCrates =
    workspaceNames.has("chess2gm-domain") &&
    workspaceNames.has("chess2gm-contracts");
  const args = ["metadata", "--locked", "--format-version", "1"];
  if (offline) {
    args.push("--offline");
  }
  if (target) {
    args.push("--filter-platform", target);
  }
  if (hasDefaultFeatureCrates) {
    args.push("--features", DEFAULT_CARGO_FEATURES);
  }
  return args;
}

export function parseCargoPackageId(id) {
  if (typeof id !== "string") return null;
  const hashIdx = id.lastIndexOf("#");
  if (hashIdx !== -1) {
    const spec = id.slice(hashIdx + 1).trim();
    const atIdx = spec.lastIndexOf("@");
    if (atIdx !== -1) {
      const name = spec.slice(0, atIdx).trim();
      const version = spec.slice(atIdx + 1).trim();
      if (name && version) return `${name}@${version}`;
      return null;
    }
    if (spec && !/\s/.test(spec)) {
      const beforeQuery = id
        .slice(0, hashIdx)
        .split("?")[0]
        .replace(/\/+$/, "");
      const slashIdx = beforeQuery.lastIndexOf("/");
      if (slashIdx !== -1) {
        const rawName = beforeQuery.slice(slashIdx + 1).replace(/\.git$/, "");
        if (rawName && !rawName.includes(":")) {
          return `${rawName}@${spec}`;
        }
      }
    }
    return null;
  }
  const legacyMatch = id.match(/^(\S+)\s+(\S+)\s+\(/);
  if (legacyMatch) return `${legacyMatch[1]}@${legacyMatch[2]}`;
  return null;
}

function loadCargoMetadataForTarget(rootDir, workspaceNames, target) {
  const execOpts = {
    cwd: rootDir,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  };

  let lastError = null;
  for (const offline of [true, false]) {
    const args = cargoMetadataArgs(workspaceNames, target, offline);
    try {
      const parsed = JSON.parse(execFileSync("cargo", args, execOpts));
      return {
        mode: offline ? "offline-host-filtered" : "target-filtered",
        target,
        note: offline
          ? HOST_FILTERED_NOTE
          : "Cargo metadata resolved for the requested target platform.",
        packages: parsed.packages ?? [],
        resolve: parsed.resolve ?? null,
        failed: false,
        error: null,
      };
    } catch (err) {
      lastError =
        (err && typeof err === "object" && typeof err.stderr === "string"
          ? err.stderr.trim()
          : "") || (err instanceof Error ? err.message : String(err));
    }
  }

  return {
    mode: "cargo-lock-only",
    target,
    note: `Cargo metadata resolution failed for target ${target}.`,
    packages: [],
    resolve: null,
    failed: true,
    error: lastError,
  };
}

function loadCargoMetadataOffline(rootDir, workspaceNames) {
  const execOpts = {
    cwd: rootDir,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  };

  try {
    const raw = execFileSync(
      "cargo",
      ["metadata", "--locked", "--format-version", "1", "--offline"],
      execOpts,
    );
    return {
      mode: "offline-full",
      target: null,
      note: "All locked crates resolved from the offline Cargo cache.",
      packages: JSON.parse(raw).packages ?? [],
    };
  } catch {
    // Non-host platform crates (e.g. Android/Linux mobile targets) are often absent from a local cache.
  }

  const host = detectHostTarget();
  if (host) {
    const args = cargoMetadataArgs(workspaceNames, host, true);
    try {
      const raw = execFileSync("cargo", args, execOpts);
      return {
        mode: "offline-host-filtered",
        target: null,
        note: HOST_FILTERED_NOTE,
        packages: JSON.parse(raw).packages ?? [],
      };
    } catch {
      // Fall through to Cargo.lock-only fallback below.
    }
  }

  return {
    mode: "cargo-lock-only",
    target: null,
    note: "Cargo.lock omits SPDX license strings and offline cargo metadata was unavailable; third-party crate licenses are marked UNRESOLVED_OFFLINE.",
    packages: [],
  };
}

function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function cargoDepKey(dep) {
  return `${dep.name}@${dep.version}\0${dep.source ?? ""}`;
}

function readExistingCargoDependencies(rootDir) {
  const jsonPath = join(rootDir, NOTICES_JSON_REL);
  if (!existsSync(jsonPath)) return new Map();
  try {
    const parsed = JSON.parse(readFileSync(jsonPath, "utf8"));
    const deps = parsed?.cargo?.dependencies;
    if (!Array.isArray(deps)) return new Map();
    const byKey = new Map();
    for (const dep of deps) {
      if (
        isRecord(dep) &&
        typeof dep.name === "string" &&
        typeof dep.version === "string"
      ) {
        byKey.set(cargoDepKey(dep), dep);
      }
    }
    return byKey;
  } catch {
    return new Map();
  }
}

function collectCargoNotices(
  rootDir,
  errors,
  cargoMetadataOverride,
  existingCargoByKey = null,
  options = {},
) {
  const strict = Boolean(options.strict);
  const requestedTarget = options.target ?? null;
  const lockPath = join(rootDir, "Cargo.lock");
  if (!existsSync(lockPath)) {
    return {
      status: "ABSENT",
      resolution: {
        mode: "absent",
        target: null,
        resolvedCount: 0,
        unresolvedCount: 0,
        note: "Cargo.lock is not present.",
      },
      firstParty: [],
      dependencies: [],
    };
  }

  const lockPackages = parseCargoLock(readFileSync(lockPath, "utf8"));
  const workspaceNames = parseWorkspaceMembers(rootDir);
  let resolvedTarget = requestedTarget;
  let metadata;
  if (cargoMetadataOverride !== undefined) {
    resolvedTarget = requestedTarget ?? cargoMetadataOverride.target ?? null;
    metadata = {
      mode: cargoMetadataOverride.mode ?? "injected",
      target: null,
      note:
        cargoMetadataOverride.note ??
        "Cargo metadata supplied directly to collectNotices.",
      packages: cargoMetadataOverride.packages ?? [],
      resolve: cargoMetadataOverride.resolve ?? null,
      targetCrates: cargoMetadataOverride.targetCrates,
      failed: Boolean(cargoMetadataOverride.failed),
      error: cargoMetadataOverride.error ?? null,
    };
  } else if (strict) {
    resolvedTarget = requestedTarget ?? detectHostTarget();
    if (!resolvedTarget) {
      errors.push(
        "cargo strict mode could not determine a target triple; pass --target <triple>",
      );
      metadata = {
        mode: "cargo-lock-only",
        target: null,
        note: "Strict mode could not determine a target triple.",
        packages: [],
        resolve: null,
        failed: true,
        error: "missing target triple",
      };
    } else {
      metadata = loadCargoMetadataForTarget(
        rootDir,
        workspaceNames,
        resolvedTarget,
      );
    }
  } else {
    metadata = loadCargoMetadataOffline(rootDir, workspaceNames);
  }

  let targetCrateSet = null;
  if (strict) {
    const targetLabel = resolvedTarget ?? "unknown";
    if (metadata.failed) {
      if (resolvedTarget) {
        errors.push(
          `cargo target ${targetLabel}: UNRESOLVED_OFFLINE (cargo metadata failed: ${metadata.error ?? "unknown error"})`,
        );
      }
      targetCrateSet = new Set();
    } else if (Array.isArray(metadata.targetCrates)) {
      targetCrateSet = new Set(metadata.targetCrates);
    } else if (Array.isArray(metadata.resolve?.nodes)) {
      const pkgByNodeId = new Map();
      for (const pkg of metadata.packages) {
        if (typeof pkg.id === "string") {
          pkgByNodeId.set(pkg.id, pkg);
        }
      }
      targetCrateSet = new Set();
      for (const node of metadata.resolve.nodes) {
        const pkg = pkgByNodeId.get(node.id);
        if (pkg) {
          if (pkg.source !== null) {
            targetCrateSet.add(`${pkg.name}@${pkg.version}`);
          }
          continue;
        }
        const parsedId = parseCargoPackageId(node.id);
        if (parsedId) {
          targetCrateSet.add(parsedId);
        } else {
          errors.push(
            `cargo target ${targetLabel}: unable to parse resolve.nodes package id "${String(node.id)}"`,
          );
        }
      }
    } else {
      errors.push(
        `cargo target ${targetLabel}: strict mode requires a resolved target graph (resolve.nodes or targetCrates)`,
      );
      targetCrateSet = new Set();
    }
  }

  const metaById = new Map();
  for (const pkg of metadata.packages) {
    metaById.set(`${pkg.name}@${pkg.version}`, pkg);
  }

  const firstParty = [];
  const dependencies = [];
  const workspaceIds = new Set();
  const matchedTargetCrates = new Set();
  let resolvedCount = 0;
  let unresolvedCount = 0;

  for (const entry of lockPackages) {
    const isWorkspace = entry.source === null && workspaceNames.has(entry.name);
    const id = `${entry.name}@${entry.version}`;
    const meta = metaById.get(id);

    if (isWorkspace) {
      workspaceIds.add(id);
      firstParty.push({
        name: entry.name,
        version: entry.version,
        ecosystem: "cargo",
        status: "FIRST_PARTY",
        license: meta?.license ?? null,
      });
      continue;
    }

    if (targetCrateSet?.has(id)) {
      matchedTargetCrates.add(id);
    }

    if (!meta) {
      const prev = strict ? null : existingCargoByKey?.get(cargoDepKey(entry));
      if (
        prev &&
        prev.status === "ALLOWED" &&
        typeof prev.license === "string"
      ) {
        const prevCheck = validateLicenseExpression(prev.license, {
          scope: "client",
        });
        if (prevCheck.allowed) {
          resolvedCount += 1;
          dependencies.push({
            name: entry.name,
            version: entry.version,
            source: entry.source,
            license: prev.license,
            normalizedLicense: prevCheck.normalizedFromLegacySlash
              ? prevCheck.normalized
              : null,
            repository:
              typeof prev.repository === "string" ? prev.repository : null,
            status: "ALLOWED",
            error: null,
          });
          continue;
        }
      }
      unresolvedCount += 1;
      if (strict && targetCrateSet?.has(id)) {
        errors.push(
          `cargo ${entry.name}@${entry.version} (target ${resolvedTarget ?? "unknown"}): UNRESOLVED_OFFLINE`,
        );
      }
      dependencies.push({
        name: entry.name,
        version: entry.version,
        source: entry.source,
        license: null,
        normalizedLicense: null,
        repository: null,
        status: "UNRESOLVED_OFFLINE",
        error: null,
      });
      continue;
    }

    resolvedCount += 1;
    const license = typeof meta.license === "string" ? meta.license : null;
    const check = validateLicenseExpression(license, { scope: "client" });
    const status = check.allowed ? "ALLOWED" : "DISALLOWED";
    if (!check.allowed) {
      const tag =
        license === null || license.trim().length === 0
          ? "MISSING_LICENSE"
          : "DISALLOWED_LICENSE";
      errors.push(
        strict
          ? `cargo ${entry.name}@${entry.version} (target ${resolvedTarget ?? "unknown"}): [${tag}] ${check.reason}`
          : `cargo ${entry.name}@${entry.version}: ${check.reason}`,
      );
    }
    dependencies.push({
      name: entry.name,
      version: entry.version,
      source: entry.source,
      license,
      normalizedLicense: check.normalizedFromLegacySlash
        ? check.normalized
        : null,
      repository: typeof meta.repository === "string" ? meta.repository : null,
      status,
      error: check.reason,
    });
  }

  if (strict && targetCrateSet) {
    for (const targetId of targetCrateSet) {
      if (matchedTargetCrates.has(targetId) || workspaceIds.has(targetId)) {
        continue;
      }
      errors.push(
        `cargo target ${resolvedTarget ?? "unknown"}: resolved target crate ${targetId} was not found in Cargo.lock`,
      );
    }
  }

  firstParty.sort((a, b) => a.name.localeCompare(b.name));
  dependencies.sort(
    (a, b) =>
      a.name.localeCompare(b.name) || a.version.localeCompare(b.version),
  );

  return {
    status: unresolvedCount > 0 ? "PARTIAL" : "COMPLETE",
    resolution: {
      mode: metadata.mode,
      target: null,
      resolvedCount,
      unresolvedCount,
      note: metadata.note,
    },
    firstParty,
    dependencies,
  };
}

function collectEngineNotice(rootDir, errors) {
  const lockPath = join(rootDir, ENGINE_LOCK_REL);
  if (!existsSync(lockPath)) {
    return {
      id: "engine",
      label: "Chess engine artifact",
      path: ENGINE_LOCK_REL,
      status: "ABSENT",
      scope: "SERVER_ONLY",
      license: null,
      sourceOffer: null,
      note: "Engine lock file is not present.",
    };
  }

  const lock = readJson(lockPath);
  const artifactPath = join(rootDir, ENGINE_ARTIFACT_REL);
  const artifact = existsSync(artifactPath) ? readJson(artifactPath) : null;

  if (artifact) {
    if (
      artifact.binary?.sha256 &&
      lock.binary?.sha256 &&
      artifact.binary.sha256 !== lock.binary.sha256
    ) {
      errors.push(
        `Engine binary SHA-256 mismatch between ${ENGINE_LOCK_REL} (${lock.binary.sha256}) and ${ENGINE_ARTIFACT_REL} (${artifact.binary.sha256})`,
      );
    }
    if (
      artifact.network?.sha256 &&
      lock.network?.sha256 &&
      artifact.network.sha256 !== lock.network.sha256
    ) {
      errors.push(
        `Engine network SHA-256 mismatch between ${ENGINE_LOCK_REL} (${lock.network.sha256}) and ${ENGINE_ARTIFACT_REL} (${artifact.network.sha256})`,
      );
    }
  }

  const rawLockLicense =
    typeof lock.license === "string"
      ? lock.license
      : typeof lock.license?.spdx === "string"
        ? lock.license.spdx
        : null;
  const spdx =
    rawLockLicense ??
    (typeof artifact?.license?.spdx === "string"
      ? artifact.license.spdx
      : null);
  const engineScope = lock.scope ?? artifact?.scope ?? "SERVER_ONLY";
  const check = validateLicenseExpression(spdx, {
    scope: engineScope === "SERVER_ONLY" ? "server-engine" : "client",
  });
  if (!check.allowed) {
    errors.push(`engine ${lock.engine ?? "unknown"}: ${check.reason}`);
  }

  return {
    id: "engine",
    label: `${lock.engine ?? "Engine"} ${lock.version ?? ""}`.trim(),
    path: ENGINE_LOCK_REL,
    evidencePath: artifact ? ENGINE_ARTIFACT_REL : null,
    status: check.allowed ? "ALLOWED" : "DISALLOWED",
    scope: engineScope,
    engine: lock.engine ?? null,
    version: lock.version ?? null,
    target: lock.target ?? null,
    release: artifact?.release ?? null,
    sourceCommit: artifact?.sourceCommit ?? null,
    binary: {
      name: artifact?.binary?.name ?? null,
      sha256: lock.binary?.sha256 ?? null,
      bytes: lock.binary?.bytes ?? null,
    },
    network: {
      name: lock.network?.name ?? null,
      sha256: lock.network?.sha256 ?? null,
      bytes: lock.network?.bytes ?? null,
    },
    license: spdx,
    noticeUrl: artifact?.license?.notice ?? null,
    sourceUrl: artifact?.license?.source ?? null,
    sourceOffer: artifact?.license?.sourceOffer ?? null,
    error: check.reason,
  };
}

function collectOptionalLocks(rootDir, errors) {
  return OPTIONAL_LOCKS.map((spec) => {
    const absPath = join(rootDir, spec.path);
    if (!existsSync(absPath)) {
      return {
        id: spec.id,
        label: spec.label,
        path: spec.path,
        status: "ABSENT",
        license: null,
        note: "Lock file is not present in this repository yet.",
      };
    }

    const data = readJson(absPath);
    const spdx =
      typeof data.license === "string"
        ? data.license
        : typeof data.license?.spdx === "string"
          ? data.license.spdx
          : null;
    const scope = data.scope === "SERVER_ONLY" ? "server-engine" : "client";
    const check = validateLicenseExpression(spdx, { scope });
    if (!check.allowed) {
      errors.push(`${spec.id} (${spec.path}): ${check.reason}`);
    }
    return {
      id: spec.id,
      label: spec.label,
      path: spec.path,
      status: check.allowed ? "ALLOWED" : "DISALLOWED",
      license: spdx,
      scope: data.scope ?? "UNSPECIFIED",
      error: check.reason,
      note: null,
    };
  });
}

function walkFiles(dirAbs) {
  if (!existsSync(dirAbs)) return [];
  const results = [];
  for (const entry of readdirSync(dirAbs, { withFileTypes: true })) {
    const full = join(dirAbs, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkFiles(full));
    } else {
      results.push(full);
    }
  }
  return results;
}

function collectPublicAssets(rootDir, errors) {
  const assetsMdPath = join(rootDir, ASSETS_MD_REL);
  if (!existsSync(assetsMdPath)) {
    return {
      source: ASSETS_MD_REL,
      status: "ABSENT",
      items: [],
    };
  }

  const md = readFileSync(assetsMdPath, "utf8");
  const declared = new Map();
  for (const line of md.split("\n")) {
    const match = line.match(
      /^\|\s*`([^`]+)`\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|\s*$/,
    );
    if (!match) continue;
    declared.set(match[1], {
      origin: match[2].trim(),
      license: match[3].trim(),
    });
  }

  const publicDir = join(rootDir, "apps/web/public");
  const diskSvgs = [
    ...walkFiles(join(publicDir, "boards")),
    ...walkFiles(join(publicDir, "pieces")),
  ]
    .filter((f) => f.endsWith(".svg"))
    .map((f) => relative(publicDir, f).split("\\").join("/"))
    .sort();

  const diskSet = new Set(diskSvgs);
  for (const file of diskSvgs) {
    if (!declared.has(file)) {
      errors.push(
        `Asset apps/web/public/${file} is not listed in ${ASSETS_MD_REL}`,
      );
    }
  }
  for (const file of declared.keys()) {
    if (!diskSet.has(file)) {
      errors.push(
        `Asset ${file} listed in ${ASSETS_MD_REL} is missing from apps/web/public/`,
      );
    }
  }

  const items = [...declared.entries()]
    .filter(([file]) => diskSet.has(file))
    .map(([file, meta]) => {
      const absPath = join(publicDir, file);
      const { bytes, sha256 } = sha256AndBytes(absPath);
      const category = file.startsWith("boards/") ? "board" : "piece";
      return {
        path: `apps/web/public/${file}`,
        publicPath: `/${file}`,
        category,
        origin: meta.origin,
        license: meta.license,
        status: "ORIGINAL_FIRST_PARTY",
        bytes,
        sha256,
      };
    })
    .sort((a, b) => a.path.localeCompare(b.path));

  return {
    source: ASSETS_MD_REL,
    status: "COMPLETE",
    items,
  };
}

function findSiblingFontLicense(fontAbsPath) {
  const dir = dirname(fontAbsPath);
  for (const candidate of FONT_LICENSE_NAMES) {
    const abs = join(dir, candidate);
    if (existsSync(abs)) {
      return abs;
    }
  }
  return null;
}

/** The name of a licence we can recognise from its own words, and who holds the copyright. */
function readFontLicense(licenseAbs) {
  if (!licenseAbs) return { license: null, copyright: null };
  const text = readFileSync(licenseAbs, "utf8");
  return {
    license: text.includes("SIL Open Font License, Version 1.1")
      ? "OFL-1.1"
      : null,
    copyright:
      text.match(/^(?:Copyright .*?\)|\(C\).*|©.*|Copyright .*)/m)?.[0] ?? null,
  };
}

function collectFonts(rootDir, errors) {
  const byPath = new Map();
  const publicFontsAbs = join(rootDir, PUBLIC_FONTS_REL);
  for (const absPath of walkFiles(publicFontsAbs)) {
    if (!FONT_EXT_RE.test(absPath)) continue;
    const relPath = toPosixRel(rootDir, absPath);
    const { bytes, sha256 } = sha256AndBytes(absPath);
    const licenseAbs = findSiblingFontLicense(absPath);
    byPath.set(relPath, {
      family: relPath.split("/").pop() ?? relPath,
      path: relPath,
      declaredIn: PUBLIC_FONTS_REL,
      format: relPath.split(".").pop()?.toLowerCase() ?? null,
      weight: null,
      bytes,
      sha256,
      licenseFile: licenseAbs ? toPosixRel(rootDir, licenseAbs) : null,
      ...readFontLicense(licenseAbs),
      status: licenseAbs ? "LICENSE_FILE_PRESENT" : "LICENSE_UNRECORDED",
      note: licenseAbs
        ? "Its license file ships with the web app and is linked from the About page."
        : "No bundled license file is present alongside this self-hosted font; confirm and commit the upstream font license text before distribution (tracked under OQ-01).",
    });
  }

  const tokensAbs = join(rootDir, TOKENS_CSS_REL);
  if (existsSync(tokensAbs)) {
    const css = readFileSync(tokensAbs, "utf8").replace(
      /\/\*[\s\S]*?\*\//g,
      "",
    );
    const tokensDir = dirname(tokensAbs);
    for (const block of css.matchAll(/@font-face\s*\{([\s\S]*?)\}/g)) {
      const body = block[1];
      const familyMatch = body.match(/font-family\s*:\s*["']?([^"';]+)["']?/i);
      const weightMatch = body.match(/font-weight\s*:\s*([^;]+);/i);
      for (const srcMatch of body.matchAll(
        /url\(\s*["']?([^"')]+)["']?\s*\)(?:\s*format\(\s*["']?([^"')]+)["']?\s*\))?/gi,
      )) {
        const rawUrl = srcMatch[1].trim();
        if (/^(?:https?:|\/\/)/i.test(rawUrl)) {
          errors.push(
            `External font URL "${rawUrl}" in ${TOKENS_CSS_REL} is not allowed; fonts must be self-hosted.`,
          );
          continue;
        }
        if (/^data:/i.test(rawUrl)) continue;
        const fontAbs = rawUrl.startsWith("/")
          ? join(rootDir, "apps/web/public", rawUrl.slice(1))
          : resolve(tokensDir, rawUrl);
        const relPath = existsSync(fontAbs)
          ? toPosixRel(rootDir, fontAbs)
          : posix.normalize(rawUrl);
        if (!existsSync(fontAbs)) {
          byPath.set(relPath, {
            family: familyMatch ? familyMatch[1].trim() : relPath,
            path: relPath,
            declaredIn: TOKENS_CSS_REL,
            format: srcMatch[2]?.trim() ?? null,
            weight: weightMatch ? weightMatch[1].trim() : null,
            bytes: null,
            sha256: null,
            licenseFile: null,
            license: null,
            copyright: null,
            status: "MISSING_FILE",
            note: "Declared in @font-face but file was not found.",
          });
          continue;
        }
        const { bytes, sha256 } = sha256AndBytes(fontAbs);
        const licenseAbs = findSiblingFontLicense(fontAbs);
        byPath.set(relPath, {
          family: familyMatch ? familyMatch[1].trim() : relPath,
          path: relPath,
          declaredIn: TOKENS_CSS_REL,
          format:
            srcMatch[2]?.trim() ??
            relPath.split(".").pop()?.toLowerCase() ??
            null,
          weight: weightMatch ? weightMatch[1].trim() : null,
          bytes,
          sha256,
          licenseFile: licenseAbs ? toPosixRel(rootDir, licenseAbs) : null,
          ...readFontLicense(licenseAbs),
          status: licenseAbs ? "LICENSE_FILE_PRESENT" : "LICENSE_UNRECORDED",
          note: licenseAbs
            ? "Its license file ships with the web app and is linked from the About page."
            : "No bundled license file is present alongside this self-hosted font; confirm and commit the upstream font license text before distribution (tracked under OQ-01).",
        });
      }
    }
  }

  return [...byPath.values()].sort((a, b) => a.path.localeCompare(b.path));
}

export function collectNotices(options = {}) {
  const rootDir = options.rootDir ? resolve(options.rootDir) : DEFAULT_ROOT;
  const errors = [];
  const existingCargoByKey = options.preserveExistingCargo
    ? readExistingCargoDependencies(rootDir)
    : null;

  const npm = collectNpmNotices(rootDir, errors);
  const cargo = collectCargoNotices(
    rootDir,
    errors,
    options.cargoMetadata,
    existingCargoByKey,
    { strict: options.strict, target: options.target },
  );
  const engine = collectEngineNotice(rootDir, errors);
  const optionalArtifacts = collectOptionalLocks(rootDir, errors);
  const assets = collectPublicAssets(rootDir, errors);
  const fonts = collectFonts(rootDir, errors);
  if (options.failUnrecordedFonts) {
    for (const font of fonts) {
      if (font.status === "LICENSE_UNRECORDED") {
        errors.push(
          `font ${font.path}: LICENSE_UNRECORDED (commit the upstream font license file before release; tracked under OQ-01)`,
        );
      }
    }
  }

  return {
    schemaVersion: 1,
    disclaimer:
      "Generated inventory sourced from lock files and apps/web/public/ASSETS.md. This output is factual metadata only and is not legal advice or legal clearance.",
    policy: {
      clientAllowedSpdx: [...ALLOWED_CLIENT_LICENSES].sort(),
      serverEngineAllowedSpdx: [...ALLOWED_SERVER_ENGINE_LICENSES].sort(),
    },
    summary: {
      npmDependencies: npm.dependencies.length,
      npmRuntimeDependencies: npm.dependencies.filter((d) => !d.dev).length,
      npmDevDependencies: npm.dependencies.filter((d) => d.dev).length,
      npmWorkspaces: npm.firstParty.length,
      cargoDependencies: cargo.dependencies.length,
      cargoResolvedDependencies: cargo.resolution.resolvedCount,
      cargoUnresolvedOfflineDependencies: cargo.resolution.unresolvedCount,
      cargoWorkspaces: cargo.firstParty.length,
      engineStatus: engine.status,
      absentOptionalLocks: optionalArtifacts.filter(
        (a) => a.status === "ABSENT",
      ).length,
      originalAssets: assets.items.length,
      selfHostedFonts: fonts.length,
      unrecordedFontLicenses: fonts.filter(
        (f) => f.status === "LICENSE_UNRECORDED",
      ).length,
    },
    engine,
    optionalArtifacts,
    assets,
    fonts: {
      items: fonts,
      systemFallbackNote:
        "Fallback font names in CSS stacks (--serif, --sans, --mono) are resolved from the viewer's operating system and are not bundled in the repository.",
    },
    firstParty: {
      npmWorkspaces: npm.firstParty,
      cargoWorkspaces: cargo.firstParty,
    },
    npm: npm.dependencies,
    cargo: {
      status: cargo.status,
      resolution: cargo.resolution,
      dependencies: cargo.dependencies,
    },
    validation: {
      ok: errors.length === 0,
      errors,
    },
  };
}

function escapeMdCell(value) {
  if (value === null || value === undefined || value === "") return "—";
  return String(value).replace(/\|/g, "\\|").replace(/\n/g, " ");
}

export function renderNoticesMarkdown(manifest) {
  const lines = [
    "# Third-Party Software, Engine, and Asset Notices",
    "",
    `> ${manifest.disclaimer}`,
    "",
    "Generated by `scripts/build-notices.mjs`. Do not edit by hand; run `npm run build:notices` to regenerate and `npm run check:notices` to verify.",
    "",
    "## Summary",
    "",
    "| Category | Count / Status |",
    "| --- | --- |",
    `| npm third-party packages | ${manifest.summary.npmDependencies} (${manifest.summary.npmRuntimeDependencies} runtime, ${manifest.summary.npmDevDependencies} dev) |`,
    `| Cargo locked crates | ${manifest.summary.cargoDependencies} (${manifest.summary.cargoResolvedDependencies} resolved offline, ${manifest.summary.cargoUnresolvedOfflineDependencies} unresolved offline) |`,
    `| First-party workspace packages | ${manifest.summary.npmWorkspaces} npm, ${manifest.summary.cargoWorkspaces} Cargo |`,
    `| Engine artifact | ${manifest.engine.label} (${manifest.engine.scope}, ${manifest.engine.status}) |`,
    `| Optional lock files absent | ${manifest.summary.absentOptionalLocks} |`,
    `| Original board & piece SVG assets | ${manifest.summary.originalAssets} |`,
    `| Self-hosted fonts | ${manifest.summary.selfHostedFonts} (${manifest.summary.unrecordedFontLicenses} without bundled license file) |`,
    "",
    "## Chess Engine (Server-Only)",
    "",
  ];

  if (manifest.engine.status === "ABSENT") {
    lines.push(`Lock file \`${manifest.engine.path}\` is **ABSENT**.`, "");
  } else {
    lines.push(
      `- **Artifact:** ${manifest.engine.label}`,
      `- **Scope:** \`${manifest.engine.scope}\` (not bundled in web or mobile client artifacts)`,
      `- **License:** \`${manifest.engine.license ?? "MISSING"}\` (permitted strictly for the server-only engine artifact)`,
      `- **Target:** \`${manifest.engine.target ?? "—"}\``,
      `- **Binary SHA-256:** \`${manifest.engine.binary.sha256 ?? "—"}\` (${manifest.engine.binary.bytes ?? "—"} bytes)`,
      `- **Network:** \`${manifest.engine.network.name ?? "—"}\` — SHA-256 \`${manifest.engine.network.sha256 ?? "—"}\` (${manifest.engine.network.bytes ?? "—"} bytes)`,
    );
    if (manifest.engine.sourceCommit) {
      lines.push(`- **Source commit:** \`${manifest.engine.sourceCommit}\``);
    }
    if (manifest.engine.release) {
      lines.push(`- **Release:** ${manifest.engine.release}`);
    }
    if (manifest.engine.noticeUrl) {
      lines.push(`- **Upstream license notice:** ${manifest.engine.noticeUrl}`);
    }
    if (manifest.engine.sourceUrl) {
      lines.push(
        `- **Corresponding source tree:** ${manifest.engine.sourceUrl}`,
      );
    }
    if (manifest.engine.sourceOffer) {
      lines.push(
        "",
        `**Corresponding-source offer:** ${manifest.engine.sourceOffer}`,
      );
    }
    lines.push("");
  }

  lines.push(
    "## Optional Artifacts",
    "",
    "| Artifact | Lock File | Status | License / Note |",
    "| --- | --- | --- | --- |",
  );
  for (const item of manifest.optionalArtifacts) {
    lines.push(
      `| ${escapeMdCell(item.label)} | \`${item.path}\` | ${item.status} | ${escapeMdCell(item.license ?? item.note)} |`,
    );
  }

  lines.push(
    "",
    "## Self-Hosted Fonts",
    "",
    "| Family | Path | Declared In | Bytes | SHA-256 | License Status |",
    "| --- | --- | --- | --- | --- | --- |",
  );
  for (const font of manifest.fonts.items) {
    lines.push(
      `| ${escapeMdCell(font.family)} | \`${font.path}\` | \`${font.declaredIn}\` | ${escapeMdCell(font.bytes)} | \`${font.sha256 ?? "—"}\` | ${font.status} |`,
    );
  }
  lines.push("", manifest.fonts.systemFallbackNote, "");
  for (const font of manifest.fonts.items) {
    if (font.note) {
      lines.push(`- \`${font.path}\`: ${font.note}`);
    }
  }

  lines.push(
    "",
    `## Original Board & Piece Assets (${manifest.assets.items.length})`,
    "",
    `Source inventory: \`${manifest.assets.source}\`.`,
    "",
    "| File | Category | Origin | License | Bytes | SHA-256 |",
    "| --- | --- | --- | --- | --- | --- |",
  );
  for (const asset of manifest.assets.items) {
    lines.push(
      `| \`${asset.publicPath}\` | ${asset.category} | ${escapeMdCell(asset.origin)} | ${escapeMdCell(asset.license)} | ${asset.bytes} | \`${asset.sha256}\` |`,
    );
  }

  lines.push(
    "",
    `## First-Party Workspace Packages (${manifest.firstParty.npmWorkspaces.length} npm, ${manifest.firstParty.cargoWorkspaces.length} Cargo)`,
    "",
    "| Ecosystem | Package | Version | Status |",
    "| --- | --- | --- | --- |",
  );
  for (const pkg of [
    ...manifest.firstParty.npmWorkspaces,
    ...manifest.firstParty.cargoWorkspaces,
  ]) {
    lines.push(
      `| ${pkg.ecosystem} | \`${pkg.name}\` | ${pkg.version} | ${pkg.status} |`,
    );
  }

  lines.push(
    "",
    `## Third-Party npm Dependencies (${manifest.npm.length})`,
    "",
    "| Package | Version | Scope | License |",
    "| --- | --- | --- | --- |",
  );
  for (const dep of manifest.npm) {
    lines.push(
      `| \`${dep.name}\` | ${dep.version} | ${dep.dev ? "dev" : "runtime"} | \`${dep.license ?? "MISSING"}\` |`,
    );
  }

  lines.push(
    "",
    `## Third-Party Cargo Crates (${manifest.cargo.dependencies.length})`,
    "",
    `Resolution mode: \`${manifest.cargo.resolution.mode}\` (${manifest.cargo.resolution.resolvedCount} resolved, ${manifest.cargo.resolution.unresolvedCount} unresolved offline).`,
    "",
    manifest.cargo.resolution.note,
    "",
    "| Crate | Version | License | Status |",
    "| --- | --- | --- | --- |",
  );
  for (const dep of manifest.cargo.dependencies) {
    lines.push(
      `| \`${dep.name}\` | ${dep.version} | ${dep.license ? `\`${dep.license}\`` : "—"} | ${dep.status} |`,
    );
  }
  lines.push("");

  return lines.join("\n");
}

function jsonEqual(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

const DETERMINISTIC_SECTIONS = [
  "schemaVersion",
  "disclaimer",
  "policy",
  "engine",
  "optionalArtifacts",
  "assets",
  "fonts",
  "npm",
];

const DETERMINISTIC_SUMMARY_KEYS = [
  "npmDependencies",
  "npmRuntimeDependencies",
  "npmDevDependencies",
  "npmWorkspaces",
  "cargoDependencies",
  "cargoWorkspaces",
  "engineStatus",
  "absentOptionalLocks",
  "originalAssets",
  "selfHostedFonts",
  "unrecordedFontLicenses",
];

const ALLOWED_RESOLUTION_MODES = new Set([
  "offline-full",
  "offline-host-filtered",
  "target-filtered",
  "cargo-lock-only",
  "absent",
  "injected",
]);

export function checkNotices(options = {}) {
  const rootDir = options.rootDir ? resolve(options.rootDir) : DEFAULT_ROOT;
  const manifest = collectNotices({
    rootDir,
    cargoMetadata: options.cargoMetadata,
    strict: options.strict,
    target: options.target,
    failUnrecordedFonts: options.failUnrecordedFonts,
  });

  if (!manifest.validation.ok) {
    return {
      ok: false,
      mode: "check",
      manifest,
      errors: manifest.validation.errors,
    };
  }

  const mdPath = join(rootDir, NOTICES_MD_REL);
  const jsonPath = join(rootDir, NOTICES_JSON_REL);
  const errors = [];

  if (!existsSync(mdPath)) {
    errors.push(`${NOTICES_MD_REL} is missing; run npm run build:notices`);
  }
  if (!existsSync(jsonPath)) {
    errors.push(`${NOTICES_JSON_REL} is missing; run npm run build:notices`);
  }
  if (errors.length > 0) {
    return { ok: false, mode: "check", manifest, errors };
  }

  const rawJsonText = readFileSync(jsonPath, "utf8");
  const rawMdText = readFileSync(mdPath, "utf8");

  let checkedIn;
  try {
    checkedIn = JSON.parse(rawJsonText);
  } catch {
    return {
      ok: false,
      mode: "check",
      manifest,
      errors: [
        `${NOTICES_JSON_REL} is invalid JSON; run npm run build:notices`,
      ],
    };
  }
  if (!isRecord(checkedIn)) {
    return {
      ok: false,
      mode: "check",
      manifest,
      errors: [
        `${NOTICES_JSON_REL} must be a JSON object; run npm run build:notices`,
      ],
    };
  }

  if (rawJsonText !== `${JSON.stringify(checkedIn, null, 2)}\n`) {
    errors.push(
      `${NOTICES_JSON_REL} formatting is out of date; run npm run build:notices`,
    );
  }

  for (const key of DETERMINISTIC_SECTIONS) {
    if (!jsonEqual(checkedIn[key], manifest[key])) {
      errors.push(
        `${NOTICES_JSON_REL} section "${key}" is out of date; run npm run build:notices`,
      );
    }
  }

  if (!isRecord(checkedIn.firstParty)) {
    errors.push(
      `${NOTICES_JSON_REL} section "firstParty" is missing or invalid; run npm run build:notices`,
    );
  } else {
    if (
      !jsonEqual(
        checkedIn.firstParty.npmWorkspaces,
        manifest.firstParty.npmWorkspaces,
      )
    ) {
      errors.push(
        `${NOTICES_JSON_REL} firstParty.npmWorkspaces is out of date; run npm run build:notices`,
      );
    }
    const checkedCargoWs = checkedIn.firstParty.cargoWorkspaces;
    const expectedCargoWs = manifest.firstParty.cargoWorkspaces;
    if (
      !Array.isArray(checkedCargoWs) ||
      checkedCargoWs.length !== expectedCargoWs.length
    ) {
      errors.push(
        `${NOTICES_JSON_REL} firstParty.cargoWorkspaces is out of date; run npm run build:notices`,
      );
    } else {
      for (let i = 0; i < expectedCargoWs.length; i += 1) {
        const actual = checkedCargoWs[i];
        const expected = expectedCargoWs[i];
        const baseMatch =
          isRecord(actual) &&
          actual.name === expected.name &&
          actual.version === expected.version &&
          actual.ecosystem === expected.ecosystem &&
          actual.status === expected.status;
        const licenseMatch =
          manifest.cargo.resolution.mode === "cargo-lock-only"
            ? isRecord(actual) &&
              (actual.license === null || typeof actual.license === "string")
            : isRecord(actual) && actual.license === expected.license;
        if (!baseMatch || !licenseMatch) {
          errors.push(
            `${NOTICES_JSON_REL} firstParty.cargoWorkspaces entry ${i} is out of date; run npm run build:notices`,
          );
          break;
        }
      }
    }
  }

  if (!jsonEqual(checkedIn.validation, { ok: true, errors: [] })) {
    errors.push(
      `${NOTICES_JSON_REL} validation section is not clean ({ ok: true, errors: [] })`,
    );
  }

  let resolvedCount = 0;
  let unresolvedCount = 0;
  let cargoInventoryValid = false;

  if (
    !isRecord(checkedIn.cargo) ||
    !isRecord(checkedIn.cargo.resolution) ||
    !Array.isArray(checkedIn.cargo.dependencies)
  ) {
    errors.push(
      `${NOTICES_JSON_REL} section "cargo" is missing or invalid; run npm run build:notices`,
    );
  } else {
    const res = checkedIn.cargo.resolution;
    if (res.target !== null) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.target must be null (host-neutral); run npm run build:notices`,
      );
    }
    if (typeof res.note !== "string" || res.note.trim().length === 0) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.note must be a non-empty string`,
      );
    } else if (HOST_TRIPLE_RE.test(res.note)) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.note must not embed a host target triple; run npm run build:notices`,
      );
    }
    if (!ALLOWED_RESOLUTION_MODES.has(res.mode)) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.mode "${String(res.mode)}" is invalid`,
      );
    }

    const expectedKeys = manifest.cargo.dependencies.map(cargoDepKey);
    const actualKeys = checkedIn.cargo.dependencies.map((dep) =>
      isRecord(dep) &&
      typeof dep.name === "string" &&
      typeof dep.version === "string"
        ? cargoDepKey(dep)
        : "",
    );
    if (!jsonEqual(actualKeys, expectedKeys)) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.dependencies inventory does not match Cargo.lock; run npm run build:notices`,
      );
    } else {
      cargoInventoryValid = true;
    }

    const hostCargoByKey = new Map(
      manifest.cargo.dependencies.map((dep) => [cargoDepKey(dep), dep]),
    );
    for (const dep of checkedIn.cargo.dependencies) {
      if (!isRecord(dep)) {
        errors.push(`${NOTICES_JSON_REL} contains a non-object Cargo entry`);
        continue;
      }
      const hostDep = hostCargoByKey.get(cargoDepKey(dep));
      if (dep.status === "ALLOWED") {
        resolvedCount += 1;
        const check = validateLicenseExpression(dep.license, {
          scope: "client",
        });
        if (!check.allowed) {
          errors.push(
            `checked-in cargo ${dep.name}@${dep.version}: ${check.reason}`,
          );
          continue;
        }
        const expectedNormalized = check.normalizedFromLegacySlash
          ? check.normalized
          : null;
        if (
          dep.normalizedLicense !== expectedNormalized ||
          dep.error !== null
        ) {
          errors.push(
            `checked-in cargo ${dep.name}@${dep.version} has inconsistent license metadata; run npm run build:notices`,
          );
        }
        if (
          hostDep &&
          hostDep.status === "ALLOWED" &&
          hostDep.license !== dep.license
        ) {
          errors.push(
            `cargo ${dep.name}@${dep.version} license mismatch: checked-in "${dep.license}" vs host metadata "${hostDep.license}"`,
          );
        }
      } else if (dep.status === "UNRESOLVED_OFFLINE") {
        unresolvedCount += 1;
        if (
          dep.license !== null ||
          dep.normalizedLicense !== null ||
          dep.error !== null
        ) {
          errors.push(
            `checked-in cargo ${dep.name}@${dep.version} marked UNRESOLVED_OFFLINE must have null license fields`,
          );
        }
      } else {
        errors.push(
          `checked-in cargo ${dep.name}@${dep.version} has disallowed or unknown status "${String(dep.status)}"`,
        );
      }
    }

    const expectedCargoStatus =
      manifest.cargo.status === "ABSENT"
        ? "ABSENT"
        : unresolvedCount > 0
          ? "PARTIAL"
          : "COMPLETE";
    if (checkedIn.cargo.status !== expectedCargoStatus) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.status is "${String(checkedIn.cargo.status)}" (expected "${expectedCargoStatus}")`,
      );
    }
    if (res.resolvedCount !== resolvedCount) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.resolvedCount (${String(res.resolvedCount)}) does not match cargo.dependencies (${resolvedCount})`,
      );
    }
    if (res.unresolvedCount !== unresolvedCount) {
      errors.push(
        `${NOTICES_JSON_REL} cargo.resolution.unresolvedCount (${String(res.unresolvedCount)}) does not match cargo.dependencies (${unresolvedCount})`,
      );
    }
  }

  if (!isRecord(checkedIn.summary)) {
    errors.push(
      `${NOTICES_JSON_REL} section "summary" is missing or invalid; run npm run build:notices`,
    );
  } else {
    for (const key of DETERMINISTIC_SUMMARY_KEYS) {
      if (checkedIn.summary[key] !== manifest.summary[key]) {
        errors.push(
          `${NOTICES_JSON_REL} summary.${key} is out of date; run npm run build:notices`,
        );
      }
    }
    if (cargoInventoryValid) {
      if (checkedIn.summary.cargoResolvedDependencies !== resolvedCount) {
        errors.push(
          `${NOTICES_JSON_REL} summary.cargoResolvedDependencies (${String(checkedIn.summary.cargoResolvedDependencies)}) does not match cargo.dependencies (${resolvedCount})`,
        );
      }
      if (
        checkedIn.summary.cargoUnresolvedOfflineDependencies !== unresolvedCount
      ) {
        errors.push(
          `${NOTICES_JSON_REL} summary.cargoUnresolvedOfflineDependencies (${String(checkedIn.summary.cargoUnresolvedOfflineDependencies)}) does not match cargo.dependencies (${unresolvedCount})`,
        );
      }
    }
  }

  try {
    const expectedMd = renderNoticesMarkdown(checkedIn);
    if (rawMdText !== expectedMd) {
      errors.push(
        `${NOTICES_MD_REL} is out of date relative to ${NOTICES_JSON_REL}; run npm run build:notices`,
      );
    }
  } catch (err) {
    errors.push(
      `${NOTICES_JSON_REL} could not be rendered to ${NOTICES_MD_REL}: ${err instanceof Error ? err.message : String(err)}`,
    );
  }

  return {
    ok: errors.length === 0,
    mode: "check",
    manifest,
    errors,
  };
}

export function buildNotices(options = {}) {
  const rootDir = options.rootDir ? resolve(options.rootDir) : DEFAULT_ROOT;
  if (options.check) {
    return checkNotices({
      rootDir,
      cargoMetadata: options.cargoMetadata,
      strict: options.strict,
      target: options.target,
      failUnrecordedFonts: options.failUnrecordedFonts,
    });
  }

  const manifest = collectNotices({
    rootDir,
    cargoMetadata: options.cargoMetadata,
    preserveExistingCargo: !options.strict,
    strict: options.strict,
    target: options.target,
    failUnrecordedFonts: options.failUnrecordedFonts,
  });

  if (!manifest.validation.ok) {
    return {
      ok: false,
      mode: "write",
      manifest,
      errors: manifest.validation.errors,
    };
  }

  const mdText = renderNoticesMarkdown(manifest);
  const jsonText = `${JSON.stringify(manifest, null, 2)}\n`;
  const mdPath = join(rootDir, NOTICES_MD_REL);
  const jsonPath = join(rootDir, NOTICES_JSON_REL);

  mkdirSync(dirname(jsonPath), { recursive: true });
  writeFileSync(mdPath, mdText, "utf8");
  writeFileSync(jsonPath, jsonText, "utf8");

  return {
    ok: true,
    mode: "write",
    manifest,
    errors: [],
  };
}

function validateTargetArg(raw) {
  const value = typeof raw === "string" ? raw.trim() : "";
  if (!value || value.startsWith("-")) {
    throw new Error("--target requires a valid target triple value");
  }
  return value;
}

export function parseCliArgs(args) {
  let checkOnly = false;
  let strict = false;
  let target = null;
  let failUnrecordedFonts = false;
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--check") {
      checkOnly = true;
    } else if (arg === "--strict") {
      strict = true;
    } else if (arg === "--fail-unrecorded-fonts") {
      failUnrecordedFonts = true;
    } else if (arg === "--target") {
      target = validateTargetArg(args[i + 1]);
      i += 1;
    } else if (arg.startsWith("--target=")) {
      target = validateTargetArg(arg.slice("--target=".length));
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  if (strict && !checkOnly) {
    throw new Error(
      "--strict requires --check so writing notices cannot drop non-target Cargo licenses",
    );
  }
  return { checkOnly, strict, target, failUnrecordedFonts };
}

function main() {
  let parsed;
  try {
    parsed = parseCliArgs(process.argv.slice(2));
  } catch (err) {
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }
  const { checkOnly, strict, target, failUnrecordedFonts } = parsed;
  const result = buildNotices({
    check: checkOnly,
    strict,
    target,
    failUnrecordedFonts,
  });

  if (!result.ok) {
    console.error(
      `Notices ${checkOnly ? "check" : "build"} failed (${result.errors.length} issue(s)):\n${result.errors
        .map((e) => `  - ${e}`)
        .join("\n")}`,
    );
    process.exit(1);
  }

  const s = result.manifest.summary;
  console.log(
    `Notices ${checkOnly ? "verified" : "generated"}: ${s.npmDependencies} npm, ${s.cargoResolvedDependencies}/${s.cargoDependencies} Cargo crates resolved (${s.cargoUnresolvedOfflineDependencies} unresolved offline), ${s.originalAssets} original SVGs, ${s.selfHostedFonts} self-hosted font(s), ${s.absentOptionalLocks} absent optional lock file(s).`,
  );
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  main();
}
