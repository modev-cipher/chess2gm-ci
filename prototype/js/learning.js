// Confidence calibration, mode-step suggestions and the review schedule.
// Thresholds are prototype choices, not calibrated values; see UX_VALIDATION.md §5.
import { HISTORY, PROFILE } from './fixtures/history.js';
import { POSITIONS } from './fixtures/positions.js';
import { settings, saveSettings } from './util.js';

export const CONFIDENCE = { SURE: 'Sure', FAIRLY: 'Fairly sure', UNSURE: 'Not sure' };
export const MODE_LABEL = { GUIDED: 'Guided', STANDARD: 'Standard', STRICT_OTB: 'Strict OTB' };
export const NEXT_MODE = { GUIDED: 'STANDARD', STANDARD: 'STRICT_OTB' };
const MODE_GAIN = {
  STANDARD: 'Moves are still checked, but your line isn’t drawn on the board and checkpoints wait until you submit.',
  STRICT_OTB: 'Like over the board: you name the squares, and nothing is checked until you submit.',
};
export const MIN_CALIBRATION = 10;
export const FEW_POSITIONS = 5;
export const STEP_WINDOW = 12;
const STEP_HELD = 9;
export const REVIEW_GAPS = [1, 3, 7, 21];
export const MAINTENANCE_GAPS = [60, 120];
export const TODAY = '2026-10-22';

const day = (iso, add = 0) => { const d = new Date(`${iso}T12:00:00`); d.setDate(d.getDate() + add); return d.toISOString().slice(0, 10); };
const between = (a, b) => Math.round((new Date(`${b}T12:00:00`) - new Date(`${a}T12:00:00`)) / 86400000);
export const shortDate = (iso) => new Date(`${iso}T12:00:00`).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
export function relDay(iso) {
  const d = between(TODAY, iso);
  if (d === 0) return 'today';
  if (d === 1) return 'tomorrow';
  if (d === -1) return 'yesterday';
  return d > 0 ? `in ${d} days` : `${-d} days ago`;
}

/** First exposures in a mode, oldest first, with this session's finished positions appended. */
export function firstExposures(mode, sessionResults = {}) {
  const today = Object.entries(sessionResults).filter(([, r]) => r.mode === mode && !r.review && r.outcome !== 'SKIPPED')
    .map(([id, r]) => ({ date: TODAY, mode, outcome: r.outcome, confidence: r.confidence ?? null, difficulty: POSITIONS[id]?.difficulty ?? SKILL_MODEL.prior }));
  return [...HISTORY.filter((h) => h.mode === mode && !h.repeat), ...today];
}

export function calibration(runs) {
  const answered = runs.filter((r) => r.confidence);
  const rows = Object.entries(CONFIDENCE).map(([k, label]) => {
    const rs = answered.filter((r) => r.confidence === k);
    const held = rs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
    return { k, label, n: rs.length, held, pct: rs.length >= FEW_POSITIONS ? Math.round((held / rs.length) * 100) : null };
  });
  const by = Object.fromEntries(rows.map((r) => [r.k, r]));
  let note = '';
  if (answered.length >= MIN_CALIBRATION && by.SURE.n >= FEW_POSITIONS && by.UNSURE.n >= FEW_POSITIONS) {
    if (by.SURE.pct >= 70 && by.SURE.pct - by.UNSURE.pct >= 20) note = 'Your confidence tracks your results: when you’re sure, the line usually holds.';
    else if (by.SURE.pct < 50) note = `When you were sure, ${by.SURE.held} of ${by.SURE.n} held. A last check of the opponent’s best reply is worth it even when a line feels clear.`;
    else note = 'Feeling sure and being right only partly line up so far. Keep answering — the picture gets clearer with more positions.';
  }
  return { rows, answered: answered.length, total: runs.length, note };
}

/** A suggestion to move up one mode after a run of sound first attempts. Never changes the mode itself. */
export function modeSuggestion(mode, sessionResults = {}) {
  const next = NEXT_MODE[mode];
  if (!next) return null;
  const runs = firstExposures(mode, sessionResults);
  const recent = runs.slice(-STEP_WINDOW);
  if (recent.length < STEP_WINDOW) return null;
  const held = recent.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
  if (held < STEP_HELD) return null;
  const snooze = settings.stepSnooze?.[mode];
  if (snooze != null && runs.length < snooze + STEP_WINDOW) return null;
  return { from: mode, to: next, held, of: STEP_WINDOW, gain: MODE_GAIN[next] };
}
export function snoozeSuggestion(mode) {
  saveSettings({ stepSnooze: { ...(settings.stepSnooze ?? {}), [mode]: firstExposures(mode).length } });
}

