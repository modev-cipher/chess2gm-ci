// v3 Progress: learning progress answers three questions from verified first attempts; consistency sits apart.
// Every rate carries its count, percentages wait for their sample, and the skill estimate keeps its uncertainty.
import { MODE_LABEL, TODAY, firstExposures, wilson, reviewMeasures, calibration, consistency, skillSeries, goalStatus, shortDate, MIN_CALIBRATION, FEW_POSITIONS } from '../learning.js';
import { settings, treeGlyph } from '../util.js';
import { I } from '../ui/glyphs.js';
import { appBar, bindBar, pct } from '../ui/common.js';
import { recurring, WINDOW } from '../ui/diagnosis.js';

const RESULTS_KEY = 'c2gm-v3-results';
let results = {};
try { results = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}'); } catch { /* none */ }
const qs = new URLSearchParams(location.search);
let mode = MODE_LABEL[qs.get('mode')] ? qs.get('mode') : settings.defaultMode in MODE_LABEL ? settings.defaultMode : 'STANDARD';
const app = document.getElementById('app');
const DEMO_GOALS = { lichess: { kind: 'online', platform: 'lichess', tc: 'rapid', target: 1900 }, training: { kind: 'training', mode: 'STANDARD', target: 50 } };
const goal = DEMO_GOALS[qs.get('goal')] ?? settings.goal;

// Position-difficulty ladder: twelve steps over the fixture difficulty range. Provisional, like the model under it.
const LADDER = { min: 1000, max: 2400, steps: 12 };
const STEP = (LADDER.max - LADDER.min) / LADDER.steps;
const level = (r) => Math.min(LADDER.steps, Math.max(1, Math.floor((r - LADDER.min) / STEP) + 1));
const avg = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);
const held = (rs) => rs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
const rate = (h, n) => (n >= FEW_POSITIONS ? `${pct(h, n)}% · ` : '');

function goalStrip() {
  const g = goalStatus(goal, results);
  if (!g) return `<section class="card quiet split" style="padding:16px 20px"><span><b>No goal set.</b> <span class="muted">Optional: a rating, a FIDE title or a training target. Progress is tracked; nothing is promised.</span></span><a class="btn sm" href="settings.html?tab=train">Set a goal</a></section>`;
  return `<section class="card quiet split" style="padding:16px 20px"><span><b>Goal: ${g.label}</b> <span class="muted">· now ${g.now ?? '—'}${g.unit} · ${g.source}</span></span><span class="tag">Tracking only; no rating or title is promised</span></section>`;
}

function holdsCard(runs) {
  const recent = runs.slice(-WINDOW), prev = runs.slice(-2 * WINDOW, -WINDOW);
  if (recent.length < 10) return `<section class="card q-card"><span class="q">Do your first attempts hold?</span><div class="a">${recent.length} first attempt${recent.length === 1 ? '' : 's'} so far</div><p class="small muted">A rate appears from 10 first attempts in ${MODE_LABEL[mode]}.</p></section>`;
  const hr = held(recent), hp = held(prev);
  const [lo, hi] = wilson(hr, recent.length), [plo, phi] = wilson(hp, prev.length);
  const row = (label, h, n, a, b, cls) => `<div class="band-row"><span>${label}</span><div class="band ${cls}"><span class="rng" style="left:${a * 100}%;width:${(b - a) * 100}%"></span><span class="pt" style="left:${(h / n) * 100}%"></span></div><b>${h}/${n}</b></div>`;
  const v = prev.length < 10 ? 'Not enough earlier attempts to compare.' : lo > phi ? '<b>Likely higher</b> than before.' : hi < plo ? '<b>Likely lower</b> than before; check the difficulty below.' : '<b>About the same</b>: the ranges overlap.';
  return `<section class="card q-card"><span class="q">Do your first attempts hold?</span>
    <div class="a">${hr} of your last ${recent.length} held</div>
    <div style="display:grid;gap:10px">${row('Last 20', hr, recent.length, lo, hi, '')}${prev.length >= FEW_POSITIONS ? row('20 before', hp, prev.length, plo, phi, 'prev') : ''}</div>
    <p class="verdict-line">${v}</p></section>`;
}

