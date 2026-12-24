import { applySettings, settings, $, h, MARK_SVG, ICONS } from './util.js';
import { SESSION_PLAN } from './fixtures/positions.js';
import { mountWorkbench } from './screens/workbench.js';
import { mountToday } from './screens/today.js';
import { mountSummary } from './screens/summary.js';
import { mountSettings } from './screens/settings.js';
import { mountProgress } from './screens/progress.js';
import { mountGames } from './screens/games.js';
import { mountDrills } from './screens/drills.js';
import { mountFirstRun } from './screens/firstrun.js';
import { installGlossary } from './glossary.js';

applySettings();
installGlossary();

/** Session store (in memory; the production app persists attempts server-side). */
export const session = {
  plan: [...SESSION_PLAN],
  index: 0,
  startedAt: null,
  runs: {},       // positionId -> run
  results: {},    // positionId -> { outcome, attempt1Fault, attempts, highestTier, mode }
  status: 'idle', // idle | active | finished
  mode: null,     // drill-only mode; null uses settings.defaultMode
  daily: null,    // the daily plan's place, set aside while a drill uses its own plan
};
function restoreDaily() {
  if (!session.daily) return;
  Object.assign(session, session.daily, { daily: null, mode: null });
}
export function startSession(fromIndex = 0, mode = null, plan = null) {
  if (plan) {
    session.daily ??= { plan: session.plan, index: session.index, status: session.status };
    session.plan = plan;
  } else restoreDaily();
  session.index = fromIndex;
  session.mode = mode;
  session.startedAt ??= Date.now();
  session.breakAt ??= Date.now();
  session.status = 'active';
  location.hash = '#/session';
}

const ROUTES = {
  today: { mount: mountToday, nav: 'today', title: 'Today' },
  session: { mount: mountWorkbench, table: true, title: 'Training' },
  summary: { mount: mountSummary, nav: 'today', title: 'Session summary' },
  start: { mount: mountFirstRun, bare: true, title: 'Welcome' },
  drills: { mount: mountDrills, nav: 'drills', title: 'Drills' },
  games: { mount: mountGames, nav: 'games', title: 'Your games' },
  progress: { mount: mountProgress, nav: 'progress', title: 'Progress' },
  settings: { mount: mountSettings, nav: 'settings', title: 'Settings' },
};

let unmount = null;
function route() {
  const key = (location.hash.replace(/^#\/?/, '').split('?')[0] || 'today');
  const r = ROUTES[key] ?? ROUTES.today;
  if (key !== 'session' && key !== 'summary') restoreDaily();
  // #/session?p=N opens position N directly (used by the dev controls and on reload).
  const raw = new URLSearchParams(location.hash.split('?')[1] ?? '').get('p');
  const p = raw === null || raw === '' ? NaN : Number(raw);
  if (key === 'session' && Number.isInteger(p) && p >= 0 && p < session.plan.length) session.index = p;
  unmount?.();
  unmount = null;
  const app = $('#app');
  app.innerHTML = '';
  document.body.className = r.table ? 'lamp table' : r.bare ? 'lamp bare' : 'chrome';
  document.title = `${r.title} · chess2gm`;
  if (!r.table && !r.bare) app.append(appbar(r.nav));
  const main = h('<main id="main" tabindex="-1"></main>');
  app.append(main);
  unmount = r.mount(main, { session, startSession, navigate: (to) => (location.hash = to) }) ?? null;
  window.scrollTo(0, 0);
  if (!r.table) main.focus({ preventScroll: true });
}

function appbar(current) {
  const link = (k, label) => `<a href="#/${k}" ${current === k ? 'aria-current="page"' : ''}>${label}</a>`;
  return h(`<header class="appbar">
    <a class="wordmark" href="#/today" aria-label="chess2gm home">${MARK_SVG}<span>chess<b>2</b>gm</span></a>
    <nav class="nav" aria-label="Primary">${link('today', 'Today')}${link('drills', 'Drills')}${link('games', 'Games')}${link('progress', 'Progress')}</nav>
    <div class="end"><a class="iconbtn" href="#/settings" aria-label="Settings" ${current === 'settings' ? 'aria-current="page"' : ''}>${ICONS.gear}</a></div>
  </header>`);
}

window.addEventListener('hashchange', route);
route();

// Debug handle for reviewers (payload inspection).
window.__c2gm = { session, settings };
