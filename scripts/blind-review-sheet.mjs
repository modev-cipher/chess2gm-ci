#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";

const REVIEWABLE_TYPES = new Set(["RUBRIC", "ACCEPT_SET", "KEYED_ANSWER"]);
const VALID_BANDS = new Set(["WHITE_BETTER", "EQUAL", "BLACK_BETTER"]);
const UCI_RE = /^[a-h][1-8][a-h][1-8][qrbn]?$/;
const SQUARE_RE = /^[a-h][1-8]$/;
const SORTED_MOVE_ARRAY_KEYS = new Set([
  "accepted",
  "acceptedMoves",
  "expectedMoves",
  "partialDecisionMoves",
  "candidates",
]);
const LOWERCASE_MOVE_FIELDS = new Set([
  "move",
  "keyReply",
  "candidate",
  "aMove",
  "bMove",
]);
const UPPERCASE_ENUM_FIELDS = new Set(["band", "type", "expected", "level"]);

function fail(msg) {
  process.stderr.write(`error: ${msg}\n`);
  process.exit(1);
}

function parseFlags(args) {
  const out = {};
  for (let i = 0; i < args.length; i++) {
    const tok = args[i];
    if (!tok.startsWith("--")) {
      throw new Error(`Unexpected argument: ${tok}`);
    }
    const val = args[i + 1];
    if (val === undefined || val.startsWith("--")) {
      throw new Error(`Missing value for ${tok}`);
    }
    out[tok.slice(2)] = val;
    i++;
  }
  return out;
}

