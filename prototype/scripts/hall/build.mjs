// Builds the original "Hall" piece set (assets/pieces/hall/*.svg) from one geometry source,
// so white and black share exact shapes. Run: node prototype/scripts/hall/build.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const OUT = join(dirname(fileURLToPath(import.meta.url)), '../../assets/pieces/hall');
mkdirSync(OUT, { recursive: true });

const C = {
  w: { fill: '#f7f3ea', line: '#1b1814', detail: '#1b1814' },
  b: { fill: '#2b2722', line: '#0f0d0b', detail: '#ece4d3' },
};
const rr = (x1, y1, x2, y2, r) => `M${x1 + r} ${y1}H${x2 - r}Q${x2} ${y1} ${x2} ${y1 + r}V${y2 - r}Q${x2} ${y2} ${x2 - r} ${y2}H${x1 + r}Q${x1} ${y2} ${x1} ${y2 - r}V${y1 + r}Q${x1} ${y1} ${x1 + r} ${y1}Z`;
const circle = (cx, cy, r) => `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`;

// One shaped foot for every piece: a domed plinth is the set's signature and keeps the bottoms quiet.
const foot = (w) => {
  const l = 22.5 - w, r = 22.5 + w;
  return `M${l} 39.8V37.4C${l} 35.4 ${l + 2.6} 34.6 ${l + 5} 34.1H${r - 5}C${r - 2.6} 34.6 ${r} 35.4 ${r} 37.4V39.8Z`;
};
const footLine = (w) => ({ d: `M${(22.5 - w + 1.6).toFixed(1)} 37.9H${(22.5 + w - 1.6).toFixed(1)}` });

// Each piece: parts (filled + outlined, drawn in order) and details (strokes only).
// details: { d, both?: true } — `both` draws on white and black; otherwise black only (ring highlights).
const P = {
  P: {
    parts: [
      'M13.2 35.2C13.9 29.4 18 26.8 18.4 23.4H26.6C27 26.8 31.1 29.4 31.8 35.2Z',
      foot(11.4),
      rr(15.3, 20.8, 29.7, 23.8, 1.5),
      circle(22.5, 14.6, 6.4),
    ],
    details: [footLine(11.4), { d: 'M17.4 22.3H27.6' }],
  },
  R: {
    parts: [
      'M13.6 34.6L14.8 17.4H30.2L31.4 34.6Z',
      foot(13.2),
      'M11.8 14.2V7.2H16.6V10.4H20.2V7.2H24.8V10.4H28.4V7.2H33.2V14.2Z',
      rr(11.6, 14, 33.4, 17.6, 1),
    ],
    details: [footLine(13.2), { d: 'M13.6 15.8H31.4' }, { d: 'M16.4 20.4H28.6' }],
  },
  B: {
    parts: [
      'M14 34.6C16.8 30 18.8 26.6 18.8 21.8H26.2C26.2 26.6 28.2 30 31 34.6Z',
      foot(12.2),
      'M16 19.4C13.2 14.6 17.6 9.6 22.5 6.4C27.4 9.6 31.8 14.6 29 19.4Z',
      rr(15.6, 19.2, 29.4, 22.1, 1.3),
      circle(22.5, 4.9, 2.1),
    ],
    details: [footLine(12.2), { d: 'M17.6 20.65H27.4' }, { d: 'M25.7 10.3L20.3 16.4', both: true, w: 1.5 }],
  },
  N: {
    parts: [
      // Neck and head, facing left. Crest and mane run down the back; the jaw is cut under the cheek.
      'M32.6 34.6C34.4 26.6 34.2 16.8 28.4 11.2L27 5.2C26.4 4.8 25.8 5 25.4 5.6L23.4 9.2C18.4 9.4 13.4 12.6 10.2 18.4C8.8 20.6 7.8 22.8 8.4 24.4C9 26.2 11.8 26.8 14 25.6C16 24.6 18 23.8 20.2 23.4C17.6 27.2 14.2 29.8 13.2 34.6Z',
      foot(12.6),
    ],
    details: [
      footLine(12.6),
      { d: 'M16.4 15.9Q17.9 14.3 19.6 15.1', both: true }, // eye
      { d: 'M10.7 21.1h.1', both: true, w: 2.1 }, // nostril
      { d: 'M29.2 13.8C31.7 17.8 32.1 24.2 31.1 31.2', both: true, w: 1.1 }, // mane edge
      { d: 'M8.9 24.2H11.4', both: true, w: 1.1 }, // mouth
    ],
  },
  Q: {
    parts: [
      'M13.4 34.6C16.2 29.8 18.2 26 18.2 21.4H26.8C26.8 26 28.8 29.8 31.6 34.6Z',
      foot(12.8),
      'M16.4 19L11.4 9.8L15.4 14.4L16.8 7.4L19.8 13.8L22.5 6L25.2 13.8L28.2 7.4L29.6 14.4L33.6 9.8L28.6 19Z',
      rr(15.4, 18.8, 29.6, 21.7, 1.3),
      circle(11.4, 9.6, 1.8), circle(16.8, 7.1, 1.8), circle(22.5, 5.6, 2), circle(28.2, 7.1, 1.8), circle(33.6, 9.6, 1.8),
    ],
    details: [footLine(12.8), { d: 'M17.4 20.25H27.6' }, { d: 'M15.6 16.6H29.4', both: true, w: 1.1 }],
  },
  K: {
    parts: [
      'M13.4 34.6C16.2 29.8 18.2 26.4 18.4 22H26.6C26.8 26.4 28.8 29.8 31.6 34.6Z',
      foot(12.8),
      'M16.2 19.6L13.4 12.8C13 11.6 13.9 10.6 15.2 10.6H29.8C31.1 10.6 32 11.6 31.6 12.8L28.8 19.6Z',
      rr(15, 19.4, 30, 22.3, 1.3),
      'M21.2 10.7V7.4H18.4V4.8H21.2V2.2H23.8V4.8H26.6V7.4H23.8V10.7Z',
    ],
    details: [footLine(12.8), { d: 'M17 20.85H28' }, { d: 'M15 15.2H30', both: true, w: 1.1 }],
  },
};

for (const [piece, g] of Object.entries(P)) {
  for (const side of ['w', 'b']) {
    const c = C[side];
    const parts = g.parts.map((d) => `<path d="${d}"/>`).join('');
    const details = g.details.filter((x) => side === 'b' || x.both)
      .map((x) => `<path d="${x.d}"${x.w ? ` stroke-width="${x.w}"` : ''}/>`).join('');
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="45" height="45" viewBox="0 0 45 45">`
      + `<g fill="${c.fill}" stroke="${c.line}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">${parts}</g>`
      + (details ? `<g fill="none" stroke="${c.detail}" stroke-width="1.2" stroke-linecap="round">${details}</g>` : '')
      + `</svg>\n`;
    writeFileSync(join(OUT, `${side}${piece}.svg`), svg);
  }
}
console.log('Wrote 12 Hall pieces to', OUT);
