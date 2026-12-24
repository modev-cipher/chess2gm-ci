import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_TOKENS_PATH = resolve("apps/web/src/styles/tokens.css");
const SURFACES_FALLBACK_ORDER = [
  ["--ground", "--bg"],
  ["--surface"],
  ["--elevated"],
  ["--raised"],
];
const TEXT_INKS = ["--ink", "--ink-2", "--ink-3"];
const CONTROL_BORDERS = ["--control-border", "--line-2"];
/** The figures on Progress: their words on a panel, and each bar's fill on its own track. */
const MEASURE_PAIRS = [
  ["--good", "--surface", "text"],
  ["--work", "--surface", "text"],
  ["--on-good", "--good", "text"],
  ["--good", "--mt-track", "fill"],
  ["--work", "--mt-track", "fill"],
  ["--mt-steady", "--mt-track", "fill"],
];
const MIN_TEXT_CONTRAST = 4.5;
const MIN_BORDER_CONTRAST = 3.0;
const MAX_DARK_INK_HALATION = 15.0;

function stripComments(cssText) {
  return cssText.replace(/\/\*[\s\S]*?\*\//g, "");
}

function normalizeHex(raw) {
  const value = raw.trim().toLowerCase();
  if (/^#[0-9a-f]{3}$/.test(value)) {
    return `#${value[1]}${value[1]}${value[2]}${value[2]}${value[3]}${value[3]}`;
  }
  if (/^#[0-9a-f]{6}$/.test(value)) {
    return value;
  }
  return null;
}

function hexToRgb(hex) {
  return [
    Number.parseInt(hex.slice(1, 3), 16),
    Number.parseInt(hex.slice(3, 5), 16),
    Number.parseInt(hex.slice(5, 7), 16),
  ];
}

function channelToLinear(value) {
  const srgb = value / 255;
  return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
}

export function relativeLuminance(hex) {
  const [r, g, b] = hexToRgb(hex);
  return (
    0.2126 * channelToLinear(r) +
    0.7152 * channelToLinear(g) +
    0.0722 * channelToLinear(b)
  );
}

export function contrastRatio(hexA, hexB) {
  const lA = relativeLuminance(hexA);
  const lB = relativeLuminance(hexB);
  const lighter = Math.max(lA, lB);
  const darker = Math.min(lA, lB);
  return (lighter + 0.05) / (darker + 0.05);
}

const MEDIA_PREFERS_LIGHT_RE = /\(\s*prefers-color-scheme\s*:\s*light\s*\)/i;

function normalizeCssValue(raw) {
  return raw.replace(/\s+/g, " ").trim().toLowerCase();
}

function extractTopLevelBlocks(cssText) {
  const blocks = [];
  let i = 0;
  let depth = 0;
  let selectorStart = 0;
  let bodyStart = -1;
  let currentSelector = "";

  while (i < cssText.length) {
    const ch = cssText[i];
    if (ch === "{") {
      if (depth === 0) {
        currentSelector = cssText.slice(selectorStart, i).trim();
        bodyStart = i + 1;
      }
      depth += 1;
    } else if (ch === "}") {
      depth -= 1;
      if (depth === 0) {
        if (bodyStart >= 0) {
          blocks.push({
            selector: currentSelector,
            body: cssText.slice(bodyStart, i),
          });
          bodyStart = -1;
        }
        selectorStart = i + 1;
      }
    }
    i += 1;
  }

  return blocks;
}

function collectCustomProps(body, hexMap, allMap) {
  for (const match of body.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);?/gi)) {
    const prop = match[1].toLowerCase();
    const rawValue = match[2];
    const hex = normalizeHex(rawValue);
    if (allMap) allMap.set(prop, hex ?? normalizeCssValue(rawValue));
    if (hex) hexMap.set(prop, hex);
  }
}

function extractThemeTokens(cssText) {
  const cleaned = stripComments(cssText);
  const dark = new Map();
  const light = new Map();
  const lightAll = new Map();
  const mediaLight = new Map();
  const mediaLightAll = new Map();

  for (const block of extractTopLevelBlocks(cleaned)) {
    if (block.selector.startsWith("@")) {
      if (
        /^@media\b/i.test(block.selector) &&
        MEDIA_PREFERS_LIGHT_RE.test(block.selector)
      ) {
        for (const inner of extractTopLevelBlocks(block.body)) {
          const selectors = inner.selector
            .split(",")
            .map((part) => part.replace(/\s+/g, " ").trim());
          if (
            selectors.includes(":root:not([data-theme])") ||
            selectors.includes(":root")
          ) {
            collectCustomProps(inner.body, mediaLight, mediaLightAll);
          }
        }
      }
      continue;
    }

    const selectors = block.selector
      .split(",")
      .map((part) => part.replace(/\s+/g, " ").trim());
    if (selectors.includes(':root[data-theme="light"]')) {
      collectCustomProps(block.body, light, lightAll);
    } else if (selectors.includes(":root")) {
      collectCustomProps(block.body, dark, null);
    }
  }

  return { dark, light, lightAll, mediaLight, mediaLightAll };
}

