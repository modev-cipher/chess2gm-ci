import { builtinModules } from "node:module";
import { resolve, dirname } from "node:path";
const builtins = new Set(
  builtinModules.flatMap((name) => [name, `node:${name}`]),
);
export function assertClientImport(source, importer) {
  const clean = importer.split("?")[0].replaceAll("\\", "/");
  const client = [
    "/apps/web/src/",
    "/packages/contracts/src/",
    "/packages/chess-domain/generated/",
  ].some((part) => clean.includes(part));
  if (!client) return;
  if (
    source.startsWith("node:") ||
    builtins.has(source) ||
    source.startsWith("@chess2gm/api") ||
    source.startsWith("@tauri-apps/")
  )
    throw new Error(`Client/server boundary: ${source}`);
  const target = (
    source.startsWith(".") ? resolve(dirname(clean), source) : source
  ).replaceAll("\\", "/");
  if (
    ["/apps/api/", "/apps/mobile/src-tauri/", "/docs/references/"].some(
      (part) => target.includes(part),
    )
  )
    throw new Error(`Client/server boundary: ${source}`);
}
