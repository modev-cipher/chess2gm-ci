import { POSITIONS } from '../fixtures/positions.js';
import { HISTORY } from '../fixtures/history.js';
import { settings, saveSettings, ICONS, modeGlyph, treeGlyph } from '../util.js';
import { firstExposures, modeSuggestion, reviewQueue, goalReason, goalStatus, consistency, PLAN_REVIEWS, MODE_LABEL, TODAY } from '../learning.js';
import { closeDialog } from './workbench.js';

const OUT_LABEL = { INITIAL_SUCCESS: 'Sound first time', UNASSISTED_CORRECTION: 'Fixed on your own', ASSISTED_CORRECTION: 'Resolved with help', GIVEN_UP: 'Solution shown', SKIPPED: 'Skipped' };
const MODE_SHORT = { GUIDED: 'Last moves drawn, checked as you go', STANDARD: 'Last move drawn, checked after', STRICT_OTB: 'Nothing drawn, all in your head' };
const WEEKS = 6;

const addDays = (iso, n) => { const d = new Date(`${iso}T12:00:00`); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); };
const avg = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);
const shortDate = (iso) => new Date(`${iso}T12:00:00`).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });

/** One tree per week: the average shape of the trees you submitted, drawn to one scale so growth is visible. */
export function weeklyTrees(runs) {
  const weeks = [];
  for (let w = WEEKS - 1; w >= 0; w--) {
    const to = addDays(TODAY, -w * 7), from = addDays(to, -6);
    weeks.push({ label: w === 0 ? 'Now' : shortDate(from), rs: runs.filter((r) => r.tree && r.date >= from && r.date <= to) });
  }
  return weeks;
}
export function shapeOf(rs) {
  const depth = Math.max(1, Math.round(avg(rs.map((r) => r.tree.depth))));
  const cands = Math.max(1, Math.round(avg(rs.map((r) => r.tree.cands))));
  const sides = Math.round(avg(rs.map((r) => r.tree.sides)));
  return Array.from({ length: cands }, (_, i) => ({
    d: i === 0 ? depth : Math.max(1, depth - 2 - i),
    m: i === 0,
    side: i < sides && depth > 2 ? [[Math.min(2 + i, depth - 1), Math.max(1, Math.floor(depth / 3))]] : [],
  }));
}

function gains(mode, results) {
  const runs = firstExposures(mode, results);
  const weeks = weeklyTrees(runs);
  const filled = weeks.filter((w) => w.rs.length);
  if (filled.length < 2) {
    return `<div class="hl"><b>Your trees start here</b></div>
      <div class="gain-empty">${treeGlyph([{ d: 2, m: 1 }], { u: 15, g: 13, r: 3.4 })}<p>Each week’s average analysis tree appears here, drawn to one scale, so you can see it grow deeper and wider.</p></div>`;
  }
  const first = filled[0], last = filled.at(-1);
  const d0 = avg(first.rs.map((r) => r.tree.depth)), d1 = avg(last.rs.map((r) => r.tree.depth));
  const growth = d0 ? d1 / d0 : 1;
  const caught = last.rs.reduce((t, r) => t + r.tree.caught, 0);
  const sound = runs.filter((r) => r.tree && r.outcome === 'INITIAL_SUCCESS');
  const best = sound.length ? Math.max(...sound.map((r) => r.tree.depth)) : 0;
  const bestRecent = sound.some((r) => r.date >= addDays(TODAY, -6) && r.tree.depth === best);
  const delta = d1 - d0;
  const trees = weeks.map((w, i) => `<figure class="${i === weeks.length - 1 ? 'now' : ''}">${w.rs.length ? treeGlyph(shapeOf(w.rs), { u: 15, g: 13, r: 3.4, w: 72, h: 112 }) : '<span class="tree-none"></span>'}<figcaption>${w.label}</figcaption></figure>`).join('');
  return `<div class="hl"><b>${growth >= 1.15 ? 'Your trees grew' : 'Your trees this month'}</b>${growth >= 1.15 ? `<span class="up">▲ ${growth.toFixed(1).replace(/\.0$/, '')}× since ${first.label}</span>` : ''}</div>
    <div class="trees" role="img" aria-label="Average analysis tree per week over ${WEEKS} weeks, from about ${d0.toFixed(1)} to ${d1.toFixed(1)} moves deep">${trees}</div>
    <div class="wins">
      <div class="stat"><span class="v">${d1.toFixed(1)}</span><span class="l">${ICONS.depth}moves deep</span>${delta >= 0.3 ? `<span class="up">+${delta.toFixed(1)}</span>` : '<span class="up flat">steady</span>'}</div>
      <div class="stat"><span class="v">${caught}</span><span class="l">${ICONS.shield}defences caught</span><span class="up ${caught ? '' : 'flat'}">this week</span></div>
      <div class="stat best"><span class="v">${best || '—'}</span><span class="l">${ICONS.star}best sound line</span>${bestRecent ? '<span class="up">new</span>' : ''}</div>
    </div>`;
}

