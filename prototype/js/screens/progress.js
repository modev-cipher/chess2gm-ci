import { HISTORY, PROFILE } from '../fixtures/history.js';
import { POSITIONS } from '../fixtures/positions.js';
import { esc, settings, saveSettings, ICONS, modeGlyph, treeGlyph, miniBoard } from '../util.js';
import { calibration, firstExposures, reviewQueue, reviewMeasures, skillSeries, difficultySuggestion, snoozeDifficulty, goalStatus, goalReason, consistency, wilson, DIFFICULTY, MODE_LABEL, MIN_CALIBRATION, FEW_POSITIONS, PLATFORMS, TIME_CONTROLS, TITLES, TODAY, shortDate } from '../learning.js';
import { weeklyTrees, shapeOf } from './today.js';
import { DRILLS, DRILL_KEY } from './drills.js';

const MODES = ['GUIDED', 'STANDARD', 'STRICT_OTB'];
const MIN_TREND = 10;
const WINDOW = 20;
const pct = (a, b) => (b ? Math.round((a / b) * 100) : 0);
const avg = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);
const held = (rs) => rs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
const daysBefore = (a, b) => Math.round((new Date(`${b}T12:00:00`) - new Date(`${a}T12:00:00`)) / 86400000);
const weeksAgo = (iso, w) => { const d = new Date(`${iso}T12:00:00`); d.setDate(d.getDate() - w * 7); return d.toISOString().slice(0, 10); };
const UP = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 8.5 6 5l3.5 3.5"/></svg>';
const DOWN = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 3.5 6 7l3.5-3.5"/></svg>';
const CHEV = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M7.5 4.5L13 10l-5.5 5.5"/></svg>';
const trend = (dir, label) => `<span class="trend ${dir}">${dir === 'ok' ? UP : dir === 'bad' ? DOWN : ''}${label}</span>`;
const SRC = { ext: (t) => `<span class="srcg">${esc(t)}</span>`, in: '<span class="srcg in">chess2gm</span>' };

let tipN = 0;
const tip = (text, side = '') => `<button class="qt ${side}" type="button" aria-describedby="qt${++tipN}" aria-label="More about this">${ICONS.question}<span role="tooltip" id="qt${tipN}">${text}</span></button>`;

/** Each recurring mistake, the drill that practises its opposite, and an example board when a position shows it. */
const FAULT = {
  POST_PROMOTION_HORIZON_STOP: { t: 'Stopping too early', s: 'A check or capture was still on.', drill: 'win', focus: 'forcing lines to the end' },
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: { t: 'Missing their best reply', s: 'You expected a weaker answer.', drill: 'hunt', focus: 'defensive resources' },
  CANDIDATE_OMISSION_BLUNDER: { t: 'Only one first move', s: 'A different first move was better.', drill: 'clock', focus: 'comparing first moves' },
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: { t: 'Right line, wrong verdict', s: 'Misjudged the final position.', drill: 'question', focus: 'judging the end position' },
};
const GLYPH = {
  POST_PROMOTION_HORIZON_STOP: '<path class="ln" d="M6 16 H62"/><path class="more" d="M62 16 H100"/><circle class="n" cx="6" cy="16" r="4"/><circle class="n" cx="34" cy="16" r="4"/><circle class="stop" cx="62" cy="16" r="6"/><circle class="fire" cx="84" cy="16" r="9"/><text class="q" x="84" y="21" text-anchor="middle">+</text>',
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: '<path class="ln" d="M6 24 H90"/><path class="more" d="M30 24 C 42 24, 44 6, 58 6 H66"/><circle class="n" cx="6" cy="24" r="4"/><circle class="n" cx="30" cy="24" r="4"/><circle class="n" cx="58" cy="24" r="4"/><circle class="stop" cx="90" cy="24" r="6"/><circle class="fire" cx="72" cy="6" r="9"/><text class="q" x="72" y="11" text-anchor="middle">?</text>',
  CANDIDATE_OMISSION_BLUNDER: '<path class="ln" d="M6 8 H90"/><path class="more" d="M6 8 C 16 8, 18 26, 32 26 H54"/><circle class="stop" cx="6" cy="8" r="5"/><circle class="n" cx="34" cy="8" r="4"/><circle class="n" cx="62" cy="8" r="4"/><circle class="stop" cx="90" cy="8" r="6"/><circle class="fire" cx="62" cy="26" r="9"/><text class="q" x="62" y="31" text-anchor="middle">?</text>',
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: '<path class="ln" d="M6 16 H70"/><circle class="n" cx="6" cy="16" r="4"/><circle class="n" cx="38" cy="16" r="4"/><circle class="stop" cx="70" cy="16" r="6"/><circle class="fire" cx="90" cy="16" r="10"/><text class="q" x="90" y="21" text-anchor="middle">=?</text>',
};
const example = (k) => Object.values(POSITIONS).find((p) => JSON.stringify(p).includes(`"${k}"`));
const drillOf = (k) => DRILLS.find((d) => d.id === FAULT[k].drill);