function repairsCard(runs) {
  const missed = (rs) => rs.filter((r) => r.outcome !== 'INITIAL_SUCCESS');
  const recent = missed(runs.slice(-WINDOW)), prev = missed(runs.slice(-2 * WINDOW, -WINDOW));
  const own = (rs) => rs.filter((r) => r.outcome === 'UNASSISTED_CORRECTION').length;
  const help = recent.filter((r) => r.outcome === 'ASSISTED_CORRECTION').length;
  const shown = recent.filter((r) => r.outcome === 'GIVEN_UP').length;
  if (!recent.length) return `<section class="card q-card"><span class="q">Do you find your own misses?</span><div class="a">No misses in your last ${Math.min(WINDOW, runs.length)}</div></section>`;
  return `<section class="card q-card"><span class="q">Do you find your own misses?</span>
    <div class="a">${rate(own(recent), recent.length)}${own(recent)} of ${recent.length} fixed on your own</div>
    <div class="summary-rows">
      <div class="r"><span>Fixed on your own</span><b class="num">${own(recent)}</b></div>
      <div class="r"><span>Fixed after asking where to look</span><b class="num">${help}</b></div>
      <div class="r"><span>Solution shown</span><b class="num">${shown}</b></div>
    </div>
    <p class="small muted">Of first attempts that didn’t hold, last ${WINDOW} positions.${prev.length ? ` The ${WINDOW} before: ${own(prev)} of ${prev.length} on your own.` : ''}</p></section>`;
}

function sticksCard() {
  const m = reviewMeasures(results);
  const sq = (t) => `<span class="squares" aria-hidden="true">${Array.from({ length: t.n }, (_, i) => `<i class="${i < t.held ? 'held' : ''}"></i>`).join('')}</span>`;
  const line = (label, about, t) => `<div style="display:grid;gap:6px"><div class="split"><span><b>${label}</b> <span class="small muted">${about}</span></span><b class="num">${rate(t.held, t.n)}${t.held}/${t.n}</b></div>${t.n ? sq(t) : '<span class="small muted">None yet</span>'}</div>`;
  return `<section class="card q-card"><span class="q">Does it stick?</span>
    ${line('Same position again', 'retention', m.retention)}
    ${line('Related new positions', 'transfer', m.transfer)}
    ${line('Long-term reviews', 'maintenance', m.maintenance)}
    <p class="small muted">Reviews are counted apart from first attempts and from each other.</p></section>`;
}

