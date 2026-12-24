// v3 Today: one session, one primary action. No pre-session focus label: the selection is shaped by verified
// evidence, and which position serves which need is revealed only after each position is resolved.
import { POSITIONS, SESSION_PLAN } from '../fixtures/positions.js';
import { PLAN_REVIEWS, TODAY, MODE_LABEL, firstExposures, wilson, reviewQueue, consistency, modeSuggestion, snoozeSuggestion, goalReason } from '../learning.js';
import { settings } from '../util.js';
import { I } from '../ui/glyphs.js';
import { appBar, bindBar, prefs, pct } from '../ui/common.js';

const RESULTS_KEY = 'c2gm-v3-results';
const MODE_ABOUT = { GUIDED: 'Moves checked as you go; your last moves drawn.', STANDARD: 'Moves checked; each move flashes once, the line stays in your head.', STRICT_OTB: 'Like over the board: nothing checked or drawn until you submit.' };
let results = {};
try { results = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}'); } catch { /* none yet */ }
let mode = settings.defaultMode in MODE_LABEL ? settings.defaultMode : 'STANDARD';

const app = document.getElementById('app');
const sideOf = (id) => POSITIONS[id].fen.split(' ')[1];
const dateLabel = new Date(`${TODAY}T12:00:00`).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long' });

function weekChip() {
  const c = consistency(results);
  if (!c.on || !prefs.streakIntroSeen) return '';
  const dots = Array.from({ length: Math.max(c.target, c.now.n) }, (_, i) => `<i class="${i < c.now.n ? 'on' : ''}"></i>`).join('');
  return `<span class="week" title="Consistency only. It never changes a learning measure."><span class="dots" aria-hidden="true">${dots}</span>${c.now.n} of ${c.target} days this week${c.streak ? ` · ${c.streak} week${c.streak === 1 ? '' : 's'} in a row` : ''}</span>`;
}

function sheets() {
  const next = SESSION_PLAN.findIndex((id) => !results[id]);
  return SESSION_PLAN.map((id, i) => {
    const done = !!results[id];
    const p = POSITIONS[id];
    const s = sideOf(id);
    return `<div class="facedown${i === next ? ' next' : ''}">
      <div class="back" aria-hidden="true"><b>${done ? '✓' : String(i + 1).padStart(2, '0')}</b></div>
      <div class="meta"><span class="side"><i class="${s}"></i>${s === 'w' ? 'White' : 'Black'}</span><span class="num">${p.estMinutes} min</span></div>
      <span class="kind${PLAN_REVIEWS[id] ? ' rev' : ''}">${done ? 'Finished' : PLAN_REVIEWS[id] ? 'Review' : 'New position'}</span>
    </div>`;
  }).join('');
}

function attemptsCard() {
  const runs = firstExposures(mode, results);
  const recent = runs.slice(-20), prev = runs.slice(-40, -20);
  const held = (rs) => rs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
  if (recent.length < 10) {
    return `<section class="card q-card"><span class="q">First attempts in ${MODE_LABEL[mode]}</span>
      <div class="a">${recent.length} so far</div><p class="small muted">A comparison appears after 10 first attempts in this mode. Only first attempts on new positions count.</p>
      <a class="btn text sm" href="progress.html?mode=${mode}">See Progress${I.next}</a></section>`;
  }
  const hr = held(recent), hp = held(prev);
  const [lo, hi] = wilson(hr, recent.length), [plo, phi] = wilson(hp, prev.length);
  const row = (label, h, n, a, b, cls) => `<div class="band-row"><span>${label}</span><div class="band ${cls}"><span class="rng" style="left:${a * 100}%;width:${(b - a) * 100}%"></span><span class="pt" style="left:${n ? (h / n) * 100 : 0}%"></span></div><b>${h}/${n}</b></div>`;
  const verdict = prev.length < 10 ? 'Not enough earlier attempts to compare yet.'
    : lo > phi ? '<b>Likely higher</b> than the 20 before.'
    : hi < plo ? '<b>Likely lower</b> than the 20 before. Harder positions can do this; Progress shows the difficulty.'
    : '<b>About the same</b> as the 20 before: the ranges overlap.';
  return `<section class="card q-card"><span class="q">First attempts that held · ${MODE_LABEL[mode]}</span>
    <div class="split"><span class="stat-big">${pct(hr, recent.length)}<small>%</small></span><span class="small muted">${hr} of your last ${recent.length}</span></div>
    <div style="display:grid;gap:10px;margin-top:6px">${row('Last 20', hr, recent.length, lo, hi, '')}${prev.length ? row('20 before', hp, prev.length, plo, phi, 'prev') : ''}</div>
    <p class="verdict-line">${verdict}</p>
    <p class="small muted">Bars show the likely range for that many positions. Only first attempts on new positions count.</p>
    <a class="btn text sm" href="progress.html?mode=${mode}" style="justify-self:start">See Progress${I.next}</a></section>`;
}