function mistakes(mode) {
  const runs = HISTORY.filter((h) => h.mode === mode && !h.repeat);
  const W = Math.min(WINDOW, Math.floor(runs.length / 2));
  const before = runs.slice(-2 * W, -W), recent = W ? runs.slice(-W) : [];
  const rows = Object.keys(FAULT).map((k) => ({ k, a: before.filter((r) => r.fault === k).length, b: recent.filter((r) => r.fault === k).length }))
    .filter((r) => r.a + r.b).sort((x, y) => y.b - x.b || y.a - x.a).slice(0, 3);
  return { W, rows, few: W < FEW_POSITIONS };
}

function lineChart(pts, { W = 560, H = 190, lo, hi, step, target, ext = false, unit = '', band } = {}) {
  const n = pts.length, R = W - 64;
  const x = (i) => (n === 1 ? R : (i * R) / (n - 1)), y = (v) => H - 24 - ((v - lo) / (hi - lo)) * (H - 44);
  const d = pts.map(([v], i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(' ');
  const last = pts.at(-1)[0];
  const ticks = [];
  for (let v = Math.ceil((lo + 1) / step) * step; v < hi; v += step) if (v !== target) ticks.push(v);
  const area = band ? `${pts.map(([v], i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v + band[i]).toFixed(1)}`).join(' ')} ${pts.map(([v], i) => [i, v]).reverse().map(([i, v]) => `L${x(i).toFixed(1)} ${y(v - band[i]).toFixed(1)}`).join(' ')} Z` : '';
  return `<svg class="pg-chart" viewBox="0 0 ${W} ${H}" aria-hidden="true">
    ${ticks.map((v) => `<line class="grid" x1="0" x2="${R}" y1="${y(v)}" y2="${y(v)}"/><text class="t" x="${W}" y="${y(v) + 4}" text-anchor="end">${v}${unit}</text>`).join('')}
    ${target != null ? `<line class="goal" x1="0" x2="${R}" y1="${y(target)}" y2="${y(target)}"/><text class="tl" x="${W}" y="${y(target) + 4}" text-anchor="end">Goal ${target}${unit}</text>` : ''}
    ${area ? `<path class="band" d="${area}"/>` : ''}<path class="ln ${ext ? 'ext' : ''}" d="${d}"/>
    ${pts.slice(0, -1).map(([v], i) => `<circle class="pt ${ext ? 'ext' : ''}" cx="${x(i)}" cy="${y(v)}" r="3.5"/>`).join('')}
    <circle class="now ${ext ? 'ext' : ''}" cx="${R}" cy="${y(last)}" r="6"/><text class="${ext ? 'tl' : 'ty'}" x="${R - 10}" y="${y(last) - 12}" text-anchor="end">${Math.round(last)}${unit}</text>
    ${pts.map(([, l], i) => (l ? `<text class="t" x="${x(i)}" y="${H - 4}" text-anchor="${i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle'}">${l}</text>` : '')).join('')}</svg>`;
}
function spark(vals, flat = false) {
  const W = 160, H = 28, lo = Math.min(...vals), hi = Math.max(...vals);
  const x = (i) => (vals.length === 1 ? W : (i * W) / (vals.length - 1)), y = (v) => (flat ? H / 2 : H - 4 - ((v - lo) / Math.max(1e-9, hi - lo)) * (H - 8));
  return `<svg class="pg-sp" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true"><path class="${flat ? 'flat' : ''}" vector-effect="non-scaling-stroke" d="${vals.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(' ')}"/></svg>`;
}
const share = (n, of) => { const k = Math.min(of, 40), on = Math.round((n / of) * k); return `<span class="pg-share" aria-hidden="true">${Array.from({ length: k }, (_, i) => `<i class="${i < on ? 'on' : ''}"></i>`).join('')}</span>`; };

