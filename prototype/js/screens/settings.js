import { settings, saveSettings, miniBoard, DEFAULT_SETTINGS } from '../util.js';
import { POSITIONS } from '../fixtures/positions.js';
import { MODE_LABEL, PLATFORMS, TIME_CONTROLS, TITLES, DIFFICULTY, goalStatus, setWeeklyTarget, targetFor, weekStart, TODAY as LTODAY } from '../learning.js';
import { PROFILE } from '../fixtures/history.js';

const TABS = [
  { id: 'board', label: 'Board & pieces', sub: 'Applies everywhere, including mid-session.' },
  { id: 'move', label: 'Moving pieces', sub: 'Pieces never move while you analyse. This is how you tell chess2gm a move.' },
  { id: 'train', label: 'Training', sub: 'Defaults for Today. You can still change mode before each session.' },
  { id: 'comfort', label: 'Comfort', sub: 'Nothing here is needed to finish a position.' },
];
const BOARD_TYPES = [['flat', 'Flat'], ['wood', 'Wood'], ['ebony', 'Dark wood']];
const COLOURS = [['walnut', 'Walnut'], ['diagram', 'Diagram'], ['slate', 'Slate'], ['green', 'Green']];
const SETS = [['hall', 'Hall', 'Fine Staunton lines'], ['club', 'Club', 'Chunky, soft shading'], ['book', 'Book', 'Printed diagram style']];
const KEY = 'c2gm-set-tab';
const GOAL_KINDS = [['none', 'No goal'], ['online', 'Online rating'], ['fide', 'FIDE rating'], ['title', 'Title'], ['training', 'Training goal']];
const GOAL_DEFAULT = {
  online: { kind: 'online', platform: 'lichess', tc: 'rapid', target: 1800 },
  fide: { kind: 'fide', current: null, start: null, target: 2000 },
  title: { kind: 'title', title: 'FM', current: null, start: null },
  training: { kind: 'training', mode: 'STRICT_OTB', target: 70 },
};

const sq = (x, y, s, l) => `<rect class="${l ? 'v-l' : 'v-d'}" x="${x}" y="${y}" width="${s}" height="${s}"/>`;
const corner = (frame) => {
  let o = frame ? '<rect class="v-fr" x="0" y="0" width="96" height="72" rx="6"/>' : '';
  const ox = frame ? 18 : 8, oy = frame ? 4 : 8, s = 20;
  for (let r = 0; r < 3; r++) for (let f = 0; f < 4; f++) o += sq(ox + f * s, oy + r * s, s, (r + f) % 2 === 0);
  return o;
};
const VIS = {
  coords: {
    frame: () => `${corner(true)}<text class="v-co" x="9" y="58">1</text><text class="v-co" x="9" y="38">2</text><text class="v-co" x="28" y="70">a</text><text class="v-co" x="48" y="70">b</text>`,
    inside: () => `${corner(false)}<text class="v-in l" x="11" y="65">a</text><text class="v-in d" x="31" y="65">b</text><text class="v-in d" x="11" y="38">2</text>`,
    none: () => corner(false),
  },
  input: {
    both: () => `${corner(false)}<circle class="v-pc" cx="18" cy="58" r="6"/><path class="v-ln" d="M18 58 Q40 30 58 20"/><circle class="v-ring" cx="58" cy="18" r="8"/>`,
    click: () => `${corner(false)}<circle class="v-ring" cx="18" cy="58" r="8"/><text class="v-n" x="18" y="62">1</text><circle class="v-ring" cx="58" cy="18" r="8"/><text class="v-n" x="58" y="22">2</text>`,
    drag: () => `${corner(false)}<circle class="v-pc ghost" cx="18" cy="58" r="6"/><path class="v-ln" d="M18 58 Q40 30 58 20"/><circle class="v-pc" cx="58" cy="18" r="7"/>`,
  },
  mode: {
    GUIDED: () => `${corner(false)}<circle class="v-pc" cx="18" cy="38" r="6"/><circle class="v-dot" cx="38" cy="38" r="3"/><circle class="v-dot" cx="58" cy="38" r="3"/><circle class="v-dot" cx="38" cy="18" r="3"/><circle class="v-dot" cx="38" cy="58" r="3"/>`,
    STANDARD: () => `${corner(false)}<circle class="v-pc" cx="18" cy="38" r="6"/><circle class="v-ring" cx="58" cy="38" r="8"/>`,
    STRICT_OTB: () => `<rect class="v-field" x="6" y="18" width="84" height="36" rx="8"/><text class="v-txt" x="18" y="42">Nb1–c3</text><rect class="v-caret" x="74" y="27" width="2" height="18"/>`,
  },
};
const vis = (group, key) => `<svg class="v-art" viewBox="0 0 96 72" aria-hidden="true">${VIS[group][key]()}</svg>`;