function levelCard(runs) {
  const s = skillSeries(mode, results);
  if (runs.length < 10 || !s.length) return `<section class="card q-card"><span class="q">Where you stand</span><div class="a">Too early</div><p class="small muted">The level estimate needs 10 first attempts in ${MODE_LABEL[mode]}; you have ${runs.length}.</p></section>`;
  const now = s.at(-1);
  const cut = new Date(`${TODAY}T12:00:00`); cut.setDate(cut.getDate() - 28);
  const then = [...s].reverse().find((x) => x.date <= cut.toISOString().slice(0, 10)) ?? s[0];
  const z = (now.r - then.r) / Math.sqrt(now.rd ** 2 + then.rd ** 2);
  const status = z > 1.96 ? 'Likely up' : z < -1.96 ? 'Likely down' : 'Steady: the ranges overlap';
  const lo = level(now.r - 1.96 * now.rd), hi = level(now.r + 1.96 * now.rd), pt = level(now.r);
  const tlo = level(then.r - 1.96 * then.rd), thi = level(then.r + 1.96 * then.rd), tpt = level(then.r);
  const recentDiff = level(avg(runs.slice(-10).map((r) => r.difficulty)));
  const earlyDiff = level(avg(runs.slice(0, 10).map((r) => r.difficulty)));
  const ladder = (a, b, p, label) => `<div style="display:grid;gap:4px"><span class="small muted">${label}</span><div class="ladder" role="img" aria-label="${label}: level ${p}, likely between ${a} and ${b} of ${LADDER.steps}">${Array.from({ length: LADDER.steps }, (_, i) => `<i class="${i + 1 === p ? 'pt' : i + 1 >= a && i + 1 <= b ? 'band' : ''}"></i>`).join('')}</div></div>`;
  return `<section class="card q-card" style="grid-column:1 / -1"><div class="split"><span class="q">Where you stand: the positions you usually hold</span><span class="chip">${status}</span></div>
    <div class="a">Level ${pt} of ${LADDER.steps}, likely ${lo}–${hi}</div>
    <div style="display:grid;gap:14px">${ladder(lo, hi, pt, 'Now')}${ladder(tlo, thi, tpt, `Around ${shortDate(then.date)}`)}</div>
    <div class="ladder-l"><span>Easier positions</span><span>Harder positions</span></div>
    <p class="small">Your recent positions averaged level ${recentDiff}; your first ten averaged level ${earlyDiff}.${recentDiff > earlyDiff ? ' A harder queue can lower the share that holds without any loss of skill.' : ''}</p>
    <details class="more"><summary>The numbers behind it</summary><p class="small muted" style="margin-top:8px">Estimate ${Math.round(now.r)} ± ${Math.round(1.96 * now.rd)} on chess2gm’s own position-difficulty scale (model ${'proto-glicko-1'}, ${runs.length} first attempts in ${MODE_LABEL[mode]}). It is not a rating and can’t be compared with Lichess, Chess.com or FIDE. Each step of the ladder covers about ${Math.round(STEP)} points of that scale.</p></details></section>`;
}

function nextSkillCard() {
  const pats = recurring(mode).slice(0, 3);
  if (!pats.length || pats[0].nRecent < 10) return `<section class="card q-card"><span class="q">What chess2gm is working on with you</span><div class="a">Too early</div><p class="small muted">Patterns appear once there are 10 verified receipts in ${MODE_LABEL[mode]}.</p></section>`;
  return `<section class="card q-card"><span class="q">What chess2gm is working on with you</span>
    <p class="small muted">Found in your verified receipts. Your sessions mix in positions that train these, without labels; you can also practise one on its own.</p>
    <div>${pats.map((p) => `<div class="pattern"><span class="t">${p.name}</span><span class="d">${p.what}</span>
      <span class="c"><span>last ${p.nRecent}: <b>${p.recent}</b></span><span>${p.nPrev ? `the ${p.nPrev} before: <b>${p.prev}</b>` : ''}</span><a class="btn text sm" href="drills.html?drill=${p.drill}&mode=${mode}">${p.practice}${I.next}</a></span></div>`).join('')}</div></section>`;
}

function calcCard(runs) {
  const withTree = runs.filter((r) => r.tree);
  if (withTree.length < 10) return '';
  const shape = (rs) => ({ d: Math.round(avg(rs.map((r) => r.tree.depth))), c: Math.max(1, Math.round(avg(rs.map((r) => r.tree.cands)))), s: Math.round(avg(rs.map((r) => r.tree.sides))) });
  const spec = (sh) => Array.from({ length: sh.c }, (_, i) => ({ d: i === 0 ? sh.d : Math.max(1, sh.d - 2 - i), m: i === 0, side: i < sh.s && sh.d > 2 ? [[Math.min(2 + i, sh.d - 1), Math.max(1, Math.floor(sh.d / 3))]] : [] }));
  const a = shape(withTree.slice(0, 10)), b = shape(withTree.slice(-10));
  const fig = (sh, label) => `<figure>${treeGlyph(spec(sh), { u: 13, g: 13, r: 3.2 })}<figcaption>${label}<br>${sh.c} first move${sh.c === 1 ? '' : 's'} · ${sh.d} moves deep</figcaption></figure>`;
  return `<section class="card q-card"><span class="q">How you calculate: a description, not a score</span>
    <div class="tree-cmp">${fig(a, 'Your first ten')}${fig(b, 'Your last ten')}</div>
    <p class="small muted">The typical shape of your submitted trees. A longer tree isn’t better by itself; a short line that holds beats a long one that doesn’t. Credit comes only from verified lines.</p></section>`;
}