/** The goal as a destination: its own source, the distance left, and how it shapes daily positions. No forecast. */
function goalView(results) {
  const goal = settings.goal;
  const g = goalStatus(goal, results);
  if (!g) {
    return { pane: `<div class="pg-goalp none"><span class="k">${ICONS.star}Goal</span>
      <div class="none-b"><h2>No goal yet</h2><p>Optional. A rating, a title or a training target.</p><a class="btn" href="#/settings?tab=train">${ICONS.plus}Set a goal</a></div></div>`, hist: null };
  }
  const head = {
    online: () => [`${TIME_CONTROLS[goal.tc]} ${goal.target}`, '', SRC.ext(PLATFORMS[goal.platform])],
    fide: () => [`FIDE ${goal.target}`, '', SRC.ext('Self-reported')],
    title: () => [`${goal.title} title`, `FIDE ${TITLES[goal.title]}`, SRC.ext('Self-reported')],
    training: () => [`Hold ${goal.target}%`, MODE_LABEL[goal.mode], SRC.in],
  }[goal.kind]();
  const u = g.unit, has = g.now != null;
  const start = g.start ?? (u === '%' ? 0 : g.now);
  const span = g.target - start;
  const p = !has ? 0 : g.now >= g.target ? 1 : span > 0 ? Math.max(0, (g.now - start) / span) : 0;
  const gap = has ? g.target - g.now : null;
  const reason = goalReason(goal);
  let pts = null;
  if (goal.kind === 'online') {
    const pr = PROFILE[goal.platform], w = pr?.ratings[goal.tc]?.weekly;
    if (w?.length >= 3) pts = w.map((v, i) => [v, i === 0 ? shortDate(weeksAgo(pr.fetched, w.length - 1)) : i === w.length - 1 ? shortDate(pr.fetched) : '']);
  }
  let counts = '';
  if (goal.kind === 'training') {
    const weeks = weeklyTrees(firstExposures(goal.mode, results)).filter((w) => w.rs.length);
    if (weeks.length >= 3) pts = weeks.map((w, i) => [pct(held(w.rs), w.rs.length), i === 0 || i === weeks.length - 1 ? w.label : '']);
    counts = weeks.map((w) => w.rs.length).join(', ');
  }
  const delta = has && g.start != null && g.start !== g.now ? g.now - g.start : null;
  const change = delta != null ? `<span class="${delta < 0 ? 'neg' : ''}">${delta > 0 ? '+' : '−'}${Math.abs(delta)}${u ? ' pts' : ''} ${g.since}</span>` : '';
  const pane = `<div class="pg-goalp">
    <span class="k">${ICONS.star}Goal<span class="end">${head[2]}${tip(`${esc(g.source)}. chess2gm shows it beside your goal; no rating or title is promised.`, 'r')}</span></span>
    <h2>${esc(head[0])}${head[1] ? ` <span>· ${esc(head[1])}</span>` : ''}</h2>
    <div class="dist"><span class="now">${has ? g.now : '—'}<small>${has ? u : ''}</small></span><span class="lab">${!has ? '<a href="#/settings?tab=train">Add your current rating</a>' : gap <= 0 ? 'Reached' : `${gap}${u ? ' pts' : ''} to go`}${g.small ? '<small>few positions yet</small>' : ''}</span></div>
    <div class="gtrend">${pts ? spark(pts.map(([v]) => v)) : '<span></span>'}${change}</div>
    <div class="track" role="img" aria-label="${has ? `From ${start}${u} to ${g.now}${u} now; goal ${g.target}${u}.` : `Goal ${g.target}${u}; no current value yet.`}">
      <span class="rail"></span><span class="fill" style="width:${p * 100}%"></span>${has ? `<span class="dot" style="left:${p * 100}%"></span>` : ''}<span class="flag"></span>
      <span class="s0">${start ?? ''}${start != null ? u : ''}</span><span class="s1">${g.target}${u}</span></div>
    <p class="why">${reason ? `Daily positions: ${reason}` : 'Not shaping daily positions'} · <a href="#/settings?tab=train">Change</a></p></div>`;
  const pctMode = u === '%';
  const hist = pts && {
    title: pctMode ? 'Held over time' : 'Rating history', tag: head[2], pctMode, pts, target: g.target,
    lo: pctMode ? 0 : Math.floor((Math.min(...pts.map(([v]) => v)) - 30) / 10) * 10, hi: pctMode ? 100 : g.target + 20,
    tip: pctMode ? `Share of your ${MODE_LABEL[goal.mode]} first attempts held each week (${counts} positions). Small samples swing.` : 'Ratings depend on games, opponents and form. Not on the same scale as chess2gm’s estimate.',
  };
  return { pane, hist };
}

