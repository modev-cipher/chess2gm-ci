// Shared pieces for the v2 mockups: one board, one tree glyph, one mode glyph, one icon set.
const PIECES = new URL('assets/pieces/hall/', document.baseURI).href;
const F = 'abcdefgh';
let uid = 0;

const P = (d) => `<svg class="i" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
export const I = {
  play: P('<path d="M6 4.5v11l9-5.5z" fill="currentColor" stroke="none"/>'),
  pause: P('<path d="M7 4.5v11M13 4.5v11"/>'),
  prev: P('<path d="M12.5 4.5 7 10l5.5 5.5"/>'),
  next: P('<path d="m7.5 4.5 5.5 5.5-5.5 5.5"/>'),
  eye: P('<path d="M1.8 10S5 4.5 10 4.5 18.2 10 18.2 10 15 15.5 10 15.5 1.8 10 1.8 10z"/><circle cx="10" cy="10" r="2.6"/>'),
  anchor: P('<circle cx="10" cy="4.6" r="1.9"/><path d="M10 6.5v10M4 11a6 6 0 0 0 12 0M7 9h6"/>'),
  note: P('<path d="M4.5 3.5h11v13h-11zM7.5 7.5h5M7.5 10.5h5M7.5 13.5h3"/>'),
  trash: P('<path d="M4 6h12M8 6V4h4v2M5.5 6l.8 10h7.4l.8-10"/>'),
  plus: P('<path d="M10 4v12M4 10h12"/>'),
  check: P('<path d="m4.5 10.5 3.5 3.5 7.5-8"/>'),
  depth: P('<path d="M10 3v14M6 13l4 4 4-4"/><path d="M5 3h10" opacity=".5"/>'),
  shield: P('<path d="M10 2.8 4 5v4.6c0 3.8 2.6 6.3 6 7.6 3.4-1.3 6-3.8 6-7.6V5z"/><path d="m7.3 10 2 2 3.6-4"/>'),
  branch: P('<circle cx="6" cy="4.5" r="1.8"/><circle cx="6" cy="15.5" r="1.8"/><circle cx="14" cy="8" r="1.8"/><path d="M6 6.3v7.4M14 9.8c0 3-8 2.4-8 3.9"/>'),
  star: P('<path d="m10 2.8 2.2 4.6 5 .6-3.7 3.4 1 5-4.5-2.5-4.5 2.5 1-5L2.8 8l5-.6z"/>'),
  flame: P('<path d="M10 17.2c3 0 5-2 5-4.9 0-3.2-2.6-4.6-3.3-8.5-2.4 1.4-3.6 3.6-3.4 5.6-1-.5-1.6-1.4-1.8-2.5C5.3 8.4 5 10 5 12.3c0 2.9 2 4.9 5 4.9z"/>'),
  review: P('<path d="M15.5 7A6 6 0 1 0 16 12"/><path d="M16 3.5V7h-3.5"/>'),
  rest: P('<path d="M1.8 10S5 4.5 10 4.5 18.2 10 18.2 10 15 15.5 10 15.5 1.8 10 1.8 10z"/><path d="M7.5 10h5"/>'),
  key: P('<rect x="2.5" y="5" width="15" height="10" rx="2"/><path d="M5.5 8h1M8.5 8h1M11.5 8h1M14.5 8h0M6 12h8"/>'),
  target: P('<circle cx="10" cy="10" r="6.5"/><circle cx="10" cy="10" r="2.5"/>'),
  head: P('<path d="M7.6 14.6h4.8M8.2 17.2h3.6M10 2.8a5 5 0 0 0-3.1 8.9c.7.6 1.1 1.4 1.1 2.3h4c0-.9.4-1.7 1.1-2.3A5 5 0 0 0 10 2.8z"/>'),
  question: P('<circle cx="10" cy="10" r="7.2"/><path d="M7.9 7.8a2.2 2.2 0 1 1 3 2.1c-.6.3-.9.7-.9 1.4v.4"/><circle cx="10" cy="14.3" r=".4" fill="currentColor"/>'),
  gear: P('<circle cx="10" cy="10" r="2.6"/><path d="M10 2.5v2M10 15.5v2M17.5 10h-2M4.5 10h-2M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4M15.3 15.3l-1.4-1.4M6.1 6.1 4.7 4.7"/>'),
};

export const MARK = `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="2" y="7" width="15" height="15" rx="2" fill="var(--raised-2)" stroke="var(--ink)" stroke-width="1.5"/><path d="M2.8 7.8h7v7h-7zM9.8 14.8h6.4v6.4H9.8z" fill="var(--ink)"/><circle cx="17" cy="7" r="5" fill="var(--you)"/></svg>`;

const NAMES = { K: 'king', Q: 'queen', R: 'rook', B: 'bishop', N: 'knight' };
export const fig = (san) => san.replace(/^([KQRBN])/, (m) => `<i class="fig" role="img" aria-label="${NAMES[m]}" style="--fig:url(${PIECES}w${m}.svg)"></i>`)
  .replace(/=([QRBN])/, (_, p) => `=<i class="fig" role="img" aria-label="${NAMES[p]}" style="--fig:url(${PIECES}w${p}.svg)"></i>`);

export const xy = (sq) => ({ x: F.indexOf(sq[0]), y: 8 - Number(sq[1]) });

export function board(fen, { ov = '', cls = '', label = 'Start position', coords = true } = {}) {
  const map = {};
  fen.split(' ')[0].split('/').forEach((row, r) => { let f = 0; for (const ch of row) { if (/\d/.test(ch)) { f += +ch; continue; } map[F[f] + (8 - r)] = (ch === ch.toUpperCase() ? 'w' : 'b') + ch.toUpperCase(); f++; } });
  let sq = '';
  for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) { const s = F[x] + (8 - y); sq += `<i class="${(x + y) % 2 ? 'd' : 'l'}">${map[s] ? `<img src="${PIECES}${map[s]}.svg" alt="">` : ''}</i>`; }
  return `<div class="board ${cls}" role="img" aria-label="${label}"><div class="sq">${sq}</div><svg class="ov" viewBox="0 0 8 8" aria-hidden="true">${ov}</svg>
    ${coords ? `<div class="fl">${[...F].map((f) => `<i>${f}</i>`).join('')}</div><div class="rk">${[8, 7, 6, 5, 4, 3, 2, 1].map((r) => `<i>${r}</i>`).join('')}</div>` : ''}</div>`;
}

export function arrow(from, to, who, op = 1, off = 0) {
  const a = xy(from), b = xy(to), x1 = a.x + 0.5, y1 = a.y + 0.5, x2 = b.x + 0.5, y2 = b.y + 0.5;
  const len = Math.hypot(x2 - x1, y2 - y1), ux = (x2 - x1) / len, uy = (y2 - y1) / len, ox = -uy * off, oy = ux * off;
  const sx = x1 + ux * 0.22 + ox, sy = y1 + uy * 0.22 + oy, ex = x2 - ux * 0.36 + ox, ey = y2 - uy * 0.36 + oy, hx = x2 - ux * 0.1 + ox, hy = y2 - uy * 0.1 + oy;
  return `<g class="a ${who}" style="opacity:${op}"><line x1="${sx}" y1="${sy}" x2="${ex}" y2="${ey}"/><polygon points="${hx},${hy} ${ex - uy * 0.22},${ey + ux * 0.22} ${ex + uy * 0.22},${ey - ux * 0.22}"/></g>`;
}
export const sqMark = (sq, cls, pad = 0.05) => { const { x, y } = xy(sq); return `<rect class="${cls}" x="${x + pad}" y="${y + pad}" width="${1 - pad * 2}" height="${1 - pad * 2}" rx="0.06"/>`; };

/** Mode glyph: a small board under a lamp. Guided is fully lit with the trail drawn; Standard keeps one move; Strict is dark, the board held in your head. */
export function modeGlyph(mode, size = 40) {
  const id = `mg${++uid}`;
  let dots = '';
  for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) if ((r + c) % 2) dots += `<rect class="d" x="${8 + c * 6}" y="${8 + r * 6}" width="6" height="6"/>`;
  const halo = { guided: [26, 0.34], standard: [17, 0.24], strict: [0, 0] }[mode];
  const arrows = {
    guided: '<path class="a" d="M14 29V19"/><path class="ah" d="m14 15.5-3 4.4h6z"/><path class="a" d="M23 13l4 6" opacity=".55"/><path class="ah" d="m28.6 21.4-4.5-1.6 3.2-2.4z" opacity=".55"/>',
    standard: '<path class="a" d="M17 29V19"/><path class="ah" d="m17 15.5-3 4.4h6z"/>',
    strict: '<circle class="ah" cx="23" cy="17" r="2.2"/>',
  }[mode];
  return `<svg class="mg ${mode}" viewBox="0 0 40 40" width="${size}" height="${size}" aria-hidden="true">
    <defs><radialGradient id="${id}"><stop offset="0" stop-color="var(--you)" stop-opacity="${halo[1]}"/><stop offset="1" stop-color="var(--you)" stop-opacity="0"/></radialGradient></defs>
    ${halo[0] ? `<circle cx="20" cy="20" r="${halo[0]}" fill="url(#${id})"/>` : ''}
    <rect class="b" x="8" y="8" width="24" height="24" rx="2"/>${dots}${arrows}</svg>`;
}
export const MODE = {
  guided: { name: 'Guided', n: 1, short: 'Trail drawn' },
  standard: { name: 'Standard', n: 2, short: 'Last move only' },
  strict: { name: 'Strict OTB', n: 3, short: 'All in your head' },
};
export const steps = (n) => `<span class="steps" aria-hidden="true">${[1, 2, 3].map((k) => `<i class="${k <= n ? 'on' : ''}"></i>`).join('')}</span>`;

/** Tree glyph: candidates fan out from the root, each line drops one node per move, side branches split off.
 *  spec: [{ d: depth, m: main line, side: [[atMove, length]] }]. Same u/g across a set keeps sizes comparable. */
export function tree(spec, { u = 9, g = 12, w, h, r = 2.6 } = {}) {
  let lane = 0, br = '', nd = '';
  const X = (l) => r + 2 + l * g, Y = (k) => r + 2 + k * u;
  const curve = (x1, y1, x2, y2) => `M${x1} ${y1} C ${x1} ${y1 + u * 0.7}, ${x2} ${y1 + u * 0.3}, ${x2} ${y2}`;
  let maxL = 0, maxD = 0;
  for (const c of spec) {
    const L = lane++;
    const m = c.m ? 'm' : '';
    br += `<path class="br ${m}" d="${curve(X(0), Y(0), X(L), Y(1))} V${Y(c.d)}"/>`;
    for (let k = 1; k <= c.d; k++) nd += k === c.d ? `<circle class="lf ${m}" cx="${X(L)}" cy="${Y(k)}" r="${r}"/>` : `<circle class="n ${m}" cx="${X(L)}" cy="${Y(k)}" r="${r * 0.8}"/>`;
    maxD = Math.max(maxD, c.d);
    for (const [at, len] of c.side ?? []) {
      const S = lane++;
      br += `<path class="br" d="${curve(X(L), Y(at), X(S), Y(at + 1))} V${Y(at + len)}"/>`;
      for (let k = at + 1; k <= at + len; k++) nd += k === at + len ? `<circle class="lf" cx="${X(S)}" cy="${Y(k)}" r="${r}"/>` : `<circle class="n" cx="${X(S)}" cy="${Y(k)}" r="${r * 0.8}"/>`;
      maxD = Math.max(maxD, at + len);
    }
    maxL = lane - 1;
  }
  const cw = X(maxL) + r + 2, W = w ?? cw, H = h ?? Y(maxD) + r + 2;
  // With a fixed width, centre the root over the space so a set of trees lines up.
  const dx = w ? Math.max(0, (W - cw) / 2) : 0;
  return `<svg class="tree" viewBox="${-dx} 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${br}<circle class="rt" cx="${X(0)}" cy="${Y(0)}" r="${r + 0.6}"/>${nd}</svg>`;
}

export function appbar(current) {
  const l = (k) => `<a ${current === k ? 'aria-current="page"' : ''}>${k}</a>`;
  return `<header class="appbar"><a class="wordmark" aria-label="chess2gm">${MARK}<span>chess<b>2</b>gm</span></a>
    <nav class="nav">${['Today', 'Drills', 'Games', 'Progress'].map(l).join('')}</nav>
    <div class="bar-end"><button class="btn q ico" aria-label="Settings">${I.gear}</button></div></header>`;
}

/** Mockup-only switcher; groups of [href, label, isCurrent]. */
export const mock = (groups) => `<nav class="mock" aria-label="Mockup states"><div class="pan">${groups.map((g) => `<div class="seg">${g.map(([href, label, on]) => `<a href="${href}" ${on ? 'aria-current="page"' : ''}>${label}</a>`).join('')}</div>`).join('')}</div><button class="tg">Mockup states</button></nav>`;

export const params = () => {
  const q = new URLSearchParams(location.search);
  if (q.has('shot')) document.body.classList.add('shots');
  return q;
};