const ICON = {
  motion: '<path d="M6 34 C18 34 18 14 30 14 S42 34 54 34"/><circle cx="54" cy="34" r="4" class="f"/>',
  eye: '<path d="M6 24 Q30 2 54 24 Q30 46 6 24Z"/><circle cx="30" cy="24" r="7"/><circle cx="30" cy="24" r="2.6" class="f"/>',
  sound: '<path d="M10 18h8l10-8v28l-10-8h-8z" class="f"/><path d="M36 16 q6 8 0 16M42 10 q12 14 0 28"/>',
  haptic: '<rect x="20" y="6" width="20" height="36" rx="4"/><path d="M12 16v16M48 16v16M6 20v8M54 20v8"/>',
  target: '<circle cx="30" cy="24" r="18"/><circle cx="30" cy="24" r="10"/><circle cx="30" cy="24" r="3" class="f"/>',
  streak: '<circle cx="8" cy="24" r="4" class="f"/><circle cx="20" cy="24" r="4" class="f"/><circle cx="32" cy="24" r="4"/><circle cx="44" cy="24" r="4" class="f"/><circle cx="56" cy="24" r="4"/><path d="M4 38h56"/>',
  tap: '<rect x="8" y="8" width="18" height="18" class="f"/><rect x="34" y="22" width="18" height="18" rx="3"/><path d="M43 31h.1" stroke-width="5"/>',
};
const icon = (k) => `<svg class="v-ico" viewBox="0 0 60 48" aria-hidden="true">${ICON[k]}</svg>`;