function levelView(mode, results) {
  const s = skillSeries(mode, results);
  if (!s.length) return null;
  const now = s.at(-1), was = s[Math.min(9, s.length - 1)];
  const ci = (x) => Math.round(1.96 * x.rd);
  const z = (now.r - was.r) / Math.sqrt(now.rd ** 2 + was.rd ** 2);
  const dir = s.length < MIN_TREND ? trend('flat', 'Too early') : z > 1.96 ? trend('ok', 'Up') : z > 1 ? trend('ok', 'Likely up') : z < -1.96 ? trend('bad', 'Down') : z < -1 ? trend('bad', 'Likely down') : trend('flat', 'Steady');
  return { s, now, was, ci, dir };
}

function summaryView(mode, runs, results, lv) {
  const weeks = weeklyTrees(runs).filter((w) => w.rs.length);
  const mean = (rs, k) => avg(rs.map((r) => r.tree[k]));
  const n = runs.length, h = held(runs);
  let level = `<div class="ktile"><span class="l">Estimated level</span><span class="v">—</span><span class="viz"><span class="cap"><span>after your first positions</span></span></span></div>`;
  if (lv) {
    const { now, was, ci, dir } = lv;
    const lo = Math.round(now.r - ci(now)), hi = Math.round(now.r + ci(now));
    const min = Math.min(lo, was.r - ci(was)) - 40, max = Math.max(hi, was.r + ci(was)) + 40;
    const at = (v) => ((v - min) / (max - min)) * 100;
    level = `<div class="ktile"><span class="l">Estimated level${tip('chess2gm’s estimate of your calculation in this mode, weighted by how hard each position was. Not a Lichess or FIDE rating. The bar is the likely range; the grey dot is the earlier estimate.')}${dir}</span>
      <span class="v">${Math.round(now.r)}<small>±${ci(now)}</small></span>
      <span class="viz"><span class="rng" aria-hidden="true"><i style="left:${at(lo)}%;right:${100 - at(hi)}%"></i><s style="left:${at(was.r)}%"></s><b style="left:${at(now.r)}%"></b></span><span class="cap"><span>${shortDate(was.date)} ${Math.round(was.r)}</span><span>${lo}–${hi}</span></span></span></div>`;
  }
  let deep = `<div class="ktile"><span class="l">Moves deep${trend('flat', 'Too early')}</span><span class="v">${weeks.length ? mean(weeks[0].rs, 'depth').toFixed(1) : '—'}</span><span class="viz"><span class="cap"><span>trend after two weeks</span></span></span></div>`;
  if (weeks.length >= 2) {
    const a = mean(weeks[0].rs, 'depth'), b = mean(weeks.at(-1).rs, 'depth'), d = b - a;
    deep = `<div class="ktile"><span class="l">Moves deep${n < MIN_TREND ? trend('flat', 'Too early') : d >= 0.5 ? trend('ok', 'Improving') : d <= -0.5 ? trend('bad', 'Shallower') : trend('flat', 'Steady')}</span>
      <span class="v">${b.toFixed(1)}</span><span class="viz">${spark(weeks.map((w) => mean(w.rs, 'depth')))}<span class="cap"><span>${weeks[0].label} ${a.toFixed(1)}</span><span>${n} positions</span></span></span></div>`;
  }
  const half = Math.floor(n / 2), A = runs.slice(0, half), B = runs.slice(half);
  const dA = avg(A.map((r) => r.difficulty)), dB = avg(B.map((r) => r.difficulty));
  let fdir = trend('flat', n < MIN_TREND ? 'Too early' : 'Steady'), diffCap = '', fTip = '';
  if (n >= MIN_TREND) {
    const [aLo, aHi] = wilson(held(A), A.length), [bLo, bHi] = wilson(held(B), B.length);
    if (bLo > aHi) fdir = trend('ok', 'Up'); else if (bHi < aLo) fdir = trend('bad', 'Down');
    diffCap = dB - dA >= 50 ? 'harder positions' : dB - dA <= -50 ? 'easier positions' : 'similar difficulty';
    fTip = tip(`Earlier half ${held(A)} of ${A.length}, recent half ${held(B)} of ${B.length}. Average position difficulty went from about ${Math.round(dA / 10) * 10} to ${Math.round(dB / 10) * 10}.`);
  }
  const first = `<div class="ktile"><span class="l">Solved first try${fTip}${fdir}</span>
    <span class="v">${h}<small>/${n}</small></span><span class="viz">${n ? share(h, n) : ''}<span class="cap"><span>${n >= MIN_TREND ? `${pct(h, n)}%` : `% after ${MIN_TREND}`}</span><span>${diffCap}</span></span></span></div>`;

  const m = mistakes(mode);
  const top = m.rows[0];
  let act = `<div class="act calm"><div class="nx"><span class="t"><small>Next</small><b>Today’s positions</b><span>${n ? 'No pattern stands out yet' : 'Your first positions in this mode'}</span></span><a class="plunger sm" href="#/today">${ICONS.play}Go to Today</a></div></div>`;
  if (top && !m.few) {
    const f = FAULT[top.k], dr = drillOf(top.k);
    act = `<div class="act">
      <div class="bad"><span class="ic">${ICONS.target}</span><span class="t"><small>Holding you back</small><b>${f.t}</b><span><span class="mono">${top.b}/${m.W}</span> recent positions</span></span></div>
      <span class="arrow">${ICONS.next}</span>
      <div class="nx"><span class="t"><small>Next</small><b>${esc(dr.title)}</b><span>${esc(dr.time)} · ${f.focus}</span></span><button class="plunger sm pg-drill" type="button" data-drill="${dr.id}">${ICONS.play}Open drill</button></div></div>`;
  }
  const sug = difficultySuggestion(mode, results);
  const dif = sug ? `<div class="pg-dif"><span>${ICONS.target}<b>${sug.dir === 'up' ? 'Ready for harder positions?' : 'Easier positions for a while?'}</b> ${sug.held} of your last ${sug.of} held at ${DIFFICULTY[settings.difficulty ?? 'matched'].toLowerCase()} difficulty.</span><span class="b"><button class="btn sm dif-yes" data-to="${sug.to}" type="button">Use ${DIFFICULTY[sug.to].toLowerCase()}</button><button class="btn sm quiet dif-no" type="button">Not now</button></span></div>` : '';
  return `<div class="pg-sump"><span class="k">${MODE_LABEL[mode]} · last 6 weeks</span><div class="tiles">${level}${deep}${first}</div>${act}${dif}</div>`;
}

