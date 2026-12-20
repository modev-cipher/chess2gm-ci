// Analysis tree for the prototype. Shapes follow docs/specification/contracts.ts (NodeSchema/TreeSchema)
// closely enough to demonstrate behaviour; production legality comes from the Rust ChessDomain port,
// here it is the vendored chess.js stand-in.
import { Chess } from './vendor/chess.js';

const FILES = 'abcdefgh';
let seq = 0;
const nid = () => 'n' + (++seq).toString(36) + Math.random().toString(36).slice(2, 5);

export function fenToMailbox(fen) {
  const box = {};
  fen.split(' ')[0].split('/').forEach((row, r) => {
    let f = 0;
    for (const ch of row) {
      if (/\d/.test(ch)) { f += +ch; continue; }
      box[FILES[f] + (8 - r)] = (ch === ch.toUpperCase() ? 'w' : 'b') + ch.toUpperCase();
      f++;
    }
  });
  return box;
}

const sideOf = (fen) => fen.split(' ')[1];

export class AnalysisTree {
  constructor(rootFen, mode) {
    this.rootFen = rootFen;
    this.mode = mode;
    this.nodes = new Map();
    this.committedNodeId = null;
    this.nodes.set('root', {
      id: 'root', parentId: null, children: [], ply: 0, uci: null, san: null, mode, input: 'ROOT',
      fen: rootFen, shadow: fenToMailbox(rootFen), turn: sideOf(rootFen),
      strictlyLegal: true, corruption: null, firstCorruptionPly: null, declaredEval: null, note: '', enteredAtMs: 0,
    });
  }

  get(id) { return this.nodes.get(id); }
  get root() { return this.nodes.get('root'); }
  get candidates() { return this.root.children.map((id) => this.get(id)); }

  path(id) {
    const out = [];
    let n = this.get(id);
    while (n && n.id !== 'root') { out.unshift(n); n = this.get(n.parentId); }
    return out;
  }
  candidateOf(id) { return this.path(id)[0] ?? null; }

  /** Legal moves in the mental position of `parentId` (Guided/Standard only). */
  legalMoves(parentId) {
    const p = this.get(parentId);
    if (!p.fen) return [];
    return new Chess(p.fen).moves({ verbose: true });
  }
  mentalPiece(parentId, sq) {
    const p = this.get(parentId);
    const pc = p.shadow[sq];
    return pc ? { color: pc[0], type: pc[1] } : null;
  }
  sideToMove(parentId) { return this.get(parentId).turn; }

  /**
   * Record a move under parentId.
   * Guided/Standard: validated; returns {error:'ILLEGAL'} when illegal.
   * Strict: never rejected; legality tracked silently.
   */
  addMove(parentId, { from, to, promotion = null, input }) {
    const parent = this.get(parentId);
    const uci = from + to + (promotion ?? '');
    const existing = parent.children.map((c) => this.get(c)).find((c) => c.uci === uci);
    if (existing) return { node: existing, created: false };

    let san = null, fen = null, legal = false;
    if (parent.fen) {
      try {
        const c = new Chess(parent.fen);
        const mv = c.move({ from, to, promotion: promotion ?? undefined });
        san = mv.san; fen = c.fen(); legal = true;
      } catch { legal = false; }
    }
    if (!legal && this.mode !== 'STRICT_OTB') return { error: 'ILLEGAL' };

    // Shadow mailbox: what the player has declared, legal or not.
    const shadow = { ...parent.shadow };
    const piece = shadow[from] ?? null;
    delete shadow[from];
    if (piece) {
      shadow[to] = promotion ? piece[0] + promotion.toUpperCase() : piece;
      if (piece[1] === 'K' && Math.abs(FILES.indexOf(from[0]) - FILES.indexOf(to[0])) === 2) {
        const rank = from[1];
        const [rf, rt] = to[0] === 'g' ? ['h', 'f'] : ['a', 'd'];
        if (shadow[rf + rank]) { shadow[rt + rank] = shadow[rf + rank]; delete shadow[rf + rank]; }
      }
    } else {
      delete shadow[to];
    }

    let corruption = null, firstCorruptionPly = parent.firstCorruptionPly;
    const ply = parent.ply + 1;
    if (!legal) {
      if (!parent.strictlyLegal) corruption = 'INHERITED';
      else if (!piece || piece[0] !== parent.turn) corruption = 'GHOST_ORIGIN';
      else corruption = 'ILLEGAL_GEOMETRY';
      firstCorruptionPly ??= ply;
    }
    if (!san) {
      const letter = piece && piece[1] !== 'P' ? piece[1] : '';
      san = `${letter}${from}–${to}${promotion ? '=' + promotion.toUpperCase() : ''}`;
    }
    const node = {
      id: nid(), parentId, children: [], ply, uci, san, from, to, promotion, mode: this.mode, input,
      fen: legal ? fen : null, shadow, turn: parent.turn === 'w' ? 'b' : 'w',
      strictlyLegal: legal && parent.strictlyLegal, corruption, firstCorruptionPly,
      declaredEval: null, note: '', enteredAtMs: Date.now(), color: parent.turn,
    };
    this.nodes.set(node.id, node);
    parent.children.push(node.id);
    return { node, created: true };
  }

