// Builds the original "Club" and "Book" piece sets (assets/pieces/<set>/*.svg). Shapes are drawn for chess2gm;
// white and black share one geometry per set. Run: node prototype/scripts/pieces/build.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '../../assets/pieces');
const rr = (x1, y1, x2, y2, r) => `M${x1 + r} ${y1}H${x2 - r}Q${x2} ${y1} ${x2} ${y1 + r}V${y2 - r}Q${x2} ${y2} ${x2 - r} ${y2}H${x1 + r}Q${x1} ${y2} ${x1} ${y2 - r}V${y1 + r}Q${x1} ${y1} ${x1 + r} ${y1}Z`;
const circle = (cx, cy, r) => `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`;

// Club: chunky silhouettes on a low puck base, soft vertical shading and a light rim on the left.
const puck = rr(9.6, 33.2, 35.4, 39.6, 2.8);
const CLUB = {
  P: { parts: ['M14.6 33.6C15.6 28.8 18.6 26.4 19 23.4H26C26.4 26.4 29.4 28.8 30.4 33.6Z', puck, rr(15, 20.6, 30, 23.8, 1.6), circle(22.5, 13.6, 7)], details: [] },
  R: { parts: ['M14 33.4L15.2 18.2H29.8L31 33.4Z', puck, 'M12 15.6V8.6Q12 7.6 13 7.6H16.6V11H20V7.6H25V11H28.4V7.6H32Q33 7.6 33 8.6V15.6Z', rr(11.8, 15, 33.2, 18.6, 1.3)], details: [] },
  B: { parts: ['M14.6 33.4C17.2 29.4 19 26 19 22.2H26C26 26 27.8 29.4 30.4 33.4Z', puck, 'M22.5 6C17 9.8 14.6 14 16.4 18.4Q17 19.8 18.6 19.8H26.4Q28 19.8 28.6 18.4C30.4 14 28 9.8 22.5 6Z', rr(15.8, 19.4, 29.2, 22.6, 1.3), circle(22.5, 4.6, 2.3)], details: [{ d: 'M25.6 10.8L21 16', w: 1.7 }] },
  N: { parts: ['M14 33.4C14.8 29.4 17.4 26.6 20 23.4C18 23.6 16.4 24.2 14.8 25C12.4 26.4 9.6 26.6 8.2 25C7 23.6 7.4 21.4 8.8 18.8C11.8 12.8 16.8 9.2 22.4 8.6L24.4 5C24.8 4.4 25.6 4.2 26.2 4.6L27.4 9.4C29.6 11 31.2 13 32.2 15.6C33.8 19.8 33.8 26.6 31.6 33.4Z', puck], details: [{ d: 'M28.4 12.8C30.8 16.8 31.2 23.2 30.2 29.6', w: 1.3 }, { d: 'M16.6 14.8h.1', w: 2.6 }, { d: 'M10.4 21.4h.1', w: 2.1 }] },
  Q: { parts: ['M13.8 33.4C16.4 29 18.2 25.6 18.2 21.6H26.8C26.8 25.6 28.6 29 31.2 33.4Z', puck, 'M16 20.2L12.2 10.2L15.6 15L17.4 7.6L20 13.6L22.5 6.4L25 13.6L27.6 7.6L29.4 15L32.8 10.2L29 20.2Z', rr(15, 19.6, 30, 22.8, 1.3), circle(12.2, 9.8, 2), circle(17.4, 7.2, 2), circle(22.5, 5.8, 2.2), circle(27.6, 7.2, 2), circle(32.8, 9.8, 2)], details: [] },
  K: { parts: ['M13.8 33.4C16.4 29 18.2 25.8 18.4 22.2H26.6C26.8 25.8 28.6 29 31.2 33.4Z', puck, 'M16 20.4L13.6 13.6C13 11.8 14.4 10.6 16 10.6H29C30.6 10.6 32 11.8 31.4 13.6L29 20.4Z', rr(15, 19.8, 30, 23, 1.3), 'M21 10.7V7.8H18.3V5.1H21V2.4H24V5.1H26.7V7.8H24V10.7Z'], details: [] },
};
const CLUB_C = {
  w: { a: '#ffffff', b: '#d9d2c4', line: '#2b2520', detail: '#2b2520', rim: 'rgba(255,255,255,.9)' },
  b: { a: '#5c554d', b: '#211d1a', line: '#0e0c0a', detail: '#d8cfbf', rim: 'rgba(255,255,255,.18)' },
};