function calcSection(runs) {
  const weeks = weeklyTrees(runs).filter((w) => w.rs.length);
  const head = `<div class="pg-sec"><h2>How you calculate</h2>${tip(`Measured from the analysis trees you submit in this mode: ${runs.length} positions over six weeks.`, 'l')}</div>`;
  if (weeks.length < 2 || runs.length < FEW_POSITIONS) {
    return `${head}<section class="card pg-calc empty" aria-label="How you calculate"><div class="then-now">${treeGlyph([{ d: 2, m: 1 }], { u: 14, g: 12, r: 3.4 })}</div><p class="pg-empty">Your typical tree appears here after a few positions across two weeks in this mode.</p></section>`;
  }
  const mean = (rs, k) => avg(rs.map((r) => r.tree[k]));
  const a = weeks[0], b = weeks.at(-1);
  const cap = (rs) => { const c = Math.max(1, Math.round(mean(rs, 'cands'))); return `${c} line${c > 1 ? 's' : ''} · ${Math.round(mean(rs, 'depth'))} deep`; };
  const kpi = (k, label) => `<div class="kpi"><span class="l">${label}</span><span class="v">${mean(b.rs, k).toFixed(1)}</span>${spark(weeks.map((w) => mean(w.rs, k)))}<span class="from">from ${mean(a.rs, k).toFixed(1)}</span></div>`;
  const rows = weeks.map((w) => `<tr><td>${w.label === 'Now' ? 'This week' : w.label}</td><td>${w.rs.length}</td><td>${mean(w.rs, 'depth').toFixed(1)}</td><td>${mean(w.rs, 'cands').toFixed(1)}</td><td>${mean(w.rs, 'sides').toFixed(1)}</td><td>${held(w.rs)}/${w.rs.length}</td></tr>`).join('');
  return `${head}<section class="card pg-calc" aria-label="How you calculate">
    <div class="then-now" role="img" aria-label="Typical tree in the week of ${a.label}: ${cap(a.rs)}. Now: ${cap(b.rs)}.">
      <figure class="past">${treeGlyph(shapeOf(a.rs), { u: 26, g: 22, r: 5 })}<figcaption><b>${a.label}</b>${cap(a.rs)}</figcaption></figure>
      <span class="arrow">${ICONS.next}</span>
      <figure class="now">${treeGlyph(shapeOf(b.rs), { u: 26, g: 22, r: 5 })}<figcaption><b>${b.label}</b>${cap(b.rs)}</figcaption></figure></div>
    <div class="calc-r"><div class="kpis">${kpi('cands', 'First moves tried')}${kpi('sides', 'Side lines checked')}</div>
      <div class="more-r"><button class="more" type="button" aria-expanded="false">Week by week${CHEV}</button></div>
      <div class="extra"><table class="pg-tb"><tr><th>Week of</th><th>Positions</th><th>Deep</th><th>First moves</th><th>Side lines</th><th>First try</th></tr>${rows}</table></div></div>
  </section>`;
}