function resolveSurfaceTokens(themeName, tokens, failures) {
  const resolved = [];
  for (const candidates of SURFACES_FALLBACK_ORDER) {
    const found = candidates.find((name) => tokens.has(name));
    if (!found) {
      failures.push({
        theme: themeName,
        fgToken: null,
        bgToken: candidates[0],
        fgHex: null,
        bgHex: null,
        ratio: null,
        rule: `missing surface token (${candidates.join(" or ")})`,
        message: `[${themeName}] missing surface token ${candidates.join(" or ")}`,
      });
      continue;
    }
    resolved.push({ name: found, hex: tokens.get(found) });
  }
  return resolved;
}

export function auditTokensCss(cssText) {
  const themes = extractThemeTokens(cssText);
  const checks = [];
  const failures = [];

  for (const [themeName, tokens] of [
    ["dark", themes.dark],
    ["light", themes.light],
  ]) {
    if (tokens.size === 0) {
      failures.push({
        theme: themeName,
        fgToken: null,
        bgToken: null,
        fgHex: null,
        bgHex: null,
        ratio: null,
        rule: "missing theme block",
        message: `[${themeName}] no hex color tokens found`,
      });
      continue;
    }

    const surfaces = resolveSurfaceTokens(themeName, tokens, failures);

    for (const fgToken of TEXT_INKS) {
      const fgHex = tokens.get(fgToken);
      if (!fgHex) {
        failures.push({
          theme: themeName,
          fgToken,
          bgToken: null,
          fgHex: null,
          bgHex: null,
          ratio: null,
          rule: "missing token",
          message: `[${themeName}] missing text token ${fgToken}`,
        });
        continue;
      }
      for (const surface of surfaces) {
        const ratio = contrastRatio(fgHex, surface.hex);
        const pass = ratio >= MIN_TEXT_CONTRAST;
        const entry = {
          theme: themeName,
          kind: "text",
          fgToken,
          fgHex,
          bgToken: surface.name,
          bgHex: surface.hex,
          ratio,
          min: MIN_TEXT_CONTRAST,
          pass,
        };
        checks.push(entry);
        if (!pass) {
          failures.push({
            ...entry,
            rule: `>= ${MIN_TEXT_CONTRAST.toFixed(1)}:1`,
            message: `[${themeName}] ${fgToken} (${fgHex}) on ${surface.name} (${surface.hex}) = ${ratio.toFixed(2)}:1 (expected >= ${MIN_TEXT_CONTRAST.toFixed(1)}:1)`,
          });
        }
      }
    }

    if (themeName === "dark") {
      const inkHex = tokens.get("--ink");
      const baseSurface = surfaces[0];
      if (inkHex && baseSurface) {
        const ratio = contrastRatio(inkHex, baseSurface.hex);
        const pass = ratio <= MAX_DARK_INK_HALATION;
        const entry = {
          theme: themeName,
          kind: "halation",
          fgToken: "--ink",
          fgHex: inkHex,
          bgToken: baseSurface.name,
          bgHex: baseSurface.hex,
          ratio,
          max: MAX_DARK_INK_HALATION,
          pass,
        };
        checks.push(entry);
        if (!pass) {
          failures.push({
            ...entry,
            rule: `<= ${MAX_DARK_INK_HALATION.toFixed(1)}:1`,
            message: `[${themeName}] --ink (${inkHex}) on ${baseSurface.name} (${baseSurface.hex}) = ${ratio.toFixed(2)}:1 (halation ceiling <= ${MAX_DARK_INK_HALATION.toFixed(1)}:1)`,
          });
        }
      }
    }

    for (const fgToken of CONTROL_BORDERS) {
      const fgHex = tokens.get(fgToken);
      if (!fgHex) {
        failures.push({
          theme: themeName,
          fgToken,
          bgToken: null,
          fgHex: null,
          bgHex: null,
          ratio: null,
          rule: "missing token",
          message: `[${themeName}] missing control border token ${fgToken}`,
        });
        continue;
      }
      for (const surface of surfaces) {
        const ratio = contrastRatio(fgHex, surface.hex);
        const pass = ratio >= MIN_BORDER_CONTRAST;
        const entry = {
          theme: themeName,
          kind: "control-border",
          fgToken,
          fgHex,
          bgToken: surface.name,
          bgHex: surface.hex,
          ratio,
          min: MIN_BORDER_CONTRAST,
          pass,
        };
        checks.push(entry);
        if (!pass) {
          failures.push({
            ...entry,
            rule: `>= ${MIN_BORDER_CONTRAST.toFixed(1)}:1`,
            message: `[${themeName}] ${fgToken} (${fgHex}) on ${surface.name} (${surface.hex}) = ${ratio.toFixed(2)}:1 (expected >= ${MIN_BORDER_CONTRAST.toFixed(1)}:1)`,
          });
        }
      }
    }
  }

  for (const [themeName, tokens] of [
    ["dark", themes.dark],
    ["light", themes.light],
  ]) {
    for (const [fgToken, bgToken, use] of MEASURE_PAIRS) {
      const fgHex = tokens.get(fgToken);
      const bgHex = tokens.get(bgToken);
      if (!fgHex || !bgHex) continue;
      const min = use === "text" ? MIN_TEXT_CONTRAST : MIN_BORDER_CONTRAST;
      const ratio = contrastRatio(fgHex, bgHex);
      const entry = {
        theme: themeName,
        kind: "measure",
        fgToken,
        fgHex,
        bgToken,
        bgHex,
        ratio,
        min,
        pass: ratio >= min,
      };
      checks.push(entry);
      if (!entry.pass) {
        failures.push({
          ...entry,
          rule: `>= ${min.toFixed(1)}:1`,
          message: `[${themeName}] ${fgToken} (${fgHex}) on ${bgToken} (${bgHex}) = ${ratio.toFixed(2)}:1 (expected >= ${min.toFixed(1)}:1)`,
        });
      }
    }
  }

  if (themes.mediaLightAll.size > 0) {
    const allLightKeys = new Set([
      ...themes.lightAll.keys(),
      ...themes.mediaLightAll.keys(),
    ]);
    const driftMessages = [];
    for (const key of [...allLightKeys].sort()) {
      const explicitVal = themes.lightAll.get(key);
      const mediaVal = themes.mediaLightAll.get(key);
      if (explicitVal === mediaVal) continue;
      const msg =
        explicitVal === undefined
          ? `[media-light] extra token ${key} (${mediaVal}) not in :root[data-theme="light"]`
          : mediaVal === undefined
            ? `[media-light] missing token ${key} (expected ${explicitVal} to match :root[data-theme="light"])`
            : `[media-light] ${key} (${mediaVal}) diverges from :root[data-theme="light"] (${explicitVal})`;
      driftMessages.push(msg);
      failures.push({
        theme: "media-light",
        kind: "media-light-parity",
        fgToken: key,
        bgToken: null,
        fgHex: themes.mediaLight.get(key) ?? null,
        bgHex: null,
        ratio: null,
        rule: 'matches :root[data-theme="light"]',
        message: msg,
      });
    }
    checks.push({
      theme: "media-light",
      kind: "media-light-parity",
      fgToken: null,
      fgHex: null,
      bgToken: null,
      bgHex: null,
      ratio: null,
      pass: driftMessages.length === 0,
    });
  }

  return {
    ok: failures.length === 0,
    checks,
    failures,
  };
}

function main() {
  const cssText = readFileSync(DEFAULT_TOKENS_PATH, "utf8");
  const result = auditTokensCss(cssText);
  if (!result.ok) {
    console.error(
      `Token contrast audit failed (${result.failures.length} failure(s)):\n${result.failures
        .map((f) => `  - ${f.message}`)
        .join("\n")}`,
    );
    process.exit(1);
  }
  const minText = Math.min(
    ...result.checks.filter((c) => c.kind === "text").map((c) => c.ratio),
  );
  const minBorder = Math.min(
    ...result.checks
      .filter((c) => c.kind === "control-border")
      .map((c) => c.ratio),
  );
  const darkHalation = result.checks.find((c) => c.kind === "halation")?.ratio;
  console.log(
    `Token contrast audit passed (${result.checks.length} checks; min text ${minText.toFixed(2)}:1, min border ${minBorder.toFixed(2)}:1, dark --ink halation ${darkHalation?.toFixed(2)}:1).`,
  );
}

if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  main();
}
