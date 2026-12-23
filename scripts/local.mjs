import { spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const stateDir = path.join(root, ".local-tools");
const stateFile = path.join(stateDir, "local-db.json");
const container = "chess2gm-local-pg";
const volume = "chess2gm-local-pgdata";
const dbPort = Number(process.env.CHESS2GM_LOCAL_DB_PORT ?? 55432);
const webOrigin = "http://127.0.0.1:5173";
const allowedOrigins = [webOrigin, "http://localhost:5173"].join(",");

export function resolveEnginePath({
  env = process.env,
  platform = process.platform,
  arch = process.arch,
  exists = fs.existsSync,
  rootDir = root,
} = {}) {
  const supportedByLock = platform === "linux" && arch === "x64";
  const explicitRaw =
    typeof env.CHESS2GM_ENGINE_PATH === "string"
      ? env.CHESS2GM_ENGINE_PATH.trim()
      : "";
  if (explicitRaw.length > 0) {
    if (!exists(explicitRaw)) {
      throw new Error(`CHESS2GM_ENGINE_PATH does not exist at ${explicitRaw}.`);
    }
    const warning = supportedByLock
      ? null
      : `Host target ${platform}/${arch} is unsupported by apps/api/engine.lock.json (linux/x64 pinned only); VerifiedEngine::open will reject engine verification on this host.`;
    return {
      enginePath: explicitRaw,
      explicit: true,
      supportedByLock,
      warning,
    };
  }

  if (supportedByLock) {
    const linuxEngine = path.join(
      rootDir,
      ".local-tools/stockfish-19/stockfish-linux-x86-64-universal",
    );
    if (!exists(linuxEngine)) {
      throw new Error(
        `Stockfish 19 is missing at ${path.relative(rootDir, linuxEngine)}. See docs/execution/evidence/2026-11-19-engine/README.md.`,
      );
    }
    return {
      enginePath: linuxEngine,
      explicit: false,
      supportedByLock: true,
      warning: null,
    };
  }

  if (platform === "darwin" && arch === "arm64") {
    const candidates = [
      path.join(
        rootDir,
        ".local-tools/stockfish-19/stockfish-macos-m1-apple-silicon",
      ),
      path.join(rootDir, ".local-tools/stockfish-19/stockfish"),
    ];
    const found = candidates.find((candidate) => exists(candidate)) ?? null;
    if (!found) {
      return {
        enginePath: null,
        explicit: false,
        supportedByLock: false,
        warning:
          "No Stockfish binary found for darwin/arm64 (and apps/api/engine.lock.json pins linux/x64); starting in local DB draft-only mode without engine verification.",
      };
    }
    return {
      enginePath: found,
      explicit: false,
      supportedByLock: false,
      warning:
        "Host target darwin/arm64 is unsupported by apps/api/engine.lock.json (linux/x64 pinned only); seeding in draft-only mode without CHESS2GM_ENGINE_PATH. Use Linux x86-64 / Docker for verified admission.",
    };
  }

  throw new Error(
    `Host target ${platform}/${arch} is unsupported by apps/api/engine.lock.json (linux/x64 pinned only). Set CHESS2GM_ENGINE_PATH or run on Linux x86-64 / Docker.`,
  );
}

export function readCredentials(filePath = stateFile, dirPath = stateDir) {
  let raw;
  try {
    raw = fs.readFileSync(filePath, "utf8");
  } catch (error) {
    if (error && typeof error === "object" && error.code === "ENOENT") {
      const created = { password: randomBytes(24).toString("hex") };
      fs.mkdirSync(dirPath, { recursive: true });
      fs.writeFileSync(filePath, JSON.stringify(created), { mode: 0o600 });
      return created;
    }
    throw new Error(
      `Failed to read local DB credentials at ${filePath}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    throw new Error(
      `Corrupt local DB credentials JSON at ${filePath}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }
  if (
    !parsed ||
    typeof parsed !== "object" ||
    typeof parsed.password !== "string" ||
    parsed.password.length === 0
  ) {
    throw new Error(
      `Invalid local DB credentials at ${filePath}: expected non-empty string "password".`,
    );
  }
  return parsed;
}

export function parseSeedReport(stdout, stderr = "") {
  let parsed;
  try {
    parsed = JSON.parse(stdout);
  } catch (error) {
    throw new Error(
      `Invalid JSON from items seed (${error instanceof Error ? error.message : String(error)}).\nstdout:\n${stdout}\nstderr:\n${stderr}`,
    );
  }
  if (!parsed || typeof parsed !== "object" || !Array.isArray(parsed.items)) {
    throw new Error(
      `Unexpected seed report shape from items seed.\nstdout:\n${stdout}\nstderr:\n${stderr}`,
    );
  }
  return parsed;
}

export function validateSeedOutcome(seedResult, seedReport) {
  if (seedResult.status !== 0) {
    throw new Error(
      `items seed exited with status ${seedResult.status}.\nstderr:\n${seedResult.stderr ?? ""}`,
    );
  }
  const failed = seedReport.items.filter(
    (item) =>
      item.status === "VERIFICATION_FAILED" || item.status === "NOT_ADMITTED",
  );
  if (failed.length > 0) {
    const summary = failed
      .map(
        (item) =>
          `${item.itemId}:${item.status}${item.reason ? `(${item.reason})` : ""}`,
      )
      .join(", ");
    throw new Error(`Seed failed for items: ${summary}`);
  }
}

function run(command, commandArgs, options = {}) {
  const result = spawnSync(command, commandArgs, {
    cwd: root,
    stdio: options.capture ? ["ignore", "pipe", "pipe"] : "inherit",
    encoding: "utf8",
    env: options.env ?? process.env,
  });
  if (result.error) throw result.error;
  if (result.status !== 0 && !options.allowFailure) {
    if (options.capture) process.stderr.write(result.stderr ?? "");
    throw new Error(
      `${command} ${commandArgs.join(" ")} exited ${result.status}`,
    );
  }
  return result;
}

async function main() {
  const args = new Set(process.argv.slice(2));

  if (args.has("--stop")) {
    run("docker", ["stop", container], { allowFailure: true });
    console.log(`Stopped ${container}. Data stays in the ${volume} volume.`);
    return;
  }

  if (args.has("--reset")) {
    run("docker", ["rm", "-f", container], { allowFailure: true });
    run("docker", ["volume", "rm", volume], { allowFailure: true });
    fs.rmSync(stateFile, { force: true });
    console.log("Removed the local database, its volume and its credentials.");
    return;
  }

  const resolvedEngine = resolveEnginePath();
  if (resolvedEngine.warning) {
    console.warn(`WARNING: ${resolvedEngine.warning}`);
  }

  const { password } = readCredentials();
  const databaseUrl = `postgresql://postgres:${password}@127.0.0.1:${dbPort}/chess2gm`;

  const inspect = run(
    "docker",
    ["inspect", "-f", "{{.State.Running}}", container],
    { capture: true, allowFailure: true },
  );
  if (inspect.status !== 0) {
    console.log(
      `Creating ${container} (PostgreSQL 18.6) on 127.0.0.1:${dbPort}`,
    );
    run(
      "docker",
      [
        "run",
        "-d",
        "--name",
        container,
        "-e",
        "POSTGRES_PASSWORD",
        "-e",
        "POSTGRES_DB=chess2gm",
        "-v",
        `${volume}:/var/lib/postgresql`,
        "-p",
        `127.0.0.1:${dbPort}:5432`,
        "postgres:18.6",
      ],
      { env: { ...process.env, POSTGRES_PASSWORD: password } },
    );
  } else if (inspect.stdout.trim() !== "true") {
    run("docker", ["start", container]);
  }

  let ready = false;
  for (let attempt = 0; attempt < 120 && !ready; attempt++) {
    ready =
      run(
        "docker",
        [
          "exec",
          container,
          "pg_isready",
          "-h",
          "127.0.0.1",
          "-U",
          "postgres",
          "-d",
          "chess2gm",
        ],
        { capture: true, allowFailure: true },
      ).status === 0;
    if (!ready) await delay(250);
  }
  if (!ready) {
    console.error("PostgreSQL did not become ready.");
    process.exit(1);
  }

  for (const [command, commandArgs] of [
    ["npm", ["run", "generate:contracts"]],
    ["npm", ["run", "build:wasm"]],
    ["cargo", ["build", "--locked", "-p", "chess2gm-api", "--bins"]],
  ]) {
    run(command, commandArgs);
  }

  const bin = (name) =>
    path.join(
      root,
      `target/debug/${name}${process.platform === "win32" ? ".exe" : ""}`,
    );
  const serverEnv = {
    ...process.env,
    DATABASE_URL: databaseUrl,
  };
  if (resolvedEngine.supportedByLock || resolvedEngine.explicit) {
    serverEnv.CHESS2GM_ENGINE_PATH = resolvedEngine.enginePath;
  } else {
    delete serverEnv.CHESS2GM_ENGINE_PATH;
  }

  run(bin("migrate"), [], { env: serverEnv });
  const settings = run(
    bin("settings"),
    ["apply", "content/settings/current.json", "--reason", "local startup"],
    { env: serverEnv, capture: true },
  );
  process.stdout.write(settings.stdout);
  console.log(
    "Seeding curated content (verified with Stockfish 19; unchanged items are skipped)",
  );
  const seed = run(
    bin("items"),
    ["seed", "content/items", "--lessons", "content/lessons"],
    { env: serverEnv, capture: true, allowFailure: true },
  );
  const seedReport = parseSeedReport(seed.stdout, seed.stderr);
  for (const item of seedReport.items) {
    const note = item.reason ? ` (${item.reason})` : "";
    console.log(`  ${item.status.padEnd(20)} ${item.itemId}${note}`);
  }
  console.log(`  playable positions: ${seedReport.playable}`);
  validateSeedOutcome(seed, seedReport);

  const children = [];
  let stopping = false;
  function stop(code, signal = "SIGTERM") {
    if (stopping) return;
    stopping = true;
    for (const child of children)
      if (child.exitCode === null) child.kill(signal);
    const timer = setTimeout(() => {
      for (const child of children)
        if (child.exitCode === null) child.kill("SIGKILL");
    }, 5000);
    timer.unref();
    process.exitCode = code;
  }
  function start(command, commandArgs, env) {
    const child = spawn(command, commandArgs, {
      cwd: root,
      stdio: "inherit",
      env,
    });
    children.push(child);
    child.on("error", (error) => {
      console.error(error.message);
      stop(1);
    });
    child.on("exit", (code) => {
      if (!stopping) stop(code ?? 1);
    });
    return child;
  }
  process.on("SIGINT", () => stop(0, "SIGINT"));
  process.on("SIGTERM", () => stop(0));

  start(bin("chess2gm-api"), [], {
    ...serverEnv,
    CHESS2GM_BIND: "127.0.0.1:3001",
    CHESS2GM_ALLOWED_ORIGINS: allowedOrigins,
    CHESS2GM_DEV_INSECURE_COOKIE: "1",
    CHESS2GM_TEST_IDENTITY: "1",
    CHESS2GM_AUDIT_WORKERS: process.env.CHESS2GM_AUDIT_WORKERS ?? "1",
  });

  let audit = null;
  for (let attempt = 0; attempt < 120 && !stopping; attempt++) {
    try {
      const response = await fetch("http://127.0.0.1:3001/api/health/ready", {
        signal: AbortSignal.timeout(1000),
      });
      if (response.ok) {
        audit = response.headers.get("x-chess2gm-audit-engine");
        break;
      }
    } catch {}
    await delay(250);
  }
  if (!stopping) {
    if (audit === null) {
      console.error("The API did not become ready on 127.0.0.1:3001.");
      stop(1);
    } else {
      console.log(`API ready; audit engine: ${audit}`);
      start(
        process.execPath,
        [
          "node_modules/vite/bin/vite.js",
          "apps/web",
          "--config",
          "apps/web/vite.config.ts",
          "--host",
          "127.0.0.1",
          "--strictPort",
        ],
        process.env,
      );
      console.log(
        `Open ${webOrigin} (Ctrl+C stops the API and web app; the database keeps running).`,
      );
    }
  }
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  });
}
