// v3 shared glyphs: notation figurines drawn for text sizes, and the icon set.
// The board keeps its detailed Staunton sets; at 13–18 px those sets lose the features that tell a king
// from a rook or a queen, so notation uses these simplified silhouettes instead.

const FIG_PATHS = {
  K: '<path d="M7.1.6h1.8v1.7h1.7v1.6H8.9v1.4H7.1V3.9H5.4V2.3h1.7z"/><path d="M3.6 5.9h8.8l-1.6 6.4H5.2z"/><rect x="2.6" y="12.9" width="10.8" height="2.5" rx=".6"/>',
  Q: '<circle cx="2.4" cy="3.9" r="1.4"/><circle cx="8" cy="2" r="1.4"/><circle cx="13.6" cy="3.9" r="1.4"/><path d="M2.6 5.6 6 8.1 8 3.9l2 4.2 3.4-2.5-1.9 6.7h-7z"/><rect x="2.6" y="12.9" width="10.8" height="2.5" rx=".6"/>',
  R: '<path d="M3.1 1.4h2.3v1.8h1.4V1.4h2.4v1.8h1.4V1.4h2.3v4.1l-1.5 1.3v5.5H4.6V6.8L3.1 5.5z"/><rect x="2.4" y="12.9" width="11.2" height="2.5" rx=".6"/>',
  B: '<circle cx="8" cy="1.8" r="1.3"/><path fill-rule="evenodd" d="M8 3.3c2.7 1.7 4 3.8 4 5.6 0 1.6-.9 2.8-2.1 3.4H6.1C4.9 11.7 4 10.5 4 8.9c0-1.8 1.3-3.9 4-5.6zm1.5 2.2-2.6 3.1 1 .8 2.6-3.1z"/><rect x="3" y="12.9" width="10" height="2.5" rx=".6"/>',
  N: '<path fill-rule="evenodd" d="M4.4 12.6c.3-1.9 1.7-3 3.2-4l-1.4-.5-2.4 1.2-1.5-1.5c.6-2.7 3-5.3 5.5-5.8L9.2 0l1.1 2.4c2.4 2 3.2 5.6 3.2 10.2zM7.2 4.6a.8.8 0 1 0 0 1.6.8.8 0 0 0 0-1.6z"/><rect x="3" y="12.9" width="10.6" height="2.5" rx=".6"/>',
  P: '<circle cx="8" cy="4" r="2.4"/><path d="M5.6 7.2h4.8l1.2 5.4H4.4z"/><rect x="3" y="12.9" width="10" height="2.5" rx=".6"/>',
};
const FIG_NAME = { K: 'king', Q: 'queen', R: 'rook', B: 'bishop', N: 'knight', P: 'pawn' };

export const figure = (p) => `<svg class="fg" viewBox="0 0 16 16" role="img" aria-label="${FIG_NAME[p]}">${FIG_PATHS[p]}</svg>`;

/** SAN with figurines in place of piece letters (Nf3 → ♘f3, c8=Q → c8=♕). */
export function figSan(san) {
  return san.replace(/^([KQRBN])/, (_, p) => figure(p)).replace(/=([QRBN])/, (_, p) => `=${figure(p)}`);
}

const S = (d) => `<svg class="i" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
export const I = {
  play: S('<path d="M6.5 4.5v11l8.5-5.5z" fill="currentColor" stroke="none"/>'),
  pause: S('<path d="M7 4.5v11M13 4.5v11"/>'),
  prev: S('<path d="M12.5 4.5 7 10l5.5 5.5"/>'),
  next: S('<path d="m7.5 4.5 5.5 5.5-5.5 5.5"/>'),
  check: S('<path d="m4.5 10.5 3.5 3.5 7.5-8"/>'),
  plus: S('<path d="M10 4v12M4 10h12"/>'),
  note: S('<path d="M4.5 3.5h11v13h-11zM7.5 7.5h5M7.5 10.5h5M7.5 13.5h3"/>'),
  trash: S('<path d="M4 6h12M8 6V4h4v2M5.5 6l.8 10h7.4l.8-10"/>'),
  pin: S('<path d="M10 17.5V12M6 3.5h8l-1.2 4.2 2.7 2.8h-11l2.7-2.8z"/>'),
  eye: S('<path d="M1.8 10S5 4.5 10 4.5 18.2 10 18.2 10 15 15.5 10 15.5 1.8 10 1.8 10z"/><circle cx="10" cy="10" r="2.6"/>'),
  clock: S('<circle cx="10" cy="10.5" r="6.5"/><path d="M10 7v3.5l2.3 1.6M8 2.5h4"/>'),
  door: S('<path d="M11.5 3.5h-6v13h6M9 10h8M14.5 7.5 17 10l-2.5 2.5"/>'),
  gear: S('<path d="M8.6 2.8h2.8l.4 2 1.6.9 1.9-.7 1.4 2.4-1.5 1.4v1.8l1.5 1.4-1.4 2.4-1.9-.7-1.6.9-.4 2H8.6l-.4-2-1.6-.9-1.9.7-1.4-2.4 1.5-1.4V9.2L3.3 7.8l1.4-2.4 1.9.7 1.6-.9z"/><circle cx="10" cy="10" r="2.4"/>'),
  sun: S('<circle cx="10" cy="10" r="3.4"/><path d="M10 2v1.8M10 16.2V18M2 10h1.8M16.2 10H18M4.3 4.3l1.3 1.3M14.4 14.4l1.3 1.3M4.3 15.7l1.3-1.3M14.4 5.6l1.3-1.3"/>'),
  moon: S('<path d="M16.2 12.6A6.8 6.8 0 0 1 7.4 3.8a6.8 6.8 0 1 0 8.8 8.8z"/>'),
  coach: S('<path d="M3.5 4.5h13v8.5h-6.5L6 16.5V13H3.5z"/><path d="M7 8.5h6"/>'),
  target: S('<circle cx="10" cy="10" r="6.5"/><circle cx="10" cy="10" r="2.5"/>'),
  review: S('<path d="M15.5 7A6 6 0 1 0 16 12"/><path d="M16 3.5V7h-3.5"/>'),
  info: S('<circle cx="10" cy="10" r="7.2"/><path d="M10 9v4.6M10 6.4v.2"/>'),
  close: S('<path d="m5 5 10 10M15 5 5 15"/>'),
  branch: S('<circle cx="6" cy="4.5" r="1.8"/><circle cx="6" cy="15.5" r="1.8"/><circle cx="14" cy="8" r="1.8"/><path d="M6 6.3v7.4M14 9.8c0 3-8 2.4-8 3.9"/>'),
  anchor: S('<circle cx="10" cy="5" r="2"/><path d="M10 7v10M5 12a5 5 0 0 0 10 0M7 10h6"/>'),
  root: S('<path d="M15 15H8a3 3 0 0 1-3-3V4M2.5 6.5 5 4l2.5 2.5"/>'),
  live: S('<rect x="3" y="3" width="14" height="14" rx="2"/><path d="M3 10h14M10 3v14"/>'),
  key: S('<rect x="2.5" y="5" width="15" height="10" rx="2"/><path d="M5.5 8h1M8.5 8h1M11.5 8h1M6 12h8"/>'),
};

export const MARK = `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="2" y="7" width="15" height="15" rx="2" fill="var(--sheet-hi)" stroke="var(--ink)" stroke-width="1.5"/><path d="M2.8 7.8h7v7h-7zM9.8 14.8h6.4v6.4H9.8z" fill="var(--ink)"/><circle cx="17" cy="7" r="5" fill="var(--you)"/></svg>`;