function workSection(mode) {
  const m = mistakes(mode);
  const head = `<div class="pg-sec"><h2>What to work on</h2>${tip(m.W ? `Patterns found in your receipts: your last ${m.W} positions against the ${m.W} before.` : 'Patterns found in your receipts.', 'l')}</div>`;
  if (!m.rows.length || m.few) return `${head}<section class="card pg-wide"><p class="pg-empty">${m.rows.length ? 'Too few positions to compare yet.' : 'Mistakes found in your receipts show up here, so you can watch them get rarer.'}</p></section>`;
  const max = Math.max(...m.rows.flatMap((r) => [r.a, r.b]), 1);
  const bar = (label, v, cls) => `<div class="${cls}"><span>${label}</span><i style="width:${(v / max) * 100}%"></i><b>${v}<small>/${m.W}</small></b></div>`;
  return `${head}<div class="pg-work">${m.rows.map(({ k, a, b }, i) => {
    const ex = example(k), f = FAULT[k];
    const pic = ex ? miniBoard(ex.fen, { orientation: ex.fen.split(' ')[1], label: `Example position: ${f.t}` }) : `<svg class="mv" viewBox="0 0 100 32" role="img" aria-label="${f.t}">${GLYPH[k]}</svg>`;
    return `<section class="card mist ${i === 0 ? 'top' : ''}" aria-label="${f.t}"><div class="pic ${ex ? '' : 'gl'}">${pic}</div>
      <div class="t">${i === 0 ? '<span class="pin">In your next drill</span>' : ''}<b>${f.t}</b><span>${f.s}</span></div>
      <div class="mrow"><div class="ba" aria-label="${a} of ${m.W} before, ${b} of ${m.W} recently">${bar('before', a, '')}${bar('recent', b, b > a ? 'r bad' : 'r')}</div>
        <button class="btn sm pg-drill" type="button" data-drill="${drillOf(k).id}">Drill</button></div></section>`;
  }).join('')}</div>`;
}

function standSection(mode, lv, goal, narrow) {
  let level = '';
  if (lv) {
    const byWeek = new Map();
    for (const p of lv.s) { const w = Math.floor(daysBefore(p.date, TODAY) / 7); if (w < 6) byWeek.set(w, p); }
    const series = [...byWeek.entries()].sort((x, y) => y[0] - x[0]).map(([, p]) => p);
    if (series.length >= 2) {
      const vals = series.flatMap((p) => [p.r - 1.96 * p.rd, p.r + 1.96 * p.rd]);
      const lo = Math.floor((Math.min(...vals) - 20) / 100) * 100, hi = Math.ceil((Math.max(...vals) + 20) / 100) * 100;
      level = `<section class="card pg-lvl ${goal.hist ? '' : 'wide'}" aria-label="Estimated level">
        <div class="ch"><h3>Estimated level</h3><span class="end">${SRC.in}${tip(`A provisional model of your calculation in ${MODE_LABEL[mode]}, weighted by position difficulty. Updates after each first attempt; reviews don’t count. Shaded: the likely range.`, 'r')}</span></div>
        ${lineChart(series.map((p, i) => [p.r, i === 0 ? shortDate(p.date) : i === series.length - 1 ? 'Now' : '']), { W: narrow ? 340 : goal.hist ? 600 : 1100, H: narrow ? 200 : 180, lo, hi, step: 200, band: series.map((p) => 1.96 * p.rd) })}</section>`;
    }
  }
  const h = goal.hist;
  const hist = h ? `<section class="card pg-hist ${level ? '' : 'wide'}" aria-label="${h.title}"><div class="ch"><h3>${h.title}</h3><span class="end">${h.tag}${tip(h.tip, 'r')}</span></div>
    ${lineChart(h.pts, { W: narrow ? 340 : level ? 440 : 1100, H: narrow || level ? 200 : 180, lo: h.lo, hi: h.hi, step: h.pctMode ? 20 : 100, target: h.target, ext: !h.pctMode, unit: h.pctMode ? '%' : '' })}</section>` : '';
  return level || hist ? `<div class="pg-sec"><h2>Where you stand</h2></div>${level}${hist}` : '';
}

