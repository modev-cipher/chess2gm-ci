// v3 study helpers: theme, per-browser study preferences, the app bar and toasts.
import { I, MARK } from './glyphs.js';
import { settings, saveSettings, applySettings } from '../util.js';

/** One settings store for the whole prototype; `prefs` is the same object under the name the pages use. */
export const prefs = settings;
export const setPref = saveSettings;
export const applyTheme = applySettings;
export function toggleTheme() {
  saveSettings({ theme: document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark' });
}

const LINKS = [['today', 'Today', 'today.html'], ['drills', 'Drills', 'drills.html'], ['games', 'Games', 'games.html'], ['progress', 'Progress', 'progress.html']];
export function appBar(current) {
  return `<header class="bar">
    <a class="wordmark" href="today.html">${MARK}<span>chess<b>2</b>gm</span></a>
    <nav class="nav" aria-label="Main">${LINKS.map(([k, label, href]) => `<a href="${href}"${k === current ? ' aria-current="page"' : ''}>${label}</a>`).join('')}</nav>
    <div class="bar-end">
      <button class="iconbtn" data-act="theme" aria-label="Switch light or dark theme">${document.documentElement.dataset.theme === 'dark' ? I.sun : I.moon}</button>
      <a class="iconbtn" href="settings.html" aria-label="Settings"${current === 'settings' ? ' aria-current="page"' : ''}>${I.gear}</a>
    </div>
  </header>`;
}
export function bindBar(root = document) {
  root.querySelector('[data-act="theme"]')?.addEventListener('click', (e) => {
    toggleTheme();
    e.currentTarget.innerHTML = document.documentElement.dataset.theme === 'dark' ? I.sun : I.moon;
  });
}

let toastTimer;
export function toast(msg) {
  document.querySelector('.toast')?.remove();
  const t = document.createElement('div');
  t.className = 'toast'; t.setAttribute('role', 'status'); t.textContent = msg;
  document.body.append(t);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.remove(), 2600);
}

export const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
export const pct = (a, b) => (b ? Math.round((a / b) * 100) : 0);
export const fmtTime = (ms) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };

applySettings();
