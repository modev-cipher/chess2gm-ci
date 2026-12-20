// v3 session: one board, one notebook. Analysis → commit → self-check → pinpoint → receipt → between positions.
// Legality comes from the tree (chess.js stand-in); audits from the fixture auditor. The assistance matrix is
// the confirmed one: Guided draws its aids, Standard flashes a transient trace, Strict records coordinates only.
import { Board } from '../board.js';
import { AnalysisTree, moveNumberLabel, fenToMailbox, fenAfter } from '../tree.js';
import { Chess } from '../vendor/chess.js';
import { POSITIONS, SESSION_PLAN, EVAL_GLYPH, EVAL_LABEL } from '../fixtures/positions.js';
import { auditTree, selfCheckView, pinpointView } from '../audit-fixture.js';
import { FAULT_COPY } from '../screens/workbench.js';
import { PLAN_REVIEWS, nextReview, consistency, CONFIDENCE, isKept, toggleKept } from '../learning.js';
import { settings, pieceBase, announce, sleep, reducedMotion, DEV } from '../util.js';
import { figSan, I, MARK } from '../ui/glyphs.js';
import { prefs, setPref, toggleTheme, toast, esc, fmtTime } from '../ui/common.js';
import { connection } from '../ui/diagnosis.js';
import { treeMap, treeRail, attemptSheets } from '../ui/trace.js';
import { drillById } from '../ui/drill-kinds.js';
import { ROOT_SCORES } from '../fixtures/root-scores.js';
import { receiptFacts, coachNote, whyQuestions } from '../coach.js';
import { term, installGlossary } from '../glossary.js';
import { eyeBreak, filedStack } from '../illustrations.js';

const MODES = {
  GUIDED: { label: 'Guided', level: 1, about: 'Moves are checked as you go. Destinations and your last four moves are drawn.', ghost: 'piece', destinationAuto: true, legalMenu: true, dests: true, path: true, reminder: true, checkpoint: 'verify' },
  STANDARD: { label: 'Standard', level: 2, about: 'Moves are checked. Each move flashes once; the rest of the line stays in your head.', ghost: 'ring', destinationAuto: true, legalMenu: true, transient: true, reminder: true, checkpoint: 'anchor' },
  STRICT_OTB: { label: 'Strict OTB', level: 3, about: 'Like over the board: name the square a piece leaves and where it lands. Nothing is checked until you submit.', ghost: 'cross', destinationAuto: false, legalMenu: false, strict: true, checkpoint: 'off' },
};
const VERDICTS = ['+-', '+/-', '=', '-/+', '-+'];
const SHORT = { '+-': 'White wins', '+/-': 'White better', '=': 'Equal', '-/+': 'Black better', '-+': 'Black wins', UNCLEAR: 'Unclear' };
const OUTCOME = {
  INITIAL_SUCCESS: ['Sound on the first attempt', 'Attempt 1 held up as submitted.'],
  UNASSISTED_CORRECTION: ['Found and fixed on your own', 'Attempt 1 didn’t hold. You repaired it without being shown where.'],
  ASSISTED_CORRECTION: ['Resolved with help', 'You repaired it after asking where to look.'],
  GIVEN_UP: ['Solution shown', 'You ended the position. Every attempt is kept as evidence.'],
  INITIAL_ASSISTED_SUCCESS: ['Sound on the first attempt, with the engine', 'Attempt 1 held. The evaluation bar was on, so it counts as assisted, not as an unassisted first attempt.'],
};
const QFAULT = { QUESTION_WRONG_ANSWER: 'The answer wasn’t right', QUESTION_PROOF_MISSING: 'The answer had no line proving it' };
const RESULTS_KEY = 'c2gm-v3-results';
const BREAK_MS = 20 * 60 * 1000;
const TIMED_MS = 30 * 60 * 1000;

const q = new URLSearchParams(location.search);
const drill = drillById(q.get('drill'));
const ownPlan = (q.get('plan') ?? '').split(',').filter((id) => POSITIONS[id]);
const PLAN = drill?.plan ?? (ownPlan.length ? ownPlan : SESSION_PLAN);
const idx = Math.min(PLAN.length - 1, Math.max(0, q.has('p') ? +q.get('p') || 0 : drill ? 0 : 1));
const posId = PLAN[idx];
const QUESTION = posId === 'saavedraQ' ? {
  ask: 'Does 6.c8=Q win?',
  how: 'Answer, then show the line that proves it: White’s winning line for yes, Black’s refutation for no.',
  answer: 'NO',
  proof: ['c7c8q', 'd4c4'],
  wrongAnswer: POSITIONS.saavedra.audit.traps[0],
  missingProof: {
    question: 'Your answer needs its proof. After 6.c8=Q, what is Black’s best reply, and what does White have left after it?',
    squares: ['c8', 'd4'],
    hint: 'Black’s rook can give a check that White can only answer by capturing. Then count Black’s legal moves.',
    hintSquares: ['c4', 'a1'],
  },
} : null;
const pos = QUESTION ? questionPosition() : POSITIONS[posId];
const askedMode = MODES[q.get('mode')] ? q.get('mode') : MODES[settings.defaultMode] ? settings.defaultMode : 'STANDARD';
if (drill?.excludes?.includes(askedMode)) location.replace(`drills.html?drill=${drill.id}&mode=${askedMode}&ask`);
const mode = askedMode;
const M = MODES[mode];
const timed = q.has('timed') || !!drill?.timed;
const assisted = !!drill?.assisted;
const FAST = q.has('fast') ? 60 : 1;
const RAIL = q.get('rail') === 'left' ? 'left' : 'right';
const href = (i, m = mode) => `session.html?p=${i}&mode=${m}${drill ? `&drill=${drill.id}` : ''}${timed ? '&timed' : ''}${q.has('fast') ? '&fast' : ''}${RAIL === 'left' ? '&rail=left' : ''}${ownPlan.length && !drill ? `&plan=${ownPlan.join(',')}` : ''}`;

/** Saavedra after 5…Rd4: the question names the tempting move; the board never plays or endorses it. */
function questionPosition() {
  const base = POSITIONS.saavedra;
  const c = new Chess(base.fen);
  base.audit.keyLine.slice(0, 10).forEach((u) => c.move({ from: u.slice(0, 2), to: u.slice(2, 4) }));
  return {
    ...base, id: 'saavedraQ', fen: c.fen(), estMinutes: 6,
    previous: { san: 'Rd4', by: 'b', from: 'd3', to: 'd4' },
    audit: { ...base.audit, keyLine: ['c7c8q', 'd4c4', 'c8c4'] },
    receipt: {
      explanation: '6.c8=Q? Rc4+! 7.Qxc4 is stalemate: Black’s king on a1 has no square and no other black piece can move. So the answer is no. 6.c8=R! avoids it and threatens Ra8 mate; after 6…Ra4 7.Kb3! White wins.',
      learning: base.receipt.learning,
      alternatives: [
        { san: 'c8=R', words: 'White wins', note: 'Threatens Ra8 mate; the known result of the Saavedra study.' },
        { san: 'c8=Q', words: 'Draw', note: '…Rc4+ and Qxc4 is stalemate.' },
      ],
    },
  };
}
const isReview = !drill && !!PLAN_REVIEWS[posId];
const rootSide = pos.fen.split(' ')[1];
const sideName = (c) => (c === 'w' ? 'White' : 'Black');

const tree = new AnalysisTree(pos.fen, mode);
const run = {
  stage: 'ANALYZING', workStage: 'ANALYZING', cursor: 'root', choice: null, attempts: [], assistance: [], help: 0,
  confidence: null, pinpoint: null, rule: null, view: 'analysis', remindedAt: -1, outcome: null, receiptPly: 0,
  startedAt: Date.now(), pausedMs: 0, pausedAt: null, peeks: [], showLines: false,
  noteOpen: false, selfView: null, answer: null, notes: [], verdictOpen: false, scCollapsed: false,
  checkpoints: [], cpMarks: null, cpResult: null, cpMessage: null, spar: null,
};
if (assisted) run.assistance.push({ kind: 'EVAL_BAR', atMs: 0 });
let flash = null;
let flashTimer = null;
let menuOpen = false;
let whyCache = [];
const dev = { failAudit: false, lastView: null };

const cur = () => tree.get(run.cursor);
const live = () => run.stage === 'SPARRING' && !!run.spar;
const editable = () => ['ANALYZING', 'SELF_CHECK'].includes(run.stage) || (run.stage === 'PINPOINT' && run.view === 'analysis');
const activeMs = () => (run.pausedAt ?? Date.now()) - run.startedAt - run.pausedMs;
const linesHidden = () => M.strict && !run.showLines && run.stage !== 'RECEIPT';
const letterOf = (cand) => String.fromCharCode(65 + tree.candidates.findIndex((c) => c.id === cand.id));
function choiceNode() {
  if (QUESTION) return null;
  if (run.choice && tree.get(run.choice)) return tree.get(run.choice);
  return (run.cursor !== 'root' && tree.candidateOf(run.cursor)) || tree.candidates[0] || null;
}

/** Strict shows every move in one coordinate style, so nothing on screen hints at legality. */
function notation(n) {
  if (!n || n.id === 'root') return '';
  if (M.strict && n.from) {
    const p = tree.get(n.parentId)?.shadow[n.from];
    const letter = p && p[1] !== 'P' ? p[1] : '';
    return figSan(`${letter}${n.from}–${n.to}${n.promotion ? '=' + n.promotion.toUpperCase() : ''}`);
  }
  return figSan(esc(n.san));
}
function numbered(n, force = true) {
  const { num, white } = moveNumberLabel(n, tree.rootFen);
  return `${white ? `${num}.` : force ? `${num}…` : ''}${notation(n)}`;
}
function spoken(n) {
  if (M.strict) return `${n.from} to ${n.to}`;
  return n.san.replace('x', ' takes ').replace('+', ' check').replace('#', ' mate').replace('=', ' promotes to ');
}

// ---------------- Shell ----------------
const desk = document.getElementById('app');
desk.innerHTML = `
  <header class="bar">
    <a class="wordmark" href="${drill ? 'drills' : 'today'}.html" aria-label="Back to ${drill ? 'Drills' : 'Today'}. This position stays unfinished.">${MARK}</a>
    <div class="pips" aria-label="Position ${idx + 1} of ${PLAN.length}">${PLAN.map((_, i) => `<i class="${i < idx ? 'done' : i === idx ? 'now' : ''}"></i>`).join('')}<span>${idx + 1} of ${PLAN.length}</span>${drill ? `<b class="drilltag">${esc(drill.title)}</b>` : ''}</div>
    <div class="bar-end">
      <span class="timebtn" data-clock></span>
      <button class="iconbtn" data-act="clock" aria-label="Show the clock" ${timed || drill?.checkpoints ? 'hidden' : ''}>${I.clock}</button>
      <button class="modechip" data-act="menu" aria-haspopup="menu" aria-expanded="false"><span class="lv" aria-hidden="true">${[1, 2, 3].map((l) => `<i class="${l <= M.level ? 'on' : ''}"></i>`).join('')}</span><span class="ml">${M.label}</span></button>
      <button class="iconbtn" data-act="pause" aria-label="Pause and hide the board">${I.pause}</button>
    </div>
  </header>
  <div class="stage">
    <section class="stage-board" aria-label="Board">
      <div class="board-cap"></div>
      ${assisted ? '<div class="evalstrip" role="status" aria-live="polite"></div>' : ''}
      <div class="boardhost"><div class="v3-board"></div></div>
      <nav class="rail" aria-label="Map of your analysis" hidden></nav>
    </section>
    <aside class="nb" aria-label="Your analysis">
      <div class="nb-now"></div>
      <div class="nb-body"></div>
      <div class="nb-foot"></div>
    </aside>
  </div>
  <div class="paused" role="dialog" aria-label="Paused"><div class="between-in"><div class="h2">Paused</div><p class="lede">The board is hidden while you’re away, and the clock is stopped.</p><button class="btn primary lg" data-act="resume">${I.play} Resume</button></div></div>`;

