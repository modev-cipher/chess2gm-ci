// Small shared helpers: settings, notation, DOM, announcements.
import { EVAL_GLYPH } from './fixtures/positions.js';

const KEY = 'c2gm-proto-settings';
export const DEFAULT_SETTINGS = {
  theme: 'system', board: 'walnut', coords: 'frame', notation: 'figurine',
  motion: 'system', sound: false, haptics: false, eyeBreaks: true, defaultMode: 'STANDARD', sessionSize: 4, boardType: 'flat', pieces: 'hall', goal: null, goalWeighting: true, difficulty: 'matched', kept: [],
  weeklyTarget: 3, targetLog: [], streakIntroSeen: false, showClock: false,
};
export const settings = (() => {
  let s = { ...DEFAULT_SETTINGS };
  try { s = { ...s, ...JSON.parse(localStorage.getItem(KEY) || '{}') }; } catch { /* storage unavailable */ }
  return s;
})();
export function saveSettings(patch) {
  Object.assign(settings, patch);
  try { localStorage.setItem(KEY, JSON.stringify(settings)); } catch { /* storage unavailable */ }
  applySettings();
}
const mq = window.matchMedia('(prefers-color-scheme: light)');
export function applySettings() {
  const r = document.documentElement;
  const theme = settings.theme === 'system' ? (mq.matches ? 'light' : 'dark') : settings.theme;
  r.dataset.theme = theme;
  r.dataset.board = settings.board;
  r.dataset.boardType = settings.boardType;
  if (settings.motion === 'off') r.dataset.motion = 'off'; else delete r.dataset.motion;
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', getComputedStyle(r).getPropertyValue('--desk').trim());
}
mq.addEventListener?.('change', () => settings.theme === 'system' && applySettings());

// Every piece set is drawn for chess2gm, so none carries a third-party artwork licence.
export const PIECE_SETS = ['hall', 'club', 'book'];
export const pieceBase = () => new URL(`assets/pieces/${PIECE_SETS.includes(settings.pieces) ? settings.pieces : 'hall'}`, document.baseURI).href;

const NAMES = { K: 'king', Q: 'queen', R: 'rook', B: 'bishop', N: 'knight' };
export function fig(san) {
  if (!san) return '';
  if (settings.notation !== 'figurine') return esc(san);
  return esc(san).replace(/^([KQRBN])/, (m) => `<i class="fig" role="img" aria-label="${NAMES[m]}" style="--fig:url(${pieceBase()}/w${m}.svg)"></i>`)
    .replace(/=([QRBN])/, (_, p) => `=<i class="fig" role="img" aria-label="${NAMES[p]}" style="--fig:url(${pieceBase()}/w${p}.svg)"></i>`);
}
export const evalGlyph = (e) => (e ? EVAL_GLYPH[e] : '');

export function moveNo(node, rootFen) {
  const [, side, , , , no] = rootFen.split(' ');
  const idx = node.ply - 1 + (side === 'b' ? 1 : 0);
  return { num: +no + Math.floor(idx / 2), white: idx % 2 === 0 };
}
/** "13." for white, "13…" for black (only when forced). */
export function numLabel(node, rootFen, force) {
  const { num, white } = moveNo(node, rootFen);
  if (white) return `${num}.`;
  return force ? `${num}…` : '';
}

export function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
}
export const $ = (sel, root = document) => root.querySelector(sel);
export const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
export function h(html) { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; }