function calibrationCard(runs) {
  const c = calibration(runs);
  if (c.answered < MIN_CALIBRATION) return `<section class="card q-card"><span class="q">Held, by how sure you felt</span><div class="a">${c.answered} of ${MIN_CALIBRATION} answers</div><p class="small muted">“How sure are you?” is optional. This appears from ${MIN_CALIBRATION} answers.</p></section>`;
  return `<section class="card q-card"><span class="q">Held, by how sure you felt</span>
    <div class="summary-rows">${c.rows.map((r) => `<div class="r"><span>${r.label}</span><b class="num">${r.pct != null ? `${r.pct}% · ` : ''}${r.held}/${r.n}</b></div>`).join('')}</div>
    ${c.note ? `<p class="verdict-line">${c.note}</p>` : ''}<p class="small muted">From ${c.answered} optional answers.</p></section>`;
}

function consistencyCard() {
  const c = consistency(results);
  if (!c.on) return `<section class="card quiet"><p class="muted">The weekly streak is off. <a href="settings.html?tab=train">Turn it on in Settings</a>.</p></section>`;
  const bars = c.weeks.map((w) => `<figure class="${w.current ? 'cur' : ''}"><div class="col${w.met ? ' met' : ''}"><i style="height:${Math.min(1, w.n / (w.target || 1)) * 100}%"></i></div><figcaption>${w.current ? 'This week' : shortDate(w.start)}<br>${w.n}/${w.target ?? '–'}</figcaption></figure>`).join('');
  return `<section class="card cons"><div style="display:grid;gap:6px"><span class="stat-big">${c.streak}<small> week${c.streak === 1 ? '' : 's'} in a row</small></span><span class="small muted">Longest: ${c.longest} · target ${c.target} days a week · <a href="settings.html?tab=train">change</a></span></div><div class="wkbars">${bars}</div></section>`;
}