const $ = (s) => desk.querySelector(s);
const boardEl = $('.v3-board');
const els = { rail: $('.rail'), evalbar: $('.evalstrip'), cap: $('.board-cap'), now: $('.nb-now'), body: $('.nb-body'), foot: $('.nb-foot'), clock: $('[data-clock]') };

// ---------------- Board ----------------
const board = new Board(boardEl, {
  pieceBase,
  announce,
  resolver: {
    policy: () => (live() ? { mode: 'LIVE', ghost: 'piece', destinationAuto: true, legalMenu: true, annotate: true, allowDrag: settings.input !== 'click', allowTap: settings.input !== 'drag' } : { mode: run.stage === 'RECEIPT' ? 'LIVE' : mode, ghost: M.ghost, destinationAuto: M.destinationAuto && settings.destFirst !== false, legalMenu: M.legalMenu, annotate: !M.strict, allowDrag: settings.input !== 'click', allowTap: settings.input !== 'drag' }),
    ownPieceAt: (sq) => {
      if (live()) { const c = run.spar.chess; const p = c.get(sq); return p && p.color === c.turn() ? p.color + p.type.toUpperCase() : null; }
      const n = cur(); const pc = n.shadow[sq]; return pc && pc[0] === n.turn ? pc : null; },
    movers: (dest) => (live() ? run.spar.chess.moves({ verbose: true }) : tree.legalMoves(run.cursor)).filter((m) => m.to === dest).map((m) => ({ from: m.from, piece: m.color + m.piece.toUpperCase() })).filter((m, i, a) => a.findIndex((x) => x.from === m.from) === i),
    needsPromotion: (from, to) => {
      if (live()) return run.spar.chess.moves({ verbose: true }).some((m) => m.from === from && m.to === to && m.promotion);
      const pc = cur().shadow[from];
      if (!pc || pc[1] !== 'P' || !(to[1] === '8' || to[1] === '1')) return false;
      return M.strict ? true : tree.legalMoves(run.cursor).some((m) => m.from === from && m.to === to && m.promotion);
    },
    promotionColor: () => (live() ? run.spar.chess.turn() : cur().turn),
  },
  onSquare: (sq) => toggleCp(sq),
  onSelect: (sq) => {
    if (M.dests) {
      const marks = baseMarks();
      tree.legalMoves(run.cursor).filter((m) => m.from === sq).forEach((m) => (marks[m.to] = (marks[m.to] ?? '') + (m.captured ? ' dest cap' : ' dest')));
      board.marks = marks; board.render();
    }
    if (M.strict) { const marks = baseMarks(); marks[sq] = 'reg'; board.marks = marks; board.render(); announce(`From ${sq}. Now the square it lands on.`); }
  },
  onIntent: (intent) => (live() ? sparMove(intent) : record(intent)),
  onCancel: () => { renderBoard(); announce('Cancelled. Nothing recorded.'); },
  onReject: ({ reason, sq }) => { if (reason === 'NO_MOVER') toast(`No piece of yours can reach ${sq} from here.`); },
});
board.orientation = rootSide;

function sizeBoard() {
  const host = $('.stage-board');
  const compact = matchMedia('(max-width: 899px)').matches;
  const r = host.getBoundingClientRect();
  const w = compact ? Math.min(document.documentElement.clientWidth - 24, 640) : Math.min(r.width, r.height - (assisted ? 92 : 48));
  const bs = Math.max(260, Math.floor(w));
  boardEl.style.setProperty('--bs', `${bs}px`);
  desk.style.setProperty('--bw', `${bs}px`);
  boardEl.dataset.frame = compact ? 'thin' : 'full';
  boardEl.dataset.coords = compact ? 'inside' : settings.coords ?? 'frame';
}

function baseMarks() {
  const m = {};
  if (run.cpMarks) run.cpMarks.forEach((s) => (m[s] = 'mark-cp'));
  if (run.cpResult) Object.entries(run.cpResult).forEach(([s, c]) => (m[s] = c));
  if (live()) {
    if (run.spar.last) { m[run.spar.last.from] = 'lastmove'; m[run.spar.last.to] = 'lastmove'; }
    if (run.spar.chess.inCheck()) {
      const k = run.spar.chess.board().flat().find((p) => p && p.type === 'k' && p.color === run.spar.chess.turn());
      if (k) m[k.square] = `${m[k.square] ?? ''} check`;
    }
    if (run.help >= 2) (run.rule?.hintSquares ?? []).forEach((sq) => (m[sq] = `${m[sq] ?? ''} hint`));
    return m;
  }
  if (run.stage === 'PINPOINT' && run.view === 'coach') {
    run.pinpoint.highlightSquares.forEach((s) => (m[s] = 'coach'));
    if (run.help >= 2) (run.rule.hintSquares ?? []).forEach((s) => (m[s] = `${m[s] ?? ''} hint`));
  }
  return m;
}

function renderBoard() {
  sizeBoard();
  if (run.stage === 'RECEIPT') {
    const line = pos.audit.keyLine;
    const c = new Chess(pos.fen);
    line.slice(0, run.receiptPly).forEach((u) => c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] }));
    board.setMode('off');
    board.fen = c.fen();
    const marks = {};
    if (run.receiptPly) { const u = line[run.receiptPly - 1]; marks[u.slice(0, 2)] = 'lastmove'; marks[u.slice(2, 4)] = 'lastmove'; }
    board.marks = marks;
    board.arrows = run.receiptPly || QUESTION ? [] : [{ from: line[0].slice(0, 2), to: line[0].slice(2, 4), cls: 'best' }];
    boardEl.classList.remove('coachview');
    board.render();
    return;
  }
  boardEl.classList.toggle('live', live());
  if (live()) {
    boardEl.classList.remove('coachview');
    board.fen = run.spar.chess.fen();
    board.setMode(run.spar.busy || run.spar.done || run.pausedAt ? 'off' : 'input');
    board.marks = baseMarks();
    board.arrows = [];
    board.badges = run.spar.badge ?? {};
    board.render();
    if (run.spar.badge) { const b = run.spar.badge; setTimeout(() => { if (run.spar?.badge === b) { run.spar.badge = null; board.setBadges({}); } }, 1400); }
    return;
  }
  const coachView = run.stage === 'PINPOINT' && run.view === 'coach';
  boardEl.classList.toggle('coachview', coachView);
  board.fen = coachView ? run.pinpoint.currentFen : pos.fen;
  board.setMode(run.cpMarks ? 'mark' : editable() && !run.pausedAt ? 'input' : 'off');
  const marks = baseMarks();
  const arrows = [];
  if (pos.previous && editable() && run.cursor === 'root') {
    marks[pos.previous.from] = `${marks[pos.previous.from] ?? ''} prevmove`;
    marks[pos.previous.to] = `${marks[pos.previous.to] ?? ''} prevmove`;
  }
  if (coachView && !M.strict) {
    const n = tree.get(run.pinpoint.breakdownNodeId);
    if (n?.from) arrows.push({ from: n.from, to: n.to, cls: 'coach' });
  }
  if (!coachView && M.path && run.cursor !== 'root') {
    tree.path(run.cursor).forEach((n, i, arr) => {
      const age = arr.length - 1 - i;
      if (age < 4) arrows.push({ from: n.from, to: n.to, n: i + 1, age, cls: n.color === rootSide ? 'you' : 'them' });
    });
  }
  if (!coachView && M.transient && flash) arrows.push({ from: flash.from, to: flash.to, cls: `${flash.color === rootSide ? 'you' : 'them'} fadeout` });
  if (!coachView && M.strict && flash) { marks[flash.from] = 'reg'; marks[flash.to] = 'reg'; }
  board.marks = marks;
  board.arrows = arrows;
  board.render();
}

/** Standard's trace and Strict's registration mark both disappear on their own. */
function flashMove(n) {
  clearTimeout(flashTimer);
  flash = n && n.from && (M.transient || M.strict) ? { from: n.from, to: n.to, color: n.color } : null;
  if (flash) flashTimer = setTimeout(() => { flash = null; renderBoard(); }, M.strict ? 700 : 1200);
}

// ---------------- Recording and navigation ----------------
function record(intent) {
  if (!editable()) return { ok: false };
  const res = tree.addMove(run.cursor, intent);
  if (res.error) {
    toast('That move isn’t possible in the position you’re picturing.');
    announce('Not a legal move here. Nothing recorded.');
    return { ok: false };
  }
  run.cursor = res.node.id;
  run.showLines = false;
  run.noteOpen = false;
  run.cpResult = null; run.cpMessage = null;
  if (run.stage === 'SELF_CHECK' && !run.scTouched) { run.scCollapsed = true; run.scTouched = true; }
  flashMove(res.node);
  announce(`Recorded ${spoken(res.node)}.${res.created ? '' : ' Already in your analysis.'}`);
  renderAll();
  return { ok: true };
}
function go(id) {
  if (!tree.get(id) || !editable() || run.cpMarks) return;
  run.cursor = id;
  run.noteOpen = false;
  run.cpResult = null; run.cpMessage = null;
  flashMove(id === 'root' ? null : tree.get(id));
  board.cancel(true);
  renderAll();
}
/** A move deeper in a line, tried as a first move of its own (the player may transfer ideas to the root). */
function transferToRoot() {
  const n = cur();
  const res = tree.addMove('root', { from: n.from, to: n.to, promotion: n.promotion, input: 'ORIGIN_TARGET_TAP' });
  if (res.error) { toast('That move isn’t possible from the start position.'); return; }
  run.cursor = res.node.id;
  flashMove(res.node);
  toast(res.created ? 'Tried as a first move: a new line.' : 'That first move is already one of your lines.');
  announce('Added as a first move from the start position.');
  renderAll();
}

