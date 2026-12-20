// v3 Drills: every format one click away, with the system's recommendation on top. The recommendation comes
// from recurring patterns in verified receipts; the player can always pick something else.
import { MODE_LABEL } from '../learning.js';
import { settings } from '../util.js';
import { I } from '../ui/glyphs.js';
import { appBar, bindBar, esc } from '../ui/common.js';
import { recurring, MIN_PATTERN } from '../ui/diagnosis.js';
import { DRILLS, GROUPS, drillById, drillArt } from '../ui/drill-kinds.js';

const RESULTS_KEY = 'c2gm-v3-results';
const MODE_ABOUT = { GUIDED: 'Moves checked; destinations and your last moves drawn.', STANDARD: 'Moves checked; each move flashes once.', STRICT_OTB: 'Nothing checked or drawn until you submit.' };
const qs = new URLSearchParams(location.search);
const base = settings.defaultMode in MODE_LABEL ? settings.defaultMode : 'STANDARD';
const picked = drillById(qs.get('drill'));
const chosen = {};
if (picked && MODE_LABEL[qs.get('mode')]) chosen[picked.id] = qs.get('mode');
let results = {};
try { results = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}'); } catch { /* none yet */ }

const modeOf = (d) => chosen[d.id] ?? base;
const blocked = (d, m) => (d.excludes ?? []).includes(m);
const startHref = (d) => `session.html?drill=${d.id}&p=0&mode=${modeOf(d)}${d.timed ? '&timed' : ''}`;

function track(d) {
  const runs = Object.values(results).filter((r) => r.drill === d.id);
  if (!runs.length) return 'No runs yet';
  return `${runs.length} position${runs.length === 1 ? '' : 's'} finished this visit`;
}

function goRow(d, primary = false) {
  const m = modeOf(d);
  const off = blocked(d, m);
  return `<div class="dr-go">
      <button class="chip dr-mode" data-drill="${d.id}" aria-haspopup="menu" aria-expanded="false" aria-label="Assistance mode for ${esc(d.title)}: ${off ? 'choose one' : MODE_LABEL[m]}">${off ? 'Choose a mode' : MODE_LABEL[m]}<span aria-hidden="true">▾</span></button>
      ${off ? `<button class="btn ${primary ? 'primary' : ''} sm" data-ask="${d.id}">Start${I.next}</button>` : `<a class="btn ${primary ? 'primary' : ''} sm" href="${startHref(d)}">Start${I.next}</a>`}
    </div>
    ${chosen[d.id] && chosen[d.id] !== base ? `<p class="dr-only">This drill only. Your default stays ${MODE_LABEL[base]}.</p>` : ''}
    ${off ? `<p class="dr-only">${esc(d.title)} isn’t available in ${MODE_LABEL[m]}. Choose a mode to start.</p>` : ''}`;
}

/** Up to two drills that train the patterns chess2gm sees most, with the counts that justify them. */
function recommendations() {
  const seen = new Set();
  return recurring(base)
    .filter((p) => p.drill && p.recent >= MIN_PATTERN)
    .filter((p) => (seen.has(p.drill) ? false : seen.add(p.drill)))
    .slice(0, 2);
}

function recCard() {
  const recs = recommendations();
  if (!recs.length) {
    const d = drillById('mixed');
    return `<section class="card dr-rec"><div class="dr-rec-in">${drillArt(d.id)}<div>
      <p class="kicker">Picked for you</p><h2 class="h3">Mixed</h2>
      <p class="muted">Nothing recurs often enough in your verified attempts to single out. Mixed keeps your training broad.</p>${goRow(d, true)}</div></div></section>`;
  }
  return `<section class="card dr-rec" aria-labelledby="rec-h">
    <p class="kicker" id="rec-h">Picked for you · from your verified ${MODE_LABEL[base]} attempts</p>
    <div class="dr-rec-list">${recs.map((p) => {
      const d = drillById(p.drill);
      return `<div class="dr-rec-in">${drillArt(d.id)}<div>
        <h2 class="h3">${esc(d.title)}</h2>
        <p><b>${esc(p.name)}</b> came up in ${p.recent} of your last ${p.nRecent} first attempts${p.nPrev ? `, against ${p.prev} in the ${p.nPrev} before` : ''}.</p>
        <p class="muted small">${esc(p.what)} Your daily sessions already mix in positions for it, without labels.</p>
        ${goRow(d, true)}</div></div>`;
    }).join('')}</div>
    <p class="small muted dr-rec-foot">These counts come from receipts, never from how you rated yourself. Any drill below is yours to pick instead.</p>
  </section>`;
}

