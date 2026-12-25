// Trace illustrations: technical drawings on drafting sheets, coloured only through theme tokens (css/screens.css, .il).
// Rules: graphite line art, one translucent trace sheet, at most one accent with its usual meaning
// (blue = the player's thinking, ochre = the coach), no faces or mascots, and never a training position.

let uid = 0;
const svg = (w, h, label, body, x0 = 0) => {
  const a11y = label ? `role="img" aria-label="${label}"` : 'aria-hidden="true"';
  return `<svg class="il" viewBox="${x0} 0 ${w} ${h}" ${a11y} focusable="false">${body}</svg>`;
};
const hatch = (id, gap = 3) => `<defs><pattern id="${id}" width="${gap}" height="${gap}" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><line class="hl" x1="0" y1="-1" x2="0" y2="${gap + 1}"/></pattern></defs>`;
const pts = (arr) => arr.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');

// Axonometric projection: board units (x right along files, y back along ranks, z up) to drawing space.
const axo = (ox, oy, s) => (x, y, z = 0) => [ox + (x - y) * 0.866 * s, oy + (x + y) * 0.5 * s - z * s];
const quad = (p, x0, y0, x1, y1, z) => [p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z)];
const sqCentre = (p, sq, z) => p('abcdefgh'.indexOf(sq[0]) + 0.5, 8 - Number(sq[1]) + 0.5, z);

function arrowOn(p, from, to, z, cls) {
  const [x1, y1] = sqCentre(p, from, z), [x2, y2] = sqCentre(p, to, z);
  const len = Math.hypot(x2 - x1, y2 - y1), ux = (x2 - x1) / len, uy = (y2 - y1) / len;
  const ex = x2 - ux * 6, ey = y2 - uy * 6;
  return `<line class="ln ${cls}" x1="${x1.toFixed(1)}" y1="${y1.toFixed(1)}" x2="${ex.toFixed(1)}" y2="${ey.toFixed(1)}"/>`
    + `<polygon class="${cls}-f" points="${pts([[x2, y2], [ex - uy * 3.6, ey + ux * 3.6], [ex + uy * 3.6, ey - ux * 3.6]])}"/>`;
}

/** Elevation of a pawn standing at (x, y): the simplest piece, drawn as a turned profile. */
function pawn(x, y, h = 16, cls = '') {
  const w = h * 0.62, r = h * 0.2;
  return `<g class="${cls}"><circle class="ln paper" cx="${x}" cy="${y - h + r}" r="${r}"/>`
    + `<path class="ln paper" d="M${x - w * 0.28} ${y - h + r * 2.1} L${x - w * 0.42} ${y - h * 0.18} L${x - w / 2} ${y - h * 0.18} L${x - w / 2} ${y} L${x + w / 2} ${y} L${x + w / 2} ${y - h * 0.18} L${x + w * 0.42} ${y - h * 0.18} L${x + w * 0.28} ${y - h + r * 2.1} Z"/></g>`;
}

/** Hero: the fixed position, with three trace sheets above it, one move sketched on each. */
export function heroTrace() {
  const id = `il-h${++uid}`;
  const p = axo(180, 112, 11.5);
  const boardOut = quad(p, 0, 0, 8, 8, 0);
  let squares = '';
  for (let f = 0; f < 8; f++) for (let r = 0; r < 8; r++) if ((f + r) % 2) squares += `<polygon class="sq-d" fill="url(#${id})" points="${pts(quad(p, f, r, f + 1, r + 1, 0))}"/>`;
  const levels = [2.6, 5.2, 7.8];
  const moves = [['e2', 'e4', 'you'], ['e7', 'e5', 'them'], ['g1', 'f3', 'you']];
  const corners = [[0, 0], [8, 0], [0, 8]];
  const cons = corners.map(([x, y]) => { const [ax, ay] = p(x, y, 0), [bx, by] = p(x, y, levels[2]); return `<line class="ln cons" x1="${ax}" y1="${ay}" x2="${bx}" y2="${by}"/>`; }).join('');
  const sheets = levels.map((z, i) => {
    const q = quad(p, 0, 0, 8, 8, z);
    const [m0, m1, cls] = moves[i];
    const [lx, ly] = p(0, 8, z);
    return `<g class="lvl lvl-${i + 1}" style="opacity:${[0.55, 0.78, 1][i]}"><polygon class="ln trace" points="${pts(q)}"/>${arrowOn(p, m0, m1, z, cls)}<text x="${(lx - 14).toFixed(1)}" y="${(ly + 3).toFixed(1)}">${i + 1}</text></g>`;
  }).join('');
  const pieces = [['e2', 'w'], ['d2', 'w'], ['f2', 'w'], ['e7', 'b']].map(([sq]) => { const [x, y] = sqCentre(p, sq, 0); return pawn(x, y + 2, 13); }).join('');
  return svg(236, 220, 'A chessboard drawn in projection with three translucent sheets above it; one move is sketched on each sheet while the board below stays unchanged.',
    `${hatch(id, 2.6)}<polygon class="ln paper" points="${pts(boardOut)}"/>${squares}<polygon class="ln" points="${pts(boardOut)}"/>${pieces}${cons}${sheets}`, 62);
}