// ---------------- Checkpoints (assistance matrix: Guided verified now, Standard anchored for later, Strict off) ----------------
function changedSquares(n) {
  const rootBox = fenToMailbox(pos.fen);
  return new Set(Object.keys({ ...rootBox, ...n.shadow }).filter((sq) => rootBox[sq] !== n.shadow[sq]));
}
function startCheckpoint() {
  if (run.cursor === 'root' || M.checkpoint === 'off') return;
  run.cpMarks = new Set();
  run.cpResult = null; run.cpMessage = null;
  announce('Mark every square that is different from the start position, then press Done.');
  renderAll();
}
function toggleCp(sq) {
  if (!run.cpMarks) return;
  run.cpMarks.has(sq) ? run.cpMarks.delete(sq) : run.cpMarks.add(sq);
  renderBoard(); renderFoot();
}
function finishCheckpoint() {
  const n = cur();
  const declared = [...run.cpMarks];
  const verify = M.checkpoint === 'verify';
  const changed = changedSquares(n);
  const passed = declared.length === changed.size && declared.every((sq) => changed.has(sq));
  run.checkpoints.push({ nodeId: n.id, mode, declared, atMs: activeMs(), assessed: verify, passed: verify ? passed : null, attemptsBefore: run.attempts.length });
  run.cpMarks = null;
  if (verify) {
    const res = {};
    changed.forEach((sq) => (res[sq] = declared.includes(sq) ? 'cp-ok' : 'cp-miss'));
    declared.filter((sq) => !changed.has(sq)).forEach((sq) => (res[sq] = 'cp-extra'));
    run.cpResult = res;
    const found = declared.filter((sq) => changed.has(sq)).length;
    const extra = declared.length - found;
    run.cpMessage = passed ? `Exactly right: ${changed.size} squares changed.` : `${found} of ${changed.size} changed squares marked${extra ? `, and ${extra} unchanged square${extra > 1 ? 's' : ''}` : ''}. Solid squares you found; striped ones you missed.`;
  } else {
    run.cpMessage = 'Anchor saved. It’s checked after you submit, with the rest of your analysis.';
  }
  announce(run.cpMessage);
  renderAll();
}
function cancelCheckpoint() { run.cpMarks = null; renderAll(); }

// ---------------- Sparring: the board goes live from the marked point ----------------
const latestAudited = () => [...run.attempts].reverse().find((a) => a.audit);
function startSparring() {
  const attempt = latestAudited();
  const rule = attempt.audit.rule;
  const a = pos.audit;
  let steps, startFen;
  if (rule.kind === 'corruption' || rule.kind === 'eval' || !a.spar) {
    const t = AnalysisTree.fromSnapshot(attempt.snapshot);
    const bn = t.get(attempt.audit.breakdownNodeId);
    startFen = (bn && t.get(bn.parentId)?.fen) ?? pos.fen;
    steps = [{ expect: '*', resolves: true }];
  } else {
    const from = rule.sparFrom ?? 0;
    steps = [];
    let consumed = 0;
    for (const st of rule.spar ?? a.spar) { if (consumed >= from) steps.push(st); consumed += st.auto ? st.auto.length : 1; }
    startFen = fenAfter(pos.fen, a.keyLine.slice(0, from)).fen();
  }
  run.assistance.push({ kind: 'SPARRING', atMs: activeMs() });
  run.spar = { chess: new Chess(startFen), steps, i: 0, log: [], busy: false, done: false };
  run.spar.log.push({ text: rule.kind === 'trap' || rule.kind === 'short' ? 'This is the position just before your line goes wrong. The board is live now: pieces move. Find the move that keeps the win.' : 'The board is live now: pieces move. Play the move you would choose here.' });
  run.stage = 'SPARRING';
  renderAll();
  advanceSpar();
}
async function advanceSpar() {
  const sp = run.spar;
  while (sp.i < sp.steps.length && !sp.steps[sp.i].expect) {
    const st = sp.steps[sp.i];
    sp.busy = true; renderAll();
    if (st.say) sp.log.push({ text: st.say });
    for (const u of st.reply ? [st.reply] : st.auto) {
      await sleep(reducedMotion() ? 60 : st.auto ? 420 : 650);
      const m = sp.chess.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
      sp.last = m;
      sp.log.push({ who: m.color === rootSide ? 'auto' : 'them', san: m.san });
      renderAll();
    }
    sp.i += 1;
  }
  sp.busy = false;
  renderAll();
}
function sparMove(intent) {
  const sp = run.spar;
  if (sp.busy || sp.done) return { ok: false };
  const st = sp.steps[sp.i];
  let mv;
  try { mv = new Chess(sp.chess.fen()).move({ from: intent.from, to: intent.to, promotion: intent.promotion ?? undefined }); } catch { mv = null; }
  if (!mv) { toast('Not a legal move.'); return { ok: false }; }
  const uci = intent.from + intent.to + (intent.promotion ?? '');
  if (!(st.expect === '*' || st.expect.includes(uci))) {
    sp.log.push({ who: 'you', san: mv.san, wrong: true });
    sp.log.push({ text: typeof st.wrong === 'string' ? st.wrong : st.wrong?.[uci] ?? st.wrong?.default ?? 'That lets the opponent off the hook. Look again.' });
    board.setBadges({ [intent.to]: 'no' });
    setTimeout(() => board.setBadges({}), 1400);
    if (st.demo?.[uci]) playDemo(uci, st.demo[uci]); else renderAll();
    return { ok: true };
  }
  const m = sp.chess.move({ from: intent.from, to: intent.to, promotion: intent.promotion ?? undefined });
  sp.last = m;
  sp.log.push({ who: 'you', san: m.san });
  sp.badge = { [m.to]: 'ok' };
  sp.i += 1;
  if (st.resolves || sp.i >= sp.steps.length) {
    sp.done = true;
    sp.log.push({ text: 'That’s it. You found it on the board.' });
    renderAll();
    setTimeout(() => resolve('ASSISTED_CORRECTION'), reducedMotion() ? 100 : 900);
    return { ok: true };
  }
  renderAll();
  advanceSpar();
  return { ok: true };
}
async function playDemo(firstUci, line) {
  const sp = run.spar;
  const back = sp.chess.fen();
  sp.busy = true;
  for (const u of [firstUci, ...line]) {
    await sleep(reducedMotion() ? 60 : 600);
    sp.last = sp.chess.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
    renderAll();
  }
  if (sp.chess.isStalemate()) { sp.log.push({ text: 'Stalemate. Black has no legal move and isn’t in check.' }); renderAll(); }
  await sleep(reducedMotion() ? 100 : 1500);
  sp.chess = new Chess(back);
  sp.last = null;
  sp.busy = false;
  sp.log.push({ text: 'Back to the position. Try another promotion.' });
  renderAll();
}

function sibling(dir) {
  const n = cur();
  if (n.id === 'root') return;
  const sibs = tree.get(n.parentId).children;
  const i = sibs.indexOf(n.id) + dir;
  if (i >= 0 && i < sibs.length) go(sibs[i]);
}

// ---------------- Notebook: where am I ----------------
function material() {
  const v = { P: 1, N: 3, B: 3, R: 5, Q: 9, K: 0 };
  let d = 0;
  Object.values(fenToMailbox(pos.fen)).forEach((pc) => (d += (pc[0] === 'w' ? 1 : -1) * v[pc[1]]));
  return d === 0 ? 'level' : `${d > 0 ? 'White' : 'Black'} +${Math.abs(d)}`;
}
function renderNow() {
  if (live()) {
    els.now.innerHTML = `<div class="where"><span class="chip coach">Live board</span></div><div class="what">${run.spar.done ? 'Found it' : run.spar.busy ? 'Watch the moves' : `${sideName(run.spar.chess.turn())} to move`}</div>`;
    return;
  }
  if (run.stage === 'RECEIPT') {
    els.now.innerHTML = `<div class="where">Position ${idx + 1} of ${PLAN.length} · resolved</div><div class="what">Your receipt</div>`;
    return;
  }
  const n = cur();
  const kind = isReview ? '<span class="chip coach">Review</span>' : '<span class="tag">New position</span>';
  if (n.id === 'root') {
    const how = M.strict ? 'Name the square a piece leaves, then where it lands. Nothing is checked until you submit.' : 'Play your ideas on the board. The pieces stay put; every line is written down.';
    els.now.innerHTML = `<div class="where">${kind}</div>
      <div class="what">${sideName(rootSide)} to move</div>
      ${drill?.objective && !QUESTION ? `<p class="objective"><b>${esc(drill.title)}.</b> ${esc(drill.objective)}</p>` : ''}
      <p class="hint">${how}</p>
      <p class="facts">Material ${material()}</p>`;
    return;
  }
  const path = tree.path(n.id);
  const cand = path[0];
  const dots = path.slice(-14).map((x) => `<i class="${x.color === rootSide ? 'y' : 't'}"></i>`).join('');
  const what = linesHidden() ? `${esc(n.from)}–${esc(n.to)} recorded` : `After ${numbered(n)}`;
  els.now.innerHTML = `<div class="where">Line ${letterOf(cand)} · move ${path.length} <span class="depth" aria-hidden="true">${dots}</span></div>
    <div class="what"><span>${what}</span><span class="tomove">${sideName(n.turn)} to move</span></div>`;
}

// ---------------- Notebook: lines ----------------
function moveBtn(n, force) {
  const { num, white } = moveNumberLabel(n, tree.rootFen);
  const no = white ? `${num}.` : force ? `${num}…` : '';
  const flag = run.stage === 'PINPOINT' && run.pinpoint?.breakdownNodeId === n.id ? ' flag' : '';
  const at = n.id === run.cursor && run.stage !== 'RECEIPT' ? ' at' : '';
  if (linesHidden()) return `<button class="mv hid${at}${flag}" data-id="${n.id}" aria-label="Move ${n.ply}, hidden">•</button>`;
  const ev = n.declaredEval ? `<span class="ev">${EVAL_GLYPH[n.declaredEval]}</span>` : '';
  const nt = n.note ? `<span class="nt" title="${esc(n.note)}">✎</span>` : '';
  return `<button class="mv${at}${flag}" data-id="${n.id}" aria-current="${at ? 'step' : 'false'}">${no ? `<span class="no">${no}</span>` : ''}${notation(n)}${ev}${nt}</button>`;
}
function rest(node) {
  let html = '';
  let c = node;
  let force = false;
  while (c.children.length) {
    const kids = c.children.map((id) => tree.get(id));
    html += moveBtn(kids[0], force);
    force = false;
    for (const alt of kids.slice(1)) { html += `<span class="var">${moveBtn(alt, true)}${rest(alt)}</span>`; force = true; }
    c = kids[0];
  }
  return html;
}
function linesHTML() {
  const cands = tree.candidates;
  if (!cands.length) {
    return `<div class="lines-empty">${I.branch}<b>No lines yet</b><span>Play a first move on the board. Branch any time by going back and trying another move.</span></div>`;
  }
  const inCand = run.cursor !== 'root' ? tree.candidateOf(run.cursor)?.id : null;
  const blocks = cands.map((c, i) => `<div class="cand${c.id === inCand ? ' cur' : ''}">
      <span class="letter" aria-hidden="true">${String.fromCharCode(65 + i)}</span>
      <div class="flow">${moveBtn(c, true)}${rest(c)}</div>
    </div>`).join('');
  const lineCount = [...tree.nodes.values()].filter((n) => n.id !== 'root' && !n.children.length).length;
  const map = railOn ? '' : `<div class="treemap"><div class="cap"><b>Your tree</b><span>${cands.length} first move${cands.length === 1 ? '' : 's'}</span><span>${lineCount} line${lineCount === 1 ? '' : 's'}</span></div>${treeMap(tree, run.cursor)}</div>`;
  const peek = M.strict && run.stage !== 'RECEIPT' ? `<div class="newcand"><button class="btn text sm" data-act="peek">${I.eye}${run.showLines ? 'Hide my lines' : 'Show my lines'}</button><span>${run.showLines ? 'Recorded as a look.' : 'Looking is allowed and recorded.'}</span></div>` : '';
  return map + blocks + peek;
}

