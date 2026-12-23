import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
const files = ["src/generated.ts", "health.schema.json", "replay.schema.json"];
// Generate into a temporary root so a failed check leaves committed files intact.
const out = mkdtempSync(join(tmpdir(), "chess2gm-contracts-"));
try {
  const result = spawnSync(
    "cargo",
    [
      "run",
      "--locked",
      "-p",
      "chess2gm-contracts",
      "--features",
      "codegen",
      "--bin",
      "export-contracts",
      "--",
      out,
    ],
    { stdio: "inherit" },
  );
  if (result.status !== 0) process.exit(result.status ?? 1);
  for (const file of files) {
    const committed = `packages/contracts/${file}`;
    if (
      readFileSync(join(out, file), "utf8") !== readFileSync(committed, "utf8")
    )
      throw new Error(
        `Generated contract drift: ${committed}. Run npm run generate:contracts and review the changes.`,
      );
  }
} finally {
  rmSync(out, { recursive: true, force: true });
}
console.log("Generated foundation contracts match their Rust source.");
