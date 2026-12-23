// Demo auditor. Deterministic fixture rules per position stand in for the production engine workers.
// It returns a full audit record, and *separate* view builders produce what each stage may disclose.
// The self-check view is built from scratch with no location/fault fields, mirroring
// SelfCheckViewSchema in docs/specification/contracts.ts.
import { ROOT_SCORES } from './fixtures/root-scores.js';

const CORRUPTION_FAULT = { GHOST_ORIGIN: 'RETAINED_IMAGE_FAULT', ILLEGAL_GEOMETRY: 'ILLEGAL_IMAGINED_MOVE', INHERITED: 'ILLEGAL_IMAGINED_MOVE' };

function subtree(tree, id) {
  const out = [];
  const walk = (x) => { const n = tree.get(x); out.push(n); n.children.forEach(walk); };
  walk(id);
  return out;
}

// A required side line counts only when the player's tree contains it move for move, including the answer to the opponent's resource.
function hasLine(tree, ucis) {
  let ids = tree.root.children;
  for (const u of ucis) {
    const next = ids.map((id) => tree.get(id)).find((n) => n.uci === u);
    if (!next) return false;
    ids = next.children;
  }
  return true;
}

export function auditTree(position, tree) {
  const a = position.audit;
  const committed = tree.get(tree.committedNodeId);
  const nodes = subtree(tree, committed.id);
  const rules = [];
  const scores = ROOT_SCORES[position.id] ?? {};
  const rootScore = scores[committed.uci];
  const best = Math.max(...Object.values(scores).filter((v) => typeof v === 'number'));

  // Follow the key line inside the committed candidate.
  let depth = 0, keyNode = null;
  if (committed.uci === a.keyLine[0]) {
    let n = committed; depth = 1; keyNode = n;
    while (depth < a.keyLine.length) {
      const next = n.children.map((c) => tree.get(c)).find((c) => c.uci === a.keyLine[depth]);
      if (!next) break;
      n = next; keyNode = n; depth++;
    }
  }
  const lineNodes = keyNode ? tree.path(keyNode.id) : [committed, ...tree.mainline(committed.id)];
  const lineLeaf = keyNode ? tree.leafOfLine(keyNode.id) : lineNodes[lineNodes.length - 1];
  const evalNodes = [...tree.path(lineLeaf.id)].reverse();
  const evalNode = evalNodes.find((n) => n.declaredEval);

  let fault = null, breakdown = null, rule = null;

  const corrupt = nodes.find((n) => n.corruption && n.corruption !== 'INHERITED');
  if (corrupt) {
    fault = CORRUPTION_FAULT[corrupt.corruption];
    breakdown = corrupt;
    rule = {
      question: 'Pause at this point in your line. Is every piece really where you are picturing it?',
      squares: [corrupt.from, corrupt.to].filter(Boolean).slice(0, 2),
      hint: 'Replay the line from the start position, one move at a time, and watch where each piece lands.',
      hintSquares: [corrupt.from],
      kind: 'corruption',
    };
  }
  rules.push({ ruleId: 'BOARD_TRACKING', ruleVersion: 'fx-1', status: corrupt ? 'OBSERVED' : 'NOT_OBSERVED', evidenceNodeIds: corrupt ? [corrupt.id] : [], limitation: null });

  const rootOk = typeof rootScore === 'number' ? rootScore >= a.acceptScore : committed.uci === a.bestRoot;
  if (!fault && !rootOk) { fault = a.wrongRoot.fault; breakdown = committed; rule = { ...a.wrongRoot, kind: 'wrongRoot' }; }
  rules.push({ ruleId: 'ROOT_DECISION', ruleVersion: 'fx-1', status: rootOk ? 'NOT_OBSERVED' : 'OBSERVED', evidenceNodeIds: [committed.id], limitation: typeof rootScore === 'number' ? null : 'Move not in fixture table' });

  let trapHit = null;
  for (const t of a.traps ?? []) {
    const hit = nodes.find((n) => tree.path(n.id).map((x) => x.uci).join(' ') === t.path.join(' '));
    if (hit) { trapHit = { t, hit }; break; }
  }
  if (!fault && trapHit) { fault = trapHit.t.fault; breakdown = trapHit.hit; rule = { ...trapHit.t, kind: 'trap' }; }
  rules.push({ ruleId: 'OPPONENT_RESOURCE', ruleVersion: 'fx-1', status: trapHit ? 'OBSERVED' : 'NOT_OBSERVED', evidenceNodeIds: trapHit ? [trapHit.hit.id] : [], limitation: null });

  const onKey = committed.uci === a.keyLine[0];
  const shortLine = onKey && depth < a.minPlies;
  if (!fault && shortLine && a.short) { fault = a.short.fault; breakdown = keyNode; rule = { ...a.short, kind: 'short' }; }
  rules.push({ ruleId: 'LINE_HORIZON', ruleVersion: 'fx-1', status: shortLine ? 'OBSERVED' : onKey ? 'NOT_OBSERVED' : 'NOT_ASSESSED', evidenceNodeIds: keyNode ? [keyNode.id] : [], limitation: onKey ? null : 'Fixture tracks the main line only' });

  const evalOk = evalNode ? a.expected.includes(evalNode.declaredEval) : null;
  if (!fault && evalOk === false) {
    fault = 'CORRECT_CALCULATION_FAULTY_LEAF_EVAL';
    breakdown = evalNode;
    rule = {
      question: 'Stop at the end of this line and count again: material, king safety, and what each side can do next. Does your evaluation still stand?',
      squares: [evalNode.to].filter(Boolean),
      hint: 'Imagine it is the other side to move here. What is their best reply?',
      hintSquares: [],
      kind: 'eval',
    };
  }
  rules.push({ ruleId: 'LEAF_EVALUATION', ruleVersion: 'fx-1', status: evalOk === false ? 'OBSERVED' : evalOk ? 'NOT_OBSERVED' : 'NOT_ASSESSED', evidenceNodeIds: evalNode ? [evalNode.id] : [], limitation: evalNode ? null : 'No evaluation declared' });

  // Illustrative rubric (fixture): 10 base points, bonus shown separately.
  const pts = {
    decision: rootOk ? 4 : 0,
    horizon: onKey ? Math.round(3 * Math.min(1, depth / Math.max(1, a.minPlies))) : rootOk ? 2 : 0,
    evaluation: evalOk ? 2 : 0,
  };
  if (a.coverage) pts.coverage = a.coverage.every((line) => hasLine(tree, line)) ? 1 : 0;
  if (trapHit) pts.horizon = Math.min(pts.horizon, 1);
  if (corrupt) pts.horizon = 0;
  const basePoints = Object.values(pts).reduce((x, y) => x + y, 0);
  const bonusPoints = committed.uci === a.bestRoot && depth >= a.keyLine.length ? 1 : 0;

  return {
    status: 'COMPLETE',
    sound: !fault,
    primaryFault: fault ?? 'NONE_SOUND',
    breakdownNodeId: breakdown?.id ?? null,
    rule,
    rules,
    grade: { rubricId: 'fixture-calculation', rubricVersion: 'fx-1', maxBasePoints: 9 + (a.coverage ? 1 : 0), basePoints, bonusPoints, parts: pts,
      coveredBranches: tree.candidates.length, totalBranches: Math.max(tree.candidates.length, 2) },
    objectiveScore: typeof rootScore === 'number' ? { type: 'CP', cp: rootScore, perspective: 'WHITE' } : null,
    bestScore: best,
    humanPolicy: null,
    committedUci: committed.uci,
    committedSan: committed.san,
    keyDepth: depth,
  };
}

/** SelfCheckViewSchema: prompt + actions only. Nothing about where or what. */
export function selfCheckView(attemptIndex, retriesSinceAttempt1) {
  return {
    prompt: retriesSinceAttempt1 >= 2 ? 'TRY_AGAIN_OR_REQUEST_HELP' : 'RECHECK_YOUR_ANALYSIS',
    actions: ['EDIT', 'RETRY', 'REQUEST_HELP', 'LEAVE', 'GIVE_UP'],
  };
}

/** PinpointViewSchema: the breakdown location, a question (≤280 chars), ≤2 squares. */
export function pinpointView(audit, tree) {
  const node = tree.get(audit.breakdownNodeId);
  return {
    breakdownNodeId: audit.breakdownNodeId,
    currentFen: (tree.get(node.parentId)?.fen) ?? tree.rootFen,
    question: audit.rule.question.slice(0, 280),
    highlightSquares: (audit.rule.squares ?? []).slice(0, 2),
  };
}