// ---------------- Notebook: coach voice ----------------
function ledger() {
  const rows = run.attempts.map((a) => `<div><span>Attempt ${a.attemptIndex} · ${MODES[a.mode].label}</span><b class="num">${fmtTime(a.atMs)}</b></div>`).join('');
  return `<div class="ledger" aria-label="Evidence so far">${rows}<div><span>Attempt 1 is kept exactly as submitted.</span></div></div>`;
}
function coachHTML() {
  const next = run.attempts.length + 1;
  if (run.stage === 'CHECKING') {
    return `<section class="coachcard"><div class="voice">${I.coach}Checking Attempt ${run.attempts.length}</div>
      <p>Your analysis is saved. This only checks it.</p><div class="progress-line"><i></i></div></section>`;
  }
  if (run.stage === 'ERROR') {
    return `<section class="coachcard"><div class="voice">${I.coach}Checking Attempt ${run.attempts.length}</div>
      <div class="h3">The check didn’t run</div><p>Your attempt is saved exactly as submitted. Nothing about the position was checked yet.</p>
      <div class="row-actions"><button class="btn coach sm" data-act="recheck">Try the check again</button></div></section>`;
  }
  if (run.stage === 'DEFERRED') {
    return `<section class="coachcard"><div class="voice">${I.clock}Timed block</div>
      <div class="h3">Attempt 1 saved</div>
      <p>Feedback for every position in this block comes when the block ends or when you leave it. Then each position goes through the usual self-check and receipt.</p>
      ${ledger()}</section>`;
  }
  if (run.stage === 'SELF_CHECK') {
    const again = run.selfView.prompt === 'TRY_AGAIN_OR_REQUEST_HELP';
    if (run.scCollapsed) {
      return `<section class="coachcard slim" aria-live="polite">
        <div class="voice">${I.coach}Coach · self-check</div>
        <p><b>${again ? 'Still not holding.' : 'Something in your analysis doesn’t hold.'}</b> Check every forcing reply, the end of each line, and where each piece stands.</p>
        <div class="row-actions"><button class="btn coach sm" data-act="help">${I.target}Show me where to look</button><button class="btn text sm" data-act="scopen" aria-expanded="false">Full checklist</button></div>
      </section>`;
    }
    return `<section class="coachcard" aria-live="polite">
      <div class="voice">${I.coach}Coach · ${term('selfcheck', 'self-check')}</div>
      <div class="h3">${again ? 'Still not holding' : 'Something in your analysis doesn’t hold'}</div>
      <p>${again ? 'You can keep going on your own, or ask where to look.' : 'Before any hint, go over your lines as if your opponent were checking them.'}</p>
      <ul class="checklist"><li>Every forcing reply, not only the natural one.</li><li>The last position of each line: is it really finished?</li><li>Whether every piece is where you picture it.</li></ul>
      <p class="small">Edit your lines, then submit Attempt ${next}.</p>
      <div class="row-actions"><button class="btn coach sm" data-act="help">${I.target}Show me where to look</button><button class="btn text sm" data-act="giveup">End this position and see the solution</button></div>
      <p class="small muted">Attempt 1 is kept exactly as submitted.${tree.candidates.length ? ' This card folds into one line when you start editing.' : ''}</p>
      ${run.scCollapsed === false && run.scTouched ? '<button class="btn text sm" data-act="scopen" aria-expanded="true">Fold the checklist</button>' : ''}</section>`;
  }
  if (live()) {
    const sp = run.spar;
    const who = { you: 'You', auto: sideName(rootSide), them: 'Reply' };
    const log = sp.log.map((x) => (x.text ? `<li class="msg coach">${esc(x.text)}</li>` : `<li class="msg mv ${x.who}${x.wrong ? ' wrong' : ''}"><span>${who[x.who]}</span>${figSan(esc(x.san))}${x.wrong ? '<em>tried</em>' : ''}</li>`)).join('');
    return `<section class="coachcard spar" aria-live="polite">
      <div class="voice">${I.coach}Coach · live board</div>
      <ol class="sparlog">${log}</ol>
      ${run.help >= 2 ? `<div class="hintbox"><span class="voice">Stronger hint</span><p>${esc(run.rule.hint)}</p></div>` : ''}
      ${sp.done ? '' : `<div class="row-actions">${run.help < 2 ? '<button class="btn text sm" data-act="hint">Stronger hint</button>' : ''}<button class="btn text sm" data-act="giveup">End this position and see the solution</button></div>`}
    </section>`;
  }
  if (run.stage === 'PINPOINT') {
    const n = tree.get(run.pinpoint.breakdownNodeId);
    const at = n?.id === 'root' ? 'There’s no line yet for this point.' : n ? `Marked in your lines: <b>${numbered(n)}</b>.` : 'The marked move is no longer in your lines.';
    return `<section class="coachcard" aria-live="polite">
      <div class="voice">${I.coach}Coach · where to look</div>
      ${run.stillWrong ? '<p>Your latest attempt still doesn’t hold at this point.</p>' : ''}
      <p class="q">${esc(run.pinpoint.question)}</p>
      <p class="small">${at}</p>
      ${run.help >= 2 ? `<div class="hintbox"><span class="voice">Stronger hint</span><p>${esc(run.rule.hint)}</p></div>` : ''}
      <div class="row-actions">
        <button class="btn coach sm" data-act="view">${run.view === 'coach' ? `${I.prev}Back to my analysis` : `${I.eye}See it on the board`}</button>
        ${QUESTION ? '' : `<button class="btn coach sm" data-act="spar">${I.live}Play it out on a live board</button>`}
        ${run.help < 2 ? '<button class="btn text sm" data-act="hint">Stronger hint</button>' : ''}
        <button class="btn text sm" data-act="giveup">End this position and see the solution</button>
      </div>
      <p class="small muted">Edit your lines and submit Attempt ${next}${QUESTION ? '' : ', or play it out on the live board, where the pieces move'}. Attempt 1 stays as submitted.</p></section>`;
  }
  return '';
}