function drillRow(d) {
  return `<article class="dr${picked?.id === d.id ? ' picked' : ''}" id="d-${d.id}" aria-labelledby="t-${d.id}">
    ${drillArt(d.id)}
    <div class="dr-body">
      <h3 class="h3" id="t-${d.id}">${esc(d.title)}${d.assisted ? ' <span class="chip coach dr-assist">Assisted</span>' : ''}</h3>
      <p class="dr-line">${esc(d.line)}</p>
      <p class="dr-meta small muted"><span>${esc(d.time)}</span><span>You submit: ${esc(d.submit)}</span><span>${track(d)}</span></p>
    </div>
    <div class="dr-end">${goRow(d)}</div>
  </article>`;
}

const app = document.getElementById('app');
function render() {
  app.innerHTML = `${appBar('drills')}
  <main class="page drills">
    <div class="page-head"><div><h1 class="h1">Drills</h1><p class="lede" style="margin-top:8px">One format at a time, on the same board with the same order of feedback: your attempt, a self-check, then help only if you ask.</p></div></div>
    ${recCard()}
    ${GROUPS.map((g) => `<section class="section dr-group"><h2 class="h2">${g}</h2><div class="card dr-list">${DRILLS.filter((d) => d.group === g).map(drillRow).join('')}</div></section>`).join('')}
    <p class="small muted" style="margin-top:32px">Drills start in your default mode, ${MODE_LABEL[base]}. Changing the mode on a drill applies to that drill only. A drill’s mode stays fixed once a position starts.</p>
  </main>`;
  bindBar(app);
}

let menu = null;
function closeMenu() {
  if (!menu) return;
  menu.anchor.setAttribute('aria-expanded', 'false');
  menu.el.remove();
  menu = null;
}
function openMenu(anchor, d, asking) {
  closeMenu();
  const r = anchor.getBoundingClientRect();
  const el = document.createElement('div');
  el.className = 'menu';
  el.setAttribute('role', 'menu');
  el.style.top = `${r.bottom + scrollY + 8}px`;
  el.style.left = `${Math.max(8, Math.min(r.left + scrollX, innerWidth - 300))}px`;
  el.innerHTML = `<p class="small muted" style="padding:6px 12px 2px">${asking ? `Choose a mode for ${esc(d.title)}.` : `Mode for ${esc(d.title)} only.`}</p>
    ${Object.entries(MODE_LABEL).map(([k, l]) => `<button role="menuitemradio" aria-checked="${!blocked(d, k) && modeOf(d) === k}" data-mode="${k}" ${blocked(d, k) ? 'aria-disabled="true" disabled' : ''}><b>${l}</b><span>${blocked(d, k) ? 'Not in this drill' : MODE_ABOUT[k]}</span></button>`).join('')}`;
  document.body.append(el);
  anchor.setAttribute('aria-expanded', 'true');
  menu = { el, anchor, d };
  (el.querySelector('[aria-checked="true"]') ?? el.querySelector('button:not([disabled])')).focus();
  el.addEventListener('click', (e) => {
    const b = e.target.closest('[data-mode]');
    if (!b || b.disabled) return;
    chosen[d.id] = b.dataset.mode;
    closeMenu();
    render();
    app.querySelector(`#d-${d.id} .dr-go a, .dr-rec [href*="drill=${d.id}&"]`)?.focus();
  });
}

app.addEventListener('click', (e) => {
  const chip = e.target.closest('.dr-mode');
  const ask = e.target.closest('[data-ask]');
  if (chip || ask) {
    e.stopPropagation();
    const d = drillById((chip ?? ask).dataset.drill ?? ask.dataset.ask);
    const anchor = chip ?? ask.parentElement.querySelector('.dr-mode');
    if (menu?.anchor === anchor) closeMenu(); else openMenu(anchor, d, !!ask);
  }
});
document.addEventListener('click', (e) => { if (menu && !e.target.closest('.menu')) closeMenu(); });
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && menu) { const a = menu.anchor; closeMenu(); a.focus(); } });

render();
if (picked) {
  requestAnimationFrame(() => {
    app.querySelector(`#d-${picked.id}`)?.scrollIntoView({ block: 'center' });
    if (qs.has('ask')) openMenu(app.querySelector(`#d-${picked.id} .dr-mode`), picked, true);
  });
}