let liveEl;
export function announce(msg) {
  liveEl ??= document.getElementById('live');
  if (!liveEl || !msg) return;
  liveEl.textContent = '';
  setTimeout(() => (liveEl.textContent = msg), 30);
}
export function toast(msg, ms = 2600) {
  let wrap = document.querySelector('.toast-wrap');
  if (!wrap) { wrap = h('<div class="toast-wrap" aria-hidden="true"></div>'); document.body.append(wrap); }
  const t = h(`<div class="toast">${msg}</div>`);
  wrap.append(t);
  setTimeout(() => t.remove(), ms);
}
export function fmtClock(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(s / 60);
  return `${String(m).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}
export function deepFreeze(o) {
  Object.values(o).forEach((v) => v && typeof v === 'object' && deepFreeze(v));
  return Object.freeze(o);
}
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const DEV = (() => { try { return new URLSearchParams(location.search).has('dev') || localStorage.getItem('c2gm-dev') === '1'; } catch { return false; } })();
export const reducedMotion = () => settings.motion === 'off' || window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export const ICONS = {
  close: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M5 5l10 10M15 5L5 15"/></svg>',
  pause: '<svg viewBox="0 0 20 20" fill="currentColor"><rect x="5" y="4" width="3.2" height="12" rx="1"/><rect x="11.8" y="4" width="3.2" height="12" rx="1"/></svg>',
  gear: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6"><circle cx="10" cy="10" r="2.6"/><path d="M10 2.5v2M10 15.5v2M17.5 10h-2M4.5 10h-2M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4M15.3 15.3l-1.4-1.4M6.1 6.1L4.7 4.7"/></svg>',
  prev: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 4.5L7 10l5.5 5.5"/></svg>',
  next: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 4.5L13 10l-5.5 5.5"/></svg>',
  first: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4.5L8.5 10l5.5 5.5M5.5 4.5v11"/></svg>',
  last: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4.5l5.5 5.5L6 15.5M14.5 4.5v11"/></svg>',
  flip: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3v13M6 16l-2.5-2.5M6 16l2.5-2.5M14 17V4M14 4l-2.5 2.5M14 4l2.5 2.5"/></svg>',
  trash: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 6h12M8 6V4h4v2M6 6l.8 10h6.4L14 6"/></svg>',
  flag: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M5 17V3.5M5 4h9l-2 3 2 3H5"/></svg>',
  anchor: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><circle cx="10" cy="5" r="2"/><path d="M10 7v10M5 12a5 5 0 0010 0M7 10h6"/></svg>',
  note: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4 4h12v9l-3 3H4z"/><path d="M13 16v-3h3M7 8h6M7 11h4"/></svg>',
  root: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M15 15H8a3 3 0 01-3-3V4M2.5 6.5L5 4l2.5 2.5"/></svg>',
  up: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 15V5M5.5 9.5L10 5l4.5 4.5"/></svg>',
  lamp: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3h6l3 7H6z"/><path d="M12 10v8M8 21h8"/></svg>',
  keyboard: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2" y="5" width="16" height="10" rx="2"/><path d="M5 8h1M8 8h1M11 8h1M14 8h1M6 12h8" stroke-linecap="round"/></svg>',
  eye: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M2 10s3-5.5 8-5.5S18 10 18 10s-3 5.5-8 5.5S2 10 2 10z"/><circle cx="10" cy="10" r="2.4"/></svg>',
  check: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 10.5l3.5 3.5 7.5-8"/></svg>',
  bulb: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M7.6 14.6h4.8M8.2 17.2h3.6M10 2.8a5 5 0 0 0-3.1 8.9c.7.6 1.1 1.4 1.1 2.3h4c0-.9.4-1.7 1.1-2.3A5 5 0 0 0 10 2.8z"/></svg>',
  branch: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="6" cy="4.5" r="1.8"/><circle cx="6" cy="15.5" r="1.8"/><circle cx="14" cy="8" r="1.8"/><path d="M6 6.3v7.4M14 9.8c0 3-8 2.4-8 3.9"/></svg>',
  shield: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2.8 4 5v4.6c0 3.8 2.6 6.3 6 7.6 3.4-1.3 6-3.8 6-7.6V5z"/><path d="m7.3 10 2 2 3.6-4"/></svg>',
  star: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"><path d="m10 2.8 2.2 4.6 5 .6-3.7 3.4 1 5-4.5-2.5-4.5 2.5 1-5L2.8 8l5-.6z"/></svg>',
  flame: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round"><path d="M10 17.2c3 0 5-2 5-4.9 0-3.2-2.6-4.6-3.3-8.5-2.4 1.4-3.6 3.6-3.4 5.6-1-.5-1.6-1.4-1.8-2.5C5.3 8.4 5 10 5 12.3c0 2.9 2 4.9 5 4.9z"/></svg>',
  review: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M15.5 7A6 6 0 1 0 16 12"/><path d="M16 3.5V7h-3.5"/></svg>',
  rest: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M1.8 10S5 4.5 10 4.5 18.2 10 18.2 10 15 15.5 10 15.5 1.8 10 1.8 10z"/><path d="M7.5 10h5"/></svg>',
  target: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7"><circle cx="10" cy="10" r="6.5"/><circle cx="10" cy="10" r="2.5"/></svg>',
  question: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="10" cy="10" r="7.2"/><path d="M7.9 7.8a2.2 2.2 0 1 1 3 2.1c-.6.3-.9.7-.9 1.4v.4"/><circle cx="10" cy="14.3" r=".4" fill="currentColor"/></svg>',
  depth: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3v14M6 13l4 4 4-4"/></svg>',
  plus: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M10 4v12M4 10h12"/></svg>',
  play: '<svg viewBox="0 0 20 20" fill="currentColor"><path d="M6 4.5v11l9-5.5z"/></svg>',
};

// The mark: a board corner under the lamp.
export const MARK_SVG = `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="2" y="7" width="15" height="15" rx="2" fill="var(--sheet-hi)" stroke="var(--ink)" stroke-width="1.5"/><path d="M2.8 7.8h7v7h-7zM9.8 14.8h6.4v6.4H9.8z" fill="var(--ink)"/><circle cx="17" cy="7" r="5" fill="var(--you)"/></svg>`;

/** Small static board for lists and summaries. */
export function miniBoard(fen, { orientation = 'w', label = '', last = null } = {}) {
  const F = 'abcdefgh';
  const rows = fen.split(' ')[0].split('/');
  const map = {};
  rows.forEach((row, r) => { let f = 0; for (const ch of row) { if (/\d/.test(ch)) { f += +ch; continue; } map[F[f] + (8 - r)] = (ch === ch.toUpperCase() ? 'w' : 'b') + ch.toUpperCase(); f++; } });
  let html = '';
  for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) {
    const f = orientation === 'w' ? x : 7 - x, r = orientation === 'w' ? 7 - y : y;
    const sq = F[f] + (r + 1);
    const p = map[sq];
    html += `<i class="${(f + r) % 2 ? 'l' : 'd'}${last && last.includes(sq) ? ' lm' : ''}">${p ? `<img src="${pieceBase()}/${p}.svg" alt="" loading="lazy">` : ''}</i>`;
  }
  return `<div class="mini" role="img" aria-label="${esc(label || 'Position preview')}">${html}</div>`;
}

let glyphId = 0;
/** Mode glyph: a small board under a lamp. Guided is fully lit with its trail drawn; Standard keeps one move; Strict OTB is dark, the board held in your head. */
export function modeGlyph(mode, size = 40) {
  const id = `mg${++glyphId}`;
  let dots = '';
  for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) if ((r + c) % 2) dots += `<rect class="d" x="${8 + c * 6}" y="${8 + r * 6}" width="6" height="6"/>`;
  const halo = { GUIDED: [26, 0.34], STANDARD: [17, 0.24], STRICT_OTB: [0, 0] }[mode];
  const marks = {
    GUIDED: '<path class="a" d="M14 29V19"/><path class="ah" d="m14 15.5-3 4.4h6z"/><path class="a" d="M23 13l4 6" opacity=".55"/><path class="ah" d="m28.6 21.4-4.5-1.6 3.2-2.4z" opacity=".55"/>',
    STANDARD: '<path class="a" d="M17 29V19"/><path class="ah" d="m17 15.5-3 4.4h6z"/>',
    STRICT_OTB: '<circle class="ah" cx="23" cy="17" r="2.2"/>',
  }[mode];
  return `<svg class="mg ${mode.toLowerCase()}" viewBox="0 0 40 40" width="${size}" height="${size}" aria-hidden="true">
    <defs><radialGradient id="${id}"><stop offset="0" stop-color="var(--you)" stop-opacity="${halo[1]}"/><stop offset="1" stop-color="var(--you)" stop-opacity="0"/></radialGradient></defs>
    ${halo[0] ? `<circle cx="20" cy="20" r="${halo[0]}" fill="url(#${id})"/>` : ''}<rect class="b" x="8" y="8" width="24" height="24" rx="2"/>${dots}${marks}</svg>`;
}
export const MODE_STEP = { GUIDED: 1, STANDARD: 2, STRICT_OTB: 3 };
export const steps = (n) => `<span class="rungs" aria-hidden="true">${[1, 2, 3].map((k) => `<i class="${k <= n ? 'on' : ''}"></i>`).join('')}</span>`;

/** Tree glyph: candidates fan out from the root, each line drops one node per move, side branches split off.
 *  spec: [{ d: depth, m: main line, side: [[atMove, length]] }]. Equal u/g across a set keeps sizes comparable. */
export function treeGlyph(spec, { u = 9, g = 12, w, h, r = 2.6 } = {}) {
  let lane = 0, br = '', nd = '', maxL = 0, maxD = 0;
  const X = (l) => r + 2 + l * g, Y = (k) => r + 2 + k * u;
  const curve = (x1, y1, x2, y2) => `M${x1} ${y1} C ${x1} ${y1 + u * 0.7}, ${x2} ${y1 + u * 0.3}, ${x2} ${y2}`;
  const node = (x, k, last, m) => (last ? `<circle class="lf ${m}" cx="${x}" cy="${Y(k)}" r="${r}"/>` : `<circle class="n ${m}" cx="${x}" cy="${Y(k)}" r="${r * 0.8}"/>`);
  for (const c of spec) {
    const L = lane++, m = c.m ? 'm' : '';
    br += `<path class="br ${m}" d="${curve(X(0), Y(0), X(L), Y(1))} V${Y(c.d)}"/>`;
    for (let k = 1; k <= c.d; k++) nd += node(X(L), k, k === c.d, m);
    maxD = Math.max(maxD, c.d);
    for (const [at, len] of c.side ?? []) {
      const S = lane++;
      br += `<path class="br" d="${curve(X(L), Y(at), X(S), Y(at + 1))} V${Y(at + len)}"/>`;
      for (let k = at + 1; k <= at + len; k++) nd += node(X(S), k, k === at + len, '');
      maxD = Math.max(maxD, at + len);
    }
    maxL = lane - 1;
  }
  const cw = X(maxL) + r + 2, W = w ?? cw, H = h ?? Y(maxD) + r + 2, dx = w ? Math.max(0, (W - cw) / 2) : 0;
  return `<svg class="tree" viewBox="${-dx} 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${br}<circle class="rt" cx="${X(0)}" cy="${Y(0)}" r="${r + 0.6}"/>${nd}</svg>`;
}
