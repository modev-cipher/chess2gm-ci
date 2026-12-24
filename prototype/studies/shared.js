// Shared static helpers for the Phase A visual studies (not used by the final prototype).
const FILES = 'abcdefgh';
const PIECE_NAMES = { k: 'king', q: 'queen', r: 'rook', b: 'bishop', n: 'knight', p: 'pawn' };

export function parseFen(fen) {
  const rows = fen.split(' ')[0].split('/');
  const map = {};
  rows.forEach((row, r) => {
    let f = 0;
    for (const ch of row) {
      if (/\d/.test(ch)) { f += +ch; continue; }
      map[FILES[f] + (8 - r)] = { color: ch === ch.toUpperCase() ? 'w' : 'b', type: ch.toLowerCase() };
      f++;
    }
  });
  return map;
}

export function squareXY(sq, orientation = 'w') {
  const f = FILES.indexOf(sq[0]);
  const r = +sq[1] - 1;
  return orientation === 'w' ? { x: f, y: 7 - r } : { x: 7 - f, y: r };
}

/**
 * Render a board into `el`.
 * opts: { orientation, pieceBase, marks: {sq: className}, arrows: [{from,to,cls}], coords: 'inside'|'outside'|'none', ghosts: [sq] }
 */
export function renderBoard(el, fen, opts = {}) {
  const { orientation = 'w', pieceBase = '../assets/pieces/hall', marks = {}, arrows = [], coords = 'inside' } = opts;
  const pos = parseFen(fen);
  el.classList.add('bd');
  el.setAttribute('role', 'img');
  el.setAttribute('aria-label', 'Chess position, ' + (fen.split(' ')[1] === 'w' ? 'White' : 'Black') + ' to move');
  const squares = [];
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 8; x++) {
      const f = orientation === 'w' ? x : 7 - x;
      const r = orientation === 'w' ? 7 - y : y;
      const sq = FILES[f] + (r + 1);
      const light = (f + r) % 2 === 1;
      const p = pos[sq];
      let coord = '';
      if (coords === 'inside') {
        if (x === 0) coord += `<span class="bd-rank">${r + 1}</span>`;
        if (y === 7) coord += `<span class="bd-file">${FILES[f]}</span>`;
      }
      squares.push(
        `<div class="bd-sq ${light ? 'l' : 'd'} ${marks[sq] || ''}" data-sq="${sq}">${coord}${
          p ? `<img class="bd-pc" alt="" draggable="false" src="${pieceBase}/${p.color}${p.type.toUpperCase()}.svg">` : ''
        }</div>`
      );
    }
  }
  const arrowSvg = arrows
    .map(({ from, to, cls = '' }) => {
      const a = squareXY(from, orientation), b = squareXY(to, orientation);
      const x1 = a.x + 0.5, y1 = a.y + 0.5, x2 = b.x + 0.5, y2 = b.y + 0.5;
      const len = Math.hypot(x2 - x1, y2 - y1);
      const ux = (x2 - x1) / len, uy = (y2 - y1) / len;
      const sx = x1 + ux * 0.28, sy = y1 + uy * 0.28;
      const ex = x2 - ux * 0.3, ey = y2 - uy * 0.3;
      return `<g class="bd-arrow ${cls}"><line x1="${sx}" y1="${sy}" x2="${ex}" y2="${ey}"/><polygon points="${x2 - ux * 0.06},${y2 - uy * 0.06} ${ex - uy * 0.2},${ey + ux * 0.2} ${ex + uy * 0.2},${ey - ux * 0.2}"/></g>`;
    })
    .join('');
  el.innerHTML = `<div class="bd-grid">${squares.join('')}</div><svg class="bd-arrows" viewBox="0 0 8 8" aria-hidden="true">${arrowSvg}</svg>`;
}

// Figurine notation: replaces piece letters in SAN with inline SVG pieces of the active set.
export function figurine(san, color, pieceBase = '../assets/pieces/hall') {
  return san.replace(/^([KQRBN])/, (m) => `<i class="fig" role="img" aria-label="${PIECE_NAMES[m.toLowerCase()]}" style="--fig:url(${pieceBase}/w${m}.svg)"></i>`);
}

// Sample analysis used by all three studies: Opera Game, move 13, White to move.
export const STUDY = {
  fen: '3rkb1r/p2nqppp/5n2/1B2p1B1/4P3/1Q6/PPP2PPP/2KR3R w k - 3 13',
  candidates: [
    {
      id: 'A',
      moves: ['Rxd7', 'Rxd7', 'Rd1', 'Qe6', 'Bxd7+', 'Nxd7'],
      eval: null,
      current: true,
      note: '',
    },
    { id: 'B', moves: ['Bxf6', 'Qxf6', 'Rxd7', 'Rxd7'], eval: '=', note: 'trades, nothing forced' },
    { id: 'C', moves: ['Qa4'], eval: 'UNCLEAR', note: '' },
  ],
  startMove: 13,
};

export function lineTokens(c, startMove = 13) {
  // returns [{num, san, color}]
  return c.moves.map((san, i) => ({
    num: startMove + Math.floor(i / 2),
    color: i % 2 === 0 ? 'w' : 'b',
    san,
    i,
  }));
}

export const EVAL_LABEL = {
  '+-': 'White winning',
  '+/-': 'White better',
  '=': 'Equal',
  '-/+': 'Black better',
  '-+': 'Black winning',
  UNCLEAR: 'Unclear',
};
export const EVAL_GLYPH = { '+-': '+−', '+/-': '±', '=': '=', '-/+': '∓', '-+': '−+', UNCLEAR: '∞' };
