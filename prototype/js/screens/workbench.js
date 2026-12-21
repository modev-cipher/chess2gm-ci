// The calculation workbench ("table mode"): orientation → analysis → commit → audit → self-check →
// pinpoint → sparring → receipt. All chess facts come from the tree (chess.js stand-in) or fixtures.
import { Board } from '../board.js';
import { eyeBreak, outOfRegister } from '../illustrations.js';
import { AnalysisTree, fenToMailbox, fenAfter } from '../tree.js';
import { Chess } from '../vendor/chess.js';
import { receiptFacts, coachNote, whyQuestions } from '../coach.js';
import { term } from '../glossary.js';
import { POSITIONS, EVAL_ORDER, EVAL_GLYPH, EVAL_LABEL } from '../fixtures/positions.js';
import { auditTree, selfCheckView, pinpointView } from '../audit-fixture.js';
import { CONFIDENCE, PLAN_REVIEWS, nextReview, relDay, isKept, toggleKept } from '../learning.js';
import { settings, saveSettings, pieceBase, fig, numLabel, moveNo, esc, $, $$, h, announce, toast, fmtClock, deepFreeze, sleep, reducedMotion, ICONS, MARK_SVG, DEV, modeGlyph, steps, MODE_STEP, treeGlyph } from '../util.js';

const MODES = {
  GUIDED: { label: 'Guided', short: 'Legal moves are checked. Destinations and the last four moves are drawn. Checkpoints are verified straight away.', ghost: 'piece', destinationAuto: true, legalMenu: true, validate: true, checkpoint: 'verify', reminder: true, dests: true, path: true },
  STANDARD: { label: 'Standard', short: 'Legal moves are checked. Only the last move is drawn; the rest of the line is yours to hold. Anchors are checked after you submit.', ghost: 'ring', destinationAuto: true, legalMenu: true, validate: true, checkpoint: 'anchor', reminder: true, dests: false, path: false },
  STRICT_OTB: { label: 'Strict OTB', short: 'Like over the board: name the square a piece leaves and the square it reaches. Nothing is checked or hinted until you submit.', ghost: 'cross', destinationAuto: false, legalMenu: false, validate: false, checkpoint: 'off', reminder: false, dests: false, path: false },
};
const OUTCOME_COPY = {
  INITIAL_SUCCESS: { title: 'Sound on the first attempt', sub: 'Your first submission held up.' },
  UNASSISTED_CORRECTION: { title: 'Found and fixed on your own', sub: 'You repaired your analysis without a pinpoint.' },
  ASSISTED_CORRECTION: { title: 'Resolved with help', sub: 'You worked it out after the problem was pinpointed.' },
  GIVEN_UP: { title: 'Solution shown', sub: 'You ended the position. Your attempts are kept as evidence.' },
};
export const FAULT_COPY = {
  NONE_SOUND: 'No fault found',
  CANDIDATE_OMISSION_BLUNDER: 'The strongest candidate was missing',
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: 'Missed the opponent’s defence',
  ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP: 'Missed a stalemate defence after promotion',
  POST_PROMOTION_HORIZON_STOP: 'Line stopped at the promotion',
  ENDGAME_TEMPO_OR_BAHR_MISCOUNT: 'King race miscounted',
  PASSIVE_RETREAT_BIAS: 'Chose a passive plan',
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: 'Line was right, evaluation wasn’t',
  RETAINED_IMAGE_FAULT: 'A piece was moved from a square it had already left',
  ILLEGAL_IMAGINED_MOVE: 'An imagined move wasn’t possible in that position',
};

let runSeq = 0;
function newRun(pos, mode, linkedFrom = null) {
  return {
    runId: `run-${pos.id}-${++runSeq}`, positionId: pos.id, mode, linkedFrom,
    tree: new AnalysisTree(pos.fen, mode), cursor: 'root',
    stage: 'ORIENTATION', attempts: [], assistance: [], outcome: null,
    elapsed: 0, startedAt: Date.now(), retriesSinceFirst: 0, checkpoints: [],
    views: [], spar: null, peeks: [],
  };
}

