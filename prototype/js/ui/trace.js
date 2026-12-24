// Trace drawings for v3, in the line style of js/illustrations.js: graphite lines on drafting sheets,
// amber for the player's own thinking, chalk blue for the coach. None of them is ever drawn on the board.

/** A map of the player's own analysis: plies run left to right, one row per line, the current move filled. */
export function treeMap(tree, cursorId, { maxW = 300 } = {}) {
  const lane = new Map();
  let lanes = 0;
  const walk = (id) => {
    const n = tree.get(id);
    if (!n.children.length) { lane.set(id, lanes++); return lane.get(id); }
    const first = walk(n.children[0]);
    n.children.slice(1).forEach(walk);
    lane.set(id, first);
    return first;
  };
  const cands = tree.root.children;
  if (!cands.length) return '';
  cands.forEach(walk);
  let maxPly = 1;
  tree.nodes.forEach((n) => { if (n.id !== 'root') maxPly = Math.max(maxPly, n.ply); });
  const gx = Math.max(7, Math.min(18, (maxW - 30) / maxPly)), gy = 18, x0 = 22, y0 = 10;
  const X = (ply) => x0 + (ply - 1) * gx, Y = (id) => y0 + lane.get(id) * gy;
  const onPath = new Set(cursorId && cursorId !== 'root' ? tree.path(cursorId).map((n) => n.id) : []);
  let edges = '', nodes = '', labels = '';
  tree.nodes.forEach((n) => {
    if (n.id === 'root') return;
    const x = X(n.ply), y = Y(n.id);
    if (n.parentId !== 'root') {
      const px = X(n.ply - 1), py = Y(n.parentId);
      const d = py === y ? `M${px} ${py} H${x}` : `M${px} ${py} C ${px + gx * 0.7} ${py}, ${x - gx * 0.8} ${y}, ${x} ${y}`;
      edges += `<path class="tm-e${onPath.has(n.id) ? ' on' : ''}" d="${d}"/>`;
    }
    const cur = n.id === cursorId;
    nodes += `<circle class="tm-n${onPath.has(n.id) ? ' on' : ''}${cur ? ' cur' : ''}" cx="${x}" cy="${y}" r="${cur ? 5 : 3.6}" data-node="${n.id}"><title>Move ${n.ply}</title></circle>`;
  });
  cands.forEach((id, i) => { labels += `<text class="tm-l${onPath.has(id) ? ' on' : ''}" x="8" y="${Y(id) + 3.5}">${String.fromCharCode(65 + i)}</text>`; });
  const w = X(maxPly) + 10, h = y0 * 2 + (lanes - 1) * gy;
  return `<svg class="tm" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="Map of your analysis: ${cands.length} first move${cands.length === 1 ? '' : 's'}, ${lanes} line${lanes === 1 ? '' : 's'}, up to ${maxPly} moves deep">${labels}${edges}${nodes}</svg>`;
}

/**
 * Attempts as filed sheets: Attempt 1 at the bottom and never redrawn, each retry laid on top,
 * the coach's help as blue tabs between them, the resolving sheet stamped.
 */
