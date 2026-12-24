// Test driver for the prototype workbench (paste into the console or inject in automation).
// Not loaded by the app. Dispatches real PointerEvents so the board's input state machine runs.
window.T = {
  wait: (ms) => new Promise((r) => setTimeout(r, ms)),
  c(sq) { const r = document.querySelector(`.wb [data-sq="${sq}"]`).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; },
  ev(type, p) { document.elementFromPoint(p.x, p.y).dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: p.x, clientY: p.y, pointerId: 1, button: 0, isPrimary: true, pointerType: 'mouse' })); },
  drag(a, b) { const p = this.c(a), q = this.c(b); this.ev('pointerdown', p); this.ev('pointermove', { x: p.x + 12, y: p.y + 12 }); this.ev('pointermove', q); this.ev('pointerup', q); },
  tap(a) { const p = this.c(a); this.ev('pointerdown', p); this.ev('pointerup', p); },
  click(text) { [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === text && b.offsetParent)?.click(); },
  async line(moves) { for (const m of moves) { const [a, b, promo] = [m.slice(0, 2), m.slice(2, 4), m[4]]; this.drag(a, b); await this.wait(120); if (promo) { document.querySelector(`[aria-label="Promote to ${{ q: 'queen', r: 'rook', b: 'bishop', n: 'knight' }[promo]}"]`).click(); await this.wait(120); } } },
  async submit() { document.querySelector('.commit-go:not([disabled])')?.click(); await this.wait(250); this.click('Commit anyway'); await this.wait(250); this.click('Submit'); await this.wait(3200); },
};