// Status words: "Likely" only when the 95% ranges separate; "Too early" below the sample minimum.
function holdStatus(runs) {
  const recent = runs.slice(-WINDOW), prev = runs.slice(-2 * WINDOW, -WINDOW);
  const hr = held(recent);
  const base = { label: 'First attempts held', value: recent.length ? `${hr}/${recent.length}` : '0', sub: recent.length >= FEW_POSITIONS ? `${pct(hr, recent.length)}% of your last ${recent.length}` : `${recent.length} so far` };
  if (recent.length < 10 || prev.length < 10) return { ...base, state: 'early' };
  const [lo, hi] = wilson(hr, recent.length), [plo, phi] = wilson(held(prev), prev.length);
  return { ...base, state: lo > phi ? 'up' : hi < plo ? 'down' : 'steady' };
}
function ownStatus(runs) {
  const missed = (rs) => rs.filter((r) => r.outcome !== 'INITIAL_SUCCESS');
  const own = (rs) => rs.filter((r) => r.outcome === 'UNASSISTED_CORRECTION').length;
  const recent = missed(runs.slice(-WINDOW)), prev = missed(runs.slice(-2 * WINDOW, -WINDOW));
  const base = { label: 'Misses fixed on your own', value: `${own(recent)}/${recent.length}`, sub: recent.length >= FEW_POSITIONS ? `${pct(own(recent), recent.length)}% of misses` : `${recent.length} misses so far` };
  if (recent.length < FEW_POSITIONS || prev.length < FEW_POSITIONS) return { ...base, state: 'early' };
  const [lo, hi] = wilson(own(recent), recent.length), [plo, phi] = wilson(own(prev), prev.length);
  return { ...base, state: lo > phi ? 'up' : hi < plo ? 'down' : 'steady' };
}
function levelStatus(runs) {
  const s = skillSeries(mode, results);
  if (runs.length < 10 || !s.length) return { label: 'Level', value: '—', sub: 'needs 10 first attempts', state: 'early' };
  const now = s.at(-1);
  const cut = new Date(`${TODAY}T12:00:00`); cut.setDate(cut.getDate() - 28);
  const then = [...s].reverse().find((x) => x.date <= cut.toISOString().slice(0, 10)) ?? s[0];
  const z = (now.r - then.r) / Math.sqrt(now.rd ** 2 + then.rd ** 2);
  return { label: 'Level', value: `${level(now.r)} of ${LADDER.steps}`, sub: `likely ${level(now.r - 1.96 * now.rd)}–${level(now.r + 1.96 * now.rd)}`, state: z > 1.96 ? 'up' : z < -1.96 ? 'down' : 'steady' };
}
function stickStatus() {
  const t = reviewMeasures(results).retention;
  return { label: 'Reviews that held', value: `${t.held}/${t.n}`, sub: t.n >= FEW_POSITIONS ? `${pct(t.held, t.n)}% of same-position reviews` : `${t.n} reviews so far`, state: t.n >= FEW_POSITIONS ? 'sofar' : 'early' };
}
const STATE = { up: 'Likely up', down: 'Likely down', steady: 'Steady', early: 'Too early', sofar: 'No trend yet' };

function goalPane() {
  const g = goalStatus(goal, results);
  if (!g) {
    const lv = levelStatus(firstExposures(mode, results));
    const setGoal = '<a class="btn text sm" href="settings.html?tab=train" style="justify-self:start;padding:0">Set a goal (optional)</a>';
    if (lv.state === 'early') return `<div class="sum-goal"><span class="kicker">Your level · ${MODE_LABEL[mode]}</span><div class="sum-big word">Too early</div><p class="small muted">The level appears after 10 first attempts in this mode.</p>${setGoal}</div>`;
    const [n] = lv.value.split(' ');
    return `<div class="sum-goal"><span class="kicker">Your level · ${MODE_LABEL[mode]}</span><div class="sum-big">${n}<small>of ${LADDER.steps}</small></div>
      <p class="small">Positions you usually hold, ${lv.sub}. ${STATE[lv.state]}.</p>${setGoal}</div>`;
  }
  const start = g.start ?? g.now, span = g.target - start;
  const share = g.now == null ? null : span > 0 ? Math.max(0, Math.min(100, Math.round(((g.now - start) / span) * 100))) : 100;
  const nowPos = g.now == null ? 0 : Math.max(0, Math.min(100, span > 0 ? ((g.now - start) / span) * 100 : 100));
  return `<div class="sum-goal"><span class="kicker">Goal · ${g.label}</span>
    <div class="sum-big">${share == null ? '—' : `${share}<small>%</small>`}</div>
    <p class="small">${share == null ? 'No current value yet.' : g.unit === '%' ? `Now ${g.now}% against a target of ${g.target}%.` : `of the way from ${start} to ${g.target}. Now ${g.now}.`}</p>
    <div class="goalbar" aria-hidden="true"><i style="width:${nowPos}%"></i></div>
    <span class="tag">${g.source}</span>
    <span class="small muted">Tracking only. No rating or title is promised.</span></div>`;
}