// ---------------- Receipt ----------------
const engineWords = (cp) => {
  const v = cp / 100;
  const side = v > 0 ? 'White' : 'Black';
  const a = Math.abs(v);
  const words = a < 0.6 ? 'about equal' : a < 1.5 ? `${side} slightly better` : a < 3 ? `${side} better` : `${side} winning`;
  return `${words} <span class="num muted">${v > 0 ? '+' : ''}${v.toFixed(2)}</span>`;
};
function receiptHTML() {
  const a1 = run.attempts[0];
  const [title, sub] = OUTCOME[run.outcome];
  const helped = run.help > 0 || run.outcome === 'GIVEN_UP' || assisted;
  const said = (a) => (QUESTION ? `answered ${a.answer === 'YES' ? 'yes' : 'no'}` : numbered(AnalysisTree.fromSnapshot(a.snapshot).get(a.snapshot.committedNodeId)));
  const events = [
    ...run.attempts.map((a) => ({ t: a.atMs, cls: 'you', mark: a.attemptIndex, html: `<b>Attempt ${a.attemptIndex}</b> · ${said(a)} · ${a.audit?.sound ? 'held' : 'didn’t hold'}` })),
    ...run.assistance.map((h) => ({ t: h.atMs, cls: 'coach', mark: '?', html: { PINPOINT: 'Asked where to look', HINT: 'Asked for a stronger hint', GIVEN_UP: 'Ended the position', EVAL_BAR: 'Evaluation bar on from the start', SPARRING: 'Played it out on the live board' }[h.kind] })),
  ].sort((x, y) => x.t - y.t);
  const steps = [
    ...run.attempts.map((a) => ({ t: a.atMs, kind: 'attempt', held: !!a.audit?.sound })),
    ...run.assistance.filter((h) => ['PINPOINT', 'HINT', 'SPARRING'].includes(h.kind)).map((h) => ({ t: h.atMs, kind: 'help' })),
  ].sort((x, y) => x.t - y.t);
  const path = `<div class="sheets-wrap">${attemptSheets(steps)}<ol class="path">${events.map((e) => `<li><span class="dot ${e.cls}">${e.mark}</span><span>${e.html}</span><span class="t">${fmtTime(e.t)}</span></li>`).join('')}</ol></div>`;

  let baseline = '';
  if (a1 && !a1.audit.sound) {
    const t1 = AnalysisTree.fromSnapshot(a1.snapshot);
    const bn = t1.get(a1.audit.breakdownNodeId);
    baseline = `<p><b>Attempt 1:</b> ${FAULT_COPY[a1.audit.primaryFault] ?? QFAULT[a1.audit.primaryFault] ?? 'Didn’t hold'}${bn && bn.id !== 'root' ? ` at ${numbered(bn)}` : ''}. It still counts as your ${term('attempt1', 'first-attempt result')}.</p>`;
  }
  let conf = '';
  if (a1?.confidence) {
    const c = CONFIDENCE[a1.confidence];
    conf = a1.audit.sound ? `<p class="muted small">You said “${c}”, and it held.</p>`
      : a1.confidence === 'SURE' ? `<p class="small"><b>You said “Sure”</b>, and Attempt 1 didn’t hold. A confident miss is worth a second look at the line below.</p>`
      : `<p class="muted small">You said “${c}”.</p>`;
  }
  const link = a1 && !a1.audit.sound ? connection(mode, a1.audit.primaryFault) : null;
  const linkHTML = link ? `<div class="card quiet"><div class="voice coachv">${I.coach}A pattern in your recent work</div><p><b>${link.name}</b> came up in ${link.recent} of your last ${link.nRecent} first attempts in ${M.label}. chess2gm keeps mixing in positions that train it, without labels. Progress shows the trend.</p></div>` : '';

  const c = new Chess(pos.fen);
  const best = pos.audit.keyLine.map((u, i) => {
    const mv = c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
    const white = mv.color === 'w';
    const num = +pos.fen.split(' ')[5] + Math.floor((i + (rootSide === 'b' ? 1 : 0)) / 2);
    const no = white ? `${num}.` : i === 0 ? `${num}…` : '';
    return `<button class="mv${run.receiptPly === i + 1 ? ' at' : ''}" data-ply="${i + 1}">${no ? `<span class="no">${no}</span>` : ''}${figSan(esc(mv.san))}</button>`;
  }).join('');

  const g = a1?.audit.grade;
  const part = (label, v, max) => `<div class="r"><span>${label}</span><b class="num">${v} / ${max}</b><span class="bar2"><i style="width:${(v / max) * 100}%"></i></span></div>`;
  const yes = (ok, a, b) => `<b class="${ok ? '' : 'muted'}">${ok ? a : b}</b>`;
  const rubric = QUESTION ? `<div class="rubric">
      <div class="r"><span>Your answer</span>${yes(a1.audit.question.answerOk, 'Right', 'Not right')}</div>
      <div class="r"><span>The line that proves it</span>${yes(a1.audit.question.proofOk, 'In your analysis', 'Missing')}</div>
      <p class="small muted">Attempt 1 as submitted. Later attempts don’t change it.</p></div>`
    : g && drill?.decisionOnly ? `<div class="rubric">${part('Your move', g.parts.decision, 4)}<p class="small muted">Only the move is scored in this drill.</p></div>`
    : g ? `<div class="rubric">
      ${part('Your move', g.parts.decision, 4)}${part('Followed far enough', g.parts.horizon, 3)}${part('Verdict at the end', g.parts.evaluation, 2)}
      ${g.parts.coverage != null ? part('Required side lines', g.parts.coverage, 1) : '<div class="r"><span>Required side lines</span><span class="na">None set for this position</span></div>'}
      <p class="small muted">Attempt 1: ${g.basePoints} of ${g.maxBasePoints}. Later attempts don’t change it.</p></div>` : '';
  const alts = pos.receipt.alternatives.map((x) => `<div class="a"><b>${figSan(esc(x.san))}</b><span class="s">${x.words ?? engineWords(x.score.cp)}</span><span class="n">${esc(x.note)}</span></div>`).join('');

  let after = '';
  if (run.outcome === 'INITIAL_SUCCESS' || run.outcome === 'INITIAL_ASSISTED_SUCCESS') {
    after = pos.mustKnow ? '<p class="small muted">A must-know position: it comes back in long-term review.</p>'
      : `<button class="btn sm" data-act="keep" aria-pressed="${isKept(posId)}">${isKept(posId) ? `${I.check}Kept for long-term review` : 'Keep for long-term review'}</button>`;
  } else {
    const nx = nextReview(false, PLAN_REVIEWS[posId]);
    after = `<p class="small muted">It comes back as a review in ${nx.gap} day${nx.gap === 1 ? '' : 's'}, as a fresh attempt.</p>`;
  }
  const notes = drill?.checkpoints && run.notes.length ? `<div><div class="here-head"><span>Your notes while thinking</span></div><ol class="notes-r">${run.notes.map((n) => `<li><span class="num">${n.min}:00</span>${n.label}</li>`).join('')}<li><span>Submitted</span>${a1 ? said(a1) : '—'}</li></ol>
    <p class="small muted">Notes record how your choice moved while you thought. They’re never graded.</p></div>` : '';
  const anchors = run.checkpoints.filter((c) => !c.assessed);
  const anchorHTML = anchors.length ? (() => {
    const t1 = run.attempts[0] ? AnalysisTree.fromSnapshot(run.attempts[0].snapshot) : tree;
    const held = anchors.filter((c) => { const n = t1.get(c.nodeId) ?? tree.get(c.nodeId); if (!n) return false; const ch = changedSquares(n); return c.declared.length === ch.size && c.declared.every((sq) => ch.has(sq)); }).length;
    return `<p class="small"><b>Your anchors:</b> ${held} of ${anchors.length} matched the board in your head. They were checked after you submitted, as Standard does.</p>`;
  })() : '';
  let coachHTMLr = '';
  if (!QUESTION && a1?.audit?.committedUci) {
    const t1 = AnalysisTree.fromSnapshot(a1.snapshot);
    const labelOf = (id) => { const n = t1.get(id); if (!n || n.id === 'root') return null; const { num, white } = moveNumberLabel(n, t1.rootFen); return `${num}${white ? '.' : '…'}${n.san}`; };
    const facts = receiptFacts(pos, run, labelOf);
    whyCache = whyQuestions(pos, run, labelOf);
    coachHTMLr = `<section class="coachnote" aria-labelledby="cn-h">
      <div class="voice coachv" id="cn-h">${I.coach}${term('coachnote')}</div>
      <p>${esc(coachNote(pos, run, facts))}</p>
      <div class="cn-why"><span class="small muted">Why?</span>${whyCache.map((x) => `<button class="chip" data-why="${x.id}" aria-expanded="false">${esc(x.q)}</button>`).join('')}</div>
      <div class="cn-ans" aria-live="polite"></div>
      <details class="more"><summary>Based on ${facts.length} checked facts</summary><ul class="cn-facts">${facts.map((f) => `<li><span>${esc(f.text)}</span><small>${f.src}</small></li>`).join('')}</ul></details>
    </section>`;
  }
  const why = drill ? `Part of the ${esc(drill.title)} drill, from ${esc(pos.context.toLowerCase())}.` : isReview ? 'A review: you first tried this position recently and it didn’t hold.' : `New ground, chosen for broad coverage: ${esc(pos.context.toLowerCase())}.`;

  return `<div class="receipt">
    <div class="outcome"><div class="h2"><span class="badge-o${helped ? ' help' : ''}">${I.check}</span>${title}</div><p class="muted">${sub}</p></div>
    ${path}${baseline}${conf}${notes}${anchorHTML}
    <div class="lesson"><b>Take this with you.</b> ${esc(pos.receipt.learning)}</div>
    ${coachHTMLr}
    ${linkHTML}
    <div><div class="here-head"><span>${QUESTION ? 'The line that answers it' : 'The solution line'}</span><span>step with ← →</span></div><div class="bestline">${best}</div><p class="small" style="margin-top:6px">${esc(pos.receipt.explanation)}</p></div>
    <details class="more"><summary>Score for Attempt 1</summary>${rubric}</details>
    <details class="more"><summary>${QUESTION ? 'The two promotions' : 'Other first moves'}</summary><div class="alts">${alts}</div><p class="small muted">${QUESTION ? 'Known results of the study.' : 'Engine evaluations. How often people play each move isn’t available yet.'}</p></details>
    <div class="small muted"><b>Why this position:</b> ${why} Source: ${esc(pos.source)}.</div>
    ${after}
  </div>`;
}

// ---------------- Notebook: footer ----------------
/** A verdict can go on any move. It opens by itself where it matters most: line ends, and moves that already carry one. */
function hereHTML() {
  const n = cur();
  if (n.id === 'root') return '';
  if (run.cpMarks) {
    return `<div class="here cpmark" role="group" aria-label="${M.checkpoint === 'verify' ? 'Checkpoint' : 'Anchor'}">
      <div class="here-head"><span>${I.anchor}Which squares changed?</span><span class="num">${run.cpMarks.size} marked</span></div>
      <p class="small">Picture the board after ${numbered(n)}. Tap every square that is different from the start position.</p>
      <div class="row-actions"><button class="btn sm" data-act="cpcancel">Cancel</button><button class="btn primary sm push" data-act="cpdone">${I.check}Done</button></div>
    </div>`;
  }
  const choice = choiceNode();
  const candHere = tree.candidateOf(n.id);
  const play = !QUESTION && candHere && tree.candidates.length > 1 && choice?.id !== candHere.id ? `<button class="btn sm" data-act="choose">${I.pin}<span>Play ${notation(candHere)}</span></button>` : '';
  const cp = M.checkpoint === 'off' ? '' : `<button class="btn text sm" data-act="cp" title="${M.checkpoint === 'verify' ? 'Check the board in your head now' : 'Checked after you submit'}">${I.anchor}${M.checkpoint === 'verify' ? 'Checkpoint' : 'Anchor'}</button>`;
  const toRoot = !QUESTION && !drill?.decisionOnly && n.ply >= 2 && n.color === rootSide ? `<button class="btn text sm" data-act="toroot" title="Start a new line with this move from the start position">${I.root}Try as first move</button>` : '';
  const cpNote = run.cpMessage ? `<p class="cpnote ${M.checkpoint === 'verify' ? (run.checkpoints.at(-1)?.passed ? 'ok' : 'off') : ''}">${I.anchor}${esc(run.cpMessage)}</p>` : '';
  const note = run.noteOpen ? `<textarea class="notefield" data-note aria-label="Note on this move" placeholder="A thought to keep with this move">${esc(n.note)}</textarea>` : '';
  const tools = `<div class="here-tools">${cp}${toRoot}</div>`;
  const leaf = !n.children.length;
  if (!leaf && !n.declaredEval && !run.verdictOpen) {
    return `<div class="here"><div class="here-head"><button class="btn text sm vopen" data-act="vopen">${I.plus}Add a verdict here</button>${play}</div>${cp || toRoot ? tools : ''}${cpNote}${note}</div>`;
  }
  const verdict = (e) => `<button class="vbtn${e === 'UNCLEAR' ? ' unclear' : ''}" data-ev="${e}" aria-pressed="${n.declaredEval === e}" title="${EVAL_LABEL[e]}"><b>${EVAL_GLYPH[e]}</b><span>${SHORT[e]}</span></button>`;
  const fold = !leaf && !n.declaredEval ? '<button class="btn text sm" data-act="vclose">Hide</button>' : '';
  return `<div class="here">
    <div class="here-head"><span>${leaf ? 'Verdict at the end of this line' : 'Verdict for this position'}</span><span class="here-acts">${fold}${play}</span></div>
    <div class="vscale"><div class="vscale-wrap"><div class="vscale-track" role="group" aria-label="Verdict, from White winning to Black winning">${VERDICTS.map(verdict).join('')}</div></div>${verdict('UNCLEAR')}</div>
    ${cp || toRoot ? tools : ''}${cpNote}${note}
  </div>`;
}
function remindHTML() {
  return `<div class="sheet"><div class="h3">One first move so far</div>
    <p>Sometimes a move really is forced. If you haven’t compared it with anything, a quick look at another first move can be worth it.</p>
    <div class="row-actions"><button class="btn sm" data-act="back">Look again</button><button class="btn primary sm push" data-act="confirm">Submit anyway</button></div></div>`;
}
/** The neutral summary only reports the player's own input. Strict shows counts only: no pre-commit interventions. */
function confirmHTML() {
  const choice = choiceNode();
  const k = run.attempts.length + 1;
  const cands = tree.candidates;
  const rows = M.strict || drill?.decisionOnly ? '' : `<div class="summary-rows">${cands.map((c) => {
    const leaf = tree.leafOfLine(c.id);
    const declared = [...tree.path(leaf.id)].reverse().find((x) => x.declaredEval);
    const v = declared ? `<b>${EVAL_GLYPH[declared.declaredEval]} ${SHORT[declared.declaredEval]}</b>${declared.id !== leaf.id ? ` <span class="muted">at ${numbered(declared)}</span>` : ''}`
      : `<span class="empty">No verdict at the end</span> <button class="btn text sm" data-act="goto" data-id="${leaf.id}">Go there</button>`;
    return `<div class="r"><span>Line ${letterOf(c)} ends ${numbered(leaf)}</span><span>${v}</span></div>`;
  }).join('')}</div>`;
  const conf = k === 1 ? `<div><div class="here-head" style="margin-bottom:6px"><span>How sure are you? <span class="muted">Optional</span></span></div>
      <div class="conf">${Object.entries(CONFIDENCE).map(([key, label]) => `<button data-conf="${key}" aria-pressed="${run.confidence === key}">${label}</button>`).join('')}</div></div>` : '';
  const head = QUESTION ? `Your answer: ${run.answer === 'YES' ? 'yes, 6.c8=Q wins' : 'no, 6.c8=Q doesn’t win'}` : `You’ll play ${numbered(choice)}`;
  const scope = drill?.decisionOnly ? '<p class="small muted">Only your move is checked in this drill.</p>' : '';
  return `<div class="sheet"><div class="h3">${head}</div>${scope}
    <p class="small">${cands.length} line${cands.length === 1 ? '' : 's'} · ${tree.countNodes()} moves</p>
    ${rows}${conf}
    <p class="small muted">${k === 1 ? 'Attempt 1 is kept exactly as submitted. You can still improve on it afterwards.' : `Attempt ${k} is added beside the earlier ones; none of them change.`}</p>
    <div class="row-actions"><button class="btn sm" data-act="back">Keep thinking</button><button class="btn primary push" data-act="submit">${I.check}Submit</button></div></div>`;
}
function renderFoot() {
  if (live()) { els.foot.innerHTML = ''; return; }
  if (run.stage === 'RECEIPT' || run.stage === 'DEFERRED') {
    const last = idx === PLAN.length - 1;
    els.foot.innerHTML = `<div class="foot-row">${run.stage === 'RECEIPT' ? `<span class="stepbtns"><button class="iconbtn" data-act="rprev" aria-label="Previous move of the solution">${I.prev}</button><button class="iconbtn" data-act="rnext" aria-label="Next move of the solution">${I.next}</button></span>` : ''}
      <button class="btn primary grow" data-act="next">${last ? (drill ? 'Finish drill' : 'Finish session') : 'Next position'}${I.next}</button></div>`;
    return;
  }
  const choice = choiceNode();
  const k = run.attempts.length + 1;
  let top = '';
  if (run.stage === 'REMIND') top = remindHTML();
  else if (run.stage === 'CONFIRM') top = confirmHTML();
  else if (editable()) top = hereHTML();
  const ready = !run.cpMarks && (QUESTION ? !!run.answer : !!choice);
  const label = QUESTION ? (k === 1 ? (run.answer ? 'Submit answer' : 'Answer the question first') : `Submit attempt ${k}`) : !choice ? 'Submit' : k === 1 ? `Submit · ${numbered(choice)}` : `Submit attempt ${k}`;
  const showSubmit = editable();
  const onMove = editable() && run.cursor !== 'root';
  els.foot.innerHTML = `${top}
    <div class="foot-row"><span class="stepbtns"><button class="iconbtn" data-act="prev" aria-label="Previous move (←)" ${editable() ? '' : 'disabled'}>${I.prev}</button><button class="iconbtn" data-act="nextmv" aria-label="Next move (→)" ${editable() ? '' : 'disabled'}>${I.next}</button></span>
      <span class="stepbtns tools2"><button class="iconbtn" data-act="note" aria-label="Note on this move" aria-pressed="${run.noteOpen}" title="Note" ${onMove ? '' : 'disabled'}>${I.note}</button><button class="iconbtn" data-act="delete" aria-label="Delete this move and everything after it" title="Delete from here" ${onMove ? '' : 'disabled'}>${I.trash}</button></span>
      ${showSubmit ? `<button class="btn primary grow" data-act="commit" ${ready ? '' : 'disabled'}>${I.check}<span>${label}</span></button>` : '<span class="grow"></span>'}</div>`;
}

