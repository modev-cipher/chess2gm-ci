// System diagnosis for the v3 study: recurring patterns from verified receipts, never from the player's
// self-report and never shown before a position is resolved. Windows and the minimum count are prototype
// choices (docs OQ-13), not calibrated values.
import { HISTORY } from '../fixtures/history.js';

export const WINDOW = 20;
export const MIN_PATTERN = 3;

export const PATTERNS = {
  POST_PROMOTION_HORIZON_STOP: {
    name: 'Lines that stop too early',
    what: 'A line ended while the opponent still had a check, capture or promotion to reply with.',
    practice: 'Find the win', drill: 'win',
  },
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: {
    name: 'The opponent’s best reply',
    what: 'A line assumed a weaker answer than the one available.',
    practice: 'Resource hunt', drill: 'hunt',
  },
  CANDIDATE_OMISSION_BLUNDER: {
    name: 'A second first move',
    what: 'The strongest first move was never in the analysis.',
    practice: '3 · 6 · 9', drill: '369',
  },
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: {
    name: 'Judging the final position',
    what: 'The line was right; the verdict at its end was not.',
    practice: 'Prove your answer', drill: 'question',
  },
  ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP: {
    name: 'Stalemate after promotion',
    what: 'A promotion that looked winning allowed a stalemate defence.',
    practice: 'Find the win', drill: 'win',
  },
};

const firsts = (mode) => HISTORY.filter((h) => h.mode === mode && !h.repeat);

/** Patterns in first attempts that did not hold: last WINDOW against the WINDOW before, most frequent first. */
export function recurring(mode) {
  const runs = firsts(mode);
  const recent = runs.slice(-WINDOW), prev = runs.slice(-2 * WINDOW, -WINDOW);
  const count = (rs, f) => rs.filter((r) => r.outcome !== 'INITIAL_SUCCESS' && r.fault === f).length;
  const faults = [...new Set(runs.map((r) => r.fault).filter((f) => PATTERNS[f]))];
  return faults
    .map((f) => ({ fault: f, ...PATTERNS[f], recent: count(recent, f), prev: count(prev, f), nRecent: recent.length, nPrev: prev.length }))
    .filter((p) => p.recent + p.prev > 0)
    .sort((a, b) => b.recent - a.recent || b.prev - a.prev);
}

/** The pattern a resolved position connects to, if the receipt's fault is one the player has met often enough. */
export function connection(mode, fault) {
  const family = fault === 'ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP' ? 'POST_PROMOTION_HORIZON_STOP' : fault;
  const p = recurring(mode).find((x) => x.fault === family);
  return p && p.recent >= MIN_PATTERN ? p : null;
}
