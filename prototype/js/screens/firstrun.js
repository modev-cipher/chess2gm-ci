import { Board } from '../board.js';
import { AnalysisTree } from '../tree.js';
import { pieceBase, fig, numLabel, announce, toast, MARK_SVG } from '../util.js';
import { heroTrace } from '../illustrations.js';

const DEMO_FEN = 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3';

export function mountFirstRun(main, ctx) {
  main.className = 'fr-wrap';
  main.innerHTML = `<div class="fr">
    <div class="fr-copy">
      <a class="wordmark" href="#/today">${MARK_SVG}<span>chess<b>2</b>gm</span></a>
      <figure class="fr-hero il-draw">${heroTrace()}</figure>
      <h1>Calculate with the pieces <em>standing still.</em></h1>
      <p class="lede">chess2gm trains what happens in your head before you move: candidates, the opponent’s best replies, and knowing when a line is really finished.</p>
      <ol class="fr-steps">
        <li><span><b>Record the lines you see.</b> The board never changes while you think.</span></li>
        <li><span><b>Commit your choice.</b> Your first attempt is kept exactly as it is.</span></li>
        <li><span><b>Find what you missed yourself.</b> Help comes only when you ask.</span></li>
        <li><span><b>See the full answer last</b>, with how you got there.</span></li>
      </ol>
      <div class="fr-cta"><button class="plunger go">Try three positions</button><button class="btn quiet signin">I have an account</button></div>
      <p class="muted small" style="margin-top:14px">No sign-up needed. Three positions show how you calculate today — they don’t produce a rating.</p>
    </div>
    <div class="fr-demo">
      <div class="caption-bubble"><span class="coach-mark" aria-hidden="true"></span><span><b>Try it here.</b> Move the knight on f3 to g5 — by dragging, or tapping f3 then g5. The knight stays where it is; the move goes into your line. Then answer for Black.</span></div>
      <div class="fr-board"></div>
      <div class="fr-line" aria-live="polite"></div>
    </div></div>`;

  const tree = new AnalysisTree(DEMO_FEN, 'GUIDED');
  let cursor = 'root';
  const host = main.querySelector('.fr-board');
  const lineEl = main.querySelector('.fr-line');
  const board = new Board(host, {
    pieceBase, announce,
    resolver: {
      policy: () => ({ mode: 'GUIDED', ghost: 'piece', destinationAuto: true, legalMenu: true, annotate: true }),
      ownPieceAt: (sq) => { const n = tree.get(cursor); const p = n.shadow[sq]; return p && p[0] === n.turn ? p : null; },
      movers: (dest) => tree.legalMoves(cursor).filter((m) => m.to === dest).map((m) => ({ from: m.from, piece: m.color + m.piece.toUpperCase() })),
      needsPromotion: () => false,
    },
    onSelect: (sq) => { const marks = {}; tree.legalMoves(cursor).filter((m) => m.from === sq).forEach((m) => (marks[m.to] = m.captured ? 'dest cap' : 'dest')); board.marks = marks; board.render(); },
    onIntent: (i) => {
      const r = tree.addMove(cursor, i);
      if (r.error) { toast('Not possible in the position you’re picturing.'); return { ok: false }; }
      cursor = r.node.id;
      board.marks = { [i.from]: 'trace', [i.to]: 'trace' };
      board.arrows = tree.path(cursor).map((n, k, a) => ({ from: n.from, to: n.to, cls: k === a.length - 1 ? 'you' : 'faint' }));
      const path = tree.path(cursor);
      lineEl.innerHTML = path.map((n, k) => `${numLabel(n, DEMO_FEN, k === 0)}${fig(n.san)}`).join(' ') + `<span class="muted" style="font-weight:500"> · ${tree.get(cursor).turn === 'w' ? 'White' : 'Black'} to move in your head</span>`;
      announce(`Recorded. The board hasn’t changed.`);
      return { ok: true };
    },
  });
  const size = () => host.firstElementChild && board.el.style.setProperty('--bs', Math.floor(Math.min(560, host.parentElement.clientWidth, window.innerHeight * 0.7)) + 'px');
  board.el.dataset.coords = 'frame';
  board.setPosition(DEMO_FEN);
  size();
  const ro = new ResizeObserver(size); ro.observe(main.querySelector('.fr-demo'));
  lineEl.innerHTML = '<span class="muted" style="font-weight:500">Your line will appear here</span>';

  main.addEventListener('click', (e) => {
    if (e.target.closest('.go')) { ctx.session.plan = ['opera', 'saavedra', 'reti']; ctx.session.calibration = true; ctx.startSession(0); }
    if (e.target.closest('.signin')) toast('Sign-in isn’t available yet.');
  });
  return () => ro.disconnect();
}