/** Today's focus: the fault that came up most in recent receipts, drawn as a small line. */
const FOCUS = {
  POST_PROMOTION_HORIZON_STOP: { t: 'Don’t stop while a capture or check is left', vis: `
    <path class="ln" d="M20 34 H170"/><path class="ln more" d="M170 34 H280"/>
    ${[20, 70, 120].map((x) => `<circle class="n" cx="${x}" cy="34" r="6"/>`).join('')}<circle class="stop" cx="170" cy="34" r="8"/>
    <circle class="fire" cx="220" cy="34" r="11"/><text class="q" x="220" y="39" text-anchor="middle">+</text>
    <text x="170" y="62" text-anchor="middle">you stop</text><text x="220" y="12" text-anchor="middle">a capture left</text>` },
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: { t: 'Before you trust a line, find their best reply', vis: `
    <path class="ln" d="M20 40 H240"/><path class="ln more" d="M70 40 C 95 40, 100 16, 130 16 H180"/>
    ${[20, 70, 120, 170, 220].map((x) => `<circle class="n" cx="${x}" cy="40" r="6"/>`).join('')}<circle class="stop" cx="240" cy="40" r="8"/>
    <circle class="fire" cx="180" cy="16" r="11"/><text class="q" x="180" y="21" text-anchor="middle">?</text>
    <text x="70" y="62" text-anchor="middle">their move</text><text x="246" y="20" text-anchor="middle">a reply you skipped</text>` },
  CANDIDATE_OMISSION_BLUNDER: { t: 'Name two or three first moves before you go deep', vis: `
    <path class="ln" d="M20 22 H220"/><path class="ln more" d="M20 22 C 40 22, 50 46, 80 46 H160"/>
    ${[70, 120, 170].map((x) => `<circle class="n" cx="${x}" cy="22" r="6"/>`).join('')}<circle class="stop" cx="20" cy="22" r="7"/><circle class="stop" cx="220" cy="22" r="8"/>
    <circle class="fire" cx="160" cy="46" r="11"/><text class="q" x="160" y="51" text-anchor="middle">?</text>
    <text x="236" y="56" text-anchor="middle">another first move</text>` },
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: { t: 'At the end of a line, count before you judge', vis: `
    <path class="ln" d="M20 34 H220"/>
    ${[20, 70, 120, 170].map((x) => `<circle class="n" cx="${x}" cy="34" r="6"/>`).join('')}<circle class="stop" cx="220" cy="34" r="8"/>
    <circle class="fire" cx="262" cy="34" r="13"/><text class="q" x="262" y="39" text-anchor="middle">=?</text>
    <text x="200" y="62" text-anchor="middle">the line is right</text><text x="262" y="12" text-anchor="middle">the verdict isn’t</text>` },
};
function focus(mode) {
  const recent = HISTORY.filter((h) => h.mode === mode && h.fault).slice(-20);
  const pool = recent.length ? recent : HISTORY.filter((h) => h.fault).slice(-20);
  const tally = {};
  pool.forEach((h) => { if (FOCUS[h.fault]) tally[h.fault] = (tally[h.fault] ?? 0) + 1; });
  const top = Object.entries(tally).sort((a, b) => b[1] - a[1])[0];
  if (!top) return null;
  const f = FOCUS[top[0]];
  return `<svg class="fv" viewBox="0 0 300 64" aria-hidden="true">${f.vis}</svg><div><h3>${f.t}</h3><p class="focus-n">Came up in ${top[1]} of your last ${pool.length} receipts</p></div>`;
}

