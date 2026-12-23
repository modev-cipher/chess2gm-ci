import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const ROOT = resolve("apps/web/src");
const ALLOWED = new Set(["styles/tokens.css", "style.css"]);
const SOURCE = /\.(css|ts|tsx)$/;
const LITERAL =
  /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(|\boklch\(|\boklab\(|\blch\(|\blab\(|\bhwb\(/g;

function* files(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) yield* files(path);
    else if (SOURCE.test(entry.name)) yield path;
  }
}

const hits = [];
for (const path of files(ROOT)) {
  const rel = relative(ROOT, path).split("\\").join("/");
  if (ALLOWED.has(rel)) continue;
  readFileSync(path, "utf8")
    .split("\n")
    .forEach((line, i) => {
      for (const m of line.matchAll(LITERAL)) {
        hits.push(`apps/web/src/${rel}:${i + 1}: ${m[0]}`);
      }
    });
}

if (hits.length > 0) {
  console.error(
    `Colour literals outside apps/web/src/styles/tokens.css:\n${hits.join("\n")}`,
  );
  process.exit(1);
}
console.log("No colour literals outside tokens.css");
