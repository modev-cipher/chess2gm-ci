// Coach layer. Every sentence is phrased from fact records produced by the audit, the engine table and the
// session record, never from free generation. In production these same records are the only input an optional
// language model may rephrase (TECH_STACK.md "Language formatting"); these templates are the required fallback.
// Only call these after a position is resolved: they disclose faults, locations and the key line.
import { Chess } from './vendor/chess.js';
import { ROOT_SCORES } from './fixtures/root-scores.js';
import { CONFIDENCE } from './learning.js';

const FAULT_KIND = {
  CANDIDATE_OMISSION_BLUNDER: 'choice', PASSIVE_RETREAT_BIAS: 'choice', MISSED_OPPONENT_DEFENSIVE_RESOURCE: 'choice',
  ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP: 'reply',
  POST_PROMOTION_HORIZON_STOP: 'short',
  ENDGAME_TEMPO_OR_BAHR_MISCOUNT: 'count',
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: 'eval',
  RETAINED_IMAGE_FAULT: 'board', ILLEGAL_IMAGINED_MOVE: 'board',
};
const KIND_PHRASE = {
  choice: 'a stronger first move was available',
  reply: 'the line missed an opponent reply',
  short: 'the line stopped before the position was clear',
  count: 'a race was miscounted',
  eval: 'the line was right but the final evaluation wasn’t',
  board: 'the line moved a piece from a square it had already left',
};
const RESOLVED = {
  INITIAL_SUCCESS: 'It held on the first attempt.',
  UNASSISTED_CORRECTION: 'You found and fixed it yourself, without a pinpoint.',
  ASSISTED_CORRECTION: 'You worked it out after the pinpoint.',
  GIVEN_UP: 'The solution was shown; your attempts are kept as they were.',
  INITIAL_ASSISTED_SUCCESS: 'It held on the first attempt, with the evaluation bar on.',
};

export function scoreText(s) {
  if (s == null) return '—';
  if (typeof s === 'number') s = { type: 'CP', cp: s };
  if (s.type === 'MATE') return `mate for ${s.winningColor === 'w' ? 'White' : 'Black'}`;
  const side = s.cp > 0 ? 'White' : 'Black', v = Math.abs(s.cp);
  if (v >= 1000) return `${side} winning`;
  if (v < 40) return 'equality';
  return `${s.cp > 0 ? '+' : '−'}${(v / 100).toFixed(2)}`;
}
function moveScore(pos, uci) {
  return pos.receipt.alternatives.find((a) => a.uci === uci)?.score ?? ROOT_SCORES[pos.id]?.[uci] ?? null;
}
function numbered(fen, ucis) {
  const g = new Chess(fen);
  const out = [];
  for (const u of ucis) {
    const turn = g.turn(), no = g.fen().split(' ')[5];
    const m = g.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
    if (!m) break;
    out.push(turn === 'w' ? `${no}.${m.san}` : out.length ? m.san : `${no}…${m.san}`);
  }
  return out.join(' ');
}
function moveAt(fen, ucis, k) {
  const g = new Chess(fen);
  for (const u of ucis.slice(0, k)) if (!g.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] })) return null;
  const u = ucis[k];
  if (!u) return null;
  const turn = g.turn(), no = g.fen().split(' ')[5];
  const m = g.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
  return m ? `${no}${turn === 'w' ? '.' : '…'}${m.san}` : null;
}
const bestAlt = (pos) => pos.receipt.alternatives[0];