export function mountWorkbench(main, ctx) {
  const { session } = ctx;
  if (session.status !== 'active') { session.status = 'active'; session.startedAt ??= Date.now(); }
  session.breakAt ??= Date.now();
  const posId = session.plan[session.index];
  const pos = POSITIONS[posId];
  let run = session.runs[posId] ??= newRun(pos, session.mode ?? settings.defaultMode);
  const demo = (window.__c2gmDemo ??= { failAudit: false });
  let cpMarks = null; // Set of squares while in checkpoint mode
  let confirmCommit = false;
  let confidence = null;
  let reminderOpen = false;
  let traceTimer = null;
  let lastEntered = null;
  let receiptPly = null;
  let whyCache = [];
  let paused = false;
  let orientationSet = false;
  let peekOpen = false;
  let strictOrigin = null;

  const policy = () => MODES[run.mode];
  const tree = () => run.tree;
  const cur = () => tree().get(run.cursor);
  const live = () => run.stage === 'SPARRING' || run.stage === 'RECEIPT';

  main.className = 'wb';
  // Three columns locked to the board: a shared header row, then cards that run from the board's top edge to the verdict's bottom edge.
  main.innerHTML = `
    <header class="wb-top">
      <div class="wb-top-l"><a class="wordmark sm" href="#/today" aria-label="Leave session and go home">${MARK_SVG}</a></div>
      <div class="wb-progress"></div>
      <div class="wb-top-r">
        ${DEV ? '<button class="chip fixture demo-fab" aria-haspopup="dialog" title="Dev controls and payload inspector">Dev</button>' : ''}
        <button class="wb-mode" aria-haspopup="dialog"></button>
        <span class="wb-clock mono" aria-label="Elapsed time on this position"></span>
        <button class="iconbtn wb-pause" aria-label="Pause">${ICONS.pause}</button>
      </div>
    </header>
    <div class="wb-desk">
      <div class="colh c1 wb-lines-h"><h2>Lines</h2><span class="chip wb-lines-n"></span></div>
      <div class="wb-tabs c2"></div>
      <div class="colh c3"><h2 class="wb-side-t">Now</h2><span class="chip wb-att"></span></div>
      <aside class="card wb-lines c1" aria-label="Your lines"></aside>
      <section class="wb-boardbox c2" aria-label="Board"><div class="wb-board"></div></section>
      <div class="wb-below c2"><div class="wb-strip"></div><div class="wb-verdict"></div></div>
      <aside class="card wb-side c3" aria-label="Your analysis">
        <div class="wb-scroll">
          <div class="wb-task" aria-live="polite"></div>
          <div class="wb-right"></div>
          <div class="wb-tools"></div>
          <div class="wb-facts"></div>
        </div>
        <div class="wb-foot"></div>
      </aside>
    </div>
    <div class="wb-paused" hidden><div><div class="eyebrow">Paused</div><h2>The board is covered while the clock is stopped.</h2><button class="plunger ink wb-resume">Resume</button></div></div>`;

  const els = {
    progress: $('.wb-progress', main), mode: $('.wb-mode', main), clock: $('.wb-clock', main),
    lines: $('.wb-lines', main), linesN: $('.wb-lines-n', main), tabs: $('.wb-tabs', main), side: $('.wb-side-t', main), att: $('.wb-att', main),
    right: $('.wb-right', main), strip: $('.wb-strip', main), verdict: $('.wb-verdict', main), facts: $('.wb-facts', main),
    task: $('.wb-task', main), tools: $('.wb-tools', main), foot: $('.wb-foot', main),
    boardEl: $('.wb-board', main), paused: $('.wb-paused', main),
  };

  // ---------------- Board ----------------
  const board = new Board(els.boardEl, {
    pieceBase,
    announce,
    resolver: {
      policy: () => {
        const input = { allowDrag: settings.input !== 'click', allowTap: settings.input !== 'drag' };
        if (live()) return { mode: 'LIVE', ghost: 'piece', destinationAuto: true, legalMenu: true, annotate: true, ...input };
        return { mode: run.mode, ...policy(), destinationAuto: policy().destinationAuto && settings.destFirst !== false, annotate: run.mode !== 'STRICT_OTB', ...input };
      },
      ownPieceAt: (sq) => {
        if (live()) { const c = run.spar?.chess; if (!c) return null; const p = c.get(sq); return p && p.color === c.turn() ? p.color + p.type.toUpperCase() : null; }
        const n = cur();
        const pc = n.shadow[sq];
        return pc && pc[0] === n.turn ? pc : null;
      },
      movers: (dest) => {
        if (live()) return run.spar.chess.moves({ verbose: true }).filter((m) => m.to === dest).map((m) => ({ from: m.from, piece: m.color + m.piece.toUpperCase() })).filter((m, i, a) => a.findIndex((x) => x.from === m.from) === i);
        return tree().legalMoves(run.cursor).filter((m) => m.to === dest).map((m) => ({ from: m.from, piece: m.color + m.piece.toUpperCase() })).filter((m, i, a) => a.findIndex((x) => x.from === m.from) === i);
      },
      needsPromotion: (from, to) => {
        const pc = live() ? (() => { const p = run.spar.chess.get(from); return p ? p.color + p.type.toUpperCase() : null; })() : cur().shadow[from];
        if (!pc || pc[1] !== 'P') return false;
        if (!(to[1] === '8' || to[1] === '1')) return false;
        if (live() || policy().validate) {
          const moves = live() ? run.spar.chess.moves({ verbose: true }) : tree().legalMoves(run.cursor);
          return moves.some((m) => m.from === from && m.to === to && m.promotion);
        }
        return true; // Strict: explicit choice whenever a pawn reaches the last rank
      },
      promotionColor: (from) => (live() ? run.spar.chess.turn() : cur().turn),
    },
    onSelect: (sq) => {
      if (!live() && policy().dests) {
        const marks = baseMarks();
        tree().legalMoves(run.cursor).filter((m) => m.from === sq).forEach((m) => (marks[m.to] = (marks[m.to] ?? '') + (m.captured ? ' dest cap' : ' dest')));
        board.marks = marks; board.render();
      }
      if (run.mode === 'STRICT_OTB' && !live()) { const m = baseMarks(); m[sq] = 'reg'; board.marks = m; board.render(); strictOrigin = sq; renderStrip(); announce(`Origin ${sq}. Now the destination.`); }
    },
    onIntent: (intent) => (live() ? sparMove(intent) : recordMove(intent)),
    onCancel: () => { strictOrigin = null; renderBoard(); renderStrip(); announce('Cancelled. Nothing recorded.'); },
    onReject: ({ reason, sq }) => { if (reason === 'NO_MOVER') toast(`No piece of yours can reach ${sq} from here.`); },
    onSquare: (sq) => toggleCp(sq),
  });

  function baseMarks() {
    const m = {};
    if (run.stage === 'PINPOINT' || (run.stage === 'SPARRING' && run.pinpoint)) run.pinpoint?.highlightSquares.forEach((s) => (m[s] = 'coach'));
    if (run.hintSquares) run.hintSquares.forEach((s) => (m[s] = (m[s] ?? '') + ' hint'));
    if (cpMarks) cpMarks.forEach((s) => (m[s] = 'mark-cp'));
    if (run.cpResult) Object.entries(run.cpResult).forEach(([s, c]) => (m[s] = c));
    if (live() && run.spar?.last) { m[run.spar.last.from] = 'lastmove'; m[run.spar.last.to] = 'lastmove'; }
    if (live() && run.spar?.chess?.inCheck()) {
      const b = run.spar.chess.board().flat().find((p) => p && p.type === 'k' && p.color === run.spar.chess.turn());
      if (b) m[b.square] = (m[b.square] ?? '') + ' check';
    }
    return m;
  }

  function renderBoard() {
    const bEl = els.boardEl;
    if (!orientationSet) { orientationSet = true; board.orientation = pos.fen.split(' ')[1]; }
    bEl.dataset.coords = settings.coords;
    bEl.classList.toggle('live', run.stage === 'SPARRING');
    const compact = window.matchMedia('(max-width: 899px)').matches;
    bEl.dataset.frame = compact ? 'thin' : 'full';
    if (compact && settings.coords === 'frame') bEl.dataset.coords = 'inside';
    if (run.stage === 'RECEIPT') {
      const line = receiptLine();
      const c = new Chess(pos.fen);
      line.slice(0, receiptPly ?? 0).forEach((u) => c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] }));
      board.setMode('off');
      board.fen = c.fen();
      const marks = {};
      if (receiptPly) { const u = line[receiptPly - 1]; marks[u.slice(0, 2)] = 'lastmove'; marks[u.slice(2, 4)] = 'lastmove'; }
      board.marks = marks;
      board.arrows = receiptPly ? [] : [{ from: line[0].slice(0, 2), to: line[0].slice(2, 4), cls: 'best' }];
      board.render();
      return;
    }
    if (run.stage === 'SPARRING') {
      board.fen = run.spar.chess.fen();
      board.setMode(run.spar.busy || run.spar.done ? 'off' : 'input');
      board.marks = baseMarks(); board.arrows = run.spar.arrows ?? []; board.badges = run.spar.badge ?? {}; board.render();
      if (run.spar.badge) { const b = run.spar.badge; setTimeout(() => { if (run.spar?.badge === b) { run.spar.badge = null; board.setBadges({}); } }, 1400); }
      return;
    }
    board.fen = run.stage === 'PINPOINT' && run.pinpoint ? run.pinpoint.currentFen : pos.fen;
    const editable = run.stage === 'ORIENTATION' || run.stage === 'ANALYZING';
    board.setMode(cpMarks ? 'mark' : editable && !paused ? 'input' : 'off');
    const marks = baseMarks();
    // The opponent's last move is context for the start position only, in a neutral tone so it can't be read as your analysis.
    if (pos.previous && editable && run.cursor === 'root') { marks[pos.previous.from] = (marks[pos.previous.from] ?? '') + ' prevmove'; marks[pos.previous.to] = (marks[pos.previous.to] ?? '') + ' prevmove'; }
    const arrows = [];
    if (run.stage === 'PINPOINT' && run.pinpoint) {
      const n = tree().get(run.pinpoint.breakdownNodeId);
      if (n?.from && run.mode !== 'STRICT_OTB') arrows.push({ from: n.from, to: n.to, cls: 'coach' });
    }
    if (editable && policy().path && run.cursor !== 'root') {
      // Guided learning aid: the last four moves of the line, numbered and fading; your side in amber, the replies in chalk.
      tree().path(run.cursor).forEach((n, i, arr) => { const age = arr.length - 1 - i; if (age < 4) arrows.push({ from: n.from, to: n.to, n: i + 1, age, cls: n.color === tree().root.turn ? 'you' : 'them' }); });
    }
    if (editable && run.mode === 'STANDARD' && run.cursor !== 'root' && !cpMarks) {
      const n = cur();
      arrows.push({ from: n.from, to: n.to, cls: n.color === tree().root.turn ? 'you' : 'them' });
    }
    if (editable && lastEntered && run.mode === 'STRICT_OTB') {
      marks[lastEntered.from] = 'reg'; marks[lastEntered.to] = 'reg';
    }
    board.marks = marks; board.arrows = arrows; board.render();
  }

  // ---------------- Recording ----------------
  function recordMove(intent) {
    if (!(run.stage === 'ORIENTATION' || run.stage === 'ANALYZING')) return { ok: false };
    const res = tree().addMove(run.cursor, { ...intent });
    if (res.error) {
      toast('That move isn’t possible in the position you’re picturing.');
      announce('Not a legal move here. Nothing recorded.');
      return { ok: false };
    }
    if (run.stage === 'ORIENTATION') run.stage = 'ANALYZING';
    run.cursor = res.node.id;
    lastEntered = { from: intent.from, to: intent.to };
    strictOrigin = null; peekOpen = false;
    clearTimeout(traceTimer);
    traceTimer = setTimeout(() => { lastEntered = run.mode === 'STRICT_OTB' ? null : lastEntered; if (run.mode === 'STRICT_OTB') renderBoard(); }, 700);
    confirmCommit = false; reminderOpen = false;
    announce(`Recorded ${spoken(res.node)}.${res.created ? '' : ' Already in your analysis.'}`);
    renderAll();
    return { ok: true };
  }

  function spoken(n) {
    if (run.mode === 'STRICT_OTB') return `${n.from} to ${n.to}${n.promotion ? ', promoting to ' + { q: 'queen', r: 'rook', b: 'bishop', n: 'knight' }[n.promotion] : ''}`;
    return n.san.replace('x', ' takes ').replace('+', ' check').replace('#', ' mate').replace('=', ' promotes to ');
  }
  /** Notation shown to the learner. Strict uses one coordinate style for every move so nothing hints at legality. */
  function noteSan(n) {
    if (run.mode === 'STRICT_OTB' && n.from) {
      const p = tree().get(n.parentId).shadow[n.from];
      const letter = p && p[1] !== 'P' ? p[1] : '';
      return fig(`${letter}${n.from}–${n.to}${n.promotion ? '=' + n.promotion.toUpperCase() : ''}`);
    }
    return fig(n.san);
  }

  // ---------------- Navigation ----------------
  function go(id) { if (!tree().get(id)) return; run.cursor = id; lastEntered = null; cpMarks = null; run.cpResult = null; peekOpen = false; strictOrigin = null; board.cancel(true); renderAll(); }
  function step(dir) {
    const n = cur();
    if (dir < 0 && n.parentId) go(n.parentId);
    if (dir > 0 && n.children.length) go(n.children[0]);
  }
  function sibling(dir) {
    const n = cur(); if (!n.parentId) return;
    const sibs = tree().get(n.parentId).children; const i = sibs.indexOf(n.id);
    const j = i + dir; if (j >= 0 && j < sibs.length) go(sibs[j]);
  }

  // ---------------- Tree ops ----------------
  function setEval(ev) {
    if (run.cursor === 'root') { toast('Evaluations belong to a position inside a line. Step into a line first.'); return; }
    tree().setEval(run.cursor, ev);
    const e = cur().declaredEval;
    announce(e ? `Evaluation: ${EVAL_LABEL[e]}.` : 'Evaluation cleared.');
    renderAll();
  }
  let undoSnap = null;
  function deleteMove() {
    if (run.cursor === 'root') return;
    undoSnap = tree().snapshot();
    const n = cur();
    const label = n.san;
    run.cursor = tree().prune(run.cursor);
    renderAll();
    toastAction(`Deleted ${esc(label)} and what followed.`, 'Undo', () => { run.tree = AnalysisTree.fromSnapshot(undoSnap); run.cursor = n.id; renderAll(); });
  }
  function transferToRoot() {
    const n = cur();
    if (n.ply < 2) return;
    const res = tree().addMove('root', { from: n.from, to: n.to, promotion: n.promotion, input: 'ORIGIN_TARGET_TAP' });
    if (res.error) { toast('That move isn’t possible from the start position.'); return; }
    run.cursor = res.node.id;
    announce('Added as a new candidate from the start position.');
    toast(res.created ? 'Tried as a first move — new candidate added.' : 'That first move is already a candidate.');
    renderAll();
  }
  function pickCommit(id) { tree().committedNodeId = tree().committedNodeId === id ? null : id; confirmCommit = false; reminderOpen = false; renderAll(); }

  // ---------------- Checkpoints ----------------
  function startCheckpoint() {
    if (run.cursor === 'root') { toast('Step into a line first — a checkpoint records the board in your head at that point.'); return; }
    cpMarks = new Set(); run.cpResult = null; renderAll();
    announce('Checkpoint. Mark every square that is different from the start position. Press Done when finished.');
  }
  function toggleCp(sq) { if (!cpMarks) return; cpMarks.has(sq) ? cpMarks.delete(sq) : cpMarks.add(sq); renderBoard(); renderTask(); }
  function finishCheckpoint() {
    const n = cur();
    const rootBox = fenToMailbox(pos.fen);
    const changed = new Set(Object.keys({ ...rootBox, ...n.shadow }).filter((s) => rootBox[s] !== n.shadow[s]));
    const declared = [...cpMarks];
    const verify = policy().checkpoint === 'verify';
    const passed = verify ? declared.length === changed.size && declared.every((s) => changed.has(s)) : null;
    run.checkpoints.push({ checkpointId: 'cp' + run.checkpoints.length, runId: run.runId, nodeId: n.id, mode: run.mode, declaredAtMs: Date.now() - run.startedAt,
      movedPieces: [], removedSquares: declared, pawnFilesChanged: [], phase: 'ANALYSIS', assessed: verify, passed, verificationVisibleToLearner: verify });
    cpMarks = null;
    if (verify) {
      const res = {};
      changed.forEach((s) => (res[s] = declared.includes(s) ? 'cp-ok' : 'cp-miss'));
      declared.filter((s) => !changed.has(s)).forEach((s) => (res[s] = 'cp-extra'));
      run.cpResult = res;
      const found = declared.filter((s) => changed.has(s)).length;
      run.cpMessage = passed ? `Exactly right — ${changed.size} squares changed.` : `${found} of ${changed.size} changed squares marked${declared.length - found ? `, ${declared.length - found} unchanged square${declared.length - found > 1 ? 's' : ''} marked` : ''}. Solid green squares are ones you found; striped ones you missed.`;
    } else {
      run.cpMessage = 'Anchor saved. It’s checked after you submit, together with the rest of your analysis.';
    }
    announce(run.cpMessage);
    renderAll();
  }

  // ---------------- Commit & audit ----------------
  function commit() {
    const t = tree();
    if (!t.candidates.length) { toast('Record at least one candidate move first.'); return; }
    if (!t.committedNodeId) {
      if (t.candidates.length === 1) t.committedNodeId = t.candidates[0].id;
      else { $$('.pick .seg', main).forEach((b) => { b.classList.remove('flash'); void b.offsetWidth; b.classList.add('flash'); }); toast('Choose the line you would play.'); return; }
    }
    if (policy().reminder && t.candidates.length === 1 && !reminderOpen && !confirmCommit) { reminderOpen = true; renderAll(); return; }
    if (!confirmCommit) { confirmCommit = true; reminderOpen = false; renderAll(); $('.commit-yes', main)?.focus(); return; }
    submitAttempt();
  }
  async function submitAttempt() {
    const t = tree();
    const attemptIndex = run.attempts.length + 1;
    const snapshot = deepFreeze(t.snapshot());
    run.attempts.push({ attemptIndex, snapshot, confidence, submittedAtMs: Date.now() - run.startedAt, mode: run.mode, audit: null, idempotencyKey: `${run.runId}:${attemptIndex}` });
    confirmCommit = false;
    confidence = null;
    run.stage = 'AUDITING';
    run.auditStep = 0;
    renderAll();
    await runAudit();
  }
  async function runAudit() {
    const steps = [600, 700, 1100];
    for (let i = 0; i < steps.length; i++) {
      run.auditStep = i; renderRight();
      await sleep(reducedMotion() ? 150 : steps[i]);
      if (run.stage !== 'AUDITING') return; // cancelled / left
      if (i === 1 && demo.failAudit) { run.stage = 'RECOVERABLE_ERROR'; renderAll(); return; }
    }
    const attempt = run.attempts[run.attempts.length - 1];
    const audit = auditTree(pos, AnalysisTree.fromSnapshot(attempt.snapshot));
    attempt.audit = deepFreeze(audit);
    if (audit.sound) {
      resolve(run.attempts.length === 1 ? 'INITIAL_SUCCESS' : run.assistance.length ? 'ASSISTED_CORRECTION' : 'UNASSISTED_CORRECTION');
      return;
    }
    if (run.attempts.length > 1) run.retriesSinceFirst++;
    run.stage = 'SELF_CHECK';
    const view = selfCheckView(attempt.attemptIndex, run.retriesSinceFirst);
    run.views.push({ stage: 'SELF_CHECK', payload: view });
    window.__c2gmLastView = view;
    renderAll();
    announce('Submitted. Your analysis has a problem worth finding. Recheck it, or ask for help.');
  }
  function retry() {
    const last = run.attempts[run.attempts.length - 1];
    run.tree = AnalysisTree.fromSnapshot(last.snapshot);
    run.tree.committedNodeId = last.snapshot.committedNodeId;
    run.stage = 'ANALYZING'; run.cursor = 'root'; run.pinpoint = run.stage === 'PINPOINT' ? run.pinpoint : run.pinpoint;
    run.hintSquares = null;
    renderAll();
    announce(`Attempt ${run.attempts.length + 1}. Attempt 1 is kept exactly as you submitted it.`);
  }
  function requestHelp() {
    const attempt = latestAudited();
    run.assistance.push({ eventId: 'as' + run.assistance.length, tier: 'PINPOINT', deliveredAtMs: Date.now() - run.startedAt, attemptIndex: attempt.attemptIndex });
    const view = pinpointView(attempt.audit, AnalysisTree.fromSnapshot(attempt.snapshot));
    run.pinpoint = view;
    run.views.push({ stage: 'PINPOINT', payload: view });
    window.__c2gmLastView = view;
    run.stage = 'PINPOINT';
    run.cursor = view.breakdownNodeId;
    run.tree = AnalysisTree.fromSnapshot(attempt.snapshot);
    renderAll();
    announce(`Pinpoint: ${view.question}`);
  }
  const latestAudited = () => [...run.attempts].reverse().find((a) => a.audit);

  function startSparring() {
    const attempt = latestAudited();
    const a = pos.audit;
    const rule = attempt.audit.rule;
    let steps, startFen;
    if (rule.kind === 'corruption' || rule.kind === 'eval') {
      const t = AnalysisTree.fromSnapshot(attempt.snapshot);
      const bn = t.get(attempt.audit.breakdownNodeId);
      const parent = t.get(bn.parentId);
      startFen = parent.fen ?? pos.fen;
      steps = [{ expect: '*', resolves: true }];
    } else {
      const from = rule.sparFrom ?? (rule.kind === 'wrongRoot' ? 0 : 0);
      const all = rule.spar ?? a.spar;
      steps = []; let consumed = 0;
      for (const s of all) { if (consumed >= from) steps.push(s); consumed += s.auto ? s.auto.length : 1; }
      startFen = fenAfter(pos.fen, a.keyLine.slice(0, from)).fen();
    }
    run.spar = { chess: new Chess(startFen), steps, i: 0, log: [], arrows: [], busy: false, done: false, startFen };
    run.spar.log.push({ who: 'coach', text: rule.kind === 'trap' || rule.kind === 'short' ? 'This is the position just before your line goes wrong. The board is live now — pieces move. Find the move that keeps the win.' : 'The board is live now — pieces move. Play the move you would choose here.' });
    run.stage = 'SPARRING';
    renderAll();
    advanceSpar();
  }
  async function advanceSpar() {
    const s = run.spar;
    while (s.i < s.steps.length && !s.steps[s.i].expect) {
      const st = s.steps[s.i];
      s.busy = true; renderAll();
      const moves = st.reply ? [st.reply] : st.auto;
      if (st.say) s.log.push({ who: 'coach', text: st.say });
      for (const u of moves) {
        await sleep(reducedMotion() ? 60 : st.auto ? 420 : 650);
        const m = s.chess.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
        s.last = m; s.log.push({ who: m.color === pos.fen.split(' ')[1] ? 'you-auto' : 'them', san: m.san, num: m.color });
        renderAll();
      }
      s.i++;
    }
    s.busy = false; renderAll();
  }
  function sparMove(intent) {
    const s = run.spar;
    if (s.busy || s.done) return { ok: false };
    const st = s.steps[s.i];
    let mv;
    try { mv = new Chess(s.chess.fen()).move({ from: intent.from, to: intent.to, promotion: intent.promotion ?? undefined }); } catch { toast('Not a legal move.'); return { ok: false }; }
    const uci = intent.from + intent.to + (intent.promotion ?? '');
    const accepted = st.expect === '*' || st.expect.includes(uci);
    if (!accepted) {
      const text = typeof st.wrong === 'string' ? st.wrong : st.wrong?.[uci] ?? st.wrong?.default ?? 'That lets the opponent off the hook. Look again.';
      s.log.push({ who: 'you', san: mv.san, wrong: true });
      board.setBadges({ [intent.to]: 'no' }); setTimeout(() => board.setBadges({}), 1400);
      s.log.push({ who: 'coach', text });
      const demoLine = st.demo?.[uci];
      if (demoLine) playDemo(uci, demoLine, st.demoBack);
      else renderAll();
      return { ok: true };
    }
    const m = s.chess.move({ from: intent.from, to: intent.to, promotion: intent.promotion ?? undefined });
    s.last = m; s.log.push({ who: 'you', san: m.san });
    s.badge = { [m.to]: 'ok' };
    s.i++;
    if (st.resolves || s.i >= s.steps.length) {
      s.done = true;
      s.log.push({ who: 'coach', text: 'That’s it. You found it on the board.' });
      renderAll();
      setTimeout(() => resolve('ASSISTED_CORRECTION'), reducedMotion() ? 100 : 900);
      return { ok: true };
    }
    renderAll();
    advanceSpar();
    return { ok: true };
  }
  async function playDemo(firstUci, line, backText = 'Back to the position. Try another promotion.') {
    const s = run.spar; const back = s.chess.fen(); s.busy = true;
    const c = s.chess;
    const seq = [firstUci, ...line];
    for (const u of seq) {
      await sleep(reducedMotion() ? 60 : 600);
      const m = c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
      s.last = m; renderAll();
    }
    if (c.isStalemate()) { s.log.push({ who: 'coach', text: 'Stalemate. Black has no legal move and isn’t in check.' }); renderAll(); }
    await sleep(reducedMotion() ? 100 : 1500);
    s.chess = new Chess(back); s.last = null; s.busy = false;
    s.log.push({ who: 'coach', text: backText });
    renderAll();
  }
  function strongerHint() {
    const rule = latestAudited().audit.rule;
    if (run.assistance.some((x) => x.tier === 'GEOMETRIC_HINT')) return;
    run.assistance.push({ eventId: 'as' + run.assistance.length, tier: 'GEOMETRIC_HINT', deliveredAtMs: Date.now() - run.startedAt });
    run.hintSquares = rule.hintSquares ?? [];
    run.spar?.log.push({ who: 'coach', text: rule.hint, hint: true });
    renderAll();
  }
  function giveUp() {
    dialog(`<h2>End this position and see the solution?</h2><p>Your attempts stay recorded as they are. The receipt will show the full answer.</p>`, [
      { label: 'Keep working', cls: 'btn' },
      { label: 'Show the solution', cls: 'plunger ink', act: () => { run.assistance.push({ eventId: 'as' + run.assistance.length, tier: 'SOLUTION', deliveredAtMs: Date.now() - run.startedAt }); resolve('GIVEN_UP'); } },
    ]);
  }
  function resolve(outcome) {
    run.frozenAt = elapsedNow();
    run.outcome = outcome;
    run.stage = 'RESOLVED';
    const a1 = run.attempts[0];
    session.results[pos.id] = {
      outcome, mode: run.mode, attempts: run.attempts.length,
      attempt1Fault: a1?.audit?.primaryFault ?? null, attempt1Sound: a1?.audit?.sound ?? null,
      highestTier: run.assistance.map((x) => x.tier).pop() ?? null,
      elapsed: elapsedNow(), base1: a1?.audit?.grade.basePoints ?? null,
      review: !!PLAN_REVIEWS[pos.id], confidence: a1?.confidence ?? null,
    };
    renderAll();
    announce(OUTCOME_COPY[outcome].title + '. Your receipt is ready.');
  }
  function openReceipt() { run.stage = 'RECEIPT'; receiptPly = 0; run.hintSquares = null; renderAll(); main.querySelector('.rc')?.focus(); }
  function nextPosition() {
    if (session.index < session.plan.length - 1) { session.index++; ctx.navigate('#/session?p=' + session.index); }
    else { session.status = 'finished'; ctx.navigate('#/summary'); }
  }
  function leave() {
    dialog(`<h2>Leave this position?</h2><p>It will be marked as skipped and no credit is recorded. You can come back to it from Today.</p>`, [
      { label: 'Stay', cls: 'btn' },
      { label: 'Leave position', cls: 'plunger ink', act: () => { run.stage = 'SKIPPED'; session.results[pos.id] = { outcome: 'SKIPPED', mode: run.mode, attempts: run.attempts.length }; nextPosition(); } },
    ]);
  }

  // ---------------- Rendering ----------------
  function renderAll() {
    main.dataset.stage = run.stage;
    main.dataset.mode = run.mode;
    renderTop(); renderBoard(); renderTabs(); renderLines(); renderTask(); renderRight(); renderTools(); renderFacts(); renderFoot(); renderStrip(); renderVerdict();
    window.__c2gmRun = run;
  }

  function renderTop() {
    els.progress.innerHTML = `<ol aria-hidden="true">${session.plan.map((id, i) => `<li class="${session.results[id] ? 'done' : ''} ${i === session.index ? 'now' : ''}"></li>`).join('')}</ol><span class="mono">${session.index + 1} / ${session.plan.length}</span>`;
    els.mode.innerHTML = `${modeGlyph(run.mode, 30)}<span>${MODES[run.mode].label}</span>${steps(MODE_STEP[run.mode])}`;
    els.mode.setAttribute('aria-label', `Assistance mode: ${MODES[run.mode].label}. Change mode`);
    const filed = run.attempts.length && !editableStage();
    els.att.className = `chip ${filed ? 'coach' : cpMarks ? 'you' : ''}`;
    els.att.textContent = run.stage === 'RECEIPT' ? 'Receipt' : cpMarks ? (policy().checkpoint === 'verify' ? 'Checkpoint' : 'Anchor') : `Attempt ${editableStage() ? run.attempts.length + 1 : run.attempts.length} · ${editableStage() ? 'draft' : 'filed'}`;
    els.side.textContent = run.stage === 'RECEIPT' ? 'Receipt' : run.stage === 'RESOLVED' ? 'Result' : run.stage === 'AUDITING' ? 'Checking' : run.stage === 'SPARRING' ? 'Sparring' : ['SELF_CHECK', 'PINPOINT'].includes(run.stage) ? 'Coach' : run.mode === 'STRICT_OTB' ? 'In your head' : 'Now';
  }
  function elapsedNow() { if (run.frozenAt != null) return run.frozenAt; return run.elapsed + (paused ? 0 : Date.now() - (run.tickFrom ?? Date.now())); }
  run.tickFrom = Date.now();
  const clockTimer = setInterval(() => { els.clock.textContent = fmtClock(elapsedNow()); }, 500);
  els.clock.textContent = fmtClock(elapsedNow());

  const sideName = (c) => (c === 'w' ? 'White' : 'Black');
  const editableStage = () => run.stage === 'ORIENTATION' || run.stage === 'ANALYZING';
  const VERDICT = { '+-': 'White winning', '+/-': 'White better', '=': 'Equal', '-/+': 'Black better', '-+': 'Black winning', UNCLEAR: 'Unclear' };
  const breakdownId = () => ((run.stage === 'PINPOINT' || run.stage === 'SPARRING') ? run.pinpoint?.breakdownNodeId : null);
  const letterOf = (c) => String.fromCharCode(65 + tree().root.children.indexOf(c.id));
  const leafEvalOf = (id) => { const t = tree(); return t.path(t.leafOfLine(id).id).reverse().find((n) => n.declaredEval)?.declaredEval; };
  /** The line on show: the path to the cursor and its continuation, or the line you chose when you're at the start. */
  function shownLine() {
    const t = tree();
    if (run.cursor !== 'root') return [...t.path(run.cursor), ...t.mainline(run.cursor)];
    const c = t.committedNodeId ? t.get(t.committedNodeId) : null;
    return c ? [c, ...t.mainline(c.id)] : [];
  }

  /** Candidate tabs above the board, plus one chip saying what the board shows. */
  function renderTabs() {
    const t = tree();
    const editable = editableStage();
    const on = run.cursor !== 'root' ? t.candidateOf(run.cursor)?.id : null;
    const tabs = t.candidates.map((c) => {
      const ev = leafEvalOf(c.id);
      return `<button class="ctab" data-go="${c.id}" aria-pressed="${on === c.id}"><span class="k">${letterOf(c)}</span>${numLabel(c, t.rootFen, true)}${noteSan(c)}${ev ? `<span class="ev" title="${VERDICT[ev]}">${EVAL_GLYPH[ev]}</span>` : ''}${t.committedNodeId === c.id ? `<span class="mine" title="The move you’ll play">${ICONS.check}</span>` : ''}</button>`;
    }).join('');
    const add = editable ? `<button class="ctab add" data-go="root" aria-label="New line from the start position (Home)" title="New line (Home)">${ICONS.plus}</button>` : '';
    const empty = !t.candidates.length ? '<span class="ctab-empty">Your candidates appear here</span>' : '';
    els.tabs.innerHTML = `${tabs}${empty}${add}${contextChip()}`;
  }
  function contextChip() {
    const side = sideName(pos.fen.split(' ')[1]);
    if (run.stage === 'RECEIPT') return `<span class="chip ctx">${esc(pos.source)}</span>`;
    if (run.stage === 'PINPOINT' && run.pinpoint) {
      const bn = tree().get(run.pinpoint.breakdownNodeId);
      return `<span class="chip coach ctx">${bn.ply > 1 ? `Your line, before ${numLabel(bn, tree().rootFen, true)}${noteSan(bn)}` : 'The start position'}</span>`;
    }
    if (run.stage === 'SPARRING') return `<span class="chip coach ctx"><span class="dot"></span>Live board · ${sideName(run.spar.chess.turn())} to move</span>`;
    return `<span class="chip ctx" title="During analysis the board always shows the start position"><span class="turn-tok ${side === 'White' ? 'w' : 'b'}"></span>${side} to move · pieces stay put</span>`;
  }
  function prevLabel() {
    const [, side, , , , no] = pos.fen.split(' ');
    return `${side === 'w' ? +no - 1 + '…' : no + '.'}${fig(pos.previous.san)}`;
  }
  function material() {
    const v = { P: 1, N: 3, B: 3, R: 5, Q: 9, K: 0 };
    let d = 0;
    Object.values(fenToMailbox(pos.fen)).forEach((pc) => (d += (pc[0] === 'w' ? 1 : -1) * v[pc[1]]));
    return d === 0 ? 'level' : `${d > 0 ? 'White' : 'Black'} +${Math.abs(d)}`;
  }

  /** Lines as rails: every move a node, branches split off to the right. Guided writes every move, Standard only the
   *  line you're on, Strict OTB none: the shape of your thinking stays, the moves stay in your head. */
  function renderLines() {
    const t = tree();
    els.linesN.innerHTML = `${ICONS.branch}${t.candidates.length} candidate${t.candidates.length === 1 ? '' : 's'}`;
    if (!t.candidates.length) {
      els.lines.innerHTML = `<div class="lines-empty">${treeGlyph([{ d: 3, m: 1, side: [[1, 2]] }, { d: 2 }], { u: 22, g: 30, r: 5 })}<b>No lines yet</b><span>Play a first move on the board.</span></div>`;
      return;
    }
    const rows = [{ id: 'root', lane: 0, parent: -1 }];
    let lanes = 0;
    const walk = (startId, lane, parentRow, first) => {
      const pending = [];
      let n = t.get(startId), prev = parentRow, isFirst = first;
      while (n) {
        rows.push({ id: n.id, lane, parent: prev, first: isFirst });
        prev = rows.length - 1; isFirst = false;
        n.children.slice(1).forEach((a) => pending.push([a, prev]));
        n = n.children.length ? t.get(n.children[0]) : null;
      }
      pending.forEach(([a, pr]) => walk(a, ++lanes, pr, false));
    };
    t.root.children.forEach((c, i) => walk(c, i === 0 ? 0 : ++lanes, 0, true));
    const strict = run.mode === 'STRICT_OTB';
    const line = new Set(shownLine().map((n) => n.id));
    const bd = breakdownId();
    const H = strict ? 24 : 30, L = (l) => Math.min(l, 6), cx = (l) => 11 + L(l) * 14, cy = (i) => i * H + H / 2;
    let paths = '', nodes = '';
    rows.forEach((r, i) => {
      const on = r.id === 'root' || line.has(r.id);
      if (r.parent >= 0) {
        const p = rows[r.parent], m = on && (p.id === 'root' || line.has(p.id)) ? 'm' : '';
        paths += p.lane === r.lane ? `<path class="br ${m}" d="M${cx(r.lane)} ${cy(r.parent)} V${cy(i)}"/>`
          : `<path class="br ${m}" d="M${cx(p.lane)} ${cy(r.parent)} C ${cx(p.lane)} ${cy(r.parent) + H * 0.6}, ${cx(r.lane)} ${cy(r.parent) + H * 0.35}, ${cx(r.lane)} ${cy(r.parent) + H} V${cy(i)}"/>`;
      }
      nodes += `<circle class="nd ${r.id === 'root' ? 'rt' : on ? 'm' : ''} ${r.id === run.cursor && r.id !== 'root' ? 'c' : ''} ${r.id === bd ? 'b' : ''}" cx="${cx(r.lane)}" cy="${cy(i)}" r="${r.id === 'root' ? 4.5 : 4}"/>`;
    });
    const li = rows.map((r) => {
      if (r.id === 'root') return `<li><button class="rw root" data-go="root" style="--lane:0"><span class="n">start</span></button></li>`;
      const n = t.get(r.id);
      const written = r.first || (!strict && (run.mode === 'GUIDED' || line.has(r.id)));
      const tag = r.first ? `<span class="tg">${letterOf(n)}</span>` : '';
      const label = written ? `<span class="n">${numLabel(n, t.rootFen, true)}</span><span class="sn">${noteSan(n)}</span>` : '<span class="gap" aria-hidden="true"></span>';
      const end = n.declaredEval ? `<span class="end">${EVAL_GLYPH[n.declaredEval]}</span>` : !n.children.length && !strict ? '<span class="open" title="Line ends here without a verdict"></span>' : '';
      return `<li><button class="rw ${r.id === run.cursor ? 'cur' : ''} ${r.id === bd ? 'bd' : ''}" data-go="${r.id}" style="--lane:${L(r.lane)}" aria-label="${written ? '' : 'Move not written'}">${tag}${label}${n.note ? '<span class="has-note" aria-label="has note">•</span>' : ''}${end}</button></li>`;
    }).join('');
    els.lines.innerHTML = `<ol class="rails ${strict ? 'tight' : ''}"><svg width="${cx(Math.min(lanes, 6)) + 10}" height="${rows.length * H}" aria-hidden="true">${paths}${nodes}</svg>${li}</ol>`;
  }

  /** The one note for this moment: what the board shows and what to do next. */
  function renderTask() {
    if (!editableStage()) { els.task.innerHTML = ''; return; }
    const t = tree();
    const n = cur();
    const strict = run.mode === 'STRICT_OTB';
    if (cpMarks) {
      els.task.innerHTML = `<div class="note"><span class="ic">${ICONS.anchor}</span><b>Which squares changed?</b><span>Picture the board after ${numLabel(n, t.rootFen, true)}${noteSan(n)}. Tap every square that differs from the start.</span></div>
        <div class="cp-row"><span class="cp-count mono">${cpMarks.size} marked</span><button class="btn sm cp-cancel">Cancel</button><button class="plunger ink cp-done">Done</button></div>`;
      return;
    }
    if (run.cursor === 'root') {
      const first = !t.candidates.length;
      els.task.innerHTML = `<div class="note"><span class="ic">${ICONS.target}</span><b>Find ${sideName(t.root.turn)}’s best move</b><span>${first ? (strict ? 'Tap the square a piece leaves, then the square it reaches. Nothing is checked until you submit.' : 'Play your ideas on the board. The pieces stay put; each line is written down.') : 'Back at the start. Try another first move, or open a line.'}</span></div>`;
      return;
    }
    const path = t.path(run.cursor);
    let state = `${sideName(n.turn)} to move`;
    if (n.fen) { const c = new Chess(n.fen); if (c.isCheckmate()) state = 'Checkmate'; else if (c.isStalemate()) state = 'Stalemate'; }
    const { num } = moveNo(n, t.rootFen);
    const where = strict ? `Move ${n.color === 'b' ? num + 1 : num}` : `${numLabel(n, t.rootFen, true)}${noteSan(n)}`;
    els.task.innerHTML = `<div class="note"><span class="ic">${ICONS.bulb}</span><b>${where} · ${state}</b><span>${path.length} ${path.length === 1 ? 'move' : 'moves'} deep, in your head</span></div>`;
  }

  /** Tools for the move you're on. */
  function renderTools() {
    if (!editableStage() || cpMarks || run.cursor === 'root') { els.tools.innerHTML = ''; return; }
    const n = cur();
    const cp = policy().checkpoint;
    const cpNote = run.cpMessage ? `<div class="note ${cp === 'verify' ? (run.cpPassed ? 'ok' : 'bad') : ''}"><span class="ic">${ICONS.anchor}</span><b>${cp === 'verify' ? (run.cpPassed ? 'Checkpoint right' : 'Checkpoint off') : 'Anchored'}</b><span>${run.cpMessage}</span></div>` : '';
    els.tools.innerHTML = `<div class="tiles">
        <button class="tile cp-start" ${cp === 'off' ? 'disabled' : ''} title="${cp === 'verify' ? 'Check the board in your head now (C)' : cp === 'anchor' ? 'Checked after you submit (C)' : 'Off in Strict OTB'}">${ICONS.anchor}<span>${cp === 'verify' ? 'Checkpoint' : 'Anchor'}</span></button>
        <button class="tile note-btn" title="A word to remember this idea (N)">${ICONS.note}<span>${n.note ? 'Edit note' : 'Note'}</span></button>
        <button class="tile del" title="Delete this move and what follows (Del)">${ICONS.trash}<span>Delete</span></button>
        <button class="tile more-tools" aria-haspopup="dialog" title="More">${ICONS.root}<span>More</span></button>
      </div>${cpNote}${n.note ? `<p class="note-show">“${esc(n.note)}”</p>` : ''}`;
  }

  /** Facts: what this mode shows you while analysing; after submitting, the evidence so far. */
  function renderFacts() {
    if (!editableStage()) { els.facts.innerHTML = run.stage === 'RECEIPT' || run.stage === 'RESOLVED' ? '' : attemptLedger(); return; }
    const rows = {
      GUIDED: [[ICONS.eye, 'Trail', 'last 4 moves'], [ICONS.anchor, 'Checkpoint', 'checked now']],
      STANDARD: [[ICONS.eye, 'Trail', 'last move'], [ICONS.anchor, 'Anchor', 'after submit']],
      STRICT_OTB: [[ICONS.eye, 'Trail', 'none'], [ICONS.keyboard, 'Input', 'coordinates']],
    }[run.mode];
    if (pos.previous) rows.push([ICONS.prev, 'Last move', prevLabel()]);
    rows.push([ICONS.flag, 'Material', material()]);
    els.facts.innerHTML = `<div class="facts">${rows.map(([i, l, v]) => `<div class="fact">${i}<span>${l}</span><b>${v}</b></div>`).join('')}</div>
      <div class="fact-links"><button class="linkbtn mode-change">Change mode</button><button class="linkbtn keys-btn">${ICONS.keyboard}Keys</button>${run.attempts.length ? '' : '<button class="linkbtn leave-btn">Leave</button>'}</div>`;
  }

  /** Footer: choose the line you'd play, then the one decisive action. */
  function renderFoot() {
    const t = tree();
    let html = '';
    if (editableStage()) {
      const c = t.committedNodeId ? t.get(t.committedNodeId) : t.candidates.length === 1 ? t.candidates[0] : null;
      let sheet = '';
      if (reminderOpen) {
        sheet = `<div class="commit-box reminder" role="group" aria-label="Before you submit">
          <p><b>One line so far.</b> Sometimes a move really is forced. If you haven’t compared it with anything, a quick look at an alternative can be worth it.</p>
          <div class="commit-row"><button class="btn sm reminder-back">Look again</button><button class="btn sm commit-anyway">Submit anyway</button></div></div>`;
      } else if (confirmCommit && c) {
        const ev = leafEvalOf(c.id);
        sheet = `<div class="commit-box confirm" role="group" aria-label="Confirm submission">
          <p class="commit-sum"><b>You’ll play ${numLabel(c, t.rootFen, true)}${noteSan(c)}</b><span>${t.candidates.length} line${t.candidates.length > 1 ? 's' : ''} · ${t.countNodes()} moves · ${ev ? 'ends ' + VERDICT[ev].toLowerCase() : 'no verdict'}</span></p>
          <div class="conf" role="group" aria-label="How sure are you? Optional"><span>How sure are you? <small>Optional</small></span><div class="conf-opts">${Object.entries(CONFIDENCE).map(([k, l]) => `<button class="conf-b" data-conf="${k}" aria-pressed="${confidence === k}">${l}</button>`).join('')}</div></div>
          <p class="commit-fine">Once submitted, this attempt can’t be changed. You can still improve on it afterwards.</p>
          <div class="commit-row"><button class="btn sm commit-no">Keep thinking</button><button class="plunger commit-yes">Submit</button></div></div>`;
      }
      const pick = t.candidates.length > 1 ? `<div class="pick"><span>You’ll play</span><div class="seg" role="group" aria-label="The line you'd play">${t.candidates.map((x) => `<button data-pick="${x.id}" aria-pressed="${t.committedNodeId === x.id}">${letterOf(x)}</button>`).join('')}</div></div>` : '';
      const label = !t.candidates.length ? 'Submit analysis' : c ? `Submit · ${noteSan(c)}` : 'Choose a line to play';
      html = sheet || `${pick}<button class="plunger commit-go" ${t.candidates.length ? '' : 'disabled'}>${ICONS.check}${label}</button><div class="foot-meta mono"><span>${t.candidates.length} line${t.candidates.length === 1 ? '' : 's'}</span><span>${t.countNodes()} moves</span></div>`;
    } else if (['SELF_CHECK', 'PINPOINT', 'SPARRING', 'RECOVERABLE_ERROR'].includes(run.stage)) {
      const a = run.attempts[run.attempts.length - 1];
      html = `<div class="filed">${ICONS.check}<span>Attempt ${a.attemptIndex} filed, unchanged</span><b class="mono">${fmtClock(a.submittedAtMs)}</b></div>`;
    }
    els.foot.innerHTML = html;
    els.foot.hidden = !html;
  }

  /** Under the board, row one: the line. Strict OTB keeps it in your head; looking is allowed and recorded. */
  function renderStrip() {
    const t = tree();
    const nav = navButtons();
    if (run.stage === 'RECEIPT') {
      const line = receiptLine();
      const c = new Chess(pos.fen);
      const sans = line.map((u) => c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] }));
      const [, side, , , , no] = pos.fen.split(' ');
      els.strip.innerHTML = `<div class="cap-line" role="list" aria-label="Best line">${sans.map((m, i) => {
        const idx = i + (side === 'b' ? 1 : 0); const num = +no + Math.floor(idx / 2); const white = idx % 2 === 0;
        return `<button role="listitem" class="ctok ${receiptPly === i + 1 ? 'cur' : ''}" data-rply="${i + 1}">${white ? `<span class="n">${num}.</span>` : i === 0 ? `<span class="n">${num}…</span>` : ''}${fig(m.san)}</button>`;
      }).join('')}</div>${nav}`;
    } else if (run.stage === 'SPARRING') {
      els.strip.innerHTML = `<div class="cap-line">${run.spar.log.filter((x) => x.san).slice(-10).map((x) => `<span class="ctok ${x.who === 'you' ? 'mine' : ''} ${x.wrong ? 'wrong' : ''}">${fig(x.san)}</span>`).join('') || '<span class="cap-empty">Moves on the live board appear here</span>'}</div>`;
    } else if (run.stage === 'PINPOINT' && run.pinpoint) {
      const bd = t.get(run.pinpoint.breakdownNodeId);
      els.strip.innerHTML = `<div class="cap-line" aria-label="Your line up to the move to look at">${t.path(bd.id).map((m, i) => `<span class="ctok ${m.id === bd.id ? 'bd cur' : ''}">${numLabel(m, t.rootFen, i === 0) ? `<span class="n">${numLabel(m, t.rootFen, i === 0)}</span>` : ''}${noteSan(m)}</span>`).join('')}</div>`;
    } else if (run.mode === 'STRICT_OTB' && editableStage() && !peekOpen) {
      const depth = run.cursor === 'root' ? 0 : t.path(run.cursor).length;
      const coord = `<span class="coord" aria-label="Square entry"><span class="${strictOrigin ? '' : 'f'}">${strictOrigin ?? '_'}</span>${ICONS.next}<span class="${strictOrigin ? 'f' : ''}">_</span></span>`;
      els.strip.innerHTML = `<div class="hidden-line"><span class="dots" aria-hidden="true">${'<i></i>'.repeat(Math.min(depth, 12))}</span><span>${depth ? `${depth} move${depth === 1 ? '' : 's'} · not shown` : 'Start position'}</span>${depth ? `<button class="btn sm quiet peek-line" title="Showing the line is recorded with your attempt">${ICONS.eye}Show <small>· recorded</small></button>` : ''}</div>${coord}`;
    } else {
      const line = shownLine();
      const curId = run.cursor;
      const inPath = new Set(curId === 'root' ? [] : t.path(curId).map((n) => n.id));
      const toks = line.map((m, i) => `<button class="ctok ${m.id === curId ? 'cur' : ''} ${curId !== 'root' && !inPath.has(m.id) ? 'dim' : ''}" data-go="${m.id}">${numLabel(m, t.rootFen, i === 0) ? `<span class="n">${numLabel(m, t.rootFen, i === 0)}</span>` : ''}${noteSan(m)}</button>`).join('');
      const peeked = run.mode === 'STRICT_OTB' && peekOpen && editableStage() ? '<span class="chip">recorded</span>' : '';
      els.strip.innerHTML = `<div class="cap-line" role="list" aria-label="The line you're on">${toks || `<span class="cap-empty">${editableStage() ? 'Start position · play a first move' : ''}</span>`}</div>${peeked}${editableStage() ? nav : ''}`;
    }
    const line = $('.cap-line', els.strip), curTok = $('.cap-line .cur', els.strip);
    if (line) line.scrollTo({ left: curTok ? Math.max(0, line.scrollLeft + curTok.getBoundingClientRect().right - line.getBoundingClientRect().right + 32) : line.scrollWidth, behavior: 'instant' });
  }

  /** Under the board, row two: your verdict on the position you're picturing. Present in every stage so the board never resizes. */
  function renderVerdict() {
    const t = tree();
    const enabled = editableStage() && !cpMarks && run.cursor !== 'root';
    const c = t.committedNodeId ? t.get(t.committedNodeId) : null;
    const value = editableStage() ? (run.cursor === 'root' ? null : cur().declaredEval) : c ? leafEvalOf(c.id) : null;
    els.verdict.innerHTML = `<span class="vl">${term('verdict', 'Verdict')}</span><div class="seg vseg" role="group" aria-label="How does this position look to you?">${EVAL_ORDER.map((e, i) => `<button data-eval="${e}" aria-pressed="${value === e}" title="${VERDICT[e]}${enabled ? ` (${i + 1})` : ''}" ${enabled ? '' : 'disabled'}>${EVAL_GLYPH[e]}</button>`).join('')}</div>`;
  }
  function navButtons() {
    return `<div class="cap-nav"><button class="iconbtn" data-nav="prev" aria-label="Previous move (←)">${ICONS.prev}</button><button class="iconbtn" data-nav="next" aria-label="Next move (→)">${ICONS.next}</button></div>`;
  }

  // Right rail: changes with the stage
  function renderRight() {
    const fn = { AUDITING: rightAuditing, RECOVERABLE_ERROR: rightError, SELF_CHECK: rightSelfCheck, PINPOINT: rightPinpoint, SPARRING: rightSparring, RESOLVED: rightResolved, RECEIPT: rightReceipt }[run.stage];
    els.right.innerHTML = fn ? fn() : '';
  }

  function rightAuditing() {
    const s = run.auditStep ?? 0;
    const steps = ['Attempt saved', 'Replaying your moves', 'Analysing your lines'];
    return `<div class="panel audit" aria-live="polite">
      <div class="eyebrow">Attempt ${run.attempts.length} submitted</div>
      <h3>Checking your analysis</h3>
      <ol class="steps">${steps.map((x, i) => `<li class="${i < s ? 'done' : i === s ? 'now' : ''}"><span class="sd">${i < s ? ICONS.check : ''}</span>${x}</li>`).join('')}</ol>
      <p class="muted">Your submitted analysis stays visible. Nothing is judged until all of it has been checked.</p>
      <button class="btn sm audit-cancel">Cancel and keep editing</button>
      ${DEV ? '<p class="fixture-note">A scripted fixture audit stands in for engine workers.</p>' : ''}</div>`;
  }
  function rightError() {
    return `<div class="panel err" role="alert">
      <div class="spot sm">${outOfRegister()}</div>
      <div class="eyebrow">Analysis didn’t finish</div>
      <h3>We couldn’t check your analysis</h3>
      <p class="muted">Attempt ${run.attempts.length} is saved exactly as you submitted it. Nothing about your moves has been judged — this was a service problem, not a chess one.</p>
      <div class="row"><button class="plunger ink audit-retry">Try again</button><button class="btn sm leave-btn">Leave position</button></div>
      ${DEV ? '<p class="fixture-note">Failure simulated from the dev panel. Retrying reuses the same attempt.</p>' : ''}</div>`;
  }
  function coachHead(eyebrow, title) {
    return `<div class="coach-h"><span class="coach-mark" aria-hidden="true"></span><div><div class="eyebrow coach">${eyebrow}</div><h3>${title}</h3></div></div>`;
  }
  function rightSelfCheck() {
    const view = run.views.filter((v) => v.stage === 'SELF_CHECK').pop().payload;
    const second = view.prompt === 'TRY_AGAIN_OR_REQUEST_HELP';
    return `<div class="panel coachp">
      ${coachHead(`Attempt ${run.attempts.length} · ${term('selfcheck', 'self-check')}`, second ? 'Still not quite there' : 'Something in your analysis doesn’t hold')}
      <p>${second ? 'You can keep looking on your own, or ask for a pinpoint — it shows where the problem is, but not the answer.' : 'Before any hint: go back over your lines as if your opponent were the one checking them. Look for replies you didn’t consider.'}</p>
      <ul class="sc-tips"><li>Every forcing reply, not just the natural one.</li><li>The last position of each line — is it really finished?</li><li>Whether every piece is where you picture it.</li></ul>
      <div class="sc-actions">
        <button class="plunger sc-retry">Recheck my analysis</button>
        <button class="btn coach sc-help">Pinpoint the problem</button>
      </div>
      <div class="sc-more"><button class="linkbtn sc-giveup">Show the solution</button><button class="linkbtn leave-btn">Leave position</button></div>
    </div>`;
  }
  function rightPinpoint() {
    const v = run.pinpoint;
    return `<div class="panel coachp">
      ${coachHead('Pinpoint', 'Look here')}
      <p class="q">${esc(v.question)}</p>
      <p class="muted">The highlighted move in your candidates is where the line breaks down. The marked squares matter.</p>
      <div class="sc-actions">
        <button class="plunger ink spar-go">Work it out on the board</button>
        <button class="btn sc-retry">Edit my analysis</button>
      </div>
      <div class="sc-more"><button class="linkbtn sc-giveup">Show the solution</button></div>
    </div>`;
  }
  function rightSparring() {
    const s = run.spar;
    const hintUsed = run.assistance.some((x) => x.tier === 'GEOMETRIC_HINT');
    const turn = s.chess.turn() === 'w' ? 'White' : 'Black';
    const log = s.log.map((x) => x.text
      ? `<li class="msg coach ${x.hint ? 'hint' : ''}">${esc(x.text)}</li>`
      : `<li class="msg mv ${x.who} ${x.wrong ? 'wrong' : ''}"><span>${x.who === 'you' ? 'You' : x.who === 'you-auto' ? 'White' : 'Reply'}</span>${fig(x.san)}${x.wrong ? '<em>tried</em>' : ''}</li>`).join('');
    return `<div class="panel coachp spar">
      ${coachHead('Sparring', s.done ? 'Found it' : s.busy ? 'Watching…' : `${turn} to move`)}
      <ol class="log" aria-live="polite">${log}</ol>
      ${s.done ? '' : `<div class="sc-more"><button class="linkbtn hint-btn" ${hintUsed ? 'disabled' : ''}>${hintUsed ? 'Hint shown' : 'Stronger hint'}</button><button class="linkbtn sc-giveup">Show the solution</button></div>`}
    </div>`;
  }
  function attemptLedger() {
    if (!run.attempts.length) return '';
    return `<div class="ledger"><div class="eyebrow">Evidence so far</div><ol>${run.attempts.map((a) => `<li><span class="mono">#${a.attemptIndex}</span> ${a.attemptIndex === 1 ? 'First submission' : 'Retry'} · ${MODES[a.mode].label}<span class="muted mono">${fmtClock(a.submittedAtMs)}</span></li>`).join('')}${run.peeks.map((x) => `<li class="help"><span class="mono">${ICONS.eye}</span> Line shown · ${MODES[x.mode].label}<span class="muted mono">${fmtClock(x.atMs)}</span></li>`).join('')}${run.assistance.map((x) => `<li class="help"><span class="mono">✦</span> ${x.tier === 'PINPOINT' ? 'Pinpoint' : x.tier === 'GEOMETRIC_HINT' ? 'Stronger hint' : 'Solution'}<span class="muted mono">${fmtClock(x.deliveredAtMs)}</span></li>`).join('')}</ol></div>`;
  }
  function rightResolved() {
    const o = OUTCOME_COPY[run.outcome];
    return `<div class="panel resolved">
      <div class="seal ${run.outcome}" aria-hidden="true">${ICONS.check}</div>
      <div class="eyebrow">${run.attempts.length} attempt${run.attempts.length > 1 ? 's' : ''} · ${fmtClock(elapsedNow())}</div>
      <h3>${o.title}</h3><p class="muted">${o.sub}</p>
      <button class="plunger ink receipt-go">See your receipt</button></div>`;
  }

  // Receipt (full analysis, only after resolution)
  function receiptLine() { return pos.audit.keyLine; }
  function scoreText(s) {
    if (!s) return '—';
    if (s.type === 'MATE') return `${s.winningColor === 'w' ? 'White' : 'Black'} mates`;
    if (s.cp === 0) return '0.00';
    return (s.cp > 0 ? '+' : '−') + (Math.abs(s.cp) / 100).toFixed(2);
  }
  function rightReceipt() {
    const a1 = run.attempts[0];
    const last = run.attempts[run.attempts.length - 1];
    const o = OUTCOME_COPY[run.outcome];
    const g1 = a1?.audit?.grade;
    const gF = last?.audit?.grade;
    const t1 = a1 ? AnalysisTree.fromSnapshot(a1.snapshot) : null;
    const c1 = t1 ? t1.get(t1.committedNodeId) : null;
    const tF = last ? AnalysisTree.fromSnapshot(last.snapshot) : null;
    const cF = tF ? tF.get(tF.committedNodeId) : null;
    const path = [
      a1 && { k: 'Attempt 1', v: a1.audit?.sound ? 'Sound' : FAULT_COPY[a1.audit?.primaryFault] ?? a1.audit?.primaryFault, t: a1.submittedAtMs, cls: a1.audit?.sound ? 'ok' : 'fault' },
      ...run.attempts.slice(1).map((a) => ({ k: `Attempt ${a.attemptIndex}`, v: a.audit?.sound ? 'Sound' : FAULT_COPY[a.audit?.primaryFault] ?? '—', t: a.submittedAtMs, cls: a.audit?.sound ? 'ok' : 'fault' })),
      ...run.assistance.map((x) => ({ k: x.tier === 'PINPOINT' ? 'Pinpoint' : x.tier === 'GEOMETRIC_HINT' ? 'Stronger hint' : 'Solution shown', v: 'Help', t: x.deliveredAtMs, cls: 'help' })),
    ].filter(Boolean).sort((a, b) => a.t - b.t);
    const parts = g1?.parts ?? {};
    const part = (k, label, max) => `<div class="rub"><span>${label}</span><span class="bar"><i style="width:${((parts[k] ?? 0) / max) * 100}%"></i></span><span class="mono">${parts[k] ?? 0}/${max}</span></div>`;
    return `<article class="rc" tabindex="-1" aria-labelledby="rc-title">
      <header class="rc-h">
        <div class="eyebrow">Analysis receipt · ${PLAN_REVIEWS[pos.id] ? 'Review · ' : ''}Position ${session.index + 1} of ${session.plan.length}</div>
        <h2 id="rc-title">${o.title}</h2>
        <p class="rc-src">Revealed now: <b>${esc(pos.source)}</b></p>
      </header>
      <section class="rc-compare">
        <div class="rc-col"><div class="eyebrow">${term('attempt1')} · as submitted</div>
          <div class="rc-move">${c1 ? fig(c1.san) : '—'}</div>
          <div class="rc-fault ${a1?.audit?.sound ? 'ok' : ''}">${a1?.audit ? (a1.audit.sound ? 'No fault found' : FAULT_COPY[a1.audit.primaryFault] ?? a1.audit.primaryFault) : 'Not submitted'}</div>
          ${g1 ? `<div class="rc-score"><b class="mono">${g1.basePoints}</b><span>/ ${g1.maxBasePoints} base</span>${g1.bonusPoints ? `<span class="bonus mono">+${g1.bonusPoints} bonus</span>` : ''}</div>` : ''}
        </div>
        <div class="rc-col final"><div class="eyebrow">Final</div>
          <div class="rc-move">${run.outcome === 'GIVEN_UP' ? fig(pos.receipt.alternatives[0].san) : cF ? fig(cF.san) : fig(pos.receipt.alternatives[0].san)}</div>
          <div class="rc-fault ok">${run.outcome === 'GIVEN_UP' ? 'Shown by the solution' : run.outcome === 'ASSISTED_CORRECTION' ? 'Found in sparring' : 'Sound'}</div>
          ${gF && run.attempts.length > 1 ? `<div class="rc-score"><b class="mono">${gF.basePoints}</b><span>/ ${gF.maxBasePoints} on attempt ${last.attemptIndex}</span></div>` : '<div class="rc-score muted">Attempt 1 score is the one that counts toward first-try stats.</div>'}
        </div>
      </section>
      ${calibrationNote(a1)}
      ${coachSection(a1, t1)}
      <section class="rc-path"><div class="eyebrow">How you got there</div><ol>${path.map((p) => `<li class="${p.cls}"><span class="mono">${fmtClock(p.t)}</span><b>${p.k}</b><span>${esc(p.v)}</span></li>`).join('')}<li class="end"><span class="mono">${fmtClock(session.results[pos.id]?.elapsed ?? elapsedNow())}</span><b>${o.title}</b></li></ol></section>
      <section class="rc-expl"><div class="eyebrow">What’s going on</div><p>${esc(pos.receipt.explanation)}</p></section>
      <section class="rc-alts"><div class="eyebrow">Alternatives at the start</div>
        <table><thead><tr><th>Move</th><th>Engine</th><th>Played by people</th><th></th></tr></thead><tbody>
        ${pos.receipt.alternatives.map((alt) => `<tr class="${c1?.uci === alt.uci ? 'mine' : ''}"><td>${fig(alt.san)}${c1?.uci === alt.uci ? '<span class="you-tag">yours</span>' : ''}</td><td class="mono">${scoreText(alt.score)}</td><td class="muted">unavailable</td><td class="muted">${esc(alt.note)}</td></tr>`).join('')}
        </tbody></table></section>
      ${g1 ? `<section class="rc-rubric"><div class="eyebrow">Attempt 1 · ${term('base', 'rubric')} (illustrative)</div>${part('decision', 'Decision', 4)}${part('horizon', 'Line depth', 3)}${part('evaluation', 'Evaluation', 2)}${'coverage' in parts ? part('coverage', 'Required side lines', 1) : '<div class="rub na"><span>Required side lines</span><span class="muted">None set for this position</span></div>'}</section>` : ''}
      <section class="rc-learn"><div class="eyebrow">Take this with you</div><p>${esc(pos.receipt.learning)}</p></section>
      ${reviewNote(a1)}${keepNote(a1)}
      ${breakNote()}
      <footer class="rc-f"><button class="plunger next-pos">${session.index < session.plan.length - 1 ? 'Next position' : 'Finish session'}</button><span class="muted">${session.index < session.plan.length - 1 ? `${session.plan.length - session.index - 1} left today` : 'See the session summary'}</span></footer>
    </article>`;
  }

  function coachSection(a1, t1) {
    if (!a1?.audit) return '';
    const labelOf = (id) => { const n = t1?.get(id); return n ? `${numLabel(n, t1.rootFen, true)}${n.san}` : null; };
    const facts = receiptFacts(pos, run, labelOf);
    whyCache = whyQuestions(pos, run, labelOf);
    return `<section class="rc-coach" aria-labelledby="cn-h">
      <div class="cn-head"><h3 id="cn-h">${term('coachnote')}</h3><button class="linkbtn cn-src" type="button" aria-expanded="false" aria-controls="cn-facts">Based on ${facts.length} checked facts</button></div>
      <p class="cn-text">${esc(coachNote(pos, run, facts))}</p>
      <ul class="cn-facts" id="cn-facts" hidden>${facts.map((f) => `<li><span>${esc(f.text)}</span><small>${f.src}</small></li>`).join('')}</ul>
      <div class="cn-why"><span class="cn-why-k">Why?</span>${whyCache.map((q) => `<button class="cn-q" type="button" data-q="${q.id}" aria-expanded="false">${esc(q.q)}</button>`).join('')}</div>
      <div class="cn-ans" aria-live="polite"></div>
    </section>`;
  }
  function showWhy(b) {
    const box = $('.cn-ans', main);
    const open = b.getAttribute('aria-expanded') === 'true';
    $$('.cn-q', main).forEach((x) => x.setAttribute('aria-expanded', 'false'));
    if (open) { box.innerHTML = ''; return; }
    const q = whyCache.find((x) => x.id === b.dataset.q);
    b.setAttribute('aria-expanded', 'true');
    box.innerHTML = `<p>${esc(q.a)}</p><small>From: ${q.src.join(' · ')}</small>`;
  }
  function calibrationNote(a1) {
    if (!a1?.confidence || !a1.audit) return '';
    const said = `You said “${CONFIDENCE[a1.confidence]}” before submitting.`;
    const msg = a1.audit.sound
      ? (a1.confidence === 'UNSURE' ? 'It held. Your read was better than it felt.' : 'It held.')
      : (a1.confidence === 'SURE' ? 'You were sure and it didn’t hold, so this one is worth a slow read.' : 'Your doubt was justified. The explanation below shows what was missing.');
    return `<section class="rc-conf"><p><b>${said}</b> ${msg}</p></section>`;
  }
  function keepNote(a1) {
    if (!a1?.audit?.sound || PLAN_REVIEWS[pos.id]) return '';
    if (pos.mustKnow) return `<p class="rc-review">${ICONS.root}<span>A must-know position: it comes back for long-term review even though you solved it.</span></p>`;
    const on = isKept(pos.id);
    return `<p class="rc-review rc-keep">${ICONS.root}<span>${on ? 'Kept for long-term review, about every two months.' : 'Solved. Want to check it again in a couple of months?'}</span><button class="btn sm ghost keep-pos" type="button" aria-pressed="${on}">${on ? 'Kept' : 'Keep for long-term review'}</button></p>`;
  }
  function reviewNote(a1) {
    if (!a1?.audit) return '';
    const rv = PLAN_REVIEWS[pos.id];
    const nx = nextReview(a1.audit.sound, rv);
    if (!nx) return '';
    const text = !rv
      ? 'This position comes back tomorrow. If it holds, the next reviews follow after 3, 7 and 21 days. Reviews are tracked apart from first attempts.'
      : nx.done ? 'Held on every review. It moves to long-term review, about every two months.'
      : nx.reset ? 'Didn’t hold this time. It comes back tomorrow, and the gaps start again.'
      : `Held on review. Next check in ${nx.gap} days.`;
    return `<p class="rc-review">${ICONS.root}<span>${text}</span></p>`;
  }
  function breakMinutes() { return settings.eyeBreaks ? Math.floor((Date.now() - session.breakAt) / 60000) : 0; }
  function breakNote() {
    const m = breakMinutes();
    return m >= 20 ? `<p class="rc-break"><span class="spot sm">${eyeBreak()}</span><span>You’ve been at the board for ${m} minutes. Before you go on, rest your eyes on something across the room for about 20 seconds.</span></p>` : '';
  }

  // ---------------- Events ----------------
  main.addEventListener('click', (e) => {
    const b = e.target.closest('button, a');
    if (!b || b.disabled) return;
    if (b.dataset.go) { if (run.stage === 'ANALYZING' || run.stage === 'ORIENTATION' || run.stage === 'PINPOINT' || run.stage === 'SELF_CHECK') go(b.dataset.go); return; }
    if (b.dataset.pick) { pickCommit(b.dataset.pick); return; }
    if (b.dataset.eval) { setEval(b.dataset.eval); return; }
    if (b.dataset.nav) {
      if (run.stage === 'RECEIPT') { const L = receiptLine().length; receiptPly = { first: 0, prev: Math.max(0, receiptPly - 1), next: Math.min(L, receiptPly + 1), last: L }[b.dataset.nav]; renderBoard(); renderStrip(); return; }
      ({ first: () => go('root'), prev: () => step(-1), next: () => step(1), last: () => go(tree().leafOfLine(run.cursor).id) })[b.dataset.nav]();
      return;
    }
    if (b.dataset.rply) { receiptPly = +b.dataset.rply; renderBoard(); renderStrip(); return; }
    const c = b.classList;
    if (c.contains('commit-go')) commit();
    else if (c.contains('commit-yes')) submitAttempt();
    else if (c.contains('peek-line')) { run.peeks.push({ nodeId: run.cursor, atMs: Date.now() - run.startedAt, mode: run.mode }); peekOpen = true; renderStrip(); announce('Line shown. This is recorded with your attempt.'); }
    else if (c.contains('conf-b')) { confidence = confidence === b.dataset.conf ? null : b.dataset.conf; renderFoot(); }
    else if (c.contains('commit-no')) { confirmCommit = false; renderAll(); }
    else if (c.contains('commit-anyway')) { reminderOpen = false; confirmCommit = true; renderAll(); $('.commit-yes', main)?.focus(); }
    else if (c.contains('reminder-back')) { reminderOpen = false; go('root'); }
    else if (c.contains('cp-start')) startCheckpoint();
    else if (c.contains('cp-done')) finishCheckpoint();
    else if (c.contains('cp-cancel')) { cpMarks = null; renderAll(); }
    else if (c.contains('note-btn')) editNote();
    else if (c.contains('to-root')) transferToRoot();
    else if (c.contains('promote')) { tree().promote(run.cursor); renderAll(); }
    else if (c.contains('del')) deleteMove();
    else if (c.contains('mode-change') || c.contains('wb-mode')) modeDialog();
    else if (c.contains('keys-btn')) keysDialog();
    else if (c.contains('leave-btn')) leave();
    else if (c.contains('audit-cancel')) { run.attempts.pop(); run.stage = 'ANALYZING'; renderAll(); toast('Submission cancelled. Your draft is unchanged.'); }
    else if (c.contains('audit-retry')) { run.stage = 'AUDITING'; demo.failAudit = false; renderAll(); runAudit(); }
    else if (c.contains('sc-retry')) retry();
    else if (c.contains('sc-help')) requestHelp();
    else if (c.contains('sc-giveup')) giveUp();
    else if (c.contains('spar-go')) startSparring();
    else if (c.contains('hint-btn')) strongerHint();
    else if (c.contains('receipt-go')) openReceipt();
    else if (c.contains('next-pos')) { if (breakMinutes() >= 20) session.breakAt = Date.now(); nextPosition(); }
    else if (c.contains('wb-pause')) setPaused(true);
    else if (c.contains('wb-resume')) setPaused(false);
    else if (c.contains('demo-fab')) demoDialog();
    else if (c.contains('more-tools')) moreTools();
    else if (c.contains('cn-q')) showWhy(b);
    else if (c.contains('keep-pos')) { toggleKept(pos.id); b.closest('.rc-keep').outerHTML = keepNote(run.attempts[0]); $('.keep-pos', main)?.focus(); }
    else if (c.contains('cn-src')) { const l = $('.cn-facts', main); l.hidden = !l.hidden; b.setAttribute('aria-expanded', String(!l.hidden)); }
  });

  function setPaused(p) {
    if (p) { run.elapsed = elapsedNow(); paused = true; } else { paused = false; run.tickFrom = Date.now(); }
    els.paused.hidden = !p;
    main.classList.toggle('is-paused', p);
    if (p) $('.wb-resume', main).focus();
    renderBoard();
  }

  function onKey(e) {
    if (e.target.closest('input, textarea, [contenteditable], .dialog')) return;
    if (paused) return;
    const editable = run.stage === 'ANALYZING' || run.stage === 'ORIENTATION';
    const k = e.key;
    if (k === '?') { keysDialog(); return; }
    if (run.stage === 'RECEIPT') {
      const L = receiptLine().length;
      if (k === 'ArrowRight') receiptPly = Math.min(L, receiptPly + 1);
      else if (k === 'ArrowLeft') receiptPly = Math.max(0, receiptPly - 1);
      else return;
      e.preventDefault(); renderBoard(); renderStrip(); return;
    }
    if (!editable) return;
    if (k === 'ArrowLeft') { e.preventDefault(); step(-1); }
    else if (k === 'ArrowRight') { e.preventDefault(); step(1); }
    else if (k === 'ArrowUp' && e.shiftKey) { e.preventDefault(); sibling(-1); }
    else if (k === 'ArrowDown' && e.shiftKey) { e.preventDefault(); sibling(1); }
    else if (k === 'ArrowUp') { e.preventDefault(); go('root'); }
    else if (k === 'ArrowDown') { e.preventDefault(); go(tree().leafOfLine(run.cursor).id); }
    else if (k === 'Home') { e.preventDefault(); go('root'); }
    else if (k === 'End') { e.preventDefault(); go(tree().leafOfLine(run.cursor).id); }
    else if (/^[1-6]$/.test(k)) setEval(EVAL_ORDER[+k - 1]);
    else if (k === 'Enter' && !e.target.closest('button')) { e.preventDefault(); commit(); }
    else if (k === 'Delete' || k === 'Backspace') { e.preventDefault(); deleteMove(); }
    else if (k.toLowerCase() === 'c' && policy().checkpoint !== 'off') startCheckpoint();
    else if (k.toLowerCase() === 'n') editNote();
    else if (k.toLowerCase() === 'f') { board.setOrientation(board.orientation === 'w' ? 'b' : 'w'); renderBoard(); }
    else if (k === 'Escape') { if (cpMarks) { cpMarks = null; renderAll(); } else if (confirmCommit || reminderOpen) { confirmCommit = reminderOpen = false; renderAll(); } }
  }
  document.addEventListener('keydown', onKey);

  function editNote() {
    if (run.cursor === 'root') return;
    const n = cur();
    dialog(`<h2>Note for ${numLabel(n, tree().rootFen, true)}${noteSan(n)}</h2><p>A few words to remember the idea. Notes stay with your analysis.</p><label class="field"><span class="sr-only">Note</span><input class="note-input" maxlength="120" value="${esc(n.note)}" placeholder="e.g. back-rank idea, check later"></label>`, [
      { label: 'Cancel', cls: 'btn' },
      { label: 'Save note', cls: 'plunger ink', act: (d) => { n.note = $('.note-input', d).value.trim(); renderAll(); } },
    ], (d) => $('.note-input', d).focus());
  }

  function modeDialog() {
    const opts = Object.entries(MODES).map(([k, m]) => `<label class="mode-opt ${k === run.mode ? 'on' : ''}"><input type="radio" name="mode" value="${k}" ${k === run.mode ? 'checked' : ''}><span><b>${m.label}</b><small>${m.short}</small></span></label>`).join('');
    dialog(`<h2>Assistance mode</h2><p>The mode is fixed for a run so results stay comparable. Switching starts a new run of this position; your current analysis is kept as its own run.</p><div class="mode-opts">${opts}</div>`, [
      { label: 'Cancel', cls: 'btn' },
      { label: 'Start new run', cls: 'plunger ink', act: (d) => {
        const m = $('input[name=mode]:checked', d).value;
        if (m === run.mode) return;
        const old = run;
        session.runs[pos.id] = run = newRun(pos, m, old.runId);
        run.elapsed = 0; run.tickFrom = Date.now();
        if (session.mode) session.mode = m; else saveSettings({ defaultMode: m });
        lastEntered = null; cpMarks = null; confirmCommit = reminderOpen = false;
        renderAll();
        toast(`New ${MODES[m].label} run started. The previous run is kept.`);
      } },
    ]);
  }

  function keysDialog() {
    const rows = [
      ['← →', 'Back / forward along the line'], ['↑ ↓  or  Home / End', 'Start position / end of line'], ['Shift + ↑ ↓', 'Switch to the sibling variation'],
      ['Right-click drag', 'Draw your own arrow or circle (not in Strict)'],
      ['1 – 6', 'Evaluate: +− ± = ∓ −+ ∞'], ['Enter', 'Commit'], ['Del', 'Delete move and what follows'],
      ['C', 'Checkpoint (Guided/Standard)'], ['N', 'Note'], ['F', 'Flip board'], ['Esc', 'Cancel the current input'],
      ['Tab to board, then arrows', 'Move square by square; Enter picks origin, then destination'],
    ];
    dialog(`<h2>Keyboard</h2><table class="keys">${rows.map(([k, v]) => `<tr><td><kbd>${k}</kbd></td><td>${v}</td></tr>`).join('')}</table>`, [{ label: 'Close', cls: 'btn' }]);
  }

  function moreTools() {
    const n = cur();
    const t = tree();
    dialog(`<h2>More for ${numLabel(n, t.rootFen, true)}${noteSan(n)}</h2><div class="sheet-tools">
      <button class="tool" data-a="root" ${n.ply >= 2 && n.color === t.root.turn ? '' : 'disabled'}>${ICONS.root}<span>Try this move first<small>Start a new line with it from the start position</small></span></button>
      <button class="tool" data-a="promote" ${t.get(n.parentId).children[0] !== n.id ? '' : 'disabled'}>${ICONS.up}<span>Make main line<small>Show this continuation first</small></span></button>
      ${DEV ? `<button class="tool" data-a="demo">${ICONS.gear}<span>Dev controls</span></button>` : ''}</div>`, [{ label: 'Close', cls: 'btn' }], (d) => {
      d.addEventListener('click', (e) => {
        const a = e.target.closest('[data-a]')?.dataset.a; if (!a) return;
        closeDialog();
        ({ root: transferToRoot, promote: () => { tree().promote(run.cursor); renderAll(); }, demo: demoDialog })[a]();
      });
    }, 'sheet');
  }

  function demoDialog() {
    const lastView = window.__c2gmLastView;
    dialog(`<h2>Dev controls</h2>
      <p>Everything here is fixture data. Legality uses chess.js as a stand-in for the production Rust core; the audit is a scripted fixture.</p>
      <label class="switch"><input type="checkbox" class="fail-toggle" ${demo.failAudit ? 'checked' : ''}><span>Simulate an analysis-service failure on the next submit</span></label>
      <div class="demo-jump"><span class="eyebrow">Jump to position</span><div>${session.plan.map((id, i) => `<button class="btn sm" data-jump="${i}">${i + 1}</button>`).join('')}</div></div>
      <div class="eyebrow">Last payload delivered to the learner view</div>
      <pre class="payload">${lastView ? esc(JSON.stringify(lastView, null, 2)) : '— none yet (submit an attempt)'}</pre>`,
    [{ label: 'Close', cls: 'btn' }], (d) => {
      $('.fail-toggle', d).addEventListener('change', (e) => (demo.failAudit = e.target.checked));
      d.addEventListener('click', (e) => { const j = e.target.closest('[data-jump]'); if (j) { closeDialog(); session.index = +j.dataset.jump; ctx.navigate('#/session?p=' + j.dataset.jump + '&t=' + Date.now()); } });
    });
  }

  function toastAction(msg, label, fn) {
    let wrap = document.querySelector('.toast-wrap');
    if (!wrap) { wrap = h('<div class="toast-wrap"></div>'); document.body.append(wrap); }
    const t = h(`<div class="toast act"><span>${msg}</span><button class="linkbtn">${label}</button></div>`);
    t.querySelector('button').addEventListener('click', () => { fn(); t.remove(); });
    wrap.append(t);
    setTimeout(() => t.remove(), 5000);
  }

  // Board size follows the room available.
  const fit = () => {
    const box = $('.wb-boardbox', main);
    const r = box.getBoundingClientRect();
    const size = Math.floor(Math.min(r.width, r.height));
    els.boardEl.style.setProperty('--bs', Math.max(240, size) + 'px');
  };
  const ro = new ResizeObserver(() => { fit(); });
  ro.observe($('.wb-boardbox', main));
  const mqCompact = window.matchMedia('(max-width: 899px)');
  const onMq = () => renderBoard();
  mqCompact.addEventListener('change', onMq);

  renderAll();
  fit();
  window.scrollTo(0, 0);
  if (run.stage === 'ORIENTATION') announce(`Position ${session.index + 1} of ${session.plan.length}. ${pos.fen.split(' ')[1] === 'w' ? 'White' : 'Black'} to move.${PLAN_REVIEWS[pos.id] ? ' A review.' : ''} The board stays fixed while you calculate.`);

  return () => {
    clearInterval(clockTimer); clearTimeout(traceTimer);
    document.removeEventListener('keydown', onKey);
    ro.disconnect(); mqCompact.removeEventListener('change', onMq);
    run.elapsed = elapsedNow();
    closeDialog();
  };
}