function reviewsCard() {
  const q = reviewQueue(results);
  const inSession = q.filter((r) => r.status === 'today').length;
  const waiting = q.filter((r) => r.status === 'next').length;
  const soon = q.filter((r) => r.status === 'soon').length;
  const long = q.filter((r) => r.status === 'long').length;
  return `<section class="card q-card"><span class="q">Reviews</span>
    <div class="a">${inSession} in this session${waiting ? ` · ${waiting} waiting` : ''}</div>
    <p class="small muted">Positions whose first attempt didn’t hold come back as fresh attempts. Waiting reviews join later sessions, one at a time, so new positions stay the majority.</p>
    <div class="summary-rows">
      <div class="r"><span>Coming back this week</span><b class="num">${soon}</b></div>
      <div class="r"><span>In long-term review</span><b class="num">${long}</b></div>
    </div></section>`;
}

function render() {
  const next = SESSION_PLAN.findIndex((id) => !results[id]);
  const started = next > 0 || (next === -1 && Object.keys(results).length);
  const sug = modeSuggestion(mode, results);
  const goal = goalReason();
  const startHref = next === -1 ? 'summary.html' : `session.html?p=${next}&mode=${mode}`;
  const startLabel = next === -1 ? 'See the session summary' : started ? `Continue · position ${next + 1}` : 'Start session';
  const minutes = SESSION_PLAN.reduce((t, id) => t + POSITIONS[id].estMinutes, 0);
  app.innerHTML = `${appBar('today')}
  <main class="page">
    <div class="page-head"><div><p class="kicker">${dateLabel}</p><h1 class="h1">Today</h1></div>${weekChip()}</div>
    <section class="session-card" aria-label="Today's session">
      <div style="display:grid;gap:18px">
        <h2 class="h2">${SESSION_PLAN.length} positions · about ${minutes} minutes</h2>
        <div class="sheets">${sheets()}</div>
        <p class="small muted">Chosen from your recent receipts, your reviews and broad coverage${goal ? `, ${goal}` : ''}. Which position is which stays hidden until you finish it.</p>
      </div>
      <div class="start-col">
        <div><div class="here-head" style="margin-bottom:8px"><span>Mode for this session</span></div>
          <div class="seg" role="group" aria-label="Assistance mode">${Object.entries(MODE_LABEL).map(([k, v]) => `<button aria-pressed="${k === mode}" data-mode="${k}" ${started ? 'disabled' : ''}>${v}</button>`).join('')}</div>
          <p class="why" style="margin-top:8px">${started ? 'A session keeps its mode. ' : ''}${MODE_ABOUT[mode]}</p></div>
        ${sug && !started ? `<div class="card quiet" style="padding:14px;display:grid;gap:8px"><b>Ready to try ${MODE_LABEL[sug.to]}?</b><span class="small muted">${sug.held} of your last ${sug.of} first attempts in ${MODE_LABEL[sug.from]} held. A suggestion only.</span><div class="row-actions"><button class="btn sm" data-act="stepup">Use ${MODE_LABEL[sug.to]}</button><button class="btn text sm" data-act="snooze">Not now</button></div></div>` : ''}
        <a class="btn primary lg block" href="${startHref}">${I.play}${startLabel}</a>
        <p class="why">Your default mode stays in Settings.</p>
      </div>
    </section>
    <div class="grid-2" style="margin-top:16px">${attemptsCard()}${reviewsCard()}</div>
  </main>`;
  bindBar(app);
}

app.addEventListener('click', (e) => {
  const m = e.target.closest('[data-mode]');
  if (m && !m.disabled) { mode = m.dataset.mode; render(); return; }
  const a = e.target.closest('[data-act]');
  if (!a) return;
  if (a.dataset.act === 'stepup') { mode = modeSuggestion(mode, results).to; render(); }
  if (a.dataset.act === 'snooze') { snoozeSuggestion(mode); render(); }
});
render();