export function receiptFacts(pos, run, labelOf) {
  const a1 = run.attempts[0];
  const au = a1?.audit;
  const facts = [];
  if (!au) return facts;
  const best = bestAlt(pos);
  const mine = au.committedUci;
  facts.push({ id: 'move', src: 'Attempt 1', text: `Your Attempt 1 move: ${au.committedSan} (${scoreText(moveScore(pos, mine))}).` });
  if (mine !== best.uci) facts.push({ id: 'best', src: 'Engine table', text: `Strongest move: ${best.san} (${scoreText(best.score)}).` });
  if (!au.sound) {
    const kind = FAULT_KIND[au.primaryFault];
    const where = au.breakdownNodeId && labelOf ? labelOf(au.breakdownNodeId) : null;
    facts.push({ id: 'fault', src: 'Audit fx-1', kind, text: `What broke: ${KIND_PHRASE[kind] ?? au.primaryFault}${where ? ` (at ${where})` : ''}.` });
  }
  if (mine === pos.audit.keyLine[0]) facts.push({ id: 'depth', src: 'Audit fx-1', text: `Your line followed the critical continuation for ${au.keyDepth} of ${pos.audit.keyLine.length} half-moves.` });
  facts.push({ id: 'key', src: 'Engine table', text: `Critical line: ${numbered(pos.fen, pos.audit.keyLine)}.` });
  facts.push({ id: 'outcome', src: 'Session record', text: RESOLVED[run.outcome] });
  if (a1.confidence) facts.push({ id: 'conf', src: 'Your answer', text: `Before submitting you said “${CONFIDENCE[a1.confidence]}”.` });
  return facts;
}

export function coachNote(pos, run, facts) {
  const au = run.attempts[0]?.audit;
  if (!au) return '';
  const best = bestAlt(pos);
  const f = Object.fromEntries(facts.map((x) => [x.id, x]));
  let s;
  if (au.sound) {
    s = au.committedUci === best.uci
      ? `${au.committedSan} was the strongest move, and your line held up against the best defence.`
      : `${au.committedSan} also works (${scoreText(moveScore(pos, au.committedUci))}), though ${best.san} was stronger (${scoreText(best.score)}).`;
  } else {
    const kind = f.fault?.kind;
    const lead = {
      choice: `You chose ${au.committedSan}, but ${best.san} was stronger: ${best.san} gives ${scoreText(best.score)}, ${au.committedSan} gives ${scoreText(moveScore(pos, au.committedUci))}.`,
      reply: `${au.committedSan} was the right idea, but your line missed a reply${f.fault.text.includes('(at') ? f.fault.text.slice(f.fault.text.indexOf(' (at')).replace(/\.$/, '') : ''}.`,
      short: `${au.committedSan} was the right idea, but the line stopped after ${au.keyDepth} half-move${au.keyDepth === 1 ? '' : 's'}, before the outcome was clear.`,
      count: `The race was miscounted: after ${au.committedSan} the numbers don’t work out the way your line assumed.`,
      eval: `Your moves were right; the evaluation at the end of the line wasn’t.`,
      board: `Your line moves a piece from a square it had already left.`,
    }[kind] ?? `Attempt 1 didn’t hold.`;
    s = lead;
  }
  return `${s} ${RESOLVED[run.outcome]}`;
}

