import { term } from '../glossary.js';
import { settings } from '../util.js';
import { MODE_LABEL } from '../learning.js';
import { MIXED_PLAN } from '../fixtures/positions.js';

const GROUPS = ['Everyday', 'Situations', 'Time', 'Assisted'];
export const DRILLS = [
  { id: 'mixed', group: 'Everyday', title: 'Mixed', line: 'Quiet, equal, defensive or tactical. Some have no trick at all, like a real game.', time: '~10 min', submit: 'Your move and lines' },
  { id: 'next', group: 'Everyday', title: 'Next move', line: 'One position, one decision. No line needed.', time: '~2 min', submit: 'One move' },
  { id: 'win', group: 'Situations', title: 'Find the win', line: 'You’re told you’re winning. Prove it with a forcing line.', time: '~8 min', submit: 'A winning line' },
  { id: 'hunt', group: 'Situations', title: 'Resource hunt', line: 'It looks lost. Find the move that keeps you in the game.', time: '~8 min', submit: 'The saving move and line' },
  { id: 'convert', group: 'Situations', title: 'Clean conversion', line: 'You’re better. Win without giving counterplay.', time: '~10 min', submit: 'Your plan as a line' },
  { id: 'question', group: 'Situations', title: 'Prove your answer', line: 'A or B? Is it sound? Answer, then back it with a line.', time: '~6 min', submit: 'An answer and its line' },
  { id: 'clock', group: 'Time', title: '3 · 6 · 9', line: 'Note your best move so far at 3, 6 and 9 minutes of thinking. The clock pauses if you step away.', time: '9 min', submit: 'Three choices' },
  { id: 'block', group: 'Time', title: 'Timed block', line: 'Six positions on one running clock. Feedback waits until the end; nothing is submitted for you.', time: '~30 min', submit: 'Six answers' },
  { id: 'evalbar', group: 'Assisted', title: 'Evaluation bar', line: 'Analyse with an engine bar beside the board.', time: '~10 min', submit: 'Your move and lines', assisted: true },
];
export const DRILL_KEY = 'c2gm-drill';

