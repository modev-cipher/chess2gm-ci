// Fixture training history for the Progress and Today screens. Synthetic, deterministic, labelled as such.
const OUTCOMES = ['INITIAL_SUCCESS', 'UNASSISTED_CORRECTION', 'ASSISTED_CORRECTION', 'GIVEN_UP'];
const FAULTS = ['POST_PROMOTION_HORIZON_STOP', 'MISSED_OPPONENT_DEFENSIVE_RESOURCE', 'POST_PROMOTION_HORIZON_STOP', 'CANDIDATE_OMISSION_BLUNDER', 'CORRECT_CALCULATION_FAULTY_LEAF_EVAL'];
// Training days, Monday = 0, by week starting 2026-09-07: rest days, one quiet week and the current week under way.
const PATTERN = [[4, 5, 6], [0, 2, 5], [1, 3, 4, 6], [2], [0, 2, 4, 6], [1, 3, 5], [0, 2]];
const TRAINED = new Set(PATTERN.flatMap((ds, w) => ds.map((k) => { const d = new Date('2026-09-07T12:00:00'); d.setDate(d.getDate() + w * 7 + k); return d.toISOString().slice(0, 10); })));
const onTrainingDay = (iso) => { const d = new Date(`${iso}T12:00:00`); for (let i = 0; i < 14 && !TRAINED.has(d.toISOString().slice(0, 10)); i++) d.setDate(d.getDate() - 1); return d.toISOString().slice(0, 10); };
function rng(seed) { let s = seed; return () => ((s = (s * 1664525 + 1013904223) % 4294967296) / 4294967296); }

// Difficulty and the transfer/maintenance flags use their own generator, so the original outcomes stay as they were.
function makeRuns(mode, n, seed, bias) {
  const r = rng(seed);
  const r2 = rng(seed + 101);
  const r3 = rng(seed + 202);
  const today = new Date('2026-10-22T12:00:00');
  const out = [];
  for (let i = 0; i < n; i++) {
    const daysAgo = Math.floor((1 - i / n) * 41);
    const d = new Date(today); d.setDate(d.getDate() - daysAgo);
    const progress = i / n; // slow drift toward cleaner first attempts
    const x = r();
    const pSound = bias[0] + progress * 0.14;
    const outcome = x < pSound ? 'INITIAL_SUCCESS' : x < pSound + bias[1] ? 'UNASSISTED_CORRECTION' : x < pSound + bias[1] + bias[2] ? 'ASSISTED_CORRECTION' : 'GIVEN_UP';
    const held = outcome === 'INITIAL_SUCCESS';
    const c = r();
    const confidence = r() > 0.72 ? null : held ? (c < 0.55 ? 'SURE' : c < 0.9 ? 'FAIRLY' : 'UNSURE') : (c < 0.38 ? 'SURE' : c < 0.76 ? 'FAIRLY' : 'UNSURE');
    const repeat = r() < 0.18;
    const difficulty = Math.round(1420 + progress * 200 + (r2() - 0.5) * 240);
    const flag = r2();
    // Shape of the submitted tree: it slowly grows deeper and wider.
    const depth = Math.max(2, Math.round(2.6 + progress * 3 + (r3() - 0.5) * 2.4));
    const cands = Math.min(3, 1 + Math.floor(progress * 1.6 + r3() * 1.2));
    const sides = Math.floor(progress * 1.5 + r3() * 1.1);
    const caught = Math.floor(r3() * (1 + progress * 2.2));
    const fault = held ? null : FAULTS[Math.floor(r3() * FAULTS.length)];
    out.push({ date: onTrainingDay(d.toISOString().slice(0, 10)), mode, outcome, confidence, repeat, difficulty, related: !repeat && progress > 0.3 && flag < 0.16, maint: repeat && flag < 0.35, family: ['Forcing lines', 'Defence', 'Endgames', 'Quiet moves'][Math.floor(r() * 4)], tree: { depth, cands, sides, caught }, fault });
  }
  return out;
}