export function whyQuestions(pos, run, labelOf) {
  const au = run.attempts[0]?.audit;
  const best = bestAlt(pos);
  const qs = [];
  const second = pos.receipt.alternatives[1];
  qs.push({ id: 'best', q: `Why is ${best.san} best?`, a: `${best.san} gives ${scoreText(best.score)}${second ? `; the next best, ${second.san}, gives ${scoreText(second.score)}` : ''}. The critical line runs ${numbered(pos.fen, pos.audit.keyLine)}. ${best.note ?? ''}`.trim(), src: ['Engine table'] });
  if (au && au.committedUci !== best.uci) {
    const alt = pos.receipt.alternatives.find((a) => a.uci === au.committedUci);
    qs.push({ id: 'mine', q: `What about ${au.committedSan}?`, a: `${au.committedSan} gives ${scoreText(moveScore(pos, au.committedUci))}; ${best.san} gives ${scoreText(best.score)}.${alt?.note ? ` ${alt.note}` : ''}`, src: ['Engine table'] });
  }
  if (au && !au.sound) {
    const kind = FAULT_KIND[au.primaryFault];
    const where = au.breakdownNodeId && labelOf ? labelOf(au.breakdownNodeId) : null;
    const why = {
      choice: `Your lines didn’t include ${best.san}. It gives ${scoreText(best.score)}; ${au.committedSan} gives ${scoreText(moveScore(pos, au.committedUci))}. ${/[+#x]/.test(best.san) ? `It’s a ${/[+#]/.test(best.san) ? 'check' : 'capture'}: a first pass over checks, captures and threats for both sides would include it.` : ''}`.trim(),
      reply: `Your line doesn’t record the opponent’s strongest reply${where ? ` after ${where}` : ''}, and that reply changes the evaluation.`,
      short: `Your line stopped after ${au.keyDepth} half-move${au.keyDepth === 1 ? '' : 's'}, before the outcome was clear${moveAt(pos.fen, pos.audit.keyLine, au.keyDepth) ? `: the critical line goes on with ${moveAt(pos.fen, pos.audit.keyLine, au.keyDepth)}` : ''}. A line is finished when you can judge the result: no check, capture, threat or quiet defence left for either side changes it.`,
      count: 'The race in your line doesn’t count every tempo, including the moves that create a threat on the way.',
      eval: 'The evaluation you declared at the end of your line doesn’t match the engine’s. Material, king safety and the side to move are the usual things to recount.',
      board: `Your line moves a piece from a square it had already left${where ? `, at ${where}` : ''}. Replaying the line from the start is one way to catch this.`,
    }[kind];
    qs.push({ id: 'miss', q: 'What did I miss?', a: `${why ?? ''} The critical line runs ${numbered(pos.fen, pos.audit.keyLine)}.`, src: ['Audit fx-1', 'Engine table'] });
  } else if (au) {
    const others = pos.receipt.alternatives.filter((a) => a.uci !== best.uci && typeof a.score === 'object' && a.score.type === 'CP' && a.score.cp >= pos.audit.acceptScore);
    qs.push({ id: 'only', q: `Was ${best.san} the only move?`, a: others.length ? `No. ${others.map((o) => `${o.san} (${scoreText(o.score)})`).join(', ')} also ${pos.audit.expected.includes('+-') ? (others.length > 1 ? 'win' : 'wins') : (others.length > 1 ? 'hold' : 'holds')}. ${pos.receipt.learning}` : `Yes. Every other move falls short. ${pos.receipt.learning}`, src: ['Engine table', 'Receipt'] });
  }
  qs.push({ id: 'a1', q: 'Why does Attempt 1 count?', a: 'Your first submission is the honest measure of how you calculate on your own. Repairs and help are kept beside it, never in place of it, so progress compares like with like.', src: ['Product rule'] });
  return qs;
}

export function sessionNote(ids, results) {
  const vals = ids.map((id) => results[id]).filter((r) => r && r.outcome !== 'SKIPPED');
  if (!vals.length) return null;
  const held = vals.filter((r) => r.attempt1Sound).length;
  const kinds = vals.filter((r) => !r.attempt1Sound).map((r) => FAULT_KIND[r.attempt1Fault]).filter(Boolean);
  const byKind = kinds.reduce((m, k) => ({ ...m, [k]: (m[k] ?? 0) + 1 }), {});
  const top = Object.entries(byKind).sort((a, b) => b[1] - a[1])[0];
  const fixedAlone = vals.filter((r) => r.outcome === 'UNASSISTED_CORRECTION').length;
  const sure = vals.filter((r) => r.confidence === 'SURE');
  const sureHeld = sure.filter((r) => r.attempt1Sound).length;
  const facts = [
    { src: 'Session record', text: `${held} of ${vals.length} first attempts held.` },
    ...Object.entries(byKind).map(([k, n]) => ({ src: 'Audit fx-1', text: `${n}× ${KIND_PHRASE[k]}.` })),
    fixedAlone ? { src: 'Session record', text: `${fixedAlone} fixed without help.` } : null,
    sure.length ? { src: 'Your answers', text: `Said “Sure” ${sure.length}×; ${sureHeld} held.` } : null,
  ].filter(Boolean);
  const parts = [`${held} of ${vals.length} first attempts held today.`];
  if (top && top[1] > 1) parts.push(`Twice ${KIND_PHRASE[top[0]]}. One session is a small sample, but it’s worth watching next time.`);
  else if (kinds.length) parts.push(`The misses had different causes: ${kinds.map((k) => KIND_PHRASE[k]).join('; ')}.`);
  if (fixedAlone) parts.push(`${fixedAlone === 1 ? 'One' : fixedAlone} of the misses you repaired on your own, without a pinpoint.`);
  if (sure.length && sureHeld < sure.length) parts.push(`When you said “Sure”, ${sureHeld} of ${sure.length} held.`);
  return { text: parts.join(' '), facts };
}