/** Reviews scheduled into today's session. At most one review per four positions, so new positions stay the majority. */
export const PLAN_REVIEWS = { lucena: { first: '2026-10-21', step: 0 } };
export const REVIEWS_PER_SESSION = 1;

/**
 * Positions that didn't hold on the first attempt come back after 1, 3, 7 and 21 days.
 * A review that holds moves to the next gap; one that doesn't starts the gaps again.
 * After the last gap a position moves to long-term maintenance, as do must-know and kept positions once solved.
 * Due reviews beyond today's session wait for the next one instead of piling up as "overdue".
 */
export function reviewQueue(sessionResults = {}) {
  const today = Object.entries(PLAN_REVIEWS).map(([id, r]) => {
    const res = sessionResults[id];
    if (!res) return { id, first: r.first, step: r.step, due: TODAY, status: 'today' };
    const nx = nextReview(res.attempt1Sound, r);
    return nx.done ? { id, first: r.first, step: REVIEW_GAPS.length, due: day(TODAY, MAINTENANCE_GAPS[0]), status: 'long' } : { id, first: r.first, step: nx.step, due: day(TODAY, nx.gap), status: 'soon', reset: nx.reset };
  });
  const past = HISTORY.filter((h) => h.review).map((h) => {
    const { step, lastDate } = h.review;
    if (step >= REVIEW_GAPS.length) return { first: h.date, step, due: day(lastDate, MAINTENANCE_GAPS[0]), status: 'long' };
    const due = day(lastDate, REVIEW_GAPS[step]);
    return { first: h.date, step, due, status: due <= TODAY ? 'next' : between(TODAY, due) <= 7 ? 'soon' : 'later' };
  });
  const order = { today: 0, next: 1, soon: 2, later: 3, long: 4 };
  return [...today, ...past].sort((a, b) => order[a.status] - order[b.status] || (a.due ?? '').localeCompare(b.due ?? ''));
}
export function nextReview(firstAttemptHeld, review) {
  if (!review) return firstAttemptHeld ? null : { gap: REVIEW_GAPS[0], step: 0 };
  if (!firstAttemptHeld) return { gap: REVIEW_GAPS[0], step: 0, reset: true };
  const step = review.step + 1;
  return step >= REVIEW_GAPS.length ? { done: true } : { gap: REVIEW_GAPS[step], step };
}

export const isKept = (id) => !!settings.kept?.includes(id);
export function toggleKept(id) {
  const kept = new Set(settings.kept ?? []);
  if (kept.has(id)) kept.delete(id); else kept.add(id);
  saveSettings({ kept: [...kept] });
}
export const inMaintenance = (id) => !!POSITIONS[id]?.mustKnow || isKept(id);

/** Retention (same position again), transfer (related unseen positions) and maintenance (long-term), never pooled. */
export function reviewMeasures(sessionResults = {}) {
  const today = Object.values(sessionResults).filter((r) => r.outcome !== 'SKIPPED');
  const tally = (rs) => ({ n: rs.length, held: rs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length });
  return {
    retention: tally([...HISTORY.filter((h) => h.repeat && !h.maint), ...today.filter((r) => r.review)]),
    transfer: tally(HISTORY.filter((h) => h.related)),
    maintenance: tally(HISTORY.filter((h) => h.maint)),
    pool: HISTORY.filter((h) => h.review?.step >= REVIEW_GAPS.length).length + Object.values(POSITIONS).filter((p) => p.mustKnow).length + (settings.kept?.length ?? 0),
  };
}

/** 95% Wilson interval for a proportion, used to keep small samples from reading as certain. */
export function wilson(held, n, z = 1.96) {
  if (!n) return [0, 1];
  const p = held / n, d = 1 + (z * z) / n;
  const c = (p + (z * z) / (2 * n)) / d;
  const h = (z * Math.sqrt((p * (1 - p)) / n + (z * z) / (4 * n * n))) / d;
  return [Math.max(0, c - h), Math.min(1, c + h)];
}