// Mulberry32 deterministic PRNG seeded from a string hash.
function seededRng(seedStr) {
  let h = 2166136261 >>> 0;
  for (let i = 0; i < seedStr.length; i++) {
    h ^= seedStr.charCodeAt(i);
    h = Math.imul(h, 16777619) >>> 0;
  }
  let state = h >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function shuffleDeterministic(list, rng) {
  const copy = list.map((item) => structuredClone(item));
  for (let i = copy.length - 1; i > 0; i--) {
    const j = Math.floor(rng() * (i + 1));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy;
}

function collectJsonFiles(dir) {
  const out = [];
  function walk(cur) {
    const entries = fs
      .readdirSync(cur, { withFileTypes: true })
      .sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const full = path.join(cur, entry.name);
      if (entry.isDirectory()) {
        walk(full);
      } else if (entry.isFile() && entry.name.endsWith(".json")) {
        out.push(full);
      }
    }
  }
  walk(dir);
  return out.sort();
}

function isSortedUnique(arr) {
  for (let i = 1; i < arr.length; i++) {
    if (arr[i - 1] >= arr[i]) {
      return false;
    }
  }
  return true;
}

function assertCanonicalUci(value, context) {
  if (typeof value !== "string" || !UCI_RE.test(value)) {
    throw new Error(
      `${context}: expected lowercase canonical UCI move, got ${JSON.stringify(value)}`,
    );
  }
}

function assertCanonicalMoveSet(arr, context) {
  if (!Array.isArray(arr) || arr.length === 0) {
    throw new Error(`${context}: expected non-empty canonical move array`);
  }
  for (const mv of arr) {
    assertCanonicalUci(mv, context);
  }
  if (!isSortedUnique(arr)) {
    throw new Error(
      `${context}: move array must be sorted and unique, got ${JSON.stringify(arr)}`,
    );
  }
}

function assertCanonicalKey(value, context, isRoot = true) {
  if (value === null || value === undefined) {
    throw new Error(`${context}: key must not be null or undefined`);
  }
  if (Array.isArray(value)) {
    if (isRoot) {
      assertCanonicalMoveSet(value, context);
      return;
    }
    for (let i = 0; i < value.length; i++) {
      assertCanonicalKey(value[i], `${context}[${i}]`, false);
    }
    return;
  }
  if (typeof value === "string") {
    if (value !== value.trim()) {
      throw new Error(
        `${context}: string contains leading/trailing whitespace: ${JSON.stringify(value)}`,
      );
    }
    return;
  }
  if (typeof value === "number" || typeof value === "boolean") {
    return;
  }
  if (typeof value === "object") {
    for (const [k, v] of Object.entries(value)) {
      const childCtx = `${context}.${k}`;
      if (SORTED_MOVE_ARRAY_KEYS.has(k)) {
        assertCanonicalMoveSet(v, childCtx);
      } else if (LOWERCASE_MOVE_FIELDS.has(k) && v !== null) {
        assertCanonicalUci(v, childCtx);
      } else if (k === "moves") {
        if (!Array.isArray(v) || v.length === 0) {
          throw new Error(
            `${childCtx}: moves sequence must be a non-empty array`,
          );
        }
        v.forEach((mv) => assertCanonicalUci(mv, childCtx));
      } else if (k === "square") {
        if (typeof v !== "string" || !SQUARE_RE.test(v)) {
          throw new Error(
            `${childCtx}: expected lowercase square, got ${JSON.stringify(v)}`,
          );
        }
      } else if (UPPERCASE_ENUM_FIELDS.has(k)) {
        if (
          typeof v !== "string" ||
          v !== v.trim().toUpperCase() ||
          v.length === 0
        ) {
          throw new Error(
            `${childCtx}: expected uppercase canonical enum, got ${JSON.stringify(v)}`,
          );
        }
        if (k === "band" && !VALID_BANDS.has(v)) {
          throw new Error(`${childCtx}: invalid band ${JSON.stringify(v)}`);
        }
      } else {
        assertCanonicalKey(v, childCtx, false);
      }
    }
    return;
  }
  throw new Error(`${context}: unsupported value type`);
}

function canonicalizeMoveSet(arr, context) {
  if (!Array.isArray(arr) || arr.length === 0) {
    throw new Error(`${context}: expected non-empty move array`);
  }
  const normalized = arr.map((raw) => {
    if (typeof raw !== "string") {
      throw new Error(`${context}: expected string UCI move`);
    }
    const mv = raw.trim().toLowerCase();
    if (!UCI_RE.test(mv)) {
      throw new Error(`${context}: invalid UCI move ${JSON.stringify(raw)}`);
    }
    return mv;
  });
  const uniqueSorted = [...new Set(normalized)].sort();
  if (uniqueSorted.length !== normalized.length) {
    throw new Error(`${context}: duplicate moves in ${JSON.stringify(arr)}`);
  }
  return uniqueSorted;
}

function canonicalizeKey(value, context, isRoot = true) {
  if (value === null || value === undefined) {
    throw new Error(`${context}: answer must not be null or undefined`);
  }
  if (Array.isArray(value)) {
    if (isRoot) {
      return canonicalizeMoveSet(value, context);
    }
    return value.map((item, i) =>
      canonicalizeKey(item, `${context}[${i}]`, false),
    );
  }
  if (typeof value === "string") {
    return value.trim();
  }
  if (typeof value === "number" || typeof value === "boolean") {
    return value;
  }
  if (typeof value === "object") {
    const out = {};
    for (const k of Object.keys(value).sort()) {
      const v = value[k];
      const childCtx = `${context}.${k}`;
      if (SORTED_MOVE_ARRAY_KEYS.has(k)) {
        out[k] = canonicalizeMoveSet(v, childCtx);
      } else if (LOWERCASE_MOVE_FIELDS.has(k) && v !== null) {
        if (typeof v !== "string") {
          throw new Error(`${childCtx}: expected string UCI move`);
        }
        const mv = v.trim().toLowerCase();
        if (!UCI_RE.test(mv)) {
          throw new Error(`${childCtx}: invalid UCI move ${JSON.stringify(v)}`);
        }
        out[k] = mv;
      } else if (k === "moves") {
        if (!Array.isArray(v) || v.length === 0) {
          throw new Error(
            `${childCtx}: moves sequence must be a non-empty array`,
          );
        }
        out[k] = v.map((raw) => {
          if (typeof raw !== "string") {
            throw new Error(`${childCtx}: expected string UCI move`);
          }
          const mv = raw.trim().toLowerCase();
          if (!UCI_RE.test(mv)) {
            throw new Error(
              `${childCtx}: invalid UCI move ${JSON.stringify(raw)}`,
            );
          }
          return mv;
        });
      } else if (k === "square") {
        if (typeof v !== "string") {
          throw new Error(`${childCtx}: expected string square`);
        }
        const sq = v.trim().toLowerCase();
        if (!SQUARE_RE.test(sq)) {
          throw new Error(`${childCtx}: invalid square ${JSON.stringify(v)}`);
        }
        out[k] = sq;
      } else if (UPPERCASE_ENUM_FIELDS.has(k)) {
        if (typeof v !== "string") {
          throw new Error(`${childCtx}: expected string enum`);
        }
        const up = v.trim().toUpperCase();
        if (!up) {
          throw new Error(`${childCtx}: empty enum`);
        }
        if (k === "band" && !VALID_BANDS.has(up)) {
          throw new Error(`${childCtx}: invalid band ${JSON.stringify(v)}`);
        }
        out[k] = up;
      } else {
        out[k] = canonicalizeKey(v, childCtx, false);
      }
    }
    return out;
  }
  throw new Error(`${context}: unsupported value type`);
}

// Structural equality matching Rust serde_json::Value::eq (object key order ignored, array order exact).
function jsonValueEqual(a, b) {
  if (a === b) return true;
  if (a === null || b === null || typeof a !== typeof b) return false;
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length)
      return false;
    return a.every((v, i) => jsonValueEqual(v, b[i]));
  }
  if (typeof a === "object") {
    const keysA = Object.keys(a).sort();
    const keysB = Object.keys(b).sort();
    if (keysA.length !== keysB.length) return false;
    return keysA.every((k, i) => k === keysB[i] && jsonValueEqual(a[k], b[k]));
  }
  return false;
}

