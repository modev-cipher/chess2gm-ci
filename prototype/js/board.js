// Interactive board. The board renders a *displayed* position (the fixed root during analysis, a live
// position during sparring) and turns pointer/keyboard input into move intents. What counts as a legal
// mover is answered by the host through `resolver`, so mode policy lives in one place (workbench).
const FILES = 'abcdefgh';
const NAMES = { K: 'king', Q: 'queen', R: 'rook', B: 'bishop', N: 'knight', P: 'pawn' };

export function parseFen(fen) {
  const map = {};
  fen.split(' ')[0].split('/').forEach((row, r) => {
    let f = 0;
    for (const ch of row) {
      if (/\d/.test(ch)) { f += +ch; continue; }
      map[FILES[f] + (8 - r)] = (ch === ch.toUpperCase() ? 'w' : 'b') + ch.toUpperCase();
      f++;
    }
  });
  return map;
}

export class Board {
  /**
   * @param {HTMLElement} el
   * @param {object} o
   *  o.pieceBase, o.orientation
   *  o.resolver: { policy(): {mode, ghost:'piece'|'ring'|'cross', destinationAuto, legalMenu},
   *                ownPieceAt(sq) -> pieceCode|null, movers(dest) -> [{from, piece}], needsPromotion(from,to) -> bool }
   *  o.onIntent(intent) -> {ok:boolean, message?}
   *  o.onCancel()
   *  o.onSquare(sq) (checkpoint marking mode)
   */
  constructor(el, o) {
    this.el = el;
    this.o = o;
    this.orientation = o.orientation ?? 'w';
    this.fen = null;
    this.marks = {};
    this.arrows = [];
    this.sel = null;
    this.focusSq = null;
    this.interactive = true;
    this.annos = { arrows: [], circles: [] };
    this.badges = {};
    this.mode = 'input'; // 'input' | 'mark' | 'off'
    el.classList.add('board');
    el.innerHTML = `<div class="board-frame"><div class="board-files board-files-top" aria-hidden="true"></div><div class="board-ranks" aria-hidden="true"></div>
      <div class="board-surface" tabindex="0" role="grid" aria-label="Chessboard"><div class="board-grid"></div><svg class="board-arrows" viewBox="0 0 8 8" aria-hidden="true"></svg><div class="board-layer"></div></div>
      <div class="board-files" aria-hidden="true"></div></div>
      <div class="board-ghost" aria-hidden="true"></div>`;
    this.surface = el.querySelector('.board-surface');
    this.grid = el.querySelector('.board-grid');
    this.svg = el.querySelector('.board-arrows');
    this.layer = el.querySelector('.board-layer');
    this.ghost = el.querySelector('.board-ghost');
    this.#bind();
  }