const GAPS = [1, 3, 7, 21];
const addDays = (iso, n) => { const d = new Date(`${iso}T12:00:00`); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); };
function withReviews(runs, seed) {
  const r = rng(seed);
  return runs.map((h) => {
    if (h.repeat || h.outcome === 'INITIAL_SUCCESS') return h;
    let step = 0; let lastDate = h.date;
    while (step < GAPS.length && addDays(lastDate, GAPS[step]) < '2026-10-22') { lastDate = addDays(lastDate, GAPS[step]); step = r() < 0.68 ? step + 1 : 0; }
    return { ...h, review: { step, lastDate } };
  });
}
// The latest Guided run is strong, so the prototype can show the step-up suggestion when Guided is selected.
function strongFinish(runs, pattern) {
  const firsts = runs.map((h, i) => (h.repeat ? -1 : i)).filter((i) => i >= 0).slice(-pattern.length);
  return runs.map((h, i) => { const k = firsts.indexOf(i); return k < 0 ? h : { ...h, outcome: pattern[k] ? 'INITIAL_SUCCESS' : 'UNASSISTED_CORRECTION' }; });
}

export const HISTORY = [
  ...withReviews(makeRuns('STANDARD', 46, 7, [0.32, 0.22, 0.3]), 3),
  ...withReviews(strongFinish(makeRuns('GUIDED', 18, 11, [0.45, 0.25, 0.22]), [1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1]), 5),
  ...withReviews(makeRuns('STRICT_OTB', 4, 19, [0.2, 0.3, 0.3]), 9),
];
export { OUTCOMES };

// Ratings as fetched from the imported public username, per time control. `start` is six weeks earlier; `weekly` runs from start to now.
export const PROFILE = {
  lichess: { fetched: '2026-10-21', ratings: {
    blitz: { now: 1688, start: 1702, weekly: [1702, 1695, 1710, 1698, 1684, 1691, 1688] },
    rapid: { now: 1712, start: 1664, weekly: [1664, 1671, 1668, 1685, 1693, 1701, 1712] },
    classical: { now: 1745, start: 1731, weekly: [1731, 1731, 1738, 1738, 1742, 1745, 1745] } } },
  chesscom: { fetched: '2026-10-21', ratings: {
    blitz: { now: 1594, start: 1610, weekly: [1610, 1602, 1611, 1597, 1588, 1599, 1594] },
    rapid: { now: 1631, start: 1598, weekly: [1598, 1604, 1601, 1615, 1622, 1626, 1631] },
    daily: { now: 1702, start: 1690, weekly: [1690, 1690, 1694, 1697, 1697, 1700, 1702] } } },
};

export const SAMPLE_GAMES = [
  { id: 'g1', white: 'you', black: 'kestrel_77', result: '0-1', tc: '10+5', date: '2026-10-20', whiteElo: 1712, blackElo: 1745, moves: 41, opening: 'Sicilian, Najdorf' },
  { id: 'g2', white: 'mossbank', black: 'you', result: '1/2-1/2', tc: '15+10', date: '2026-10-19', whiteElo: null, blackElo: null, moves: 58, opening: 'Queen’s Gambit Declined' },
  { id: 'g3', white: 'you', black: 'ladderline', result: '1-0', tc: '5+3', date: '2026-10-18', whiteElo: 1698, blackElo: 1650, moves: 33, opening: 'Italian Game' },
  { id: 'g4', white: 'parallax_9', black: 'you', result: '1-0', tc: '10+0', date: '2026-10-16', whiteElo: 1760, blackElo: 1701, moves: 29, opening: 'Caro-Kann, Advance' },
  { id: 'g5', white: 'you', black: 'old_tower', result: '0-1', tc: 'Daily', date: '2026-10-11', whiteElo: 1690, blackElo: null, moves: 47, opening: 'English Opening' },
];