const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

/** Weekly streak: consistency only. It never touches a learning measure, and nothing here warns or counts down. */
function weekStrip(results, open) {
  const c = consistency(results, 1);
  if (!c.on) return '';
  const { now, target, streak, longest } = c;
  const dots = Array.from({ length: target }, (_, i) => `<i class="${i < now.n ? 'on' : ''}"></i>`).join('');
  const intro = !settings.streakIntroSeen;
  return `<div class="wk">
    <button class="wk-b" type="button" aria-expanded="${open || intro}" aria-controls="wk-pop" aria-label="Weekly streak: ${now.n} of ${target} days this week${streak ? `, ${plural(streak, 'week')} in a row` : ''}">
      <span class="wk-dots" aria-hidden="true">${dots}</span>
      <span class="wk-n">${now.met ? `${ICONS.check}Week done` : `${now.n} of ${plural(target, 'day')}`}</span>
      ${streak ? `<span class="wk-s">${ICONS.flame}<b>${plural(streak, 'week')}</b></span>` : ''}
    </button>
    <div class="wk-pop" id="wk-pop" role="dialog" aria-label="Weekly streak" ${open || intro ? '' : 'hidden'}>
      ${intro ? '<span class="chip you">New</span>' : ''}
      <b>Weekly streak</b>
      <ol class="wk-how"><li><span class="wk-dots"><i class="on"></i><i class="on"></i><i></i></span>Finish a position to fill a day. Any mode, any result.</li><li><span class="wk-dots"><i class="on"></i><i class="on"></i><i class="on"></i></span>Fill ${plural(target, 'day')} and the week is done.</li><li>${ICONS.flame}Done weeks in a row make your streak. Days off are fine.</li></ol>
      <dl><div><dt>This week</dt><dd class="mono">${now.n} of ${target}</dd></div><div><dt>In a row</dt><dd class="mono">${plural(streak, 'week')}</dd></div><div><dt>Longest</dt><dd class="mono">${plural(longest, 'week')}</dd></div></dl>
      <p class="wk-fine">Separate from your learning progress. A quiet week starts the count again; your longest stays.</p>
      <div class="wk-act"><a class="btn sm" href="#/settings?tab=train">Change target or turn off</a>${intro ? '<button class="btn sm wk-ok" type="button">Got it</button>' : ''}</div>
    </div>
  </div>`;
}

