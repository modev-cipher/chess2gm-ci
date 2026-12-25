// Drill formats for the v3 study. Assistance mode and exercise objective stay separate axes: a drill sets
// the objective and its positions; the player picks the mode. Plans use the authored fixture positions.
import { MIXED_PLAN, SESSION_PLAN } from '../fixtures/positions.js';

export const GROUPS = ['Everyday', 'Situations', 'Time', 'Assisted'];

export const DRILLS = [
  { id: 'mixed', group: 'Everyday', title: 'Mixed', line: 'Quiet, equal, defensive or tactical. Some have no trick at all, like a real game.', time: '~10 min a position', submit: 'Your move and lines', plan: MIXED_PLAN },
  { id: 'next', group: 'Everyday', title: 'Next move', line: 'One position, one decision. Think as deep as you like; only the move is checked.', time: '~2 min', submit: 'One move', plan: ['colle', 'kasparov99'], decisionOnly: true,
    objective: 'Choose your move. Lines are optional; only the move is checked.' },
  { id: 'win', group: 'Situations', title: 'Find the win', line: 'You’re told you’re winning. Prove it with a forcing line.', time: '~8 min', submit: 'A winning line', plan: ['opera', 'saavedra'],
    objective: 'You’re winning. Prove it with a forcing line and a verdict at its end.' },
  { id: 'hunt', group: 'Situations', title: 'Resource hunt', line: 'It looks lost. Find the move that keeps you in the game.', time: '~8 min', submit: 'The saving move and line', plan: ['reti'],
    objective: 'It looks lost. Find the move that keeps you in the game, and show why it holds.' },
  { id: 'convert', group: 'Situations', title: 'Clean conversion', line: 'You’re better. Win without giving counterplay.', time: '~10 min', submit: 'Your plan as a line', plan: ['lucena'],
    objective: 'You’re better. Show how you win without giving counterplay.' },
  { id: 'question', group: 'Situations', title: 'Prove your answer', line: 'A yes-or-no question about a position. Answer, then back it with the line that proves it.', time: '~6 min', submit: 'An answer and its line', plan: ['saavedraQ'] },
  { id: '369', group: 'Time', title: '3 · 6 · 9', line: 'Your best move so far is noted at 3, 6 and 9 minutes of thinking. Notes aren’t submissions; the clock pauses when you do.', time: '9 min or more', submit: 'Three notes, then your move', plan: ['fischer72'], checkpoints: [3, 6, 9],
    objective: 'Think as long as you need. Your best move so far is noted at 3, 6 and 9 minutes.' },
  { id: 'timed', group: 'Time', title: 'Timed block', line: 'Several positions on one running clock. Feedback waits until the block ends; nothing is submitted for you.', time: '~30 min', submit: 'One answer per position', plan: SESSION_PLAN, timed: true },
  { id: 'evalbar', group: 'Assisted', title: 'Evaluation bar', line: 'Analyse with an engine reading beside the board. Results count as assisted, never as unassisted first attempts.', time: '~10 min', submit: 'Your move and lines', plan: ['kasparov99'], assisted: true, excludes: ['STRICT_OTB'],
    objective: 'The engine reading is on. This run counts as assisted.' },
];

export const drillById = (id) => DRILLS.find((d) => d.id === id) ?? null;

/** Small Trace-style drawings: graphite for the board, amber for the player's line, chalk blue for the coach. */
const sq = (x, y, s) => {
  const c = s / 4;
  let out = `<rect class="ln paper" x="${x}" y="${y}" width="${s}" height="${s}" rx="2"/>`;
  for (let i = 1; i < 4; i++) out += `<path class="ln fine" d="M${x + i * c} ${y} V${y + s} M${x} ${y + i * c} H${x + s}"/>`;
  return out;
};
const ART = {
  mixed: () => `${sq(14, 22, 44)}${sq(30, 14, 44)}${sq(46, 6, 44)}`,
  next: () => `${sq(18, 10, 64)}<path class="ln you" d="M34 66 L58 34"/><circle class="you-f" cx="58" cy="34" r="3.5"/>`,
  win: () => `${sq(10, 14, 60)}<path class="ln you" d="M22 64 C 34 52, 44 50, 50 36 S 66 22, 82 18"/><path class="ln co" d="M76 12 l6 6 -6 6"/>`,
  hunt: () => `${sq(10, 14, 60)}<path class="ln co" d="M84 14 l12 4 v8 c0 8 -5 12 -12 15 c-7 -3 -12 -7 -12 -15 v-8 z"/><path class="ln you" d="M50 64 L60 44"/>`,
  convert: () => `<path class="ln fine" d="M8 70 H96"/><path class="ln you" d="M12 64 L30 58 L42 60 L56 46 L70 40 L84 22"/><path class="ln" d="M84 22 V6"/><path class="ln co" d="M84 6 h12 l-4 4 4 4 h-12"/>`,
  question: () => `<rect class="ln paper" x="12" y="12" width="40" height="22" rx="11"/><text x="27" y="27">Yes</text><rect class="ln paper" x="12" y="42" width="40" height="22" rx="11"/><text x="28" y="57">No</text><path class="ln co" d="M60 53 l4 4 8 -9"/><path class="ln you" d="M60 30 C 72 30, 80 20, 94 22"/>`,
  369: () => `<circle class="ln" cx="52" cy="40" r="30"/>${[3, 6, 9].map((m) => { const a = (m / 12) * 2 * Math.PI - Math.PI / 2; return `<circle class="you-f" cx="${52 + 30 * Math.cos(a)}" cy="${40 + 30 * Math.sin(a)}" r="4"/>`; }).join('')}<path class="ln" d="M52 40 V18 M52 40 L66 48"/>`,
  timed: () => Array.from({ length: 4 }, (_, i) => `<rect class="ln paper" x="${10 + i * 22}" y="${16 + (i % 2) * 6}" width="18" height="24" rx="2"/>`).join('') + `<path class="ln fine" d="M10 62 H96"/><path class="ln you" d="M10 62 H54"/>`,
  evalbar: () => `<rect class="ln" x="12" y="10" width="10" height="62" rx="2"/><rect class="paper" x="13" y="38" width="8" height="33"/><path class="ln co" d="M8 38 H26"/>${sq(32, 10, 62)}`,
};
export const drillArt = (id) => `<svg class="il dr-art" viewBox="0 0 104 80" aria-hidden="true">${ART[id]()}</svg>`;