// Provisional skill estimate: Glicko-1 style updates of the player's level against each position's difficulty, per mode.
// Every constant here is a prototype guess (docs/OPEN_QUESTIONS.md OQ-13), not a calibrated model.
export const SKILL_MODEL = { version: 'proto-glicko-1', prior: 1500, priorRd: 300, minRd: 50, rdGrowthPerDay: 4 };
const Q = Math.log(10) / 400;
const gRd = (rd) => 1 / Math.sqrt(1 + (3 * Q * Q * rd * rd) / (Math.PI * Math.PI));
export function skillSeries(mode, sessionResults = {}) {
  const runs = firstExposures(mode, sessionResults);
  let r = SKILL_MODEL.prior, rd = SKILL_MODEL.priorRd, last = null;
  const out = [];
  for (const run of runs) {
    if (last) rd = Math.min(SKILL_MODEL.priorRd, Math.sqrt(rd * rd + SKILL_MODEL.rdGrowthPerDay ** 2 * between(last, run.date)));
    const g = gRd(0), e = 1 / (1 + 10 ** ((-g * (r - run.difficulty)) / 400));
    const d2 = 1 / (Q * Q * g * g * e * (1 - e));
    const s = run.outcome === 'INITIAL_SUCCESS' ? 1 : 0;
    r += (Q / (1 / (rd * rd) + 1 / d2)) * g * (s - e);
    rd = Math.max(SKILL_MODEL.minRd, Math.sqrt(1 / (1 / (rd * rd) + 1 / d2)));
    last = run.date;
    out.push({ date: run.date, r, rd, difficulty: run.difficulty });
  }
  return out;
}

/** Suggest easier or harder positions only when the recent held rate is credibly outside a middle band. Never applied automatically. */
export const DIFFICULTY = { easier: 'Easier', matched: 'Matched', harder: 'Harder' };
const DIFF_STEP = { easier: 'matched', matched: 'harder' };
const DIFF_DOWN = { harder: 'matched', matched: 'easier' };
export function difficultySuggestion(mode, sessionResults = {}) {
  const recent = firstExposures(mode, sessionResults).slice(-STEP_WINDOW);
  if (recent.length < STEP_WINDOW) return null;
  const held = recent.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
  const [lo, hi] = wilson(held, recent.length);
  const cur = settings.difficulty ?? 'matched';
  if (settings.diffSnooze?.[mode] === `${cur}:${firstExposures(mode, sessionResults).length}`) return null;
  if (lo > 0.6 && DIFF_STEP[cur]) return { to: DIFF_STEP[cur], held, of: recent.length, dir: 'up' };
  if (hi < 0.4 && DIFF_DOWN[cur]) return { to: DIFF_DOWN[cur], held, of: recent.length, dir: 'down' };
  return null;
}
export function snoozeDifficulty(mode) {
  saveSettings({ diffSnooze: { ...(settings.diffSnooze ?? {}), [mode]: `${settings.difficulty ?? 'matched'}:${firstExposures(mode).length}` } });
}