const board = (x, y, s) => {
  const c = s / 4;
  let out = `<rect class="bd-f" x="${x - 2}" y="${y - 2}" width="${s + 4}" height="${s + 4}" rx="5"/>`;
  for (let r = 0; r < 4; r++) for (let f = 0; f < 4; f++) out += `<rect class="${(r + f) % 2 ? 'bd-d' : 'bd-l'}" x="${x + f * c}" y="${y + r * c}" width="${c}" height="${c}"/>`;
  return out;
};
const arrow = (x1, y1, x2, y2, cls) => {
  const a = Math.atan2(y2 - y1, x2 - x1), h = 12;
  const p = (d) => `${x2 - h * Math.cos(a + d)},${y2 - h * Math.sin(a + d)}`;
  return `<line class="${cls}" x1="${x1}" y1="${y1}" x2="${x2 - 4 * Math.cos(a)}" y2="${y2 - 4 * Math.sin(a)}"/><path class="${cls} hd" d="M${p(0.5)} L${x2},${y2} L${p(-0.5)} Z"/>`;
};
const ART = {
  mixed: () => `${board(24, 24, 72)}<circle class="veil" cx="60" cy="60" r="20"/><text class="q" x="60" y="68" text-anchor="middle">?</text>`,
  next: () => `${board(24, 24, 72)}${arrow(42, 87, 69, 42, 'ac-ln')}`,
  win: () => `${board(16, 32, 72)}<rect class="ac-f" x="66" y="16" width="40" height="26" rx="8"/><text class="tag" x="86" y="34" text-anchor="middle">+−</text>${arrow(34, 95, 52, 59, 'ac-ln')}`,
  hunt: () => `${board(16, 32, 72)}<path class="co-o" d="M86 14 l18 6 v12 c0 12 -8 19 -18 23 c-10 -4 -18 -11 -18 -23 v-12 z"/>${arrow(70, 95, 52, 77, 'co-ln')}`,
  convert: () => `<path class="ln" d="M14 100 H106"/><path class="ac-ln" d="M18 92 L38 84 L54 86 L70 66 L86 58 L98 36"/><circle class="ac-f" cx="98" cy="36" r="4"/><path class="ac-ln" d="M98 36 V14"/><path class="ac-f" d="M98 14 h16 l-5 6 l5 6 h-16 z"/>`,
  question: () => `<rect class="pill" x="18" y="22" width="84" height="26" rx="13"/><text class="pt" x="34" y="40">A</text><rect class="pill on" x="18" y="56" width="84" height="26" rx="13"/><text class="pt on" x="34" y="74">B</text><path class="ac-ln" d="M78 69 l5 5 l10 -11"/><path class="dot" d="M30 98 H92"/>`,
  clock: () => `<circle class="dial" cx="60" cy="62" r="40"/>${[3, 6, 9].map((m) => { const a = (m / 12) * 2 * Math.PI - Math.PI / 2; return `<circle class="ac-f" cx="${60 + 40 * Math.cos(a)}" cy="${62 + 40 * Math.sin(a)}" r="6"/>`; }).join('')}<path class="hand" d="M60 62 L60 34"/><path class="hand" d="M60 62 L78 72"/><circle class="ink-f" cx="60" cy="62" r="3.5"/><rect class="ink-f" x="54" y="12" width="12" height="7" rx="2"/>`,
  block: () => Array.from({ length: 6 }, (_, i) => `<rect class="${i < 2 ? 'ac-f' : i === 2 ? 'cell now' : 'cell'}" x="${16 + (i % 3) * 32}" y="${30 + Math.floor(i / 3) * 32}" width="24" height="24" rx="6"/>`).join('') + `<path class="ln" d="M16 98 H104"/><path class="ac-ln" d="M16 98 H56"/>`,
  evalbar: () => `<rect class="bar-b" x="14" y="24" width="12" height="72" rx="3"/><rect class="bar-w" x="14" y="52" width="12" height="44" rx="3"/>${board(36, 24, 72)}<path class="co-ln" d="M10 52 H30"/>`,
};
const art = (id, cls = '') => `<svg class="dr-svg ${cls}" viewBox="0 0 120 120" aria-hidden="true">${ART[id]()}</svg>`;