function sticksSection(runs, results) {
  const m = reviewMeasures(results);
  const due = reviewQueue(results).filter((x) => x.status === 'today' || x.status === 'next').length;
  const cells = (t) => (t.n <= 24 ? `<span class="cells" aria-hidden="true">${Array.from({ length: t.n }, (_, i) => `<i class="${i < t.held ? 'on' : ''}"></i>`).join('')}</span>` : share(t.held, t.n));
  const row = (label, t) => `<div class="sq-row"><span class="l">${label}</span><span class="n">${t.n ? `${t.held}<small>/${t.n} held</small>` : '<small>none yet</small>'}</span>${t.n ? cells(t) : ''}</div>`;
  const c = calibration(runs);
  const by = Object.fromEntries(c.rows.map((r) => [r.k, r]));
  const ready = c.answered >= MIN_CALIBRATION && by.SURE.n >= FEW_POSITIONS;
  const verdict = !ready ? `${c.answered} of ${MIN_CALIBRATION} “How sure?” answers so far.`
    : by.SURE.pct >= 70 && by.UNSURE.pct != null && by.SURE.pct - by.UNSURE.pct >= 20 ? 'When you feel sure, you’re usually right.'
      : by.SURE.pct < 50 ? 'Feeling sure isn’t paying off yet. Check their best reply.' : 'Feeling sure and being right only partly line up.';
  const name = { SURE: 'Sure', FAIRLY: 'Fairly', UNSURE: 'Not sure' };
  const confRow = (r) => `<div><span>${name[r.k]}</span><span class="bar ${r.k === 'SURE' ? 'sure' : ''}"><i style="width:${r.n ? pct(r.held, r.n) : 0}%"></i></span><b>${r.n ? `${r.held}/${r.n}` : '—'}</b></div>`;
  return `<div class="pg-sec"><h2>What sticks</h2>${tip(`Positions that came back 1, 3, 7 or 21 days later.${m.pool ? ` ${m.pool} in long-term review, about every two months.` : ''}`, 'l')}${due ? `<span class="srcg coach">${due} review${due > 1 ? 's' : ''} waiting</span>` : ''}</div>
    <section class="card pg-sticks" aria-label="What sticks">${row('Same position, later', m.retention)}${row('Related new position', m.transfer)}</section>
    <section class="card pg-conf" aria-label="Held, by how sure you felt">
      <div class="ch"><h3>Held, by how sure you felt</h3>${tip(ready ? 'Few positions per answer, so treat this as a hint, not a verdict.' : `The picture appears after ${MIN_CALIBRATION} answers.`, 'r')}</div>
      <div class="sure-rows">${['SURE', 'FAIRLY', 'UNSURE'].map((k) => confRow(by[k])).join('')}</div>
      <p class="verdict">${verdict}</p></section>`;
}

/** Consistency: showing up, week by week. Never feeds a learning number. */
function consistencySection(results) {
  const c = consistency(results, 7);
  const bars = c.weeks.map((w) => {
    const state = w.target == null ? 'off' : w.met ? 'met' : w.current ? 'now' : '';
    const say = w.target == null ? 'streak off' : `${w.n} of ${w.target} days${w.met ? ', done' : ''}`;
    return `<div class="${state}"><i style="--p:${w.target ? Math.min(100, (w.n / w.target) * 100) : 0}%" title="${say}"></i><span>${w.current ? 'This week' : shortDate(w.start)}</span></div>`;
  }).join('');
  const lead = !c.on ? 'Weekly streak off' : c.streak ? `${c.streak} week${c.streak > 1 ? 's' : ''} in a row` : 'A new streak starts this week';
  const label = c.weeks.map((w) => `${w.current ? 'this week' : shortDate(w.start)}: ${w.target == null ? 'off' : `${w.n} of ${w.target}`}`).join('; ');
  return `<div class="pg-sec"><h2>Consistency</h2>${tip('Showing up, kept apart from learning. A missed week never lowers a learning number.', 'l')}</div>
    <section class="card pg-cons" aria-label="Consistency">
      <div class="fl"><span>${ICONS.flame}</span><div><b>${lead}</b><small>${c.on ? `best ${c.longest}` : 'training days still show'}</small></div></div>
      <div class="wbars" role="img" aria-label="Training days per week. ${label}">${bars}</div>
      <div class="side">${c.on ? `<b>${c.now.n} of ${c.target} days</b><small>this week · <a href="#/settings?tab=train">Change</a></small>` : '<a href="#/settings?tab=train">Turn on</a>'}</div>
    </section>`;
}