  setPosition(fen) { this.fen = fen; this.render(); }
  setMarks(marks) { this.marks = marks; this.render(); }
  setArrows(arrows) { this.arrows = arrows; this.#renderArrows(); }
  setOrientation(o) { this.orientation = o; this.render(); }
  setMode(m) { if (m === this.mode) return; this.mode = m; this.cancel(true); this.el.dataset.mode = m; }

  squareAt(clientX, clientY) {
    const r = this.surface.getBoundingClientRect();
    const x = Math.floor(((clientX - r.left) / r.width) * 8);
    const y = Math.floor(((clientY - r.top) / r.height) * 8);
    if (x < 0 || x > 7 || y < 0 || y > 7) return null;
    return this.orientation === 'w' ? FILES[x] + (8 - y) : FILES[7 - x] + (y + 1);
  }
  xy(sq) {
    const f = FILES.indexOf(sq[0]), r = +sq[1] - 1;
    return this.orientation === 'w' ? { x: f, y: 7 - r } : { x: 7 - f, y: r };
  }

  render() {
    const pos = this.fen ? parseFen(this.fen) : {};
    const ranks = this.orientation === 'w' ? [8, 7, 6, 5, 4, 3, 2, 1] : [1, 2, 3, 4, 5, 6, 7, 8];
    const files = this.orientation === 'w' ? FILES.split('') : FILES.split('').reverse();
    this.el.querySelectorAll('.board-files').forEach((n) => (n.innerHTML = files.map((f) => `<span>${f}</span>`).join('')));
    this.el.querySelector('.board-ranks').innerHTML = ranks.map((r) => `<span>${r}</span>`).join('');
    let html = '';
    for (const r of ranks) {
      for (const f of files) {
        const sq = f + r;
        const light = (FILES.indexOf(f) + r) % 2 === 1;
        const p = pos[sq];
        const m = this.marks[sq] ?? '';
        const cls = `sq ${light ? 'l' : 'd'} ${m} ${this.sel === sq ? 'sel' : ''} ${this.focusSq === sq ? 'kfocus' : ''}`;
        const label = `${sq}${p ? ', ' + (p[0] === 'w' ? 'white ' : 'black ') + NAMES[p[1]] : ''}`;
        html += `<div class="${cls}" data-sq="${sq}" role="gridcell" aria-label="${label}">${
          f === files[0] ? `<i class="co co-r">${r}</i>` : ''}${r === ranks[7] ? `<i class="co co-f">${f}</i>` : ''}${
          p ? `<img class="pc" src="${this.o.pieceBase()}/${p}.svg" alt="" draggable="false">` : ''}</div>`;
      }
    }
    this.grid.innerHTML = html;
    this.#renderArrows();
  }

  setBadges(b) { this.badges = b; this.#renderArrows(); }
  clearAnnotations() { if (this.annos.arrows.length || this.annos.circles.length) { this.annos = { arrows: [], circles: [] }; this.#renderArrows(); } }
  #renderArrows() {
    const all = [...this.arrows, ...this.annos.arrows.map((a) => ({ ...a, cls: 'anno' }))];
    const circles = this.annos.circles.map((sq) => { const { x, y } = this.xy(sq); return `<circle class="anno-c" cx="${x + 0.5}" cy="${y + 0.5}" r="0.44"/>`; }).join('');
    const badges = Object.entries(this.badges).map(([sq, kind]) => { const { x, y } = this.xy(sq); return `<g class="badge ${kind}" transform="translate(${x + 0.86} ${y + 0.14})"><circle r="0.17"/><path d="${kind === 'ok' ? 'M-0.08 0 L-0.02 0.06 L0.09 -0.06' : 'M-0.06 -0.06 L0.06 0.06 M0.06 -0.06 L-0.06 0.06'}"/></g>`; }).join('');
    // `n` numbers an arrow (the order of moves in the line you're picturing); the number sits mid-shaft, off the pieces.
    // `age` counts plies back from the current move; older moves fade so the latest stays readable.
    this.svg.innerHTML = circles + all.map(({ from, to, cls = 'you', n, age = 0 }) => {
      const a = this.xy(from), b = this.xy(to);
      const x1 = a.x + 0.5, y1 = a.y + 0.5, x2 = b.x + 0.5, y2 = b.y + 0.5;
      const len = Math.hypot(x2 - x1, y2 - y1) || 1;
      const ux = (x2 - x1) / len, uy = (y2 - y1) / len;
      const sx = x1 + ux * 0.22, sy = y1 + uy * 0.22, ex = x2 - ux * 0.36, ey = y2 - uy * 0.36;
      const hx = x2 - ux * 0.1, hy = y2 - uy * 0.1;
      const mx = (sx + ex) / 2, my = (sy + ey) / 2;
      const num = n ? `<g class="anum"><circle cx="${mx}" cy="${my}" r="0.17"/><text x="${mx}" y="${my}">${n}</text></g>` : '';
      return `<g class="arrow ${cls}"${age ? ` style="opacity:${[1, 0.62, 0.4, 0.24][age] ?? 0.24}"` : ''}><line x1="${sx}" y1="${sy}" x2="${ex}" y2="${ey}"/><polygon points="${hx},${hy} ${ex - uy * 0.22},${ey + ux * 0.22} ${ex + uy * 0.22},${ey - ux * 0.22}"/>${num}</g>`;
    }).join('') + badges;
  }

  // ---------- input ----------
  #bind() {
    const s = this.surface;
    let press = null;
    let rpress = null;
    s.addEventListener('pointerdown', (e) => {
      if (e.button === 2) {
        if (!this.o.resolver.policy().annotate) return;
        rpress = this.squareAt(e.clientX, e.clientY);
        return;
      }
      if (e.button !== 0 || this.mode === 'off') return;
      this.clearAnnotations();
      const sq = this.squareAt(e.clientX, e.clientY);
      if (!sq) return;
      e.preventDefault();
      s.focus({ preventScroll: true });
      this.#closeOverlays();
      if (this.mode === 'mark') { this.o.onSquare?.(sq); return; }
      press = { sq, x: e.clientX, y: e.clientY, id: e.pointerId, dragging: false, origin: this.#canOrigin(sq) };
      try { s.setPointerCapture(e.pointerId); } catch { /* synthetic or already-released pointer */ }
    });
    s.addEventListener('pointermove', (e) => {
      if (!press || e.pointerId !== press.id) return;
      if (!press.dragging && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 6 && press.origin && this.#policy().allowDrag !== false) {
        press.dragging = true;
        this.sel = press.sq;
        this.render();
        this.#showGhost(press.sq);
      }
      if (press.dragging) {
        this.#moveGhost(e.clientX, e.clientY);
        const over = this.squareAt(e.clientX, e.clientY);
        this.grid.querySelectorAll('.hover').forEach((n) => n.classList.remove('hover'));
        if (over) this.grid.querySelector(`[data-sq="${over}"]`)?.classList.add('hover');
      }
    });
    const end = (e, cancelled) => {
      if (!press || e.pointerId !== press.id) return;
      const p = press; press = null;
      this.#hideGhost();
      this.grid.querySelectorAll('.hover').forEach((n) => n.classList.remove('hover'));
      if (cancelled) { this.cancel(); return; }
      const sq = this.squareAt(e.clientX, e.clientY);
      if (p.dragging) {
        if (!sq || sq === p.sq) { this.cancel(); return; } // off-board drop records nothing
        this.#attempt(p.sq, sq, 'DRAG', 'ORIGIN_DESTINATION');
        return;
      }
      if (this.#policy().allowTap === false) { this.cancel(true); return; }
      this.#tap(p.sq, p.origin);
    };
    s.addEventListener('pointerup', (e) => {
      if (e.button === 2) {
        const from = rpress; rpress = null;
        const to = this.squareAt(e.clientX, e.clientY);
        if (!from || !to) return;
        if (from === to) {
          const i = this.annos.circles.indexOf(to);
          i >= 0 ? this.annos.circles.splice(i, 1) : this.annos.circles.push(to);
        } else {
          const i = this.annos.arrows.findIndex((a) => a.from === from && a.to === to);
          i >= 0 ? this.annos.arrows.splice(i, 1) : this.annos.arrows.push({ from, to });
        }
        this.#renderArrows();
        return;
      }
      end(e, false);
    });
    s.addEventListener('pointercancel', (e) => end(e, true));
    s.addEventListener('lostpointercapture', (e) => { if (press && press.id === e.pointerId) end(e, true); });
    s.addEventListener('contextmenu', (e) => e.preventDefault());

    // Keyboard square navigation (board focused): arrows move, Enter/Space selects, Esc cancels.
    s.addEventListener('keydown', (e) => {
      if (this.mode === 'off') return;
      const k = e.key;
      if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(k)) {
        e.preventDefault(); e.stopPropagation();
        const cur = this.focusSq ?? (this.orientation === 'w' ? 'e2' : 'e7');
        let { x, y } = this.xy(cur);
        if (k === 'ArrowUp') y = Math.max(0, y - 1);
        if (k === 'ArrowDown') y = Math.min(7, y + 1);
        if (k === 'ArrowLeft') x = Math.max(0, x - 1);
        if (k === 'ArrowRight') x = Math.min(7, x + 1);
        this.focusSq = this.orientation === 'w' ? FILES[x] + (8 - y) : FILES[7 - x] + (y + 1);
        this.render();
        this.o.announce?.(this.grid.querySelector(`[data-sq="${this.focusSq}"]`)?.getAttribute('aria-label'));
      } else if ((k === 'Enter' || k === ' ') && this.focusSq) {
        e.preventDefault(); e.stopPropagation();
        if (this.mode === 'mark') this.o.onSquare?.(this.focusSq);
        else this.#tap(this.focusSq, this.#canOrigin(this.focusSq));
      } else if (k === 'Escape') {
        if (this.sel || this.layer.childElementCount) { e.stopPropagation(); this.cancel(); }
      }
    });
    s.addEventListener('blur', () => { if (this.focusSq) { this.focusSq = null; this.render(); } });
  }

  #policy() { return this.o.resolver.policy(); }
  #canOrigin(sq) {
    const pol = this.#policy();
    if (pol.mode === 'STRICT_OTB') return true; // explicit origin: any square can be an origin
    return !!this.o.resolver.ownPieceAt(sq);
  }

  #tap(sq, canOrigin) {
    const pol = this.#policy();
    if (this.sel) {
      if (sq === this.sel) { this.cancel(); return; }
      if (pol.mode !== 'STRICT_OTB' && this.o.resolver.ownPieceAt(sq)) { this.sel = sq; this.render(); this.o.onSelect?.(sq); return; }
      this.#attempt(this.sel, sq, 'ORIGIN_TARGET_TAP', 'ORIGIN_DESTINATION');
      return;
    }
    if (canOrigin) {
      this.sel = sq; this.render();
      this.o.onSelect?.(sq);
      return;
    }
    // Destination-first (Guided/Standard only)
    if (!pol.destinationAuto) return;
    const movers = this.o.resolver.movers(sq);
    if (movers.length === 0) { this.#nudge(sq); this.o.onReject?.({ reason: 'NO_MOVER', sq }); return; }
    if (movers.length === 1) { this.#attempt(movers[0].from, sq, 'DESTINATION_TAP', 'DESTINATION_ONLY'); return; }
    if (pol.legalMenu) this.#radial(sq, movers);
  }

  #attempt(from, to, input, style) {
    if (this.o.resolver.needsPromotion(from, to)) { this.#promotion(from, to, input, style); return; }
    this.#emit({ from, to, promotion: null, input, style });
  }

  #emit(intent) {
    const res = this.o.onIntent(intent) ?? { ok: true };
    this.sel = null;
    this.#closeOverlays();
    if (!res.ok) this.#nudge(intent.to);
    this.render();
  }

  cancel(silent) {
    const had = this.sel || this.layer.childElementCount;
    this.sel = null;
    this.#closeOverlays();
    this.render();
    if (had && !silent) this.o.onCancel?.();
  }

  #nudge(sq) {
    const n = this.grid.querySelector(`[data-sq="${sq}"]`);
    if (!n) return;
    n.classList.remove('nudge'); void n.offsetWidth; n.classList.add('nudge');
  }

  #closeOverlays() { this.layer.innerHTML = ''; }

  #place(sq) {
    const { x, y } = this.xy(sq);
    return `left:${x * 12.5}%;top:${y * 12.5}%`;
  }