export function mountSettings(main) {
  const fromHash = new URLSearchParams(location.hash.split('?')[1] ?? '').get('tab');
  let tab = TABS.some((t) => t.id === fromHash) ? fromHash : 'board';
  if (!fromHash) try { const s = localStorage.getItem(KEY); if (TABS.some((t) => t.id === s)) tab = s; } catch { /* storage unavailable */ }

  const pressed = (k, v) => String(settings[k]) === String(v);
  const tile = (k, v, label, art, sub = '') => `<button class="vt" type="button" data-k="${k}" data-v="${v}" aria-pressed="${pressed(k, v)}">${art}<span class="vt-l">${label}${sub ? `<small>${sub}</small>` : ''}</span></button>`;
  const tog = (key, label) => `<button class="toggle" type="button" role="switch" data-t="${key}" aria-checked="${!!settings[key]}" aria-label="${label}"></button>`;
  const row = (title, sub, ctl, ico = '') => `<div class="set-row">${ico}<div class="set-txt"><b>${title}</b>${sub ? `<small>${sub}</small>` : ''}</div><div class="set-ctl">${ctl}</div></div>`;

  const previewBoard = () => {
    const files = 'abcdefgh', fen = POSITIONS.opera.fen;
    const co = settings.coords;
    return `<figure class="sp" data-coords="${co}">
      <div class="sp-frame">${co === 'frame' ? `<span class="sp-ranks mono">${[8, 7, 6, 5, 4, 3, 2, 1].map((n) => `<i>${n}</i>`).join('')}</span>` : ''}
        <div class="sp-b">${miniBoard(fen, { label: 'Preview of your board and pieces' })}${co === 'inside' ? `<span class="sp-in mono">${[...files].map((f, i) => `<i class="${i % 2 ? 'l' : 'd'}" style="left:${i * 12.5}%">${f}</i>`).join('')}${[1, 2, 3, 4, 5, 6, 7, 8].map((n) => `<i class="r ${n % 2 ? 'l' : 'd'}" style="top:${(8 - n) * 12.5}%">${n}</i>`).join('')}</span>` : ''}</div>
        ${co === 'frame' ? `<span class="sp-files mono">${[...files].map((f) => `<i>${f}</i>`).join('')}</span>` : ''}</div>
      <figcaption class="mono">${settings.notation === 'figurine' ? `12.<img class="sp-fig" src="assets/pieces/${settings.pieces}/wN.svg" alt="knight">f3` : '12.Nf3'} · ${BOARD_TYPES.find((b) => b[0] === settings.boardType)?.[1]}${settings.boardType === 'flat' ? ` ${COLOURS.find((c) => c[0] === settings.board)?.[1].toLowerCase()}` : ''} · ${SETS.find((s) => s[0] === settings.pieces)?.[1]} pieces</figcaption>
    </figure>`;
  };
  const fen = POSITIONS.opera.fen;
  const panels = {
    board: () => `<div class="set-split"><div>
      ${row('Board', 'Wood boards are textured like a real set.', `<div class="vts">${BOARD_TYPES.map(([v, l]) => `<button class="vt bt" type="button" data-k="boardType" data-v="${v}" aria-pressed="${pressed('boardType', v)}"><span class="bt-b" data-bt="${v}" data-swatch="${settings.board}">${miniBoard(fen)}</span><span class="vt-l">${l}</span></button>`).join('')}</div>`)}
      ${row('Flat colours', settings.boardType === 'flat' ? '' : 'Picking one switches to the flat board.', `<div class="sw-row">${COLOURS.map(([v, l]) => `<button class="sw" type="button" data-k="board" data-v="${v}" data-flat aria-pressed="${settings.boardType === 'flat' && pressed('board', v)}" data-swatch="${v}"><i></i><i></i>${l}</button>`).join('')}</div>`)}
      ${row('Pieces', 'All drawn for chess2gm.', `<div class="vts">${SETS.map(([v, l, d]) => `<button class="vt ps" type="button" data-k="pieces" data-v="${v}" aria-pressed="${pressed('pieces', v)}"><span class="ps-strip">${['wK', 'bQ', 'wN', 'bB', 'wR', 'bP'].map((p) => `<i><img src="assets/pieces/${v}/${p}.svg" alt=""></i>`).join('')}</span><span class="vt-l">${l}<small>${d}</small></span></button>`).join('')}</div>`)}
      ${row('Coordinates', '', `<div class="vts">${tile('coords', 'frame', 'On the frame', vis('coords', 'frame'))}${tile('coords', 'inside', 'Inside', vis('coords', 'inside'))}${tile('coords', 'none', 'Off', vis('coords', 'none'))}</div>`)}
      ${row('Notation', '', `<div class="vts">${tile('notation', 'figurine', 'Figurines', `<span class="nt mono">2.<img src="assets/pieces/${settings.pieces}/wN.svg" alt="">f3</span>`)}${tile('notation', 'letters', 'Letters', '<span class="nt mono">2.Nf3</span>')}</div>`)}
      </div><aside class="set-prev" aria-label="Preview">${previewBoard()}</aside></div>`,
    move: () => `
      ${row('Move input', 'Strict OTB always asks for both squares.', `<div class="vts">${tile('input', 'both', 'Drag or click', vis('input', 'both'))}${tile('input', 'click', 'Click squares', vis('input', 'click'))}${tile('input', 'drag', 'Drag pieces', vis('input', 'drag'))}</div>`)}
      ${row('Tap an empty square', 'Guided and Standard: if only one piece can go there, it’s recorded straight away.', tog('destFirst', 'Tap an empty square'), icon('tap'))}`,
    train: () => {
      const n = settings.sessionSize;
      const g = settings.goal;
      const gopt = (k, v, l, on) => `<button class="opt" type="button" data-g="${k}" data-v="${v}" aria-pressed="${on}">${l}</button>`;
      const num = (k, label, v, min, max) => `<label class="set-num"><span>${label}</span><input type="number" inputmode="numeric" data-gn="${k}" min="${min}" max="${max}" value="${v ?? ''}"></label>`;
      const st = goalStatus(g);
      const detail = !g ? '' : g.kind === 'online' ? `
          <div class="opts">${Object.entries(PLATFORMS).map(([k, l]) => gopt('platform', k, l, g.platform === k)).join('')}</div>
          <div class="opts">${Object.entries(TIME_CONTROLS).map(([k, l]) => gopt('tc', k, `${l}${PROFILE[g.platform]?.ratings[k] ? ` <small class="mono">${PROFILE[g.platform].ratings[k].now}</small>` : ''}`, g.tc === k)).join('')}</div>
          ${num('target', 'Target rating', g.target, 400, 3400)}`
        : g.kind === 'fide' ? `${num('current', 'Your FIDE rating now', g.current, 1000, 2900)}${num('target', 'Target rating', g.target, 1000, 2900)}`
        : g.kind === 'title' ? `<div class="opts">${Object.keys(TITLES).map((t) => gopt('title', t, t, g.title === t)).join('')}</div>${num('current', 'Your FIDE rating now', g.current, 1000, 2900)}`
        : `<div class="opts">${Object.entries(MODE_LABEL).map(([k, l]) => gopt('mode', k, l, g.mode === k)).join('')}</div>${num('target', 'First attempts held, %', g.target, 30, 95)}`;
      return `
      ${row('Default mode', 'How much the board helps while you calculate.', `<div class="vts">${tile('defaultMode', 'GUIDED', MODE_LABEL.GUIDED, vis('mode', 'GUIDED'), 'Legal moves shown')}${tile('defaultMode', 'STANDARD', MODE_LABEL.STANDARD, vis('mode', 'STANDARD'), 'Legal check, brief trace')}${tile('defaultMode', 'STRICT_OTB', MODE_LABEL.STRICT_OTB, vis('mode', 'STRICT_OTB'), 'Like a scoresheet')}</div>`)}
      ${row('Session length', 'About 10 minutes per position.', `<div class="len">${[3, 4, 6].map((v) => `<button class="len-o" type="button" data-k="sessionSize" data-v="${v}" aria-pressed="${n === v}"><span class="len-b">${Array.from({ length: v }, () => '<i></i>').join('')}</span><span class="vt-l">${v} positions<small class="mono">~${v * 10} min</small></span></button>`).join('')}</div>`)}
      ${row('Weekly streak', 'Days with at least one finished position, in any mode. Kept apart from your learning progress. A change applies from this week; past weeks keep the target they had.', `<div class="opts">${[null, 1, 2, 3, 4, 5, 6, 7].map((v) => `<button class="opt" type="button" data-wt="${v ?? 'off'}" aria-pressed="${targetFor(weekStart(LTODAY)) === v}">${v == null ? 'Off' : `${v} day${v > 1 ? 's' : ''}`}</button>`).join('')}</div>`, icon('streak'))}
      ${row('Goal', 'Optional. Tracked on Progress. chess2gm can’t promise a rating or title.', `<div class="set-goal"><div class="opts">${GOAL_KINDS.map(([k, l]) => gopt('kind', k, l, (g?.kind ?? 'none') === k)).join('')}</div>${detail}${st ? `<p class="set-goal-s">${st.source}</p>` : ''}</div>`)}
      ${g ? row('Let my goal shape daily positions', 'Adds a provisional weighting inside the usual mix of needs, reviews and broad practice. Today says when it’s in use; it never names a position’s type.', tog('goalWeighting', 'Let my goal shape daily positions'), icon('target')) : ''}
      ${row('Position difficulty', 'Relative to your estimated level. chess2gm may suggest a change after enough positions; it never changes this by itself.', `<div class="opts">${Object.entries(DIFFICULTY).map(([k, l]) => `<button class="opt" type="button" data-k="difficulty" data-v="${k}" aria-pressed="${(settings.difficulty ?? 'matched') === k}">${l}</button>`).join('')}</div>`)}`;
    },
    comfort: () => `
      ${row('Theme', 'System follows your device.', `<div class="vts">${[['system', 'System'], ['dark', 'Night'], ['light', 'Day']].map(([v, l]) => tile('theme', v, l, `<span class="th th-${v}" aria-hidden="true"><i></i><i></i><i></i></span>`)).join('')}</div>`)}
      ${row('Motion', 'Traces and sheet slides. System follows “reduce motion”.', `<div class="seg-o">${['system', 'off'].map((v) => `<button class="opt" type="button" data-k="motion" data-v="${v}" aria-pressed="${pressed('motion', v)}">${v === 'system' ? 'System' : 'Off'}</button>`).join('')}</div>`, icon('motion'))}
      ${row('Eye breaks', 'After 20 minutes at the board, a reminder between positions to look 20 feet away for 20 seconds. Never during a calculation.', tog('eyeBreaks', 'Eye breaks'), icon('eye'))}
      ${settings.eyeBreaks ? `<div class="eb" aria-hidden="true"><div class="eb-in"><span class="eb-w" style="flex:2"><i></i><i></i><small class="mono">20 min</small></span><span class="eb-b mono">look away · 20 s</span><span class="eb-w" style="flex:1"><i></i></span></div></div>` : ''}
      ${row('Sounds', 'A soft tick when a move is recorded. Never right or wrong.', tog('sound', 'Sounds'), icon('sound'))}
      ${row('Haptics', 'Mobile app only.', tog('haptics', 'Haptics'), icon('haptic'))}
      <div class="set-reset"><button class="btn sm reset" type="button">Restore defaults</button></div>`,
  };

  const render = () => {
    const t = TABS.find((x) => x.id === tab);
    main.className = 'page settings';
    main.innerHTML = `
      <header class="pr-top"><div><h1>Settings</h1></div></header>
      <div class="set-grid">
        <div class="set-nav" role="tablist" aria-label="Settings" aria-orientation="vertical">${TABS.map((x) => `<button type="button" role="tab" id="tab-${x.id}" aria-controls="panel" aria-selected="${x.id === tab}" tabindex="${x.id === tab ? 0 : -1}" data-tab="${x.id}">${x.label}</button>`).join('')}</div>
        <section class="set-panel" id="panel" role="tabpanel" aria-labelledby="tab-${t.id}" data-tab="${t.id}">
          <header class="set-head"><h2>${t.label}</h2><p>${t.sub}</p></header>
          ${panels[t.id]()}
        </section>
      </div>`;
  };
  const go = (id, focus) => {
    tab = id;
    try { localStorage.setItem(KEY, id); } catch { /* storage unavailable */ }
    history.replaceState(null, '', `#/settings?tab=${id}`);
    render();
    if (focus) main.querySelector(`#tab-${id}`).focus();
  };
  const keepFocus = (sel) => { render(); main.querySelector(sel)?.focus(); };

  settings.input ??= 'both';
  settings.destFirst ??= true;
  render();
  main.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    if (b.dataset.tab) { go(b.dataset.tab, false); return; }
    if (b.dataset.k) {
      const v = b.dataset.v;
      saveSettings({ [b.dataset.k]: /^\d+$/.test(v) ? +v : v, ...('flat' in b.dataset ? { boardType: 'flat' } : {}) });
      keepFocus(`[data-k="${b.dataset.k}"][data-v="${v}"]`);
    } else if (b.dataset.t) { saveSettings({ [b.dataset.t]: !settings[b.dataset.t] }); keepFocus(`[data-t="${b.dataset.t}"]`); }
    else if (b.dataset.g) {
      const k = b.dataset.g, v = b.dataset.v;
      const goal = k === 'kind' ? (v === 'none' ? null : settings.goal?.kind === v ? settings.goal : { ...GOAL_DEFAULT[v] }) : { ...settings.goal, [k]: v };
      saveSettings({ goal });
      keepFocus(`[data-g="${k}"][data-v="${v}"]`);
    }
    else if (b.dataset.wt) { setWeeklyTarget(b.dataset.wt === 'off' ? null : +b.dataset.wt); keepFocus(`[data-wt="${b.dataset.wt}"]`); }
    else if (b.classList.contains('reset')) {
      saveSettings({ ...DEFAULT_SETTINGS, targetLog: settings.targetLog, streakIntroSeen: settings.streakIntroSeen });
      if (targetFor(weekStart(LTODAY)) !== DEFAULT_SETTINGS.weeklyTarget) setWeeklyTarget(DEFAULT_SETTINGS.weeklyTarget);
      keepFocus('.reset');
    }
  });
  main.addEventListener('change', (e) => {
    const inp = e.target.closest('[data-gn]');
    if (!inp || !settings.goal) return;
    const v = inp.value === '' ? null : Math.round(+inp.value);
    const goal = { ...settings.goal, [inp.dataset.gn]: v };
    if (inp.dataset.gn === 'current' && goal.start == null) goal.start = v;
    saveSettings({ goal });
    keepFocus(`[data-gn="${inp.dataset.gn}"]`);
  });
  main.addEventListener('keydown', (e) => {
    const cur = e.target.closest('[role="tab"]');
    if (!cur || !['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return;
    e.preventDefault();
    const i = TABS.findIndex((x) => x.id === cur.dataset.tab);
    const n = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: TABS.length - 1 }[e.key];
    go(TABS[(n + TABS.length) % TABS.length].id, true);
  });
}
