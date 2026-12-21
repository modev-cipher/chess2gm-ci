import { Board } from '../board.js';
import { AnalysisTree } from '../tree.js';
import { Chess } from '../vendor/chess.js';
import { DEMO_SCENARIOS } from '../fixtures/demo-scenarios.js';
import { EVAL_GLYPH, EVAL_ORDER } from '../fixtures/positions.js';
import { pieceBase, fig, numLabel, esc, ICONS, reducedMotion } from '../util.js';

// Today's film: the real workbench in miniature, driven by a cursor, with the player's thoughts as subtitles.
// It runs on curated positions that never appear in a session (checked by scripts/validate-fixtures.mjs).

const MODE = {
  GUIDED: { label: 'Guided', ghost: 'piece', path: true, checkpoint: true, reminder: true },
  STANDARD: { label: 'Standard', ghost: 'ring', trace: true, reminder: true },
  STRICT_OTB: { label: 'Strict OTB', ghost: 'tap' },
};
const VERDICT = { '+-': 'White winning', '+/-': 'White better', '=': 'Equal', '-/+': 'Black better', '-+': 'Black winning', UNCLEAR: 'Unclear' };
const OUTCOME = {
  INITIAL_SUCCESS: ['Sound on the first attempt', 'Your first submission held up.'],
  UNASSISTED_CORRECTION: ['Found and fixed on your own', 'You repaired your analysis without a pinpoint. Attempt 1 is kept as it was.'],
  ASSISTED_CORRECTION: ['Resolved with help', 'You worked it out on the live board after the problem was pinpointed.'],
};
// Design canvases (CSS px before scaling). The film is laid out once at this size and scaled to fit, like a screenshot.
const LAYOUT = { wide: { w: 820, h: 564, bs: 470 }, tall: { w: 500, h: 930, bs: 476 } };
const PLAY = '<svg viewBox="0 0 20 20" fill="currentColor"><path d="M6.5 4.2v11.6c0 .6.7 1 1.2.6l8.4-5.8c.4-.3.4-.9 0-1.2L7.7 3.6c-.5-.4-1.2 0-1.2.6z"/></svg>';
const POINTER = '<svg class="fm-arrow" viewBox="0 0 20 24"><path d="M3 2.2v17.4l4.6-4.3 3.1 7 3-1.3-3.1-6.9h6.3z"/></svg>';
const sideName = (c) => (c === 'w' ? 'White' : 'Black');
const fmtClock = (ms) => { const sec = Math.floor(ms / 1000); return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`; };

export function mountDemo(host, { mode = null } = {}) {
  const idxOf = (m) => Math.max(0, DEMO_SCENARIOS.findIndex((sc) => sc.mode === m));
  let only = mode ? idxOf(mode) : null;
  host.innerHTML = `
    <section class="film" aria-labelledby="film-h">
      <div class="film-head">
        <div><h2 id="film-h">What a session looks like</h2><p class="film-n"></p></div>
        <div class="film-ctl">
          <button class="iconbtn film-next" type="button" aria-label="${only == null ? 'Next demo' : 'Replay from the start'}">${only == null ? ICONS.next : ICONS.first}</button>
          <button class="iconbtn film-pp" type="button"></button>
        </div>
      </div>
      <div class="film-view">
        <div class="film-canvas" aria-hidden="true" inert>
          <div class="fm-top"><span class="fm-pips"><i></i></span><span class="fm-mode"></span><span class="fm-clock mono">0:00</span></div>
          <div class="fm-body">
            <div class="fm-stage"><div class="fm-ctx"></div><div class="fm-board"></div></div>
            <div class="fm-panel"><div class="fm-scroll"></div><div class="fm-foot"></div></div>
          </div>
          <div class="fm-cursor"><div class="fm-carry"></div>${POINTER}</div>
        </div>
        <span class="film-held" aria-hidden="true">Paused while you look</span>
      </div>
      <p class="film-sub" aria-hidden="true"><span></span></p>
      <p class="sr-only film-sr"></p>
    </section>`;
  const q = (sel) => host.querySelector(sel);
  const els = {
    root: q('.film'), h: q('#film-h'), n: q('.film-n'), pp: q('.film-pp'), next: q('.film-next'), view: q('.film-view'), canvas: q('.film-canvas'),
    mode: q('.fm-mode'), clock: q('.fm-clock'), ctx: q('.fm-ctx'), scroll: q('.fm-scroll'), foot: q('.fm-foot'),
    cursor: q('.fm-cursor'), carry: q('.fm-carry'), sub: q('.film-sub'), subText: q('.film-sub span'), sr: q('.film-sr'),
  };

  const board = new Board(q('.fm-board'), {
    pieceBase,
    resolver: { policy: () => ({ mode: 'GUIDED' }), ownPieceAt: () => null, movers: () => [], needsPromotion: () => false },
    onIntent: () => ({ ok: false }),
  });
  board.setMode('off');
  board.surface.tabIndex = -1;
  board.el.dataset.coords = 'frame';
  const fx = document.createElement('div');
  fx.className = 'fm-fx';
  board.surface.append(fx);

  // ---------- playback ----------
  const reduce = reducedMotion();
  const pause = { user: reduce, hover: false, hidden: document.hidden, offscreen: false };
  const paused = () => pause.user || pause.hover || pause.hidden || pause.offscreen;
  let token = { cancelled: false };
  let s; // per-scenario state
  let k = 1; // canvas scale
  let layout = 'wide';
  let cpos = { x: 700, y: 470 };
  let subLeft = 0;

  const wait = (ms, tk) => new Promise((resolve, reject) => {
    let left = ms;
    const tick = () => {
      if (tk.cancelled) return reject(new Error('cancelled'));
      if (!paused()) left -= 50;
      if (left <= 0) resolve(); else setTimeout(tick, 50);
    };
    setTimeout(tick, 50);
  });
  // One ticker for the miniature's session clock and for subtitles, so both stop while paused.
  const ticker = setInterval(() => {
    if (paused() || !s) return;
    if (s.stage !== 'done') { s.clock += 100; els.clock.textContent = fmtClock(s.clock); }
    if (subLeft > 0 && (subLeft -= 100) <= 0) els.sub.classList.remove('on');
  }, 100);

  function reset(i) {
    const sc = DEMO_SCENARIOS[i];
    s = {
      i, sc, m: MODE[sc.mode], tree: new AnalysisTree(sc.fen, sc.mode), labels: {}, cursor: 'root', committed: null,
      stage: 'analyse', attempts: 0, sheet: null, cp: null, cpOk: null, cpMsg: null, sel: null, trace: null,
      audit: 0, pinpoint: null, live: null, log: [], badge: null, lastMove: null, hideFrom: null, outcome: null, clock: 0,
    };
    if (only == null) els.n.textContent = `${i + 1} of ${DEMO_SCENARIOS.length} · ${sc.title} · a demo position, not from your session`;
    else { els.h.textContent = `What ${MODE[sc.mode].label} looks like`; els.n.textContent = `${sc.title} · a demo position, not from your session`; }
    els.mode.textContent = s.m.label;
    els.clock.textContent = '0:00';
    els.sr.textContent = `Demo ${i + 1} of ${DEMO_SCENARIOS.length}, ${s.m.label} mode. ${sc.summary}`;
    els.sub.classList.remove('on');
    subLeft = 0;
    fx.innerHTML = '';
    els.scroll.scrollTop = 0;
    render();
  }

  // ---------- rendering (mirrors js/screens/workbench.js) ----------
  const T = () => s.tree;
  const label = (n) => {
    if (s.sc.mode === 'STRICT_OTB') {
      const p = T().get(n.parentId).shadow[n.from];
      return fig(`${p && p[1] !== 'P' ? p[1] : ''}${n.from}–${n.to}`);
    }
    return fig(n.san);
  };
  const moveName = (n) => `${numLabel(n, T().rootFen, true)}${label(n)}`;
  const letterOf = (id) => String.fromCharCode(65 + T().root.children.indexOf(id));
  const editable = () => s.stage === 'analyse';

  function tok(n, force, bd) {
    const num = numLabel(n, T().rootFen, force);
    return `<span class="tok ${s.cursor === n.id && editable() ? 'cur' : ''} ${bd === n.id ? 'bd' : ''}" data-id="${n.id}">${num ? `<span class="n">${num}</span>` : ''}${label(n)}${n.declaredEval ? `<span class="ev">${EVAL_GLYPH[n.declaredEval]}</span>` : ''}</span>`;
  }
  function moveRun(id, bd) {
    let out = ''; let n = T().get(id); let force = false;
    while (n.children.length) {
      const [main, ...alts] = n.children.map((c) => T().get(c));
      out += tok(main, force, bd); force = false;
      for (const a of alts) { out += `<span class="var">(${tok(a, true, bd)}${moveRun(a.id, bd)})</span>`; force = true; }
      n = main;
    }
    return out;
  }
  function lines() {
    const t = T();
    if (!t.candidates.length) return '';
    const ed = editable();
    const bd = s.pinpoint?.at;
    const sub = ed ? (s.attempts ? `Attempt ${s.attempts + 1} · Attempt 1 is kept as submitted` : t.candidates.length > 1 ? 'Choose the one you’d play' : 'Attempt 1 · draft') : `Attempt ${s.attempts} · submitted`;
    const items = t.candidates.map((c) => {
      const committed = s.committed === c.id;
      const inCand = ed && s.cursor !== 'root' && t.candidateOf(s.cursor)?.id === c.id;
      const leafEval = t.path(t.leafOfLine(c.id).id).reverse().find((n) => n.declaredEval)?.declaredEval;
      const choose = ed ? `<span class="cand-choose" data-pick="${c.id}" aria-pressed="${committed}">${committed ? `${ICONS.check}Your move` : 'Play this'}</span>`
        : committed ? `<span class="cand-choose static">${ICONS.check}Played</span>` : '';
      const rest = moveRun(c.id, bd);
      return `<li class="cand ${inCand ? 'on' : ''} ${committed ? 'committed' : ''}">
        <div class="cand-head"><span class="cand-k">${letterOf(c.id)}</span><span class="tok first ${s.cursor === c.id && ed ? 'cur' : ''} ${bd === c.id ? 'bd' : ''}" data-id="${c.id}">${moveName(c)}</span><span class="cand-ev">${leafEval ? EVAL_GLYPH[leafEval] : ''}</span>${choose}</div>
        ${rest ? `<div class="cand-line">${rest}</div>` : ''}</li>`;
    }).join('');
    return `<div class="wb-left"><div class="lines-h"><h3>Your lines</h3><span>${sub}</span></div><ol class="cands">${items}</ol>
      ${ed ? '<span class="add-cand"><span class="plus">+</span>New line from the start position</span>' : ''}</div>`;
  }
  function task() {
    const t = T();
    const n = t.get(s.cursor);
    if (s.cp) {
      return `<div class="task cp"><div class="task-k">Checkpoint</div><h2>Which squares are different now?</h2>
        <p>Picture the board after ${moveName(n)}. Tap every square that changed since the start.</p>
        <div class="row"><span class="cp-count mono">${s.cp.size} marked</span><span class="plunger ink cp-done">Done</span></div></div>`;
    }
    if (s.cursor === 'root') {
      const first = !t.candidates.length;
      return `<div class="task"><div class="task-k"><span class="turn-tok ${t.root.turn}"></span>Your task</div>
        <h2>Find ${sideName(t.root.turn)}’s best move</h2>
        ${first ? `<p>Play your ideas on the board. <b>The pieces won’t move</b> — each line stays in your head, and its moves are written down here.</p>
          <ol class="task-how"><li>${s.sc.mode === 'STRICT_OTB' ? 'Tap the square a piece leaves, then the square it reaches.' : 'Drag a piece, or tap it and then its destination.'}</li><li>Keep going: the next move is the reply.</li><li>Choose the line you’d play and submit.</li></ol>`
          : '<p>Back at the start position. Play a different first move to compare it.</p>'}</div>`;
    }
    let state = `${sideName(n.turn)} to move`;
    let next = `Play ${sideName(n.turn)}’s ${n.turn === t.root.turn ? 'next move' : 'reply'} on the board.`;
    if (n.fen && new Chess(n.fen).isCheckmate()) { state = 'Checkmate'; next = 'This line is finished. Say how it ends below.'; }
    const depth = t.path(s.cursor).length;
    return `<div class="task head"><div class="task-k"><span class="turn-tok ${n.turn}"></span>In your head</div>
      <h2>After ${moveName(n)} <span>· ${state}</span></h2><p>${next} <span class="muted">${depth} ${depth === 1 ? 'move' : 'moves'} deep · the pieces on the board haven’t moved.</span></p></div>`;
  }
  function tools() {
    if (s.cursor === 'root' || s.cp) return '';
    const n = T().get(s.cursor);
    const vb = EVAL_ORDER.map((e) => `<span class="vb ${n.declaredEval === e ? 'on' : ''}" data-eval="${e}"><b>${EVAL_GLYPH[e]}</b><span>${VERDICT[e]}</span></span>`).join('');
    return `<section class="at"><div class="at-h"><h3>Your verdict after ${moveName(n)}</h3><span class="mono">1–6</span></div>
      <div class="verdict">${vb}</div>
      <div class="at-actions">${s.m.checkpoint ? `<span class="act cp-start">${ICONS.anchor}Checkpoint</span>` : ''}<span class="act">${ICONS.note}Note</span><span class="act">${ICONS.trash}Delete</span><span class="act more-tools">•••</span></div>
      ${s.cpMsg ? `<p class="cp-msg verify">${s.cpMsg}</p>` : ''}</section>`;
  }
  const coachHead = (eyebrow, title) => `<div class="coach-h"><span class="coach-mark"></span><div><div class="eyebrow coach">${eyebrow}</div><h3>${title}</h3></div></div>`;
  function stagePanel() {
    switch (s.stage) {
      case 'audit': {
        const steps = ['Attempt saved', 'Replaying your moves', 'Analysing your lines'];
        return `<div class="panel audit"><div class="eyebrow">Attempt ${s.attempts} submitted</div><h3>Checking your analysis</h3>
          <ol class="steps">${steps.map((x, i) => `<li class="${i < s.audit ? 'done' : i === s.audit ? 'now' : ''}"><span class="sd">${i < s.audit ? ICONS.check : ''}</span>${x}</li>`).join('')}</ol>
          <p class="muted">Nothing is judged until all of it has been checked.</p></div>`;
      }
      case 'selfcheck':
        return `<div class="panel coachp">${coachHead(`Attempt ${s.attempts} · self-check`, 'Something in your analysis doesn’t hold')}
          <p>Before any hint: go back over your lines as if your opponent were checking them.</p>
          <ul class="sc-tips"><li>Every forcing reply, not just the natural one.</li><li>The last position of each line — is it really finished?</li></ul>
          <div class="sc-actions"><span class="plunger sc-retry">Recheck my analysis</span><span class="btn coach sc-help">Pinpoint the problem</span></div></div>`;
      case 'pinpoint':
        return `<div class="panel coachp">${coachHead('Pinpoint', 'Look here')}<p class="q">${esc(s.pinpoint.text)}</p>
          <div class="sc-actions"><span class="plunger ink spar-go">Work it out on the board</span></div></div>`;
      case 'live': {
        const done = s.live.isCheckmate();
        const log = s.log.map((x) => (x.text ? `<li class="msg coach">${esc(x.text)}</li>` : `<li class="msg mv ${x.who}"><span>${x.who === 'you' ? 'You' : 'Reply'}</span>${fig(x.san)}</li>`)).join('');
        return `<div class="panel coachp spar">${coachHead('Sparring', done ? 'Found it' : `${sideName(s.live.turn())} to move`)}<ol class="log">${log}</ol></div>`;
      }
      case 'done': {
        const [title, sub] = OUTCOME[s.outcome];
        return `<div class="panel resolved"><div class="seal ${s.outcome}">${ICONS.check}</div>
          <div class="eyebrow">${s.attempts} attempt${s.attempts > 1 ? 's' : ''} · ${fmtClock(s.clock)}</div><h3>${title}</h3><p class="muted">${sub}</p>
          <p class="fm-src">Only now is the source revealed: <b>${esc(s.sc.source)}</b></p>
          <span class="plunger ink">See your receipt</span></div>`;
      }
      default: return '';
    }
  }
  function renderPanel() {
    const ed = editable();
    els.scroll.innerHTML = ed ? `${task()}${lines()}${tools()}` : `${stagePanel()}${s.stage === 'done' ? '' : lines()}`;
    let foot = '';
    if (ed && !s.cp) {
      const t = T();
      const c = s.committed ? t.get(s.committed) : t.candidates.length === 1 ? t.candidates[0] : null;
      if (s.sheet === 'reminder') {
        foot += `<div class="commit-box reminder"><p><b>One line so far.</b> Sometimes a move really is forced. If you haven’t compared it with anything, a quick look at an alternative can be worth it.</p>
          <div class="commit-row"><span class="btn sm">Look again</span><span class="btn sm commit-anyway">Submit anyway</span></div></div>`;
      } else if (s.sheet === 'confirm' && c) {
        foot += `<div class="commit-box confirm"><div class="task-k">Submit attempt ${s.attempts + 1}</div>
          <p class="commit-sum"><b>You’ll play ${moveName(c)}</b><span>${t.candidates.length} line${t.candidates.length > 1 ? 's' : ''} · ${t.countNodes()} moves</span></p>
          <div class="conf"><span>How sure are you? <small>Optional</small></span><div class="conf-opts">${['SURE:Sure', 'FAIRLY:Fairly sure', 'UNSURE:Not sure'].map((x) => { const [k, l] = x.split(':'); return `<span class="conf-b" data-conf="${k}" aria-pressed="${s.confidence === k}">${l}</span>`; }).join('')}</div></div>
          <p class="commit-fine">Once submitted, this attempt can’t be changed.</p>
          <div class="commit-row"><span class="btn sm">Keep thinking</span><span class="plunger commit-yes">Submit</span></div></div>`;
      }
      const lab = !t.candidates.length ? 'Submit analysis' : c ? `Submit · play ${letterOf(c.id)} ${label(c)}` : 'Choose a line to play';
      foot += `<div class="foot-row"><div class="cap-nav"><span class="iconbtn">${ICONS.prev}</span><span class="iconbtn">${ICONS.next}</span></div><span class="plunger commit-go ${t.candidates.length ? '' : 'off'}">${lab}</span></div>`;
    }
    els.foot.innerHTML = foot;
    els.foot.hidden = !foot;
  }
  function renderCtx() {
    if (s.stage === 'live') { els.ctx.innerHTML = `<span class="live-tag"><span class="dot"></span>Live board — pieces move</span><span>${s.live.isCheckmate() ? '<b>Checkmate</b>' : `${sideName(s.live.turn())} to move`}</span>`; return; }
    if (s.stage === 'pinpoint') { els.ctx.innerHTML = `<span class="coach-tag">Your line, after ${moveName(T().get(s.pinpoint.at))}</span><span class="fixed-tag">The marked squares matter</span>`; return; }
    if (s.stage === 'done') { els.ctx.innerHTML = '<span class="fm-ctx-main"><b>Resolved</b></span>'; return; }
    const turn = T().root.turn;
    els.ctx.innerHTML = `<span class="fm-ctx-main"><span class="turn-tok ${turn}"></span><b>${sideName(turn)} to move</b></span><span class="fixed-tag">Start position · pieces stay put</span>`;
  }
  function renderBoard() {
    board.el.classList.toggle('live', s.stage === 'live');
    if (s.stage === 'live' || (s.stage === 'done' && s.live)) {
      board.fen = s.live.fen();
      const lm = s.lastMove;
      board.marks = lm ? { [lm.from]: 'lastmove', [lm.to]: 'lastmove' } : {};
      if (s.hideFrom) board.marks[s.hideFrom] = `${board.marks[s.hideFrom] ?? ''} fm-hide`;
      board.arrows = [];
      board.badges = s.badge ?? {};
      board.render();
      return;
    }
    if (s.stage === 'pinpoint') {
      const n = T().get(s.pinpoint.at);
      board.fen = n.fen;
      board.marks = Object.fromEntries(s.pinpoint.squares.map((x) => [x, 'coach']));
      board.arrows = [{ from: n.from, to: n.to, cls: 'coach' }];
      board.badges = {};
      board.render();
      return;
    }
    board.fen = s.sc.fen;
    const marks = {};
    const arrows = [];
    if (s.cp) s.cp.forEach((x) => (marks[x] = 'mark-cp'));
    else if (s.cpOk) s.cpOk.forEach((x) => (marks[x] = 'cp-ok'));
    if (s.sel) marks[s.sel] = 'reg';
    if (s.trace && editable()) { const c = `trace${s.trace.fade ? ' fade' : ''}`; marks[s.trace.from] = c; marks[s.trace.to] = c; }
    if (s.m.path && editable() && s.cursor !== 'root' && !s.cp) {
      T().path(s.cursor).forEach((n, i, arr) => arrows.push({ from: n.from, to: n.to, n: i + 1, cls: `${n.color === T().root.turn ? 'you' : 'them'}${i === arr.length - 1 ? '' : ' past'}` }));
    }
    board.marks = marks; board.arrows = arrows; board.badges = {};
    board.render();
  }
  function render() { renderCtx(); renderBoard(); renderPanel(); }

  // ---------- the cursor ----------
  const canvasRect = () => els.canvas.getBoundingClientRect();
  function ptEl(el) {
    const c = canvasRect(), r = el.getBoundingClientRect();
    return { x: (r.left - c.left + r.width / 2) / k, y: (r.top - c.top + r.height / 2) / k };
  }
  const sqSize = () => board.surface.getBoundingClientRect().width / k / 8;
  function ptSq(sq) {
    const c = canvasRect(), r = board.surface.getBoundingClientRect();
    const { x, y } = board.xy(sq);
    return { x: (r.left - c.left) / k + (x + 0.5) * sqSize(), y: (r.top - c.top) / k + (y + 0.5) * sqSize() };
  }
  function place(p, ms) {
    els.cursor.style.transitionDuration = `${ms}ms`;
    els.cursor.style.transform = `translate(${p.x}px, ${p.y}px)`;
    cpos = p;
  }
  async function moveTo(p, tk, slow = 1) {
    const d = Math.hypot(p.x - cpos.x, p.y - cpos.y);
    const ms = reduce ? 0 : Math.round(Math.min(950, 240 + d * 0.95) * slow);
    place(p, ms);
    await wait(ms + 40, tk);
  }
  // Keep a target inside the panel's visible area without scrolling the page.
  function reveal(el) {
    const sc = el.closest('.fm-scroll');
    if (!sc) return;
    const top = (el.getBoundingClientRect().top - sc.getBoundingClientRect().top) / k + sc.scrollTop;
    const h = el.getBoundingClientRect().height / k;
    if (top < sc.scrollTop) sc.scrollTop = top - 8;
    else if (top + h > sc.scrollTop + sc.clientHeight) sc.scrollTop = top + h - sc.clientHeight + 12;
  }
  async function press(tk, el) {
    els.cursor.classList.add('press');
    el?.classList.add('pressed', 'fm-hit');
    const ring = document.createElement('span');
    ring.className = 'fm-ring';
    ring.style.transform = `translate(${cpos.x}px, ${cpos.y}px)`;
    els.canvas.append(ring);
    setTimeout(() => ring.remove(), 600);
    await wait(170, tk);
    els.cursor.classList.remove('press');
    await wait(120, tk);
  }
  async function click(sel, tk) {
    const el = host.querySelector(sel);
    if (!el) throw new Error(`demo target missing: ${sel}`);
    reveal(el);
    await moveTo(ptEl(el), tk);
    await press(tk, el);
  }
  async function clickSq(sq, tk) { await moveTo(ptSq(sq), tk); await press(tk); }

  // Carry a piece to another square. In analysis the piece stays put: only your idea of it travels.
  async function drag(from, to, piece, kind, tk) {
    await moveTo(ptSq(from), tk);
    els.carry.style.setProperty('--sq', `${sqSize()}px`);
    els.carry.className = `fm-carry on ${kind}`;
    els.carry.innerHTML = kind === 'ring' ? '' : `<img src="${pieceBase()}/${piece}.svg" alt="">`;
    els.cursor.classList.add('grab');
    if (kind === 'real') { s.hideFrom = from; renderBoard(); }
    await wait(160, tk);
    await moveTo(ptSq(to), tk, 1.15);
    els.cursor.classList.remove('grab');
    if (kind !== 'real' && !reduce) {
      // The idea lands, then fades: the board itself never changed.
      const drop = document.createElement('div');
      drop.className = `fm-drop ${kind}`;
      drop.innerHTML = els.carry.innerHTML;
      const { x, y } = board.xy(to);
      drop.style.left = `${x * 12.5}%`; drop.style.top = `${y * 12.5}%`;
      fx.append(drop);
      requestAnimationFrame(() => requestAnimationFrame(() => drop.classList.add('out')));
      setTimeout(() => drop.remove(), 1000);
    }
    els.carry.className = 'fm-carry';
    els.carry.innerHTML = '';
  }
  async function glide(piece, from, to, tk) {
    if (reduce) return;
    const g = document.createElement('img');
    g.className = 'fm-glide';
    g.src = `${pieceBase()}/${piece}.svg`;
    g.alt = '';
    const a = board.xy(from), b = board.xy(to);
    g.style.left = `${a.x * 12.5}%`; g.style.top = `${a.y * 12.5}%`;
    fx.append(g);
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    g.style.transform = `translate(${(b.x - a.x) * 100}%, ${(b.y - a.y) * 100}%)`;
    try { await wait(520, tk); } finally { g.remove(); }
  }
  // The cursor steps aside while the opponent or the product is acting.
  const rest = (tk) => {
    const r = els.canvas.querySelector('.fm-panel').getBoundingClientRect(), c = canvasRect();
    return moveTo({ x: (r.left - c.left) / k - 14, y: (r.top - c.top) / k + (layout === 'wide' ? 380 : -24) }, tk);
  };

  function think(text) {
    els.subText.textContent = `“${text}”`;
    els.sub.classList.add('on');
    subLeft = Math.min(5600, 2800 + text.length * 40);
    return Math.min(3400, 1100 + text.length * 32);
  }

  // ---------- steps ----------
  async function goTo(from, tk) {
    const target = from === 'root' ? 'root' : s.labels[from];
    if (target === s.cursor) return;
    await click(target === 'root' ? '.add-cand' : `.tok[data-id="${target}"]`, tk);
    s.cursor = target; s.cpOk = null; s.cpMsg = null; s.trace = null;
    render();
    await wait(300, tk);
  }
  async function recordMove(st, tk) {
    if (st.from) await goTo(st.from, tk);
    const parent = T().get(s.cursor);
    const from = st.uci.slice(0, 2), to = st.uci.slice(2, 4);
    if (s.m.ghost === 'tap') {
      await clickSq(from, tk);
      s.sel = from; renderBoard();
      await wait(150, tk);
      await clickSq(to, tk);
      s.sel = null;
    } else {
      await drag(from, to, parent.shadow[from], s.m.ghost, tk);
    }
    const r = T().addMove(s.cursor, { from, to, promotion: st.uci[4] ?? null, input: 'DEMO' });
    s.cursor = r.node.id;
    if (st.as) s.labels[st.as] = r.node.id;
    s.cpOk = null; s.cpMsg = null;
    if (s.m.trace) {
      const tr = (s.trace = { from, to });
      setTimeout(() => { if (s.trace === tr) { tr.fade = true; renderBoard(); } }, 1150);
    }
    render();
    await wait(reduce ? 500 : 420, tk);
  }
  async function submit(st, tk) {
    await click('.commit-go', tk);
    if (s.m.reminder && T().candidates.length === 1 && !s.attempts) {
      s.sheet = 'reminder'; renderPanel(); await wait(1900, tk);
      await click('.commit-anyway', tk);
    }
    s.sheet = 'confirm'; s.confidence = null; renderPanel(); await wait(1000, tk);
    if (st.confidence) { await click(`.conf-b[data-conf="${st.confidence}"]`, tk); s.confidence = st.confidence; renderPanel(); await wait(500, tk); }
    await click('.commit-yes', tk);
    s.sheet = null;
    s.attempts += 1;
    if (!s.committed) s.committed = T().candidates[0].id;
    s.stage = 'audit'; s.audit = 0; s.cpOk = null; s.trace = null;
    render();
    await rest(tk);
    for (let i = 1; i <= 3; i++) { await wait(620, tk); s.audit = i; renderPanel(); }
    await wait(300, tk);
  }

  async function step(st, tk) {
    switch (st.t) {
      case 'think': return wait(think(st.text), tk);
      case 'move': return recordMove(st, tk);
      case 'eval': {
        await click(`.vb[data-eval="${st.glyph}"]`, tk);
        T().get(s.cursor).declaredEval = st.glyph;
        renderPanel();
        return wait(520, tk);
      }
      case 'check': {
        await click('.cp-start', tk);
        s.cp = new Set(); render();
        await wait(500, tk);
        for (const sq of st.squares) { await clickSq(sq, tk); s.cp.add(sq); render(); }
        await click('.cp-done', tk);
        s.cpOk = [...s.cp]; s.cp = null;
        s.cpMsg = `Exactly right — ${st.squares.length} squares changed.`;
        render();
        return wait(1700, tk);
      }
      case 'pick': {
        await click(`.cand-choose[data-pick="${s.labels[st.label]}"]`, tk);
        s.committed = s.labels[st.label];
        renderPanel();
        return wait(600, tk);
      }
      case 'submit': return submit(st, tk);
      case 'selfcheck': s.stage = 'selfcheck'; render(); return wait(2200, tk);
      case 'recheck': {
        await click('.sc-retry', tk);
        s.stage = 'analyse'; s.cursor = 'root'; s.committed = null;
        render();
        return wait(600, tk);
      }
      case 'pinpoint': {
        await click('.sc-help', tk);
        s.stage = 'pinpoint'; s.pinpoint = { at: s.labels[st.at], squares: st.squares, text: st.text };
        render();
        await rest(tk);
        return wait(3600, tk);
      }
      case 'live': {
        await click('.spar-go', tk);
        s.stage = 'live';
        s.live = new Chess(T().get(s.labels[st.at]).fen);
        s.log = [{ text: 'Show it on the board. I’ll defend.' }];
        render();
        return wait(700, tk);
      }
      case 'play': {
        const from = st.uci.slice(0, 2), to = st.uci.slice(2, 4);
        const pc = s.live.get(from);
        const code = pc.color + pc.type.toUpperCase();
        if (st.who === 'you') await drag(from, to, code, 'real', tk);
        else { await rest(tk); s.hideFrom = from; renderBoard(); await glide(code, from, to, tk); }
        const mv = s.live.move({ from, to, promotion: st.uci[4] });
        s.hideFrom = null;
        s.lastMove = { from: mv.from, to: mv.to };
        s.badge = st.who === 'you' ? { [mv.to]: 'ok' } : null;
        s.log.push({ who: st.who, san: mv.san });
        render();
        els.scroll.scrollTop = els.scroll.scrollHeight;
        return wait(st.who === 'you' ? 520 : 700, tk);
      }
      case 'outcome': {
        await rest(tk);
        s.stage = 'done'; s.outcome = st.kind; s.badge = null;
        render();
        els.scroll.scrollTop = 0;
        els.sub.classList.remove('on');
        return wait(5600, tk);
      }
      default: return undefined;
    }
  }

  async function play(from) {
    token.cancelled = true;
    const tk = (token = { cancelled: false });
    let i = from;
    try {
      for (let first = true; ; first = false) {
        // The first demo appears at once, so a film that starts paused (reduced motion) still shows the workbench.
        if (!first) { els.view.classList.add('swap'); await wait(340, tk); }
        reset(i);
        els.view.classList.remove('swap');
        if (first) place({ x: LAYOUT[layout].w * 0.8, y: LAYOUT[layout].h * 0.84 }, 0);
        for (const st of DEMO_SCENARIOS[i].steps) await step(st, tk);
        i = only ?? (i + 1) % DEMO_SCENARIOS.length;
      }
    } catch (e) {
      if (e.message !== 'cancelled') throw e;
    }
  }

  // ---------- layout & controls ----------
  function fit() {
    const w = els.view.clientWidth;
    if (!w) return;
    const next = w < 520 ? 'tall' : 'wide';
    if (next !== layout || !els.canvas.style.width) {
      layout = next;
      els.canvas.dataset.layout = layout;
      els.canvas.style.width = `${LAYOUT[layout].w}px`;
      els.canvas.style.height = `${LAYOUT[layout].h}px`;
      board.el.style.setProperty('--bs', `${LAYOUT[layout].bs}px`);
    }
    k = w / LAYOUT[layout].w;
    els.canvas.style.transform = `scale(${k})`;
    els.view.style.height = `${LAYOUT[layout].h * k}px`;
  }
  const renderPP = () => {
    els.pp.innerHTML = pause.user ? PLAY : ICONS.pause;
    els.pp.setAttribute('aria-label', pause.user ? 'Play demo' : 'Pause demo');
    els.root.classList.toggle('is-paused', pause.user);
  };
  const renderHeld = () => els.root.classList.toggle('is-held', pause.hover && !pause.user);
  els.pp.addEventListener('click', () => { pause.user = !pause.user; renderPP(); });
  els.next.addEventListener('click', () => { pause.user = false; renderPP(); play(only ?? ((s?.i ?? 0) + 1) % DEMO_SCENARIOS.length); });
  let rest0 = null;
  els.view.addEventListener('pointermove', (e) => {
    if (pause.hover) return;
    rest0 ??= [e.clientX, e.clientY];
    if (Math.hypot(e.clientX - rest0[0], e.clientY - rest0[1]) > 4) { pause.hover = true; renderHeld(); }
  });
  els.view.addEventListener('pointerleave', () => { pause.hover = false; rest0 = null; renderHeld(); });
  const onVis = () => { pause.hidden = document.hidden; };
  document.addEventListener('visibilitychange', onVis);
  const io = new IntersectionObserver(([e]) => { pause.offscreen = !e.isIntersecting; }, { threshold: 0.25 });
  io.observe(els.view);
  const ro = new ResizeObserver(fit);
  ro.observe(els.view);

  fit();
  renderPP();
  play(only ?? 0);

  const stop = () => {
    token.cancelled = true;
    clearInterval(ticker);
    io.disconnect(); ro.disconnect();
    document.removeEventListener('visibilitychange', onVis);
  };
  const show = (m) => { only = idxOf(m); play(only); };
  return { stop, show };
}
