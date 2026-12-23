import { formatNotation } from "../../lib/format";
import type { NotationStyle } from "./localStore";
import {
  displayMoveLabel,
  firstLeafInSubtree,
  formatEvalGlyph,
  type CaptureNode,
  type DeclaredEval,
} from "./treeState";

export interface CollapsedCandidateSummary {
  readonly tag: string;
  readonly plyCount: number;
  readonly plyText: string;
  readonly moveText: string | null;
  readonly verdictGlyph: string | null;
  readonly ariaLabel: string;
}

export function countCandidatePlies(
  nodes: Record<string, CaptureNode>,
  candId: string,
): number {
  const visited = new Set<string>();
  const stack = [candId];
  while (stack.length > 0) {
    const id = stack.pop()!;
    if (visited.has(id)) continue;
    const node = nodes[id];
    if (!node) continue;
    visited.add(id);
    for (const childId of node.children) {
      stack.push(childId);
    }
  }
  return visited.size;
}

export function candidateSummaryVerdict(
  nodes: Record<string, CaptureNode>,
  candId: string,
): string | null {
  const leaf = firstLeafInSubtree(nodes, candId);
  const rootCand = nodes[candId];
  const code = (leaf?.declaredEval ??
    rootCand?.declaredEval ??
    null) as DeclaredEval | null;
  const glyph = formatEvalGlyph(code);
  return glyph ? glyph : null;
}

export function buildCollapsedCandidateSummary(params: {
  readonly tag: string;
  readonly nodes: Record<string, CaptureNode>;
  readonly candId: string;
  readonly notationFormat: "SAN" | "COORDINATES";
  readonly notationStyle: NotationStyle;
  readonly maskNotation: boolean;
}): CollapsedCandidateSummary {
  const { tag, nodes, candId, notationFormat, notationStyle, maskNotation } =
    params;
  const plyCount = countCandidatePlies(nodes, candId);
  const plyText = `${plyCount} ${plyCount === 1 ? "move" : "moves"}`;

  if (maskNotation) {
    return {
      tag,
      plyCount,
      plyText,
      moveText: null,
      verdictGlyph: null,
      ariaLabel: `Candidate ${tag}, ${plyText}. Expand branch.`,
    };
  }

  const node = nodes[candId];
  const rawMove = node ? displayMoveLabel(node, notationFormat) : "";
  const moveText =
    rawMove && notationFormat === "SAN"
      ? formatNotation(rawMove, notationStyle)
      : rawMove || null;
  const verdictGlyph = candidateSummaryVerdict(nodes, candId);

  const parts = [`Candidate ${tag}`];
  if (moveText) parts.push(moveText);
  parts.push(plyText);
  if (verdictGlyph) parts.push(`verdict ${verdictGlyph}`);

  return {
    tag,
    plyCount,
    plyText,
    moveText,
    verdictGlyph,
    ariaLabel: `${parts.join(", ")}. Expand branch.`,
  };
}