function tabsHTML() {
  if (run.stage === 'RECEIPT' || live() || !tree.candidates.length) return '';
  const inCand = run.cursor !== 'root' ? tree.candidateOf(run.cursor)?.id : null;
  const tabs = tree.candidates.map((c) => {
    const leaf = tree.leafOfLine(c.id);
    const ev = linesHidden() ? null : [...tree.path(leaf.id)].reverse().find((x) => x.declaredEval)?.declaredEval;
    const mine = run.choice === c.id && tree.candidates.length > 1 ? `<span class="mine" title="The move you’ll play">${I.check}</span>` : '';
    return `<button class="ctab" data-tab="${c.id}" aria-pressed="${inCand === c.id}"><span class="k">${letterOf(c)}</span>${linesHidden() ? '' : `<span class="mvt">${numbered(c)}</span>`}${ev ? `<span class="ev" title="${EVAL_LABEL[ev]}">${EVAL_GLYPH[ev]}</span>` : ''}${mine}</button>`;
  }).join('');
  const add = editable() ? `<button class="ctab add" data-act="home" aria-pressed="${run.cursor === 'root'}" aria-label="New line from the start position (Home)" title="New line (Home)">${I.plus}<span>New line</span></button>` : '';
  return `<div class="ctabs" role="group" aria-label="Your first moves">${tabs}${add}</div>`;
}
function renderCap() {
  const turn = `<span class="turn"><i class="${rootSide}"></i>${sideName(rootSide)} to move</span>`;
  let right = '<span class="ctx-x">Pieces stay put</span>';
  if (run.stage === 'RECEIPT') right = '<span class="ctx-x">The solution line · pieces move</span>';
  else if (live()) right = '<span class="view">Live board · pieces move</span>';
  else if (run.stage === 'PINPOINT' && run.view === 'coach') right = '<span class="view">Coach view: the real position before the marked move</span>';
  else if (pos.previous && run.cursor === 'root') right = `<span class="ctx-x">${sideName(pos.previous.by)} just played ${figSan(esc(pos.previous.san))}</span>`;
  const tabs = tabsHTML();
  els.cap.classList.toggle('has-tabs', !!tabs);
  els.cap.innerHTML = tabs ? `${tabs}<span class="ctx">${turn}</span>` : `${turn}${right}`;
}

let railOn = false;
/** The rail uses only the space beside the board; when that space is too narrow it isn't drawn and the notebook keeps the map. */
function renderRail() {
  railOn = false;
  if (!els.rail) return;
  sizeBoard();
  const host = $('.stage-board');
  const bw = parseFloat(desk.style.getPropertyValue('--bw')) || 0;
  const side = (host.clientWidth - bw) / 2;
  const gap = parseFloat(getComputedStyle($('.stage')).columnGap) || 0;
  const spare = RAIL === 'right' ? side + gap - 20 : side - 14;
  const compact = matchMedia('(max-width: 899px)').matches;
  const show = !compact && spare >= 32 && run.stage !== 'RECEIPT' && !live() && tree.candidates.length > 0;
  els.rail.hidden = !show;
  if (!show) return;
  railOn = true;
  const w = Math.min(spare, 64);
  const top = $('.boardhost').offsetTop;
  els.rail.style.cssText = `top:${top}px;height:${bw}px;width:${w}px;${RAIL === 'left' ? `left:${(host.clientWidth - bw) / 2 - w - 14}px` : `left:${(host.clientWidth + bw) / 2 + 10}px`}`;
  els.rail.innerHTML = treeRail(tree, run.cursor, { w, h: bw });
}

function questionHTML() {
  if (!QUESTION) return '';
  const locked = !editable();
  const opt = (v, label) => `<button data-act="answer" data-answer="${v}" aria-pressed="${run.answer === v}" ${locked ? 'disabled' : ''}>${label}</button>`;
  return `<section class="qcard" aria-label="The question">
    <div class="q">${`Does 6.c8${figSan('=Q')} win?`}</div>
    <div class="qa" role="group" aria-label="Your answer">${opt('YES', 'Yes, it wins')}${opt('NO', 'No, it doesn’t')}</div>
    <p class="small muted">${esc(QUESTION.how)} The question names a move; it doesn’t recommend it.</p>
  </section>`;
}
function notesHTML() {
  if (!drill?.checkpoints) return '';
  const slot = (m) => {
    const n = run.notes.find((x) => x.min === m);
    return `<li class="${n ? 'on' : ''}"><span class="t num">${m}:00</span><span>${n ? n.label : 'Waiting'}</span></li>`;
  };
  return `<section class="notes369" aria-label="Notes at 3, 6 and 9 minutes"><ol>${drill.checkpoints.map(slot).join('')}</ol>
    <p class="small muted">Your best move so far is noted at each mark: the move you’d play now. Notes aren’t submissions.</p></section>`;
}
/** Scroll only the notebook; on phones it doesn't scroll, and moving the page would take the board away. */
function keepInView(el) {
  const box = els.body;
  if (!el || box.scrollHeight <= box.clientHeight) return;
  const r = el.getBoundingClientRect(), b = box.getBoundingClientRect();
  if (r.top < b.top || r.bottom > b.bottom) box.scrollTop += r.top - b.top - b.height / 2;
}
function renderBody() {
  if (run.stage === 'RECEIPT') { els.body.innerHTML = receiptHTML(); return; }
  if (live()) { els.body.innerHTML = coachHTML(); els.body.querySelector('.sparlog li:last-child')?.scrollIntoView?.({ block: 'nearest' }); return; }
  els.body.innerHTML = coachHTML() + questionHTML() + notesHTML() + linesHTML();
  keepInView(els.body.querySelector('.mv.at'));
}
const thinkMs = () => activeMs() * FAST;
function renderClock() {
  if (drill?.checkpoints) {
    const nextMark = drill.checkpoints.find((m) => !run.notes.some((n) => n.min === m));
    const a1 = run.attempts[0];
    if (a1) { els.clock.innerHTML = `<span class="chip">Thought for <span class="num">${fmtTime(a1.atMs * FAST)}</span></span>`; return; }
    els.clock.innerHTML = `<span class="chip">Thinking · <span class="num">${fmtTime(thinkMs())}</span>${nextMark && run.stage === 'ANALYZING' ? ` · note at ${nextMark}:00` : ''}</span>`;
    return;
  }
  if (timed) {
    els.clock.innerHTML = `<span class="chip">Timed block · <span class="num">${fmtTime(TIMED_MS - activeMs())}</span></span>`;
    return;
  }
  els.clock.innerHTML = prefs.showClock ? `<span class="num">${fmtTime(activeMs())}</span>` : '';
  const b = desk.querySelector('[data-act="clock"]');
  b.setAttribute('aria-pressed', String(!!prefs.showClock));
  b.setAttribute('aria-label', prefs.showClock ? 'Hide the clock' : 'Show the clock');
}
/** The assisted bar reads the fixture's root-move table only, so it says which move its number belongs to. */
function renderEval() {
  if (!els.evalbar) return;
  if (run.stage === 'RECEIPT') { els.evalbar.hidden = true; return; }
  const scores = ROOT_SCORES[pos.id] ?? {};
  const cand = run.cursor !== 'root' ? tree.candidateOf(run.cursor) : null;
  const cp = cand ? scores[cand.uci] : Math.max(...Object.values(scores));
  const share = typeof cp === 'number' ? 50 + 50 * Math.tanh(cp / 400) : 50;
  const what = !cand ? 'This position, best play' : `After ${numbered(cand)}${run.cursor !== cand.id ? ' · deeper moves aren’t in this table' : ''}`;
  els.evalbar.innerHTML = `<span class="eb-l">Engine</span><span class="eb-track" aria-hidden="true"><i style="width:${share}%"></i></span><span class="eb-v">${typeof cp === 'number' ? engineWords(cp) : 'No reading'}</span><span class="eb-w">${what}</span>`;
}
function renderAll() {
  if (!editable()) desk.classList.remove('thinking');
  renderCap(); renderEval(); renderNow(); renderRail(); renderBody(); renderFoot(); renderBoard(); renderClock();
}