function writeAtomic(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  const tmpPath = `${filePath}.tmp-${process.pid}-${Date.now()}`;
  try {
    fs.writeFileSync(tmpPath, content, "utf8");
    fs.renameSync(tmpPath, filePath);
  } catch (err) {
    if (fs.existsSync(tmpPath)) {
      fs.unlinkSync(tmpPath);
    }
    throw err;
  }
}

function renderSheetMarkdown(sheet) {
  const lines = [
    "# Blind Second-Reviewer Sheet",
    "",
    "Fill in `answer` for each item in the paired JSON sheet using only the position and prompt shown below.",
    "",
  ];
  for (const entry of sheet.entries) {
    lines.push(`## ${entry.blindId}`);
    lines.push("");
    lines.push(
      `- Type: \`${entry.truthSourceType}\` (\`${entry.answerKind}\`)`,
    );
    lines.push(`- Root FEN: \`${entry.position.rootFen}\``);
    if (entry.prompt.question) {
      lines.push(`- Question: ${entry.prompt.question}`);
    }
    if (entry.prompt.closedAnswer) {
      lines.push(`- Closed answer type: \`${entry.prompt.closedAnswer.type}\``);
      if (entry.prompt.closedAnswer.options.length > 0) {
        lines.push("- Options:");
        for (const opt of entry.prompt.closedAnswer.options) {
          lines.push(`  - \`${opt.id}\`: ${opt.text}`);
        }
      }
    }
    if (entry.prompt.reasons.length > 0) {
      lines.push("- Reasons:");
      for (const r of entry.prompt.reasons) {
        lines.push(`  - \`${r.id}\`: ${r.text}`);
      }
    }
    lines.push("- Answer: ");
    lines.push("");
  }
  return lines.join("\n");
}

function cmdExport(args) {
  const flags = parseFlags(args);
  const { dir, out, md, map } = flags;
  const seed = flags.seed ?? "c2gm-blind-review-v1";
  if (!dir || !out || !md || !map) {
    throw new Error(
      "usage: blind-review-sheet.mjs export --dir <dir> --out <sheet.json> --md <sheet.md> --map <map.json> [--seed <seed>]",
    );
  }
  if (!fs.existsSync(dir) || !fs.statSync(dir).isDirectory()) {
    throw new Error(`Directory not found: ${dir}`);
  }

  const files = collectJsonFiles(dir);
  const candidates = [];

  for (const filePath of files) {
    const raw = fs.readFileSync(filePath, "utf8");
    const item = JSON.parse(raw);
    if (item?.source?.rightsTag !== "OWN") continue;
    if (!REVIEWABLE_TYPES.has(item?.truthSourceType)) continue;
    if (item?.readings?.independent) continue;

    if (
      !item?.readings ||
      !Object.prototype.hasOwnProperty.call(item.readings, "authorKey")
    ) {
      throw new Error(
        `${filePath} (${item?.itemId ?? "unknown"}): missing readings.authorKey`,
      );
    }
    assertCanonicalKey(
      item.readings.authorKey,
      `${filePath} (${item?.itemId ?? "unknown"}) readings.authorKey`,
      true,
    );
    candidates.push({ filePath: path.resolve(filePath), item });
  }

  const rng = seededRng(seed);
  const shuffled = shuffleDeterministic(candidates, rng);

  const entries = [];
  const mapping = {};

  shuffled.forEach(({ filePath, item }, idx) => {
    const blindId = `BR-${String(idx + 1).padStart(3, "0")}`;
    const promptCopy = {
      question: item.prompt?.question ?? null,
      closedAnswer: item.prompt?.closedAnswer
        ? {
            type: item.prompt.closedAnswer.type,
            options: shuffleDeterministic(
              item.prompt.closedAnswer.options ?? [],
              seededRng(`${seed}:${blindId}:opts`),
            ),
          }
        : null,
      reasons: shuffleDeterministic(
        item.prompt?.reasons ?? [],
        seededRng(`${seed}:${blindId}:reasons`),
      ),
      freeTextReason: Boolean(item.prompt?.freeTextReason),
    };

    entries.push({
      blindId,
      truthSourceType: item.truthSourceType,
      answerKind: item.answerKind,
      position: {
        rootFen: item.position.rootFen,
        history: structuredClone(item.position.history),
      },
      prompt: promptCopy,
      answer: null,
    });

    mapping[blindId] = {
      filePath,
      itemId: item.itemId,
      truthSourceType: item.truthSourceType,
    };
  });

  const sheet = { version: 1, entries };
  const mapDoc = { version: 1, entries: mapping };

  writeAtomic(out, JSON.stringify(sheet, null, 2) + "\n");
  writeAtomic(md, renderSheetMarkdown(sheet));
  writeAtomic(map, JSON.stringify(mapDoc, null, 2) + "\n");
  process.stdout.write(`exported=${entries.length}\n`);
}