/** Goals: optional, informational, never a promise. Online ratings come from the imported profile; FIDE and titles are self-reported. */
export const TIME_CONTROLS = { bullet: 'Bullet', blitz: 'Blitz', rapid: 'Rapid', classical: 'Classical', daily: 'Daily' };
export const PLATFORMS = { lichess: 'Lichess', chesscom: 'Chess.com' };
export const TITLES = { CM: 2200, FM: 2300, IM: 2400, GM: 2500, WCM: 2000, WFM: 2100, WIM: 2200, WGM: 2300 };
const NORM_TITLES = new Set(['IM', 'GM', 'WIM', 'WGM']);
export function goalStatus(goal = settings.goal, sessionResults = {}) {
  if (!goal) return null;
  if (goal.kind === 'online') {
    const p = PROFILE[goal.platform], rt = p?.ratings[goal.tc];
    return { label: `${PLATFORMS[goal.platform]} ${TIME_CONTROLS[goal.tc].toLowerCase()} ${goal.target}`, now: rt?.now ?? null, start: rt?.start ?? null, target: goal.target, source: rt ? `Fetched ${shortDate(p.fetched)} from your imported username` : 'No rated games at this time control in your import', unit: '', since: 'in six weeks' };
  }
  if (goal.kind === 'fide') return { label: `FIDE ${goal.target}`, now: goal.current ?? null, start: goal.start ?? goal.current ?? null, target: goal.target, source: 'You entered this; it isn’t checked against FIDE', unit: '', since: 'since you set the goal' };
  if (goal.kind === 'title') return { label: `${goal.title} title`, now: goal.current ?? null, start: goal.start ?? goal.current ?? null, target: TITLES[goal.title], source: `FIDE rating you entered · ${goal.title} needs ${TITLES[goal.title]}${NORM_TITLES.has(goal.title) ? ' plus norms' : ''}`, unit: '', since: 'since you set the goal' };
  const runs = firstExposures(goal.mode, sessionResults).slice(-20);
  const held = runs.filter((r) => r.outcome === 'INITIAL_SUCCESS').length;
  return { label: `${MODE_LABEL[goal.mode]}: ${goal.target}% of first attempts held`, now: runs.length ? Math.round((held / runs.length) * 100) : null, start: null, target: goal.target, source: `${held} of your last ${runs.length} ${MODE_LABEL[goal.mode]} first attempts`, unit: '%', small: runs.length < FEW_POSITIONS };
}
export function goalReason(goal = settings.goal) {
  if (!goal || settings.goalWeighting === false) return null;
  if (goal.kind === 'online') return goal.tc === 'classical' || goal.tc === 'rapid' || goal.tc === 'daily' ? 'leaning toward longer calculation' : 'leaning toward quicker decisions';
  if (goal.kind === 'training') return `leaning toward ${MODE_LABEL[goal.mode]} practice`;
  return 'leaning toward longer calculation';
}

// Consistency: is the player showing up? Kept apart from every learning measure: volume never counts as improvement,
// and a missed week never lowers a learning number.
export const WEEKLY_TARGET_DEFAULT = 3;
export const weekStart = (iso) => { const d = new Date(`${iso}T12:00:00`); return day(iso, -((d.getDay() + 6) % 7)); };

/** Days with at least one finished position, in any mode and with any outcome. */
export function trainingDays(sessionResults = {}) {
  const days = new Set(HISTORY.map((h) => h.date));
  if (Object.values(sessionResults).some((r) => r.outcome && r.outcome !== 'SKIPPED')) days.add(TODAY);
  return days;
}

/** The target in force for a week. A change applies from the week it was made; earlier weeks keep theirs. */
export function targetFor(week) {
  const log = [...(settings.targetLog ?? [])].sort((a, b) => a.from.localeCompare(b.from));
  let t = WEEKLY_TARGET_DEFAULT;
  for (const e of log) if (e.from <= week) t = e.target;
  return t;
}
export function setWeeklyTarget(target) {
  const from = weekStart(TODAY);
  const log = (settings.targetLog ?? []).filter((e) => e.from !== from);
  saveSettings({ weeklyTarget: target, targetLog: [...log, { from, target }] });
}

/** Weekly streak. Weeks with the streak switched off pause it; an unfinished week never breaks it. */
export function consistency(sessionResults = {}, show = 8) {
  const days = trainingDays(sessionResults);
  const thisWeek = weekStart(TODAY);
  const first = weekStart([...days].sort()[0] ?? TODAY);
  const weeks = [];
  for (let w = first; w <= thisWeek; w = day(w, 7)) {
    const dates = Array.from({ length: 7 }, (_, i) => day(w, i));
    const n = dates.filter((d) => days.has(d)).length;
    const target = targetFor(w);
    weeks.push({ start: w, dates, trained: dates.map((d) => days.has(d)), n, target, met: target != null && n >= target, current: w === thisWeek });
  }
  let run = 0, longest = 0;
  for (const wk of weeks) {
    if (wk.current) break;
    if (wk.target == null) continue;
    run = wk.met ? run + 1 : 0;
    longest = Math.max(longest, run);
  }
  const now = weeks.at(-1);
  const streak = now.met ? run + 1 : run;
  return { on: now.target != null, target: now.target, streak, longest: Math.max(longest, streak), now, weeks: weeks.slice(-show) };
}
