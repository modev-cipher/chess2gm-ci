// Replays every fixture line with the vendored chess.js. Run: node prototype/scripts/validate-fixtures.mjs
import { Chess } from '../js/vendor/chess.js';
import { POSITIONS } from '../js/fixtures/positions.js';
import { DEMO_SCENARIOS } from '../js/fixtures/demo-scenarios.js';

let failures = 0;
const check = (label, fen, ucis) => {
  const c = new Chess(fen);
  for (const [i, u] of ucis.entries()) {
    try {
      c.move({ from: u.slice(0, 2), to: u.slice(2, 4), promotion: u[4] });
    } catch {
      console.error(`FAIL ${label}: ply ${i + 1} ${u} illegal in ${c.fen()}`);
      failures++;
      return null;
    }
  }
  return c;
};

const sparPlies = (steps) =>
  steps.flatMap((s) => (s.expect ? [s.expect[0]] : s.reply ? [s.reply] : s.auto ? s.auto : []));

for (const p of Object.values(POSITIONS)) {
  const a = p.audit;
  check(`${p.id} keyLine`, p.fen, a.keyLine);
  for (const t of a.traps ?? []) {
    const c = check(`${p.id} trap`, p.fen, t.path);
    if (c && p.id === 'saavedra') {
      c.move('Rc4+');
      c.move('Qxc4');
      if (!c.isStalemate()) { console.error('FAIL saavedra trap does not end in stalemate'); failures++; }
    }
  }
  for (const [k, rule] of Object.entries({ wrongRoot: a.wrongRoot, short: a.short })) {
    if (!rule) continue;
    const steps = rule.spar ?? a.spar;
    const from = rule.sparFrom ?? 0;
    const start = check(`${p.id} ${k} sparFrom`, p.fen, a.keyLine.slice(0, from));
    if (!start) continue;
    let consumed = 0;
    const rest = [];
    for (const s of steps) {
      const n = s.auto ? s.auto.length : 1;
      if (consumed >= from) rest.push(s);
      consumed += n;
    }
    check(`${p.id} ${k} spar`, start.fen(), sparPlies(rest));
  }
  for (const alt of p.receipt.alternatives) {
    const c = check(`${p.id} alt ${alt.san}`, p.fen, [alt.uci]);
    const san = c?.history().at(-1);
    if (c && san !== alt.san) { console.error(`FAIL ${p.id} alt ${alt.san}: chess.js writes ${san}`); failures++; }
  }
}
// Today demo: replay each scripted move from the node it branches from, and the live-board play.
// Demo positions must never coincide with session positions, so the demo can't reveal what comes next.
const sessionBoards = new Set(Object.values(POSITIONS).map((p) => p.fen.split(' ')[0]));
for (const sc of DEMO_SCENARIOS) {
  if (sessionBoards.has(sc.fen.split(' ')[0])) { console.error(`FAIL demo ${sc.id} reuses a session position`); failures++; }
  const lines = { root: [] };
  let cur = [];
  let live = null;
  for (const st of sc.steps) {
    if (st.t === 'move') {
      if (st.from) cur = [...lines[st.from]];
      cur = [...cur, st.uci];
      if (!check(`demo ${sc.id} ${cur.join(' ')}`, sc.fen, cur)) break;
      if (st.as) lines[st.as] = cur;
    } else if (st.t === 'live') {
      live = check(`demo ${sc.id} live start`, sc.fen, lines[st.at]);
    } else if (st.t === 'play' && live) {
      if (!check(`demo ${sc.id} play ${st.uci}`, live.fen(), [st.uci])) { live = null; continue; }
      live.move({ from: st.uci.slice(0, 2), to: st.uci.slice(2, 4), promotion: st.uci[4] });
    } else if ((st.t === 'pick' && !lines[st.label]) || (st.t === 'pinpoint' && !lines[st.at])) {
      console.error(`FAIL demo ${sc.id}: unknown label ${st.label ?? st.at}`); failures++;
    }
  }
  if (sc.id === 'lasker-1912' && !live?.isCheckmate()) { console.error('FAIL demo lasker-1912 live play does not end in mate'); failures++; }
}
console.log(failures ? `${failures} fixture failure(s)` : 'All fixture lines legal.');
process.exit(failures ? 1 : 0);