/** Look across the room: a window, the horizon, and the distance to rest your eyes on. */
export function eyeBreak() {
  return svg(160, 110, '',
    `<rect class="ln paper" x="58" y="10" width="92" height="70" rx="1"/>
     <line class="ln fine" x1="104" y1="10" x2="104" y2="80"/><line class="ln fine" x1="58" y1="45" x2="150" y2="45"/>
     <path class="ln" d="M58 62 C 76 54, 88 58, 100 55 S 128 50, 150 57"/>
     <path class="ln fine" d="M118 55 l0 -9 m-4 4 l4 -5 4 5"/>
     <path class="ln" d="M14 70 q10 -9 20 0 q-10 9 -20 0 z"/><circle class="you-f" cx="24" cy="70" r="2.6"/>
     <line class="ln cons" x1="36" y1="70" x2="58" y2="62"/>
     <line class="ln fine" x1="24" y1="92" x2="150" y2="92"/><path class="ln fine" d="M24 88 v8 M150 88 v8 M30 89 l-6 3 6 3 M144 89 l6 3 -6 3"/>
     <rect class="paper-f" x="70" y="85" width="34" height="14"/><text x="87" y="95" text-anchor="middle">6 m</text>
     <text x="24" y="107">20 s</text>`);
}

/** A blank scoresheet with a trace sheet waiting on it: no games yet. */
export function scoresheet() {
  let rows = '';
  for (let i = 0; i < 7; i++) { const y = 40 + i * 8.4; rows += `<line class="ln fine" x1="30" y1="${y}" x2="96" y2="${y}"/><text x="24" y="${y - 2}" text-anchor="end">${i + 1}</text>`; }
  return svg(160, 110, '',
    `<rect class="ln paper" x="14" y="12" width="92" height="88" rx="1"/><line class="ln fine" x1="63" y1="26" x2="63" y2="96"/><line class="ln" x1="14" y1="26" x2="106" y2="26"/>${rows}
     <rect class="ln trace" x="62" y="20" width="84" height="74" rx="1"/>
     <path class="ln you" d="M80 74 C 92 60, 108 62, 120 46"/><polygon class="you-f" points="124,41 116,44 121,49"/>
     <path class="ln cons" d="M152 4 C 150 14, 146 18, 140 22"/>`);
}

/** Four filed sheets, the top one stamped: the session's work is in. */
export function filedStack() {
  const id = `il-f${++uid}`;
  const sheets = [3, 2, 1, 0].map((i) => `<rect class="ln paper" x="${26 + i * 5}" y="${18 + i * 5}" width="88" height="70" rx="1"/>`).join('');
  let grid = '';
  for (let f = 0; f < 4; f++) for (let r = 0; r < 4; r++) if ((f + r) % 2) grid += `<rect fill="url(#${id})" x="${36 + f * 11}" y="${28 + r * 11}" width="11" height="11"/>`;
  return svg(160, 110, '',
    `${hatch(id, 2.4)}${sheets}<rect class="ln fine" x="36" y="28" width="44" height="44"/>${grid}
     <line class="ln fine" x1="88" y1="34" x2="104" y2="34"/><line class="ln fine" x1="88" y1="42" x2="100" y2="42"/><line class="ln fine" x1="88" y1="50" x2="104" y2="50"/>
     <rect class="ln co" x="94" y="62" width="20" height="20" rx="2" transform="rotate(-8 104 72)"/><path class="ln co" d="M98 72 l4 4 8 -9" transform="rotate(-8 104 72)"/>`);
}

/** A sheet with only a few marks and a bracket: not enough to measure yet. */
export function fewMarks() {
  return svg(160, 110, '',
    `<rect class="ln paper" x="14" y="12" width="132" height="86" rx="1"/>
     <line class="ln fine" x1="28" y1="78" x2="132" y2="78"/><line class="ln fine" x1="28" y1="26" x2="28" y2="78"/>
     <line class="ln cons" x1="28" y1="52" x2="132" y2="52"/>
     <circle class="you-f" cx="44" cy="60" r="3"/><circle class="ln you paper" cx="58" cy="46" r="3"/><circle class="you-f" cx="72" cy="56" r="3"/>
     <path class="ln cons" d="M86 66 h40"/>
     <path class="ln fine" d="M40 86 v4 h36 v-4 M58 90 v3"/><text x="62" y="96">n</text>`);
}

/** Two halves of a sheet out of register: the connection dropped, the drawing is kept. */
export function outOfRegister() {
  return svg(160, 110, '',
    `<rect class="ln paper" x="18" y="18" width="60" height="74" rx="1"/><rect class="ln paper" x="86" y="12" width="56" height="74" rx="1"/>
     <path class="ln" d="M30 70 C 44 56, 58 60, 78 48"/><path class="ln" d="M86 44 C 100 38, 112 40, 128 28"/>
     <line class="ln cons" x1="78" y1="48" x2="86" y2="44"/>
     <path class="ln fine" d="M10 18 h6 M18 10 v6 M144 12 h6 M142 4 v6"/>`);
}

/** A blank sheet with registration marks and a pencil: nothing drawn yet. */
export function blankSheet() {
  return svg(160, 110, '',
    `<rect class="ln paper" x="30" y="14" width="86" height="84" rx="1"/>
     <path class="ln fine" d="M22 14 h6 M30 6 v6 M118 14 h6 M116 6 v6 M22 98 h6 M30 100 v6 M118 98 h6 M116 100 v6"/>
     <g transform="rotate(-38 112 76)"><rect class="ln paper" x="92" y="72" width="44" height="8" rx="1"/><path class="ln" d="M92 72 l-10 4 10 4"/><path class="you-f" d="M85 74.8 l-3 1.2 3 1.2 z"/><line class="ln fine" x1="128" y1="72" x2="128" y2="80"/></g>
     <path class="ln you" d="M48 80 C 58 76, 66 79, 74 74"/>`);
}
