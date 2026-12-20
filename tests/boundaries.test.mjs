import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { build } from "vite";
import { assertClientImport } from "../scripts/import-boundaries.mjs";
function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(`${dir}/${e.name}`) : [`${dir}/${e.name}`],
  );
}
test("browser boundary rejects server, native and secret provenance imports", () => {
  const file = resolve("apps/web/src/bad.ts");
  for (const source of [
    "node:fs",
    "fs",
    "../../api/src/main.rs",
    "@chess2gm/api",
    "@tauri-apps/api/core",
    "../../../docs/references/history/gemini-conversation.md",
  ])
    assert.throws(() => assertClientImport(source, file), /boundary/);
  assert.doesNotThrow(() => assertClientImport("@chess2gm/contracts", file));
});
test("the Vite build rejects a server-only import from a client module", async () => {
  const id = resolve("apps/web/src/__boundary_probe__.ts");
  await assert.rejects(
    build({
      configFile: resolve("apps/web/vite.config.ts"),
      root: resolve("apps/web"),
      logLevel: "silent",
      build: { write: false, rollupOptions: { input: "boundary-probe" } },
      plugins: [
        {
          name: "boundary-probe",
          resolveId(source) {
            if (source === "boundary-probe") return id;
          },
          load(source) {
            if (source === id)
              return "import {readFileSync} from 'node:fs'; console.log(readFileSync('/etc/passwd','utf8'));";
          },
        },
      ],
    }),
    /Client\/server boundary/,
  );
});
test("Rust core source and manifest do not depend on API, storage or platform frameworks", () => {
  const manifest = readFileSync("packages/chess-domain/Cargo.toml", "utf8");
  assert(!/axum|sqlx|tauri|tokio/.test(manifest));
  for (const file of walk("packages/chess-domain/src"))
    assert(
      !/std::(?:fs|net|process)|tokio::|sqlx::|tauri::|axum::/.test(
        readFileSync(file, "utf8"),
      ),
      file,
    );
});

test("web feature modules read AssistancePolicy instead of comparing mode strings directly", () => {
  const modeComparison =
    /(?:===|!==|==|!=)\s*["'](?:GUIDED|STANDARD|STRICT_OTB)["']|["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*(?:===|!==|==|!=)|case\s+["'](?:GUIDED|STANDARD|STRICT_OTB)["']\s*:/;
  for (const file of walk("apps/web/src/features")) {
    const source = readFileSync(file, "utf8");
    assert.equal(
      modeComparison.test(source),
      false,
      `Direct mode string comparison found in ${file}`,
    );
  }
});