export function mountToday(main, ctx) {
  const { session } = ctx;
  let wkOpen = false;
  const render = () => {
    const date = new Date(`${TODAY}T19:30:00`);
    const day = date.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' });
    const mins = session.plan.reduce((t, id) => t + POSITIONS[id].estMinutes, 0);
    const reviews = session.plan.filter((id) => PLAN_REVIEWS[id]).length;
    const done = session.plan.filter((id) => session.results[id]).length;
    const status = session.status === 'finished' ? 'finished' : done || session.status === 'active' ? 'active' : 'idle';
    const locked = status !== 'idle';
    const mode = settings.defaultMode;
    const nextIdx = status === 'active' ? session.index : status === 'idle' ? 0 : -1;
    const waiting = reviewQueue(session.results).filter((r) => r.status === 'next').length;

    const restAt = settings.eyeBreaks && session.plan.length >= 4 ? Math.floor(session.plan.length / 2) - 1 : -1;
    const sheets = session.plan.map((id, i) => {
      const p = POSITIONS[id];
      const r = session.results[id];
      const side = p.fen.split(' ')[1];
      return `<li class="sh ${i === nextIdx ? 'now' : ''} ${r ? 'done' : ''}">
        <div class="face" aria-label="Position ${i + 1}${r ? `: ${OUT_LABEL[r.outcome]}` : ', face down until you play it'}">${r ? `<span class="oc-mark ${r.outcome}"></span>` : `<b>${String(i + 1).padStart(2, '0')}</b>`}${PLAN_REVIEWS[id] ? `<span class="tag" title="Review">${ICONS.review}</span>` : ''}</div>
        <div class="meta"><span class="side ${side}" title="${side === 'w' ? 'White' : 'Black'} to move"></span>${p.estMinutes} min</div></li>${i === restAt ? `<li class="rest" title="Eye break">${ICONS.rest}</li>` : ''}`;
    }).join('');

    const sg = locked ? null : modeSuggestion(mode, session.results);
    const modes = ['GUIDED', 'STANDARD', 'STRICT_OTB'].map((k) => `<button class="mode-t" data-mode="${k}" aria-pressed="${k === mode}" ${locked && k !== mode ? 'disabled' : ''}>
        ${sg?.to === k ? `<span class="chip you flag" title="${sg.held} of your last ${sg.of} ${MODE_LABEL[sg.from]} first attempts held">Ready</span>` : ''}
        ${modeGlyph(k, 72)}<b>${MODE_LABEL[k]}</b><small>${MODE_SHORT[k]}</small></button>`).join('');

    const cta = status === 'finished'
      ? `<a class="plunger ink" href="#/summary">${ICONS.check}See today’s summary</a>`
      : status === 'active' ? `<button class="plunger start" data-from="${session.index}">${ICONS.play}Resume · position ${session.index + 1} of ${session.plan.length}</button>`
      : `<button class="plunger start" data-from="0">${ICONS.play}Start · ${MODE_LABEL[mode]}</button>`;
    const fc = focus(mode);

    main.className = 'page today td';
    main.innerHTML = `
      <header class="pagehead"><div><p>${day}</p><h1>Today</h1></div>
        ${weekStrip(session.results, wkOpen)}<div class="sum"><span class="chip">${ICONS.target}${status === 'idle' ? session.plan.length : `${done}/${session.plan.length}`} positions</span><span class="chip">${ICONS.pause}${mins} min</span>${reviews ? `<span class="chip coach">${ICONS.review}${reviews} review${reviews > 1 ? 's' : ''}</span>` : ''}</div></header>

      <div class="colh tc-1"><h2>Session</h2><span class="chip">face down until you play</span></div>
      <section class="card ses" aria-label="Session">
        <ol class="sheets" aria-label="Today’s positions">${sheets}</ol>
        <div class="sub">Mode<span>${locked ? 'fixed until this session ends' : 'how much the screen shows you'}</span></div>
        <div class="modes" role="group" aria-label="Mode">${modes}</div>
        ${goalReason() ? `<p class="ts-why">Weighted toward your goal (${goalStatus().label}), ${goalReason()}. <a href="#/settings?tab=train">Change</a></p>` : ''}
        ${cta}
      </section>

      <div class="colh tc-2"><h2>What you’ve built</h2><a class="chip" href="#/progress">${MODE_LABEL[mode]} · ${WEEKS} weeks</a></div>
      <section class="card gain" aria-label="What you’ve built">${gains(mode, session.results)}</section>

      <div class="colh tc-3"><h2>Today’s focus</h2>${waiting ? `<span class="chip coach">${ICONS.review}${waiting} reviews waiting</span>` : `<span class="chip">${ICONS.bulb}from your receipts</span>`}</div>
      <section class="card focus" aria-label="Today’s focus">${fc ?? '<div><h3>Play a few positions</h3><p class="focus-n">Your focus comes from what your receipts show most often.</p></div>'}</section>`;
  };

  render();
  main.addEventListener('click', (e) => {
    if (e.target.closest('.wk-ok')) { saveSettings({ streakIntroSeen: true }); wkOpen = false; render(); return; }
    if (e.target.closest('.wk-b')) {
      const intro = !settings.streakIntroSeen;
      if (intro) saveSettings({ streakIntroSeen: true });
      wkOpen = intro ? false : !wkOpen; render(); main.querySelector('.wk-b')?.focus(); return;
    }
    if (wkOpen && !e.target.closest('.wk-pop')) { wkOpen = false; render(); }
    const m = e.target.closest('.mode-t');
    if (m && !m.disabled) { saveSettings({ defaultMode: m.dataset.mode }); render(); return; }
    const b = e.target.closest('.start');
    if (b) ctx.startSession(+b.dataset.from);
  });
  main.addEventListener('keydown', (e) => { if (e.key === 'Escape' && (wkOpen || !settings.streakIntroSeen) && main.querySelector('.wk-pop:not([hidden])')) { if (!settings.streakIntroSeen) saveSettings({ streakIntroSeen: true }); wkOpen = false; render(); main.querySelector('.wk-b')?.focus(); } });
  return () => closeDialog();
}