// ---------------- Submission and discovery ----------------
function commit() {
  if (QUESTION ? !run.answer : !choiceNode()) return;
  run.workStage = run.stage;
  const k = run.attempts.length + 1;
  run.stage = M.reminder && !drill?.decisionOnly && !QUESTION && tree.candidates.length === 1 && run.remindedAt !== k ? 'REMIND' : 'CONFIRM';
  run.remindedAt = k;
  renderAll();
}
function hasPath(t, ucis) {
  let ids = t.root.children;
  let node = null;
  for (const u of ucis) {
    node = ids.map((id) => t.get(id)).find((n) => n.uci === u);
    if (!node) return null;
    ids = node.children;
  }
  return node;
}
/** The question drill is judged on the answer and the line that proves it; Next move on the move alone. */
function assess(t, answer) {
  if (QUESTION) {
    const answerOk = answer === QUESTION.answer;
    const proof = hasPath(t, QUESTION.proof);
    const tested = t.candidates.find((c) => c.uci === QUESTION.proof[0]);
    const fault = !answerOk ? 'QUESTION_WRONG_ANSWER' : !proof ? 'QUESTION_PROOF_MISSING' : null;
    const rule = !answerOk ? { ...QUESTION.wrongAnswer, kind: 'answer' } : !proof ? { ...QUESTION.missingProof, kind: 'proof' } : null;
    return {
      status: 'COMPLETE', sound: !fault, primaryFault: fault ?? 'NONE_SOUND', rule,
      breakdownNodeId: fault ? (tested?.id ?? t.candidates[0]?.id ?? 'root') : null,
      grade: null, question: { answerOk, proofOk: !!proof },
    };
  }
  const a = auditTree(pos, t);
  if (!drill?.decisionOnly || a.sound) return a;
  const decided = a.rules.every((r) => !['ROOT_DECISION', 'BOARD_TRACKING'].includes(r.ruleId) || r.status !== 'OBSERVED');
  return decided ? { ...a, sound: true, primaryFault: 'NONE_SOUND', breakdownNodeId: null, rule: null } : a;
}
function submit() {
  const choice = QUESTION ? (tree.candidates.find((c) => c.uci === QUESTION.proof[0]) ?? tree.candidates[0] ?? tree.root) : choiceNode();
  tree.committedNodeId = choice.id;
  const k = run.attempts.length + 1;
  run.attempts.push({ attemptIndex: k, snapshot: tree.snapshot(), answer: run.answer, confidence: k === 1 ? run.confidence : null, atMs: activeMs(), mode, audit: null, idempotencyKey: `${posId}:${k}` });
  if (timed) {
    run.stage = 'DEFERRED';
    announce(`Attempt ${k} saved. Feedback comes when the block ends.`);
    renderAll();
    return;
  }
  run.stage = 'CHECKING';
  renderAll();
  setTimeout(() => checkAttempt(k), 1300);
}
/** Operational failures may be shown before resolution; they never disclose a chess finding. */
function checkAttempt(k) {
  {
    const a = run.attempts.at(-1);
    if (dev.failAudit) { dev.failAudit = false; run.stage = 'ERROR'; announce('The check didn’t run. Your attempt is saved.'); renderAll(); return; }
    a.audit = assess(AnalysisTree.fromSnapshot(a.snapshot), a.answer);
    if (a.audit.sound) { resolve(k === 1 ? (assisted ? 'INITIAL_ASSISTED_SUCCESS' : 'INITIAL_SUCCESS') : run.help || assisted ? 'ASSISTED_CORRECTION' : 'UNASSISTED_CORRECTION'); return; }
    if (run.help) {
      run.pinpoint = pinpointView(a.audit, AnalysisTree.fromSnapshot(a.snapshot));
      run.rule = a.audit.rule;
      run.stillWrong = true;
      run.stage = 'PINPOINT';
    } else {
      run.selfView = selfCheckView(k, k - 1);
      run.stage = 'SELF_CHECK';
      run.scCollapsed = false;
      run.scTouched = false;
    }
    dev.lastView = run.stage === 'SELF_CHECK' ? run.selfView : run.pinpoint;
    announce(run.stage === 'SELF_CHECK' ? 'Something in your analysis doesn’t hold. Recheck before any hint.' : 'Your latest attempt still doesn’t hold.');
    renderAll();
  }
}
function requestHelp() {
  const a = run.attempts.at(-1);
  run.assistance.push({ kind: 'PINPOINT', atMs: activeMs(), attemptIndex: a.attemptIndex });
  run.help = 1;
  run.pinpoint = pinpointView(a.audit, AnalysisTree.fromSnapshot(a.snapshot));
  dev.lastView = run.pinpoint;
  run.rule = a.audit.rule;
  run.stillWrong = false;
  run.stage = 'PINPOINT';
  run.view = 'coach';
  renderAll();
}
function strongerHint() {
  run.assistance.push({ kind: 'HINT', atMs: activeMs() });
  run.help = 2;
  run.view = 'coach';
  renderAll();
}
function resolve(outcome) {
  if (outcome === 'GIVEN_UP') run.assistance.push({ kind: 'GIVEN_UP', atMs: activeMs() });
  run.outcome = outcome;
  run.stage = 'RECEIPT';
  run.receiptPly = 0;
  try {
    const all = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}');
    const a1 = run.attempts[0];
    const tiers = run.assistance.map((h) => h.kind);
    all[posId] = {
      outcome, mode, drill: drill?.id ?? null, assisted, review: isReview,
      confidence: a1?.confidence ?? null, attempt1Sound: !!a1?.audit?.sound, attempt1Fault: a1?.audit?.primaryFault ?? null,
      attempts: run.attempts.length, elapsed: activeMs(),
      highestTier: tiers.includes('GIVEN_UP') ? 'SOLUTION' : tiers.includes('HINT') ? 'GEOMETRIC_HINT' : tiers.includes('PINPOINT') ? 'PINPOINT' : null,
    };
    sessionStorage.setItem(RESULTS_KEY, JSON.stringify(all));
    if (!drill) sessionStorage.setItem('c2gm-v3-plan', JSON.stringify(PLAN));
  } catch { /* storage unavailable: the receipt still works */ }
  announce(OUTCOME[outcome][0]);
  renderAll();
  els.body.scrollTop = 0;
}

// ---------------- Between positions ----------------
function showBetween() {
  let results = {};
  try { results = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}'); } catch { /* none */ }
  const cons = consistency(results);
  const wk = cons.now;
  const needBreak = !timed && settings.eyeBreaks !== false && (q.has('break') || activeMs() >= BREAK_MS);
  const last = idx === PLAN.length - 1;
  const nextId = PLAN[idx + 1];
  const np = nextId ? POSITIONS[nextId] : null;
  const intro = !prefs.streakIntroSeen && cons.on;
  const dots = cons.on ? Array.from({ length: Math.max(cons.target, wk.n) }, (_, i) => `<i class="${i < wk.n ? 'on' : ''}"></i>`).join('') : '';
  const streak = cons.on ? `<div class="daycount">
      <span class="week"><span class="dots" aria-hidden="true">${dots}</span>${wk.n} of ${cons.target} days this week${cons.streak ? ` · ${cons.streak} week${cons.streak === 1 ? '' : 's'} in a row` : ''}</span>
      <p>${intro ? `Any day you finish a position counts, in any mode and with any result. Reach ${cons.target} days and the week is done; done weeks in a row make your streak. Rest days are fine, and none of this changes your learning numbers.` : 'Today counts toward your week.'}</p>
      ${intro ? '<div class="row-actions"><a class="btn text sm" href="settings.html?tab=train">Change the target</a><button class="btn sm" data-act="introok">Got it</button></div>' : ''}
    </div>` : '';
  const ov = document.createElement('div');
  ov.className = 'between';
  ov.setAttribute('role', 'dialog');
  ov.setAttribute('aria-label', 'Between positions');
  ov.innerHTML = `<div class="between-in">
    <p class="kicker">Position ${idx + 1} of ${PLAN.length} ${timed ? 'submitted · the block clock keeps running' : 'finished'}</p>
    ${needBreak ? `<div class="spot" style="width:220px">${eyeBreak()}</div><div class="h2">Rest your eyes · <span class="num" data-count>20</span> s</div><p class="lede">Look at something across the room for about 20 seconds. The next position waits; skip whenever you like.</p>`
      : last ? `<div class="spot" style="width:200px">${filedStack()}</div><div class="h2">${drill ? `${esc(drill.title)} finished` : 'Session finished'}</div>` : '<div class="h2">Take a breath before the next one</div>'}
    ${streak}
    ${np ? `<div class="nextcard"><span class="veil">${String(idx + 2).padStart(2, '0')}</span><div style="flex:1"><b>${sideName(np.fen.split(' ')[1])} to move</b><div class="small muted">${!drill && PLAN_REVIEWS[nextId] ? 'Review' : 'New position'} · about ${np.estMinutes} min</div></div><a class="btn primary" href="${href(idx + 1)}">Begin${I.next}</a></div>`
      : drill ? '<a class="btn primary lg" href="drills.html">Back to Drills</a>' : '<a class="btn primary lg" href="summary.html">See the session summary</a>'}
    <a class="btn text sm" href="today.html">Back to Today</a>
  </div>`;
  desk.append(ov);
  ov.querySelector('.btn.primary')?.focus();
  ov.querySelector('[data-act="introok"]')?.addEventListener('click', (e) => { setPref({ streakIntroSeen: true }); e.currentTarget.closest('.row-actions').remove(); });
  if (needBreak) {
    const num = ov.querySelector('[data-count]');
    let s = 20;
    const t = setInterval(() => {
      s -= 1;
      num.textContent = Math.max(0, s);
      if (s <= 0) clearInterval(t);
    }, 1000);
  }
}

