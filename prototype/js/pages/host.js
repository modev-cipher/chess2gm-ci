// Hosts the Lit Board screens that v3 kept (Games, Settings, Summary, first run) inside the v3 app bar.
// They were written for the hash router, so their #/… links and session calls are mapped to pages here.
import { appBar, bindBar } from '../ui/common.js';
import { installGlossary } from '../glossary.js';
import { SESSION_PLAN } from '../fixtures/positions.js';

const RESULTS_KEY = 'c2gm-v3-results';
const PLAN_KEY = 'c2gm-v3-plan';
const PAGES = ['today', 'session', 'summary', 'start', 'drills', 'games', 'progress', 'settings'];

export const pageFor = (hash) => {
  const [route, query] = hash.replace(/^#\/?/, '').split('?');
  return `${PAGES.includes(route) ? route : 'today'}.html${query ? `?${query}` : ''}`;
};

export function host(mount, { nav = '', bare = false, bodyClass = 'chrome' } = {}) {
  installGlossary();
  document.body.className = bodyClass;
  const tab = new URLSearchParams(location.search).get('tab');
  if (tab) history.replaceState(null, '', `${location.pathname}#/settings?tab=${tab}`);
  document.addEventListener('click', (e) => {
    const a = e.target.closest('a[href^="#/"]');
    if (!a) return;
    e.preventDefault();
    location.href = pageFor(a.getAttribute('href'));
  });
  let results = {};
  let plan = SESSION_PLAN;
  try {
    results = JSON.parse(sessionStorage.getItem(RESULTS_KEY) || '{}');
    plan = JSON.parse(sessionStorage.getItem(PLAN_KEY) || 'null') ?? SESSION_PLAN;
  } catch { /* nothing stored yet */ }
  const session = { plan: [...plan], results, imported: [] };
  const startSession = (index = 0, mode = null, nextPlan = null) => {
    const ids = nextPlan ?? session.plan;
    const own = ids.join(',') !== SESSION_PLAN.join(',');
    location.href = `session.html?p=${index}${mode ? `&mode=${mode}` : ''}${own ? `&plan=${ids.join(',')}` : ''}`;
  };
  const app = document.getElementById('app');
  if (!bare) { app.insertAdjacentHTML('beforeend', appBar(nav)); bindBar(app); }
  const main = document.createElement('main');
  main.id = 'main';
  main.tabIndex = -1;
  app.append(main);
  mount(main, { session, startSession, navigate: (to) => { location.href = pageFor(to); } });
}