// ---------- dialogs ----------
let openDlg = null;
export function closeDialog() { openDlg?._onClose?.(); openDlg?.remove(); openDlg = null; document.removeEventListener('keydown', dlgKey, true); }
function dlgKey(e) {
  if (e.key === 'Escape') { e.stopPropagation(); closeDialog(); }
  if (e.key === 'Tab' && openDlg) {
    const f = [...openDlg.querySelectorAll('button:not([disabled]), input, [tabindex="0"]')];
    if (!f.length) return;
    if (e.shiftKey && document.activeElement === f[0]) { e.preventDefault(); f[f.length - 1].focus(); }
    else if (!e.shiftKey && document.activeElement === f[f.length - 1]) { e.preventDefault(); f[0].focus(); }
  }
}
export function dialog(body, actions, onOpen, variant = '', onClose = null) {
  closeDialog();
  const prev = document.activeElement;
  const wrap = h(`<div class="dlg-root"><div class="scrim"></div><div class="dialog ${variant}" role="dialog" aria-modal="true">${body}<div class="dlg-actions"></div></div></div>`);
  const d = wrap.querySelector('.dialog');
  const acts = wrap.querySelector('.dlg-actions');
  actions.forEach((a) => {
    const b = h(`<button class="${a.cls}">${a.label}</button>`);
    b.addEventListener('click', () => { const keep = a.act?.(d); if (keep !== true) { closeDialog(); prev?.focus?.(); } });
    acts.append(b);
  });
  wrap.querySelector('.scrim').addEventListener('click', () => { closeDialog(); prev?.focus?.(); });
  document.body.append(wrap);
  wrap._onClose = onClose;
  openDlg = wrap;
  document.addEventListener('keydown', dlgKey, true);
  onOpen?.(d);
  if (!onOpen) acts.lastElementChild?.focus();
  return d;
}