  #radial(dest, movers) {
    const { x, y } = this.xy(dest);
    const n = movers.length;
    const r = 1.05; // in squares
    const items = movers.map((m, i) => {
      const ang = -Math.PI / 2 + (i * 2 * Math.PI) / n;
      let cx = x + 0.5 + Math.cos(ang) * r, cy = y + 0.5 + Math.sin(ang) * r;
      cx = Math.min(7.55, Math.max(0.45, cx)); cy = Math.min(7.55, Math.max(0.45, cy));
      return `<button class="radial-item" style="left:${cx * 12.5}%;top:${cy * 12.5}%" data-from="${m.from}" aria-label="${NAMES[m.piece[1]]} from ${m.from}">
        <img src="${this.o.pieceBase()}/${m.piece}.svg" alt=""><span>${m.from}</span></button>`;
    }).join('');
    this.layer.innerHTML = `<div class="radial" role="menu" aria-label="Which piece moves to ${dest}?"><div class="radial-target" style="${this.#place(dest)}"></div>${items}</div>`;
    const first = this.layer.querySelector('.radial-item');
    this.layer.querySelectorAll('.radial-item').forEach((b) => {
      b.addEventListener('pointerdown', (e) => e.stopPropagation());
      b.addEventListener('click', (e) => { e.stopPropagation(); this.#attempt(b.dataset.from, dest, 'DESTINATION_TAP', 'DESTINATION_ONLY'); });
      b.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); this.cancel(); this.surface.focus(); } });
    });
    first?.focus({ preventScroll: true });
    this.o.announce?.(`${movers.length} pieces can reach ${dest}. Choose one.`);
  }

  #promotion(from, to, input, style) {
    const color = this.o.resolver.promotionColor?.(from) ?? 'w';
    const { x, y } = this.xy(to);
    const down = y === 0;
    const items = ['q', 'r', 'b', 'n'].map((p, i) => `<button class="promo-item" data-p="${p}" style="left:${x * 12.5}%;top:${(down ? y + i : y - i) * 12.5}%" aria-label="Promote to ${NAMES[p.toUpperCase()]}"><img src="${this.o.pieceBase()}/${color}${p.toUpperCase()}.svg" alt=""></button>`).join('');
    this.layer.innerHTML = `<div class="promo" role="menu" aria-label="Choose promotion piece"><div class="promo-scrim"></div>${items}</div>`;
    this.layer.querySelectorAll('.promo-item').forEach((b) => {
      b.addEventListener('pointerdown', (e) => e.stopPropagation());
      b.addEventListener('click', (e) => { e.stopPropagation(); this.#emit({ from, to, promotion: b.dataset.p, input, style }); });
      b.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); this.cancel(); this.surface.focus(); } });
    });
    this.layer.querySelector('.promo-scrim').addEventListener('pointerdown', (e) => { e.stopPropagation(); this.cancel(); });
    this.layer.querySelector('.promo-item')?.focus({ preventScroll: true });
    this.o.announce?.('Choose a promotion piece: queen, rook, bishop or knight.');
  }

  #showGhost(sq) {
    const pol = this.#policy();
    const g = this.ghost;
    const size = this.surface.getBoundingClientRect().width / 8;
    g.style.width = g.style.height = size + 'px';
    if (pol.ghost === 'piece') {
      const pc = this.o.resolver.ownPieceAt(sq);
      g.className = 'board-ghost piece';
      g.innerHTML = pc ? `<img src="${this.o.pieceBase()}/${pc}.svg" alt="">` : '';
    } else {
      g.className = 'board-ghost ' + pol.ghost; // ring | cross
      g.innerHTML = '';
    }
    g.hidden = false;
  }
  #moveGhost(x, y) {
    const r = this.el.getBoundingClientRect();
    const w = this.ghost.offsetWidth;
    this.ghost.style.transform = `translate(${x - r.left - w / 2}px, ${y - r.top - w / 2}px)`;
  }
  #hideGhost() { this.ghost.className = 'board-ghost'; this.ghost.innerHTML = ''; }
}