// ---------------- Menu ----------------
function openMenu(anchor) {
  closeMenu();
  menuOpen = true;
  anchor.setAttribute('aria-expanded', 'true');
  const r = anchor.getBoundingClientRect();
  const m = document.createElement('div');
  m.className = 'menu';
  m.setAttribute('role', 'menu');
  m.style.top = `${r.bottom + 8}px`;
  m.style.right = `${Math.max(8, innerWidth - r.right)}px`;
  m.innerHTML = `<p class="small muted" style="padding:6px 12px 2px">This position runs in ${M.label}. Switching starts a new linked run; this run’s evidence is kept.</p>
    ${Object.entries(MODES).map(([k, v]) => { const off = drill?.excludes?.includes(k); return `<button role="menuitemradio" aria-checked="${k === mode}" data-mode="${k}" ${off ? 'disabled aria-disabled="true"' : ''}><b>${v.label}</b><span>${off ? 'Not in this drill' : v.about}</span></button>`; }).join('')}
    <hr>
    ${timed || drill?.checkpoints ? '' : `<button role="menuitemcheckbox" aria-checked="${!!prefs.showClock}" data-act="clock"><b>Show the clock</b><span>Time is always recorded; showing it is your choice.</span></button>`}
    <button role="menuitem" data-act="keys"><b>Keyboard</b><span>← → step · ↑ ↓ other lines · Home start position · Esc cancel</span></button>
    <button role="menuitem" data-act="theme"><b>Light or dark</b><span>Switch the theme</span></button>
    <hr>
    ${DEV ? `<hr><p class="small muted" style="padding:6px 12px 2px">Dev controls · fixture data</p>
    <button role="menuitemcheckbox" aria-checked="${dev.failAudit}" data-act="devfail"><b>Fail the next check</b><span>Simulates the analysis service being unavailable.</span></button>
    <button role="menuitem" data-act="devview"><b>Last learner payload</b><span>${dev.lastView ? 'Exactly what the learner view received' : 'None yet: submit an attempt'}</span></button>
    <div class="devjump">${PLAN.map((_, i) => `<a class="btn sm" href="${href(i)}">${i + 1}</a>`).join('')}</div><hr>` : ''}
    <button role="menuitem" data-act="leave"><b>Leave this position</b><span>It stays unresolved and isn’t counted as solved.</span></button>`;
  document.body.append(m);
  m.querySelector('[aria-checked="true"]')?.focus();
  m.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    if (b.dataset.mode && b.dataset.mode !== mode) location.href = href(idx, b.dataset.mode);
    else if (b.dataset.act === 'clock') { setPref({ showClock: !prefs.showClock }); renderClock(); closeMenu(); }
    else if (b.dataset.act === 'keys') { toast('← → step · ↑ ↓ other lines · Home start position'); closeMenu(); }
    else if (b.dataset.act === 'theme') { toggleTheme(); closeMenu(); }
    else if (b.dataset.act === 'devfail') { dev.failAudit = !dev.failAudit; b.setAttribute('aria-checked', String(dev.failAudit)); }
    else if (b.dataset.act === 'devview') { const pre = m.querySelector('pre.payload') ?? m.appendChild(Object.assign(document.createElement('pre'), { className: 'payload' })); pre.textContent = dev.lastView ? JSON.stringify(dev.lastView, null, 2) : 'None yet.'; }
    else if (b.dataset.act === 'leave') location.href = `${drill ? 'drills' : 'today'}.html`;
    else closeMenu();
  });
}
function closeMenu() {
  if (!menuOpen) return;
  menuOpen = false;
  document.querySelector('.menu')?.remove();
  const a = desk.querySelector('[data-act="menu"]');
  a.setAttribute('aria-expanded', 'false');
}

// ---------------- Events ----------------
desk.addEventListener('click', (e) => {
  const mv = e.target.closest('.mv[data-id], [data-node], [data-tab]');
  if (mv) { go(mv.dataset.id ?? mv.dataset.node ?? mv.dataset.tab); return; }
  const ply = e.target.closest('.mv[data-ply]');
  if (ply) { run.receiptPly = +ply.dataset.ply; renderAll(); return; }
  const wq = e.target.closest('[data-why]');
  if (wq) {
    const open = wq.getAttribute('aria-expanded') === 'true';
    desk.querySelectorAll('[data-why]').forEach((x) => x.setAttribute('aria-expanded', 'false'));
    const box = desk.querySelector('.cn-ans');
    const item = whyCache.find((x) => x.id === wq.dataset.why);
    box.innerHTML = open || !item ? '' : `<p>${esc(item.a)}</p><small>From: ${item.src.join(' · ')}</small>`;
    wq.setAttribute('aria-expanded', String(!open));
    return;
  }
  const v = e.target.closest('.vbtn[data-ev]');
  if (v && run.cursor !== 'root') {
    tree.setEval(run.cursor, v.dataset.ev);
    if (run.stage === 'SELF_CHECK' && !run.scTouched) { run.scCollapsed = true; run.scTouched = true; }
    announce(cur().declaredEval ? `Verdict: ${EVAL_LABEL[cur().declaredEval]}.` : 'Verdict cleared.');
    renderAll();
    return;
  }
  const cf = e.target.closest('[data-conf]');
  if (cf) { run.confidence = run.confidence === cf.dataset.conf ? null : cf.dataset.conf; renderFoot(); return; }
  const b = e.target.closest('[data-act]');
  if (!b) return;
  const act = b.dataset.act;
  if (act === 'menu') { menuOpen ? closeMenu() : openMenu(b); e.stopPropagation(); }
  else if (act === 'recheck') { run.stage = 'CHECKING'; renderAll(); setTimeout(() => checkAttempt(run.attempts.length), 900); }
  else if (act === 'cp') startCheckpoint();
  else if (act === 'cpdone') finishCheckpoint();
  else if (act === 'cpcancel') cancelCheckpoint();
  else if (act === 'toroot') transferToRoot();
  else if (act === 'spar') startSparring();
  else if (act === 'vopen') { run.verdictOpen = true; renderFoot(); desk.querySelector('.vbtn')?.focus(); }
  else if (act === 'vclose') { run.verdictOpen = false; renderFoot(); }
  else if (act === 'scopen') { run.scCollapsed = !run.scCollapsed; renderBody(); }
  else if (act === 'answer') { run.answer = b.dataset.answer; renderAll(); }
  else if (act === 'clock') { setPref({ showClock: !prefs.showClock }); renderClock(); }
  else if (act === 'pause') { run.pausedAt = Date.now(); desk.classList.add('is-paused'); desk.querySelector('[data-act="resume"]').focus(); }
  else if (act === 'resume') { run.pausedMs += Date.now() - run.pausedAt; run.pausedAt = null; desk.classList.remove('is-paused'); renderBoard(); }
  else if (act === 'prev') { if (cur().parentId) go(cur().parentId); }
  else if (act === 'nextmv') { if (cur().children.length) go(cur().children[0]); }
  else if (act === 'home') go('root');
  else if (act === 'commit') commit();
  else if (act === 'confirm') { run.stage = 'CONFIRM'; renderAll(); }
  else if (act === 'back') { run.stage = run.workStage; renderAll(); }
  else if (act === 'goto') { run.stage = run.workStage; go(b.dataset.id); }
  else if (act === 'submit') submit();
  else if (act === 'help') requestHelp();
  else if (act === 'hint') strongerHint();
  else if (act === 'view') { run.view = run.view === 'coach' ? 'analysis' : 'coach'; renderAll(); }
  else if (act === 'giveup') resolve('GIVEN_UP');
  else if (act === 'choose') { run.choice = tree.candidateOf(run.cursor).id; renderAll(); }
  else if (act === 'note') { run.noteOpen = !run.noteOpen; renderFoot(); desk.querySelector('[data-note]')?.focus(); }
  else if (act === 'delete') { if (run.stage === 'SELF_CHECK' && !run.scTouched) { run.scCollapsed = true; run.scTouched = true; } const parent = tree.prune(run.cursor); if (run.choice && !tree.get(run.choice)) run.choice = null; go(parent); announce('Deleted from here.'); }
  else if (act === 'peek') { run.showLines = !run.showLines; if (run.showLines) run.peeks.push({ atMs: activeMs(), nodes: tree.countNodes() }); renderAll(); }
  else if (act === 'rprev') { run.receiptPly = Math.max(0, run.receiptPly - 1); renderAll(); }
  else if (act === 'rnext') { run.receiptPly = Math.min(pos.audit.keyLine.length, run.receiptPly + 1); renderAll(); }
  else if (act === 'keep') { toggleKept(posId); renderBody(); }
  else if (act === 'next') showBetween();
});
desk.addEventListener('input', (e) => { if (e.target.matches('[data-note]')) cur().note = e.target.value; });
desk.addEventListener('focusout', (e) => { if (e.target.matches('[data-note]')) renderBody(); });
document.addEventListener('click', (e) => { if (menuOpen && !e.target.closest('.menu')) closeMenu(); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { if (menuOpen) { closeMenu(); return; } if (run.cpMarks) { cancelCheckpoint(); return; } if (run.stage === 'CONFIRM' || run.stage === 'REMIND') { run.stage = run.workStage; renderAll(); } return; }
  if (e.target.closest('textarea, input, .menu, .board-surface') || e.metaKey || e.ctrlKey || e.altKey) return;
  if (run.stage === 'RECEIPT') {
    if (e.key === 'ArrowLeft') { run.receiptPly = Math.max(0, run.receiptPly - 1); renderAll(); }
    if (e.key === 'ArrowRight') { run.receiptPly = Math.min(pos.audit.keyLine.length, run.receiptPly + 1); renderAll(); }
    return;
  }
  const n = cur();
  if (e.key === 'ArrowLeft' && n.parentId) { e.preventDefault(); go(n.parentId); }
  else if (e.key === 'ArrowRight' && n.children.length) { e.preventDefault(); go(n.children[0]); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); sibling(-1); }
  else if (e.key === 'ArrowDown') { e.preventDefault(); sibling(1); }
  else if (e.key === 'Home') { e.preventDefault(); go('root'); }
  else if (e.key === 'End') { e.preventDefault(); go(tree.leafOfLine(n.id).id); }
});

// Focus dim: only for a mouse resting over the board while analysis is open.
let dimTimer = null;
desk.addEventListener('pointermove', (e) => {
  if (e.pointerType !== 'mouse') return;
  const over = !!e.target.closest('.boardhost') && editable();
  clearTimeout(dimTimer);
  if (!over) { desk.classList.remove('thinking'); return; }
  dimTimer = setTimeout(() => desk.classList.add('thinking'), 900);
});
desk.addEventListener('pointerleave', () => { clearTimeout(dimTimer); desk.classList.remove('thinking'); });

addEventListener('resize', () => { renderBoard(); const was = railOn; renderRail(); if (was !== railOn) renderBody(); });
/** 3·6·9: the best move so far is noted at each mark of active thinking; a note is never a submission. */
function checkpoint() {
  if (!drill?.checkpoints || run.stage !== 'ANALYZING' || run.attempts.length) return;
  const due = drill.checkpoints.find((m) => thinkMs() >= m * 60000 && !run.notes.some((n) => n.min === m));
  if (!due) return;
  const c = choiceNode();
  run.notes.push({ min: due, label: c ? numbered(c) : 'No move yet', atMs: activeMs() });
  toast(`${due}-minute note: ${c ? (M.strict ? `${c.from}–${c.to}` : c.san) : 'no move yet'}. Not a submission.`);
  renderBody();
}
setInterval(() => {
  if (run.pausedAt) return;
  checkpoint();
  if (prefs.showClock || timed || drill?.checkpoints) renderClock();
}, FAST > 1 ? 250 : 1000);
document.title = `Position ${idx + 1} · chess2gm`;
installGlossary();
renderAll();
requestAnimationFrame(renderBoard);
window.__v3 = { run, tree };
