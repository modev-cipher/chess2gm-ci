import { spawn, spawnSync } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { resolve } from "node:path";
for (const [command, args] of [
  ["npm", ["run", "generate:contracts"]],
  ["npm", ["run", "build:wasm"]],
  ["cargo", ["build", "--locked", "-p", "chess2gm-api"]],
]) {
  const result = spawnSync(command, args, { stdio: "inherit" });
  if (result.status !== 0) process.exit(result.status ?? 1);
}
const children = [];
let stopping = false;
function stop(code, signal = "SIGTERM") {
  if (stopping) return;
  stopping = true;
  for (const child of children) if (child.exitCode === null) child.kill(signal);
  const timer = setTimeout(() => {
    for (const child of children)
      if (child.exitCode === null) child.kill("SIGKILL");
  }, 5000);
  timer.unref();
  process.exitCode = code;
}
function start(command, args) {
  const child = spawn(command, args, { stdio: "inherit" });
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
start(
  resolve(
    `target/debug/chess2gm-api${process.platform === "win32" ? ".exe" : ""}`,
  ),
  [],
);
let available = false;
for (let attempt = 0; attempt < 40 && !stopping; attempt++) {
  try {
    const response = await fetch("http://127.0.0.1:3001/api/health/live", {
      signal: AbortSignal.timeout(1000),
    });
    if (response.ok) {
      available = true;
      break;
    }
  } catch {}
  await delay(250);
}
if (!stopping) {
  if (available)
    start(process.execPath, [
      "node_modules/vite/bin/vite.js",
      "apps/web",
      "--config",
      "apps/web/vite.config.ts",
    ]);
  else {
    console.error(
      "API did not become live during development startup. The combined dev command uses 127.0.0.1:3001.",
    );
    stop(1);
  }
}
