const TERMS = {
  GUIDED: ['Guided mode', 'Moves are checked as you enter them, your line is drawn on the board, and checkpoints are verified right away.'],
  STANDARD: ['Standard mode', 'Moves are still checked, but your line only shows as a brief trace and anchors are assessed after you submit.'],
  STRICT_OTB: ['Strict OTB mode', 'Like over the board: you name the squares, and nothing is checked until you submit.'],
  attempt1: ['Attempt 1', 'Your first submission for a position, kept exactly as you sent it. It’s the result that counts toward progress.'],
  selfcheck: ['Self-check', 'When a submission doesn’t hold, you’re told only that something is off, not where, so you can find it yourself first.'],
  pinpoint: ['Pinpoint', 'Help you can ask for after the self-check: at most two squares are marked to show where to look.'],
  sparring: ['Sparring', 'The board goes live from a point in your line and you play it out against the engine.'],
  checkpoint: ['Checkpoint', 'In Guided, you mark the squares that have changed so far, and they’re checked straight away, so a misplaced piece shows up early.'],
  anchor: ['Anchor', 'In Standard, you mark the squares that have changed, like a checkpoint, but it’s only assessed after you submit.'],
  verdict: ['Verdict symbols', '+− White winning · ± White better · = equal · ∓ Black better · −+ Black winning · ∞ unclear.'],
  held: ['Held', 'The engine check found no fault in what your first attempt required. It isn’t a verdict on everything you thought.'],
  firstexp: ['First exposure', 'The first time you see a position. Only these count in progress rates; reviews and repeats are tracked apart.'],
  review: ['Review', 'A position that didn’t hold comes back after 1, 3, 7 and 21 days, then about every two months. You’ve seen it before, so it’s tracked apart from first exposures. A miss starts the gaps again.'],
  base: ['Base points', 'Attempt 1 scored on what this position asks for: the first move, how far the line went, the final evaluation, and any side line the position requires, answered correctly. Entering more lines earns nothing by itself.'],
  surevheld: ['Sure vs. held', 'How often your first attempt held, split by how sure you said you were before submitting.'],
  assisted: ['Assisted', 'Practice with engine help. Its results are kept apart from your progress.'],
  coachnote: ['Coach note', 'Written only from facts the engine and the audit have checked, and only after the position is finished.'],
};

export const term = (key, label = TERMS[key][0]) => `<button type="button" class="term" data-term="${key}" aria-expanded="false">${label}</button>`;

let pop = null, owner = null, openedAt = 0;
function close() { pop?.remove(); owner?.setAttribute('aria-expanded', 'false'); pop = owner = null; }
function open(btn) {
  close();
  const [title, text] = TERMS[btn.dataset.term] ?? [];
  if (!title) return;
  owner = btn;
  openedAt = performance.now();
  pop = document.createElement('div');
  pop.className = 'term-pop';
  pop.id = 'term-pop';
  pop.setAttribute('role', 'note');
  pop.innerHTML = `<b>${title}</b><span>${text}</span>`;
  document.body.append(pop);
  const r = btn.getBoundingClientRect(), w = pop.offsetWidth, h = pop.offsetHeight;
  const left = Math.max(12, Math.min(innerWidth - w - 12, r.left + r.width / 2 - w / 2));
  const top = r.bottom + 8 + h > innerHeight - 8 ? r.top - h - 8 : r.bottom + 8;
  pop.style.left = `${left}px`; pop.style.top = `${top}px`;
  btn.setAttribute('aria-expanded', 'true');
  btn.setAttribute('aria-describedby', 'term-pop');
}

export function installGlossary() {
  document.addEventListener('click', (e) => {
    const b = e.target.closest('.term');
    if (b) { e.preventDefault(); e.stopPropagation(); if (b === owner) close(); else open(b); return; }
    if (!e.target.closest('.term-pop')) close();
  }, true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && pop) { e.stopPropagation(); const b = owner; close(); b?.focus(); } }, true);
  addEventListener('scroll', () => { if (pop && performance.now() - openedAt > 300) close(); }, true);
  addEventListener('hashchange', close);
}