// Book: diagram-style Staunton forms, as in printed chess books. Black pieces are solid with light inner lines.
const bookBase = rr(10.8, 35.6, 34.2, 39.8, 1.3);
const BOOK = {
  P: { parts: ['M18.4 21.4C18.4 26 15.8 29.4 12.8 32.4C11.8 33.4 12.2 35.6 13.6 35.6H31.4C32.8 35.6 33.2 33.4 32.2 32.4C29.2 29.4 26.6 26 26.6 21.4Z', bookBase, 'M17.4 19.8Q22.5 17 27.6 19.8L27 21.8Q22.5 20.2 18 21.8Z', circle(22.5, 13, 4.7)], details: [{ d: 'M13.6 33.6H31.4' }] },
  R: { parts: [bookBase, rr(12.6, 32.4, 32.4, 35.8, 0.8), 'M15.2 32.4L16.2 17.8H28.8L29.8 32.4Z', 'M13.2 14.8L16.2 17.8H28.8L31.8 14.8Z', 'M13.2 14.8V8.6H16.8V11.2H20.6V8.6H24.4V11.2H28.2V8.6H31.8V14.8Z'], details: [{ d: 'M16.2 17.8H28.8' }, { d: 'M15.4 29.4H29.6' }, { d: 'M13.2 14.8H31.8' }] },
  B: { parts: [bookBase, 'M15.4 35.8C17 32.8 18.6 31.2 18.6 28.4H26.4C26.4 31.2 28 32.8 29.6 35.8Z', rr(16.4, 26.2, 28.6, 28.8, 1), 'M22.5 7.8C16.6 11.8 15 16.8 17 21.8Q17.8 24 19.2 26.2H25.8Q27.2 24 28 21.8C30 16.8 28.4 11.8 22.5 7.8Z', circle(22.5, 5.9, 2)], details: [{ d: 'M24.9 13.4L20.6 18.8' }, { d: 'M18.6 23.2H26.4' }] },
  N: { parts: [bookBase, 'M15 35.8C15.4 31.4 18.6 28.6 20.8 25.2C18.8 25.8 17.2 27 15.6 27.6C13.4 28.4 11.4 27.4 10.6 25.8C9.8 24 11 22.6 12 21.4C14.4 18.4 16.4 14.6 18.6 12.2L18 8.6C17.8 7.6 18.8 7 19.6 7.6L22 9.4L23.2 6.4C23.6 5.6 24.6 5.6 25 6.4L25.8 9C30.8 10.6 34.2 15.4 34.2 22.4C34.2 27.6 32.6 31.6 31.4 35.8Z'], details: [{ d: 'M27 12C30.2 14.6 31.6 18.8 31.4 23.4' }, { d: 'M28.6 14.6L31.4 13.8' }, { d: 'M30 18.2L32.8 17.8' }, { d: 'M19.6 15.2h.1', w: 2.4 }, { d: 'M13 23.2h.1', w: 2 }] },
  Q: { parts: [bookBase, 'M14.2 35.8C16.6 31.6 17.6 27 17.4 22.6H27.6C27.4 27 28.4 31.6 30.8 35.8Z', 'M17.4 22.6L12 12.2L16.4 16.6L17.4 9.8L20.6 16L22.5 8.8L24.4 16L27.6 9.8L28.6 16.6L33 12.2L27.6 22.6Z', circle(12, 11.4, 1.8), circle(17.4, 9, 1.8), circle(22.5, 7.8, 1.9), circle(27.6, 9, 1.8), circle(33, 11.4, 1.8)], details: [{ d: 'M17.6 25.2H27.4' }, { d: 'M15.6 33H29.4' }] },
  K: { parts: [bookBase, 'M14.2 35.8C16.6 31.6 17.6 27 17.4 22.6H27.6C27.4 27 28.4 31.6 30.8 35.8Z', 'M17.4 22.6C15.2 19.4 12.6 16.4 13.8 13.6C15 11 18.4 11.2 20.2 13.4L22.5 16L24.8 13.4C26.6 11.2 30 11 31.2 13.6C32.4 16.4 29.8 19.4 27.6 22.6Z', 'M21.4 12.4V9H18.8V6.8H21.4V4H23.6V6.8H26.2V9H23.6V12.4Z'], details: [{ d: 'M17.6 25.2H27.4' }, { d: 'M15.6 33H29.4' }, { d: 'M22.5 16V21.4' }] },
};
const BOOK_C = { w: { fill: '#ffffff', line: '#111', detail: '#111' }, b: { fill: '#161514', line: '#000', detail: '#f4f1ea' } };

function write(set, side, piece, svg) {
  mkdirSync(join(ROOT, set), { recursive: true });
  writeFileSync(join(ROOT, set, `${side}${piece}.svg`), svg);
}
for (const [piece, g] of Object.entries(CLUB)) {
  for (const side of ['w', 'b']) {
    const c = CLUB_C[side];
    const id = `c${side}${piece}`;
    const parts = g.parts.map((d) => `<path d="${d}"/>`).join('');
    const details = g.details.map((x) => `<path d="${x.d}"${x.w ? ` stroke-width="${x.w}"` : ''}/>`).join('');
    write('club', side, piece, `<svg xmlns="http://www.w3.org/2000/svg" width="45" height="45" viewBox="0 0 45 45">`
      + `<defs><linearGradient id="${id}" x1="0" y1="0" x2=".35" y2="1"><stop offset="0" stop-color="${c.a}"/><stop offset="1" stop-color="${c.b}"/></linearGradient></defs>`
      + `<g fill="url(#${id})" stroke="${c.line}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">${parts}</g>`
      + `<g fill="none" stroke="${c.rim}" stroke-width="1.1" stroke-linecap="round"><path d="M12.4 35.4H32.6"/></g>`
      + (details ? `<g fill="none" stroke="${c.detail}" stroke-width="1.4" stroke-linecap="round">${details}</g>` : '')
      + `</svg>\n`);
  }
}
for (const [piece, g] of Object.entries(BOOK)) {
  for (const side of ['w', 'b']) {
    const c = BOOK_C[side];
    const parts = g.parts.map((d) => `<path d="${d}"/>`).join('');
    const details = g.details.map((x) => `<path d="${x.d}"${x.w ? ` stroke-width="${x.w}"` : ''}/>`).join('');
    write('book', side, piece, `<svg xmlns="http://www.w3.org/2000/svg" width="45" height="45" viewBox="0 0 45 45">`
      + `<g fill="${c.fill}" stroke="${c.line}" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">${parts}</g>`
      + `<g fill="none" stroke="${c.detail}" stroke-width="1.2" stroke-linecap="round">${details}</g></svg>\n`);
  }
}
console.log('Wrote Club and Book pieces to', ROOT);
