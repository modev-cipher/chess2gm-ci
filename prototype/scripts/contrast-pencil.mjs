// Checks the "Pencil, then ink" tokens (css/tokens-pencil.css) for text contrast, control boundaries and board-to-page luminance.
// Run: node prototype/scripts/contrast-pencil.mjs
import { readFileSync } from 'node:fs';

const css = readFileSync(new URL('../css/tokens-pencil.css', import.meta.url), 'utf8');
const block = (sel) => {
  const i = css.indexOf(sel);
  return css.slice(i, css.indexOf('}', i));
};
const read = (src) => Object.fromEntries([...src.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})\b/gi)].map((m) => [m[1], m[2]]));
const day = read(block(':root {'));
const night = { ...day, ...read(block(":root[data-theme='night']")) };

const lum = (hex) => {
  const c = hex.slice(1).match(/../g).map((x) => parseInt(x, 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };

const text = ['ink', 'graphite', 'graphite-soft', 'coach', 'danger'];
const grounds = ['desk', 'sheet', 'sheet-hi'];
let fail = 0;
const check = (ok, label, value, rule) => { if (!ok) fail++; console.log(`${ok ? 'PASS' : 'FAIL'}  ${label.padEnd(44)} ${value.toFixed(2)} (${rule})`); };

for (const [name, t] of Object.entries({ day, night })) {
  for (const fg of text) for (const bg of grounds) check(ratio(t[fg], t[bg]) >= 4.5, `${name} ${fg} on ${bg}`, ratio(t[fg], t[bg]), 'min 4.5');
  check(ratio(t['on-ink'], t.ink) >= 4.5, `${name} ink button label`, ratio(t['on-ink'], t.ink), 'min 4.5');
  for (const bg of ['sheet', 'sheet-hi']) check(ratio(t['line-strong'], t[bg]) >= 3, `${name} control border on ${bg}`, ratio(t['line-strong'], t[bg]), 'min 3');
  check(ratio(t['sq-l'], t['sq-d']) >= 1.8, `${name} light vs dark square`, ratio(t['sq-l'], t['sq-d']), 'min 1.8');
  check(ratio(t.ink, t.desk) <= 15, `${name} text ceiling`, ratio(t.ink, t.desk), 'max 15');
  const board = (lum(t['sq-l']) + lum(t['sq-d'])) / 2;
  const page = Math.max(lum(t.desk), 0.001);
  const spread = Math.max(board, page) / Math.min(board, page);
  const limit = name === 'day' ? 3 : 10;
  check(spread <= limit, `${name} board mean vs page luminance`, spread, `max ${limit}`);
}
process.exitCode = fail ? 1 : 0;