export function mountProgress(main, ctx) {
  const results = ctx?.session?.results ?? {};
  const narrow = window.matchMedia('(max-width: 700px)');
  let mode = settings.defaultMode ?? 'STANDARD';
  let open = false;
  const render = () => {
    tipN = 0;
    const runs = firstExposures(mode, results);
    const lv = levelView(mode, results);
    const goal = goalView(results);
    main.className = 'page progress pg';
    main.innerHTML = `
      <header class="pagehead"><h1>Progress</h1>
        <div class="seg pg-modes" role="tablist" aria-label="Mode">${MODES.map((k) => `<button role="tab" data-mode="${k}" aria-selected="${k === mode}" aria-pressed="${k === mode}">${modeGlyph(k, 22)}${MODE_LABEL[k]}</button>`).join('')}</div></header>
      <section class="card pg-glance" aria-label="At a glance">${goal.pane}${summaryView(mode, runs, results, lv)}</section>
      ${calcSection(runs)}${workSection(mode)}${standSection(mode, lv, goal, narrow.matches)}${sticksSection(runs, results)}${consistencySection(results)}`;
    if (open) { main.querySelector('.pg-calc')?.classList.add('open'); main.querySelector('.pg-calc .more')?.setAttribute('aria-expanded', 'true'); }
  };
  const closeTips = (except) => main.querySelectorAll('.qt.on').forEach((t) => t !== except && t.classList.remove('on'));
  // Keep a tooltip inside the viewport and clear of the sticky app bar.
  const place = (t) => {
    const tt = t.querySelector('[role=tooltip]');
    tt.style.setProperty('--dx', '0px');
    t.classList.remove('below');
    let r = tt.getBoundingClientRect();
    if (!r.width) return;
    if (r.top < 72) { t.classList.add('below'); r = tt.getBoundingClientRect(); }
    tt.style.setProperty('--dx', `${r.left < 12 ? 12 - r.left : r.right > innerWidth - 12 ? innerWidth - 12 - r.right : 0}px`);
  };
  render();
  const onNarrow = () => render();
  const onDoc = (e) => { if (!e.target.closest?.('.qt')) closeTips(); };
  const onKey = (e) => { if (e.key === 'Escape') closeTips(); };
  narrow.addEventListener('change', onNarrow);
  document.addEventListener('click', onDoc);
  document.addEventListener('keydown', onKey);
  main.addEventListener('mouseover', (e) => { const t = e.target.closest('.qt'); if (t) place(t); });
  main.addEventListener('focusin', (e) => { const t = e.target.closest('.qt'); if (t) requestAnimationFrame(() => place(t)); });
  main.addEventListener('click', (e) => {
    const q = e.target.closest('.qt');
    if (q) { closeTips(q); q.classList.toggle('on'); place(q); return; }
    const t = e.target.closest('[data-mode]');
    if (t) { mode = t.dataset.mode; render(); return; }
    const mo = e.target.closest('.pg-calc .more');
    if (mo) { open = !open; mo.closest('.card').classList.toggle('open', open); mo.setAttribute('aria-expanded', String(open)); return; }
    const d = e.target.closest('.pg-drill');
    if (d) { try { localStorage.setItem(DRILL_KEY, d.dataset.drill); } catch { /* storage unavailable */ } ctx?.navigate?.('#/drills'); return; }
    const y = e.target.closest('.dif-yes');
    if (y) { saveSettings({ difficulty: y.dataset.to }); render(); }
    if (e.target.closest('.dif-no')) { snoozeDifficulty(mode); render(); }
  });
  return () => {
    narrow.removeEventListener('change', onNarrow);
    document.removeEventListener('click', onDoc);
    document.removeEventListener('keydown', onKey);
  };
}