function cmdApply(args) {
  const flags = parseFlags(args);
  const { sheet: sheetPath, map: mapPath } = flags;
  const reviewer = (flags.reviewer ?? "").trim();
  if (!sheetPath || !mapPath || !reviewer) {
    throw new Error(
      'usage: blind-review-sheet.mjs apply --sheet <completed.json> --map <map.json> --reviewer "<name>"',
    );
  }

  const sheet = JSON.parse(fs.readFileSync(sheetPath, "utf8"));
  const mapDoc = JSON.parse(fs.readFileSync(mapPath, "utf8"));
  if (
    !Array.isArray(sheet?.entries) ||
    typeof mapDoc?.entries !== "object" ||
    mapDoc.entries === null
  ) {
    throw new Error("Invalid sheet or map JSON structure");
  }

  // Validate and stage all updates first so any error prevents partial mutation.
  const staged = [];
  const seenBlindIds = new Set();
  for (const entry of sheet.entries) {
    const blindId = entry?.blindId;
    if (
      typeof blindId !== "string" ||
      !Object.hasOwn(mapDoc.entries, blindId)
    ) {
      throw new Error(`Unknown blindId in sheet: ${String(blindId)}`);
    }
    if (seenBlindIds.has(blindId)) {
      throw new Error(`Duplicate blindId in sheet: ${blindId}`);
    }
    seenBlindIds.add(blindId);
    const target = mapDoc.entries[blindId];
    if (!target || typeof target.filePath !== "string") {
      throw new Error(`Unknown blindId in sheet: ${String(blindId)}`);
    }
    if (entry.answer === null || entry.answer === undefined) {
      throw new Error(`${blindId}: missing reviewer answer`);
    }
    const canonicalKey = canonicalizeKey(
      entry.answer,
      `${blindId}.answer`,
      true,
    );
    const item = JSON.parse(fs.readFileSync(target.filePath, "utf8"));
    if (item.itemId !== target.itemId) {
      throw new Error(`${blindId}: itemId mismatch in ${target.filePath}`);
    }
    if (
      !item?.readings ||
      !Object.prototype.hasOwnProperty.call(item.readings, "authorKey")
    ) {
      throw new Error(
        `${blindId}: missing readings.authorKey in ${target.filePath}`,
      );
    }
    assertCanonicalKey(
      item.readings.authorKey,
      `${blindId} readings.authorKey`,
      true,
    );
    if (item.readings.independent) {
      throw new Error(
        `${blindId}: readings.independent already exists in ${target.filePath}`,
      );
    }

    const agreed = jsonValueEqual(canonicalKey, item.readings.authorKey);
    item.readings.independent = {
      route: "SECOND_REVIEWER",
      reviewer,
      key: canonicalKey,
    };
    staged.push({ blindId, filePath: target.filePath, item, agreed });
  }

  let agreedCount = 0;
  const disagreedIds = [];
  for (const row of staged) {
    writeAtomic(row.filePath, JSON.stringify(row.item, null, 2) + "\n");
    if (row.agreed) {
      agreedCount++;
    } else {
      disagreedIds.push(row.blindId);
    }
  }

  const summary = {
    total: staged.length,
    agreed: agreedCount,
    disagreed: disagreedIds.length,
    disagreedBlindIds: disagreedIds,
  };
  process.stdout.write(`${JSON.stringify(summary, null, 2)}\n`);
}

function main() {
  const [subcmd, ...rest] = process.argv.slice(2);
  try {
    if (subcmd === "export") {
      cmdExport(rest);
    } else if (subcmd === "apply") {
      cmdApply(rest);
    } else {
      throw new Error("usage: blind-review-sheet.mjs <export|apply> ...");
    }
  } catch (err) {
    fail(err instanceof Error ? err.message : String(err));
  }
}

main();
