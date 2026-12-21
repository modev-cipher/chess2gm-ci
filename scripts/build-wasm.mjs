import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const EXPECTED_VERSION = "wasm-bindgen 0.2.129";
const exe = process.platform === "win32" ? "wasm-bindgen.exe" : "wasm-bindgen";
const cargoBin = join(
  process.env.CARGO_HOME || join(homedir(), ".cargo"),
  "bin",
  exe,
);

function resolveCli() {
  if (process.env.WASM_BINDGEN) return process.env.WASM_BINDGEN;
  const candidates = [
    resolve(".local-tools/wasm-bindgen/bin", exe),
    exe,
    cargoBin,
  ];
  for (const candidate of candidates) {
    if (candidate !== exe && !existsSync(candidate)) continue;
    const probe = spawnSync(candidate, ["--version"], { encoding: "utf8" });
    if (!probe.error && probe.stdout.trim() === EXPECTED_VERSION) {
      return candidate;
    }
  }
  return exe;
}

const cli = resolveCli();
function run(command, args) {
  const r = spawnSync(command, args, { stdio: "inherit" });
  if (r.error) throw r.error;
  if (r.status !== 0) process.exit(r.status ?? 1);
}
const version = spawnSync(cli, ["--version"], { encoding: "utf8" });
if (version.error || version.stdout.trim() !== EXPECTED_VERSION)
  throw new Error(
    "Install wasm-bindgen-cli 0.2.129 or set WASM_BINDGEN to that exact executable; see README.md.",
  );
run("cargo", [
  "build",
  "--locked",
  "--release",
  "-p",
  "chess2gm-domain",
  "--target",
  "wasm32-unknown-unknown",
  "--features",
  "wasm",
]);
mkdirSync("packages/chess-domain/generated", { recursive: true });
run(cli, [
  "target/wasm32-unknown-unknown/release/chess2gm_domain.wasm",
  "--target",
  "web",
  "--out-dir",
  "packages/chess-domain/generated",
  "--out-name",
  "chess_domain",
]);
writeFileSync(
  "packages/chess-domain/generated/package.json",
  JSON.stringify({ private: true, type: "module" }),
);