export function attemptSheets(steps) {
  const sheets = steps.filter((s) => s.kind === 'attempt');
  const n = sheets.length;
  const W = 168, H = 86, dx = 26, dy = 18;
  const w = 24 + W + (n - 1) * dx + 6, h = 18 + H + (n - 1) * dy + 18;
  let body = '';
  let helpBefore = 0;
  let si = 0;
  for (const s of steps) {
    if (s.kind !== 'attempt') { helpBefore += 1; continue; }
    const x = 14 + si * dx, y = 14 + (n - 1 - si) * dy;
    const tabs = Array.from({ length: helpBefore }, (_, k) => `<rect class="co-tab" x="${x - 8}" y="${y + 8 + k * 13}" width="10" height="10" rx="2"/>`).join('');
    helpBefore = 0;
    const sketch = `<path class="ln you" d="M${x + 26} ${y + H - 20} C ${x + 40} ${y + H - 38}, ${x + 56} ${y + H - 30}, ${x + 74} ${y + H - 50}"/>`;
    const label = `<text x="${x + 7}" y="${y + H - 5}">Attempt ${si + 1}</text>`;
    const stamp = s.held ? `<g transform="rotate(-8 ${x + W - 26} ${y + 28})"><rect class="ln co" x="${x + W - 38}" y="${y + 16}" width="24" height="24" rx="3"/><path class="ln co" d="M${x + W - 32} ${y + 28} l5 5 9 -11"/></g>` : `<text class="dim" x="${x + W - 7}" y="${y + H - 5}" text-anchor="end">${si === 0 ? 'kept as filed' : 'didn’t hold'}</text>`;
    body += `<g><rect class="ln paper" x="${x}" y="${y}" width="${W}" height="${H}" rx="1.5"/>${tabs}${label}${sketch}${stamp}</g>`;
    si += 1;
  }
  const said = sheets.map((s, i) => `Attempt ${i + 1} ${s.held ? 'held' : 'didn’t hold'}`).join(', ');
  return `<svg class="il sheets-il" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${said}. Attempt 1 is kept as filed.">${body}</svg>`;
}

/**
 * The same map turned upright for a rail beside the board: moves run downward, lines sit side by side.
 * It fits the space it is given and never asks the board to shrink.
 */
export function treeRail(tree, cursorId, { w, h }) {
  const cands = tree.root.children;
  if (!cands.length) return '';
  const lane = new Map();
  let lanes = 0;
  const walk = (id) => {
    const n = tree.get(id);
    if (!n.children.length) { lane.set(id, lanes++); return lane.get(id); }
    const first = walk(n.children[0]);
    n.children.slice(1).forEach(walk);
    lane.set(id, first);
    return first;
  };
  cands.forEach(walk);
  let maxPly = 1;
  tree.nodes.forEach((n) => { if (n.id !== 'root') maxPly = Math.max(maxPly, n.ply); });
  const x0 = 12, y0 = 26;
  const gx = lanes > 1 ? Math.max(8, Math.min(16, (w - 2 * x0) / (lanes - 1))) : 0;
  const gy = Math.max(8, Math.min(24, (h - y0 - 12) / Math.max(1, maxPly - 1)));
  const X = (id) => x0 + lane.get(id) * gx, Y = (ply) => y0 + (ply - 1) * gy;
  const onPath = new Set(cursorId && cursorId !== 'root' ? tree.path(cursorId).map((n) => n.id) : []);
  let edges = '', nodes = '', labels = '';
  tree.nodes.forEach((n) => {
    if (n.id === 'root') return;
    const x = X(n.id), y = Y(n.ply);
    if (n.parentId !== 'root') {
      const px = X(n.parentId), py = Y(n.ply - 1);
      const d = px === x ? `M${px} ${py} V${y}` : `M${px} ${py} C ${px} ${py + gy * 0.7}, ${x} ${y - gy * 0.8}, ${x} ${y}`;
      edges += `<path class="tm-e${onPath.has(n.id) ? ' on' : ''}" d="${d}"/>`;
    }
    const cur = n.id === cursorId;
    nodes += `<circle class="tm-n${onPath.has(n.id) ? ' on' : ''}${cur ? ' cur' : ''}" cx="${x}" cy="${y}" r="${cur ? 5 : 3.6}" data-node="${n.id}"><title>Move ${n.ply}</title></circle>`;
  });
  cands.forEach((id, i) => { labels += `<text class="tm-l${onPath.has(id) ? ' on' : ''}" x="${X(id)}" y="12">${String.fromCharCode(65 + i)}</text>`; });
  const sw = Math.max(w, x0 * 2 + (lanes - 1) * gx), sh = Y(maxPly) + 12;
  return `<svg class="tm rail-svg" viewBox="0 0 ${sw} ${sh}" width="${sw}" height="${sh}" role="img" aria-label="Map of your analysis: ${cands.length} first move${cands.length === 1 ? '' : 's'}, ${lanes} line${lanes === 1 ? '' : 's'}, up to ${maxPly} moves deep">${labels}${edges}${nodes}</svg>`;
}
