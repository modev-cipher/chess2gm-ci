import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { auditTokensCss } from "../scripts/contrast.mjs";

test("tokens.css passes all WCAG contrast and dark halation checks", () => {
  const cssText = readFileSync(
    resolve("apps/web/src/styles/tokens.css"),
    "utf8",
  );
  const result = auditTokensCss(cssText);
  assert.equal(
    result.ok,
    true,
    result.failures.map((f) => f.message).join("\n"),
  );
  assert.equal(result.checks.length, 54);
  assert(
    result.checks.some((c) => c.kind === "media-light-parity" && c.pass),
    "Expected media-light parity check to pass",
  );
});

test("auditTokensCss fails low-contrast text, border, and dark halation violations", () => {
  const failingCss = `
    :root {
      --bg: #000000;
      --surface: #111111;
      --raised: #1a1a1a;
      --elevated: #222222;
      --ink: #ffffff;
      --ink-2: #333333;
      --ink-3: #2a2a2a;
      --control-border: #2c2c2c;
      --line-2: #2c2c2c;
    }
    :root[data-theme="light"] {
      --bg: #ffffff;
      --surface: #f8f8f8;
      --raised: #f0f0f0;
      --elevated: #fafafa;
      --ink: #111111;
      --ink-2: #999999;
      --ink-3: #bbbbbb;
      --control-border: #dcdcdc;
      --line-2: #e0e0e0;
    }
  `;
  const result = auditTokensCss(failingCss);
  assert.equal(result.ok, false);
  assert(
    result.failures.some((f) => f.kind === "halation" && f.theme === "dark"),
    "Expected dark halation ceiling failure",
  );
  assert(
    result.failures.some(
      (f) => f.kind === "text" && f.theme === "dark" && f.fgToken === "--ink-2",
    ),
    "Expected dark text contrast failure",
  );
  assert(
    result.failures.some(
      (f) =>
        f.kind === "control-border" &&
        f.theme === "light" &&
        f.fgToken === "--control-border",
    ),
    "Expected light control border contrast failure",
  );
});

test("auditTokensCss fails a Progress bar that melts into its track", () => {
  const css = readFileSync(resolve("apps/web/src/styles/tokens.css"), "utf8");
  const track = /--mt-track: (#[0-9a-f]{6});/.exec(css)?.[1];
  assert.ok(track);
  const result = auditTokensCss(
    css.replace(/--mt-steady: #[0-9a-f]{6};/, `--mt-steady: ${track};`),
  );
  assert(
    result.failures.some(
      (f) => f.kind === "measure" && f.fgToken === "--mt-steady",
    ),
  );
});

test("auditTokensCss fails when @media (prefers-color-scheme: light) drifts from :root[data-theme='light']", () => {
  const driftedCss = `
    :root {
      --ground: #0f1217;
      --surface: #151921;
      --raised: #1c212c;
      --elevated: #222836;
      --ink: #dfd9ce;
      --ink-2: #a9aeb8;
      --ink-3: #8f96a3;
      --control-border: #6d7688;
      --line-2: #6d7688;
    }
    :root[data-theme="light"] {
      --ground: #e6e3dc;
      --surface: #efede7;
      --raised: #f7f5f1;
      --elevated: #fffefb;
      --ink: #1b1a17;
      --ink-2: #46433d;
      --ink-3: #5e5a52;
      --control-border: #7d776b;
      --line-2: #7d776b;
    }
    @media (prefers-color-scheme: light) {
      :root:not([data-theme]) {
        --ground: #e6e3dc;
        --surface: #efede7;
        --raised: #f7f5f1;
        --elevated: #fffefb;
        --ink: #1b1a17;
        --ink-2: #46433d;
        --ink-3: #aaaaaa;
        --control-border: #7d776b;
        --line-2: #7d776b;
      }
    }
  `;
  const result = auditTokensCss(driftedCss);
  assert.equal(result.ok, false);
  assert(
    result.failures.some(
      (f) =>
        f.kind === "media-light-parity" &&
        f.theme === "media-light" &&
        f.fgToken === "--ink-3",
    ),
    "Expected media-light parity failure for drifted --ink-3",
  );
});
