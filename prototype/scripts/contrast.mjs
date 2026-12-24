// Contrast and comfort checks for the Lit Board tokens, read straight from css/tokens.css.
// Run: node prototype/scripts/contrast.mjs
import { readFileSync } from 'node:fs';

const css = readFileSync(new URL('../css/tokens.css', import.meta.url), 'utf8');
const block = (selector) => {
  const at = css.indexOf(`${selector} {`);
  const body = css.slice(at, css.indexOf('}', at));
  return Object.fromEntries([...body.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-f]{6})\b/gi)].map((m) => [m[1], m[2]]));
};
const night = block(':root');
const T = { night, day: { ...night, ...block(":root[data-theme='light']") } };

const lum = (hex) => {
  const c = hex.slice(1).match(/../g).map((x) => parseInt(x, 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };

// [foreground, background, minimum]: 4.5 = text, 3 = large text and UI marks
const text = ['ink', 'ink-2', 'ink-3', 'you-ink', 'coach', 'ok', 'warn', 'error'];
const pairs = [
  ...text.flatMap((fg) => ['desk', 'sheet', 'sheet-hi'].map((bg) => [fg, bg, 4.5])),
  ['on-you', 'you', 4.5], ['on-coach', 'coach-fill', 4.5], ['on-ink', 'ink', 4.5],
  ['arrow-you-ink', 'arrow-you-solid', 4.5], ['arrow-them-ink', 'arrow-them-solid', 4.5],
  ['line-2', 'sheet', 3], ['line-2', 'desk', 3], ['line-2', 'sheet-hi', 2.8],
];
let fail = 0;
const report = (ok, msg) => { if (!ok) fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${msg}`); };
for (const [theme, t] of Object.entries(T)) {
  for (const [fg, bg, min] of pairs) {
    if (!t[fg] || !t[bg]) { report(false, `${theme} missing ${fg} or ${bg}`); continue; }
    const r = ratio(t[fg], t[bg]);
    report(r >= min, `${theme.padEnd(5)} ${fg.padEnd(15)} on ${bg.padEnd(16)} ${r.toFixed(2)} (min ${min})`);
  }
  // Comfort ceiling: primary text never at full black-on-white or white-on-black contrast.
  // The board is deliberately the lit object in the room, so there is no board-vs-desk ceiling.
  const ink = ratio(t.ink, t.desk);
  report(ink <= 15, `${theme.padEnd(5)} ink ceiling ${ink.toFixed(2)} (max 15)`);
  const sq = ratio(t['sq-l'], t['sq-d']);
  report(sq >= 1.6 && sq <= 2.6, `${theme.padEnd(5)} square contrast ${sq.toFixed(2)} (1.6–2.6)`);
}
process.exitCode = fail ? 1 : 0;
