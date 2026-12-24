import { SAMPLE_GAMES } from '../fixtures/history.js';
import { POSITIONS } from '../fixtures/positions.js';
import { miniBoard, esc, toast, DEV } from '../util.js';
import { scoresheet, outOfRegister } from '../illustrations.js';

// Fixture moments from imported games (synthetic positions reuse fixture boards for the preview).
const MOMENTS = {
  g1: [{ move: 23, side: 'w', fen: POSITIONS.opera.fen, note: 'White to move' }],
  g2: [{ move: 41, side: 'b', fen: POSITIONS.lucena.fen.replace(' w ', ' b '), note: 'Black to move' }],
  g4: [{ move: 18, side: 'b', fen: POSITIONS.reti.fen.replace(' w ', ' b '), note: 'Black to move' }, { move: 25, side: 'b', fen: POSITIONS.saavedra.fen.replace(' w ', ' b '), note: 'Black to move' }],
};

export function mountGames(main, ctx) {
  const st = { platform: 'LICHESS', user: '', max: 20, phase: 'idle', read: 0, games: [], error: null, retryIn: 0, demoError: null };
  let timer = null;
  const valid = (u) => /^[a-zA-Z0-9_-]{2,30}$/.test(u);

  const render = () => {
    const invalid = st.user && !valid(st.user);
    const busy = st.phase === 'streaming';
    let right = '';
    if (st.phase === 'idle') {
      const steps = [
        [POSITIONS.opera.fen, 'w', 'Your decisions, not whole games', 'Good moves, quiet choices, saves and misses, each just before you moved.'],
        [POSITIONS.reti.fen.replace(' w ', ' b '), 'b', 'Your thinking first', 'Note what you remember considering before any engine verdict.'],
        [POSITIONS.lucena.fen, 'w', 'Then the same workbench', 'Calculate it again, with the usual self-check and receipt.'],
      ];
      right = `<section class="gm-how" aria-labelledby="how-h">
          <h2 id="how-h">What an import gives you</h2>
          <ol class="gm-steps">${steps.map(([fen, o, t, d], i) => `<li><div class="gm-step-b">${miniBoard(fen, { orientation: o, label: 'Example moment' })}<span class="gm-n mono">${i + 1}</span></div><b>${t}</b><span>${d}</span></li>`).join('')}</ol>
          <p class="gm-foot">Nothing imported yet. Today’s positions work without it.</p>
        </section>`;
    } else {
      const pct = Math.round((st.read / st.max) * 100);
      right = `<div class="stream" aria-live="polite">
          <div class="row" style="justify-content:space-between"><b>${st.phase === 'done' ? `${st.games.length} games imported · ${st.games.reduce((t, g) => t + (MOMENTS[g.id]?.length ?? 0), 0)} moments to calculate` : st.phase === 'error' ? 'Import paused' : `Reading games… ${st.read} of up to ${st.max}`}</b>${busy ? '<button class="btn sm cancel">Cancel</button>' : ''}</div>
          <div class="bar"><i style="width:${st.phase === 'done' ? 100 : pct}%"></i></div>
          ${st.phase === 'error' ? errorBox() : ''}
        </div>
        <ul class="game-list">${st.games.map(gameRow).join('')}${busy ? '<li class="game"><div class="skel" style="height:18px;width:60%"></div><div class="skel" style="height:14px;width:40%;grid-column:1"></div></li>' : ''}</ul>
        `;
    }
    main.className = 'page games';
    main.innerHTML = `<header class="pr-top"><div><h1>Games</h1><p class="pr-sub">Decisions from your own games, calculated again</p></div></header>
      <div class="games-grid">
        <section class="import-card" aria-labelledby="imp-h">
          ${st.phase === 'error' ? `<div class="spot sm">${outOfRegister()}</div>` : st.games.length ? '' : `<div class="spot sm">${scoresheet()}</div>`}
          <h2 id="imp-h">Import recent games</h2>
          <div class="seg plat" role="group" aria-label="Platform">${[['CHESS_COM', 'Chess.com'], ['LICHESS', 'Lichess']].map(([k, l]) => `<button aria-pressed="${st.platform === k}" data-plat="${k}" ${busy ? 'disabled' : ''}>${l}</button>`).join('')}</div>
          <div class="fld"><label for="u">Username on ${st.platform === 'LICHESS' ? 'Lichess' : 'Chess.com'}</label>
            <input id="u" autocomplete="off" spellcheck="false" value="${esc(st.user)}" aria-invalid="${invalid}" aria-describedby="u-help" ${busy ? 'disabled' : ''} placeholder="e.g. jeneral_example">
            <span id="u-help" class="${invalid ? 'err' : 'hint'}">${invalid ? '2–30 letters, numbers, - or _.' : 'Public games only. No password, ever.'}</span></div>
          <div class="fld"><label for="mx">How many recent games</label><select id="mx" ${busy ? 'disabled' : ''}>${[10, 20, 50].map((v) => `<option ${v === st.max ? 'selected' : ''}>${v}</option>`).join('')}</select></div>
          <button class="plunger go" ${!valid(st.user) || busy ? 'disabled' : ''}>${st.phase === 'done' ? 'Import again' : 'Import games'}</button>
          <p class="note-box">Reads public games only. It isn’t a login, so imported positions stay in your private queue.</p>
          ${DEV ? `<details class="note-box"><summary>Simulate a problem</summary>
            <label class="switch"><input type="radio" name="de" value="" ${!st.demoError ? 'checked' : ''}> No problem</label>
            <label class="switch"><input type="radio" name="de" value="RATE_LIMIT" ${st.demoError === 'RATE_LIMIT' ? 'checked' : ''}> Platform rate limit</label>
            <label class="switch"><input type="radio" name="de" value="UNAVAILABLE" ${st.demoError === 'UNAVAILABLE' ? 'checked' : ''}> Platform unavailable</label>
          </details>` : ''}
        </section>
        <section aria-label="Imported games">${right}</section>
      </div>`;
  };
  const errorBox = () => st.error === 'RATE_LIMIT'
    ? `<div class="banner warn" role="alert"><span><b>${st.platform === 'LICHESS' ? 'Lichess' : 'Chess.com'} asked us to slow down.</b> ${st.games.length} games are already saved. Continuing in ${st.retryIn}s.</span><button class="btn sm resume" ${st.retryIn > 0 ? 'disabled' : ''}>Continue now</button></div>`
    : `<div class="banner error" role="alert"><span><b>${st.platform === 'LICHESS' ? 'Lichess' : 'Chess.com'} isn’t responding.</b> ${st.games.length} games are saved. Try again later, or train on curated positions meanwhile.</span><button class="btn sm resume">Try again</button></div>`;
  const gameRow = (g) => {
    const you = g.white === 'you' ? 'w' : 'b';
    const opp = you === 'w' ? g.black : g.white;
    const oppElo = you === 'w' ? g.blackElo : g.whiteElo;
    const res = g.result === '1/2-1/2' ? '½–½' : g.result.replace('-', '–');
    const m = MOMENTS[g.id] ?? [];
    return `<li class="game"><b>vs ${esc(opp)} ${oppElo ? `<span class="muted mono">(${oppElo})</span>` : '<span class="miss">rating not recorded</span>'}</b><span class="res">${res}</span>
      <div class="meta"><span>${you === 'w' ? 'White' : 'Black'}</span><span>${g.tc}</span><span>${g.date}</span><span>${esc(g.opening)}</span><span>${g.moves} moves</span>${g.tc === 'Daily' ? '<span class="miss">no clock data</span>' : ''}</div>
      ${m.length ? `<div class="moments">${m.map((x, i) => `<button class="moment" data-g="${g.id}" data-i="${i}">${miniBoard(x.fen, { orientation: x.side })}<span><b>Move ${x.move}</b><small>${esc(x.note)}</small></span></button>`).join('')}</div>` : '<div class="moments"><span class="muted small">No critical moments found.</span></div>'}</li>`;
  };

  const stream = () => {
    st.phase = 'streaming'; st.error = null;
    clearInterval(timer);
    timer = setInterval(() => {
      st.read = Math.min(st.max, st.read + 2);
      const next = SAMPLE_GAMES[st.games.length];
      if (next && st.read >= (st.games.length + 1) * 3) st.games.push(next);
      if (st.demoError && st.read >= 6 && !st.errorShown) {
        clearInterval(timer); st.errorShown = true; st.phase = 'error'; st.error = st.demoError;
        if (st.error === 'RATE_LIMIT') { st.retryIn = 8; const cd = setInterval(() => { st.retryIn--; if (st.retryIn <= 0) clearInterval(cd); if (st.phase === 'error') render(); }, 1000); }
      } else if (st.read >= st.max) {
        clearInterval(timer); st.games = SAMPLE_GAMES.slice(); st.phase = 'done';
      }
      render();
    }, 160);
    render();
  };

  render();
  main.addEventListener('input', (e) => {
    if (e.target.id === 'u') {
      st.user = e.target.value.trim();
      const pos = e.target.selectionStart;
      render();
      const inp = main.querySelector('#u'); inp.focus(); inp.setSelectionRange(pos, pos);
    }
  });
  main.addEventListener('change', (e) => {
    if (e.target.id === 'mx') st.max = +e.target.value;
    if (e.target.name === 'de') st.demoError = e.target.value || null;
  });
  main.addEventListener('click', (e) => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.plat) { st.platform = b.dataset.plat; render(); }
    else if (b.classList.contains('go')) { st.read = 0; st.games = []; st.errorShown = false; stream(); }
    else if (b.classList.contains('cancel')) { clearInterval(timer); st.phase = 'done'; toast(`Stopped. ${st.games.length} games kept.`); render(); }
    else if (b.classList.contains('resume')) stream();
    else if (b.dataset.g) {
      ctx.session.imported = [...(ctx.session.imported ?? []), b.dataset.g + ':' + b.dataset.i];
      toast('Added to your queue. You’ll be asked what you remember thinking before any engine feedback — marked as retrospective.', 4200);
    }
  });
  return () => clearInterval(timer);
}