  setEval(id, ev) { const n = this.get(id); if (n && id !== 'root') n.declaredEval = n.declaredEval === ev ? null : ev; }

  prune(id) {
    if (id === 'root') return 'root';
    const n = this.get(id);
    const parent = this.get(n.parentId);
    parent.children = parent.children.filter((c) => c !== id);
    const drop = (x) => { this.get(x).children.forEach(drop); this.nodes.delete(x); };
    drop(id);
    if (this.committedNodeId && !this.nodes.has(this.committedNodeId)) this.committedNodeId = null;
    return parent.id;
  }

  promote(id) {
    // Move a variation to be the first child (main line) of its parent.
    const n = this.get(id); const p = this.get(n.parentId);
    p.children = [id, ...p.children.filter((c) => c !== id)];
  }

  /** Main continuation (first child chain) from a node. */
  mainline(id) {
    const out = [];
    let n = this.get(id);
    while (n && n.children.length) { n = this.get(n.children[0]); out.push(n); }
    return out;
  }

  leafOfLine(id) { const m = this.mainline(id); return m.length ? m[m.length - 1] : this.get(id); }

  /** Display line for a candidate: path to `focusId` if inside it, else its main line. */
  lineFor(candidateId, focusId) {
    const inside = focusId && focusId !== 'root' && this.candidateOf(focusId)?.id === candidateId;
    if (inside) return [...this.path(focusId), ...this.mainline(focusId)];
    return [this.get(candidateId), ...this.mainline(candidateId)];
  }

  countNodes() { return this.nodes.size - 1; }

  snapshot() {
    return {
      rootFen: this.rootFen, mode: this.mode, committedNodeId: this.committedNodeId,
      nodes: [...this.nodes.values()].map((n) => ({ ...n, children: [...n.children], shadow: { ...n.shadow } })),
    };
  }
  static fromSnapshot(s) {
    const t = new AnalysisTree(s.rootFen, s.mode);
    t.nodes = new Map(s.nodes.map((n) => [n.id, { ...n, children: [...n.children], shadow: { ...n.shadow } }]));
    t.committedNodeId = s.committedNodeId;
    return t;
  }
}

export function moveNumberLabel(node, rootFen) {
  // Full-move number label for a node given root fen.
  const parts = rootFen.split(' ');
  const startNo = +parts[5];
  const rootSide = parts[1];
  const idx = node.ply - 1 + (rootSide === 'b' ? 1 : 0);
  const num = startNo + Math.floor(idx / 2);
  const white = idx % 2 === 0;
  return { num, white };
}

export function fenAfter(rootFen, ucis) {
  const c = new Chess(rootFen);
  for (const u of ucis) c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
  return c;
}