export function mountDrills(main, ctx) {
  let sel = 'mixed';
  let menuOpen = false, askMode = false;
  const chosen = {};
  const modeOf = (d) => chosen[d.id] ?? settings.defaultMode;
  const blocked = (d, m) => !!d.assisted && m === 'STRICT_OTB';
  try { sel = DRILLS.some((d) => d.id === localStorage.getItem(DRILL_KEY)) ? localStorage.getItem(DRILL_KEY) : sel; } catch { /* storage unavailable */ }

  const hero = () => {
    const d = DRILLS.find((x) => x.id === sel);
    return `<div class="dr-art">${art(d.id)}</div>
      <div class="dr-copy">
        <span class="chip ${d.assisted ? 'coach' : ''}">${d.assisted ? term('assisted') : d.group}</span>
        <h2 id="dr-h">${d.title}</h2>
        <p class="dr-line">${d.line}</p>
        <dl class="dr-facts">
          <div><dt>Time</dt><dd>${d.time}</dd></div>
          <div><dt>You submit</dt><dd>${d.submit}</dd></div>
          <div><dt>Counts</dt><dd>${d.assisted ? 'Kept apart' : d.id === 'mixed' ? 'Toward progress' : 'In its own track'}</dd></div>
        </dl>
        <div class="ts-cta"><button class="plunger dr-go" type="button">Start drill</button>
          <div class="dr-mode-w"><button class="dr-mode ${blocked(d, modeOf(d)) ? 'warn' : ''}" type="button" aria-expanded="${menuOpen}" aria-controls="dr-menu">${MODE_LABEL[modeOf(d)]} mode<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M3 4.5l3 3 3-3"/></svg></button>
            <div class="dr-menu" id="dr-menu" role="group" aria-label="Assistance mode for this drill" ${menuOpen ? '' : 'hidden'}>${Object.entries(MODE_LABEL).map(([k, l]) => `<button type="button" data-mode="${k}" aria-pressed="${modeOf(d) === k}" ${blocked(d, k) ? 'disabled' : ''}>${l}${blocked(d, k) ? '<small>Not in this drill</small>' : ''}</button>`).join('')}</div></div></div>
        ${modeOf(d) !== settings.defaultMode ? `<p class="dr-only">This drill only. Your default stays ${MODE_LABEL[settings.defaultMode]}.</p>` : ''}
        ${askMode && blocked(d, modeOf(d)) ? '<p class="dr-ask" role="alert">Strict OTB never shows engine help, so it isn’t available here. Choose Guided or Standard to start.</p>' : ''}
      </div>`;
  };
  const render = () => {
    main.className = 'page drills';
    main.innerHTML = `
      <header class="pr-top"><div><h1>Drills</h1><p class="pr-sub">One format at a time. Same workbench, same feedback order.</p></div></header>
      <div class="dr-grid">
        <section class="tc dr-hero" aria-labelledby="dr-h" aria-live="polite">${hero()}</section>
        <nav class="tc dr-pick" aria-label="Drill formats">${GROUPS.map((g) => `
          <div class="dr-grp"><h3>${g}</h3><ul>${DRILLS.filter((d) => d.group === g).map((d) => `
            <li><button class="dr-item ${d.id === sel ? 'on' : ''}" type="button" data-drill="${d.id}" aria-pressed="${d.id === sel}">${art(d.id, 'sm')}<span>${d.title}</span><small class="mono">${d.time}</small></button></li>`).join('')}</ul></div>`).join('')}
        </nav>
      </div>`;
  };
  render();
  main.addEventListener('click', (e) => {
    const it = e.target.closest('[data-drill]');
    if (it) {
      sel = it.dataset.drill;
      menuOpen = false; askMode = false;
      try { localStorage.setItem(DRILL_KEY, sel); } catch { /* storage unavailable */ }
      main.querySelectorAll('.dr-item').forEach((b) => { const on = b.dataset.drill === sel; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on); });
      main.querySelector('.dr-hero').innerHTML = hero();
      if (window.matchMedia('(max-width: 900px)').matches) main.querySelector('.dr-hero').scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
    const heroEl = main.querySelector('.dr-hero');
    const redraw = (focus) => { heroEl.innerHTML = hero(); if (focus) heroEl.querySelector(focus)?.focus(); };
    if (e.target.closest('.dr-mode')) { menuOpen = !menuOpen; redraw('.dr-mode'); return; }
    const pick = e.target.closest('.dr-menu [data-mode]');
    if (pick) { chosen[sel] = pick.dataset.mode; menuOpen = false; askMode = false; redraw('.dr-go'); return; }
    if (e.target.closest('.dr-go')) {
      const d = DRILLS.find((x) => x.id === sel);
      if (blocked(d, modeOf(d))) { askMode = true; menuOpen = true; redraw('.dr-menu button:not([disabled])'); return; }
      if (d.id === 'mixed') {
        const next = MIXED_PLAN.findIndex((id) => !ctx.session.results[id]);
        ctx.startSession(Math.max(0, next), modeOf(d), [...MIXED_PLAN]);
        return;
      }
      ctx.startSession(ctx.session.index ?? 0, modeOf(d));
    }
  });
  main.addEventListener('keydown', (e) => { if (e.key === 'Escape' && menuOpen) { menuOpen = false; main.querySelector('.dr-hero').innerHTML = hero(); main.querySelector('.dr-mode')?.focus(); } });
}