function headline(st) {
  const known = st.filter((x) => x.state !== 'early' && x.state !== 'sofar');
  if (!known.length) return `Too early to say. A picture forms after about 10 first attempts in ${MODE_LABEL[mode]}.`;
  const phrase = { 'First attempts held': ['holding more first attempts', 'holding fewer first attempts', 'first attempts that hold'], 'Misses fixed on your own': ['fixing more misses on your own', 'fixing fewer misses on your own', 'fixing your own misses'], Level: ['likely higher on the level ladder', 'likely lower on the level ladder', 'your level'] };
  const up = known.filter((x) => x.state === 'up').map((x) => phrase[x.label][0]);
  const down = known.filter((x) => x.state === 'down').map((x) => phrase[x.label][1]);
  const steady = known.filter((x) => x.state === 'steady').map((x) => phrase[x.label][2]);
  const join = (a) => (a.length > 1 ? `${a.slice(0, -1).join(', ')} and ${a.at(-1)}` : a[0]);
  const parts = [];
  if (up.length) parts.push(`You’re ${join(up)}.`);
  if (down.length) parts.push(`You’re ${join(down)}; harder positions can do this.`);
  if (steady.length) parts.push(`${join(steady).replace(/^./, (c) => c.toUpperCase())} ${steady.length > 1 ? 'are' : 'is'} steady.`);
  if (!up.length && !down.length) return 'Steady so far: nothing has moved beyond normal variation.';
  return parts.join(' ');
}

function summaryCard(runs) {
  const st = [holdStatus(runs), ownStatus(runs), goalStatus(goal, results) ? levelStatus(runs) : stickStatus()];
  const top = recurring(mode)[0];
  const next = top && top.nRecent >= 10 ? `<div class="sum-next"><span><span class="kicker">Next</span><br><b>${top.name}</b> <span class="muted small">· ${top.recent} of your last ${top.nRecent}</span></span><a class="btn sm" href="drills.html?drill=${top.drill}&mode=${mode}">Practise: ${top.practice}${I.next}</a></div>` : '';
  return `<section class="summary" aria-label="Summary">
    ${goalPane()}
    <div class="sum-main">
      <span class="kicker">${MODE_LABEL[mode]} · your last ${WINDOW} first attempts against the ${WINDOW} before</span>
      <p class="sum-head">${headline(st)}</p>
      <div class="sum-ind">${st.map((x) => `<div class="ind"><span class="l">${x.label}</span><b>${x.value}</b><span class="s">${x.sub}</span><span class="chip st-${x.state}">${STATE[x.state]}</span></div>`).join('')}</div>
      ${next}
    </div></section>`;
}

function render() {
  const runs = firstExposures(mode, results);
  app.innerHTML = `${appBar('progress')}
  <main class="page">
    <div class="page-head"><div><h1 class="h1">Progress</h1><p class="lede" style="margin-top:8px">Learning and consistency are reported separately. Only first attempts on new positions count toward learning.</p></div>
      <div class="seg" role="group" aria-label="Mode">${Object.entries(MODE_LABEL).map(([k, v]) => `<button aria-pressed="${k === mode}" data-mode="${k}">${v}</button>`).join('')}</div></div>
    ${summaryCard(runs)}
    <section class="section"><h2 class="h2">Learning progress, in detail</h2><p class="lede">${MODE_LABEL[mode]} · ${runs.length} first attempts</p>
      <div class="grid-3">${holdsCard(runs)}${repairsCard(runs)}${sticksCard()}</div>
      <div class="grid-2" style="margin-top:16px">${levelCard(runs)}</div>
      <div class="grid-2" style="margin-top:16px">${nextSkillCard()}${calcCard(runs) || calibrationCard(runs)}</div>
      ${calcCard(runs) ? `<div class="grid-2" style="margin-top:16px">${calibrationCard(runs)}</div>` : ''}
    </section>
    <section class="section"><h2 class="h2">Consistency</h2><p class="lede">Showing up. It never raises or lowers a learning measure.</p>${consistencyCard()}</section>
  </main>`;
  bindBar(app);
}
app.addEventListener('click', (e) => {
  const m = e.target.closest('[data-mode]');
  if (!m) return;
  mode = m.dataset.mode;
  history.replaceState(null, '', `progress.html?mode=${mode}`);
  render();
});
render();
