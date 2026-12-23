import {
  TrainingSnapshotSchema,
  type RunStartView,
  type SnapshotAnswer,
  type SnapshotResponse,
  type TrainingHistory,
  type TrainingNode,
  type TrainingSnapshot,
} from "@chess2gm/contracts";
import type { MoveCorruption, NodeLegality } from "../../lib/domainClient";
import type { AssistanceMode } from "../../lib/router";

export type ExerciseDrill = RunStartView["drill"];
export type PositionHistory = TrainingHistory;

export type DeclaredEval = "+-" | "+/-" | "=" | "-/+" | "-+" | "UNCLEAR";
export type MoveInputKind =
  "ROOT" | "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP" | "VOICE";

export const EVAL_OPTIONS: ReadonlyArray<{
  code: DeclaredEval;
  glyph: string;
  label: string;
}> = [
  { code: "+-", glyph: "+−", label: "White winning (+−)" },
  { code: "+/-", glyph: "±", label: "White better (±)" },
  { code: "=", glyph: "=", label: "Equal (=)" },
  { code: "-/+", glyph: "∓", label: "Black better (∓)" },
  { code: "-+", glyph: "−+", label: "Black winning (−+)" },
  { code: "UNCLEAR", glyph: "∞", label: "Unclear (∞)" },
];

export function formatEvalGlyph(code: DeclaredEval | null | undefined): string {
  if (!code) return "";
  return EVAL_OPTIONS.find((item) => item.code === code)?.glyph ?? code;
}

export function formatUciCoord(uci: string): string {
  if (uci.length < 4) return uci;
  const from = uci.slice(0, 2);
  const to = uci.slice(2, 4);
  const promo = uci.length === 5 ? `=${uci[4]!.toUpperCase()}` : "";
  return `${from}–${to}${promo}`;
}

export interface CaptureNode extends TrainingNode {
  san: string | null;
  note: string;
}

export interface TreeState {
  treeId: string;
  runId: string;
  positionId: string;
  mode: AssistanceMode;
  drill: ExerciseDrill;
  rootFen: string;
  history: PositionHistory;
  nodes: Record<string, CaptureNode>;
  candidateIds: string[];
  committedNodeId: string | null;
  curNodeId: string;
  nextNodeNum: number;
  questionOption: "YES" | "NO" | "A" | "B" | null;
  questionJustificationNodeId: string | null;
  closedAnswer: SnapshotAnswer | null;
  reasonChoiceId: string | null;
  freeTextReason: string;
}

export function createInitialTreeState(params: {
  treeId?: string;
  runId: string;
  positionId: string;
  mode: AssistanceMode;
  drill: ExerciseDrill;
  rootFen: string;
  history: PositionHistory;
}): TreeState {
  const root: CaptureNode = {
    nodeId: "root",
    parentId: null,
    ply: 0,
    mode: params.mode,
    move: null,
    san: null,
    declaredEval: null,
    strictlyLegal: true,
    strictFen: params.rootFen,
    firstCorruptionPly: null,
    corruption: null,
    children: [],
    enteredAtMs: 0,
    input: "ROOT",
    note: "",
  };
  return {
    treeId: params.treeId ?? `tree-${params.runId}`,
    runId: params.runId,
    positionId: params.positionId,
    mode: params.mode,
    drill: params.drill,
    rootFen: params.rootFen,
    history: params.history,
    nodes: { root },
    candidateIds: [],
    committedNodeId: null,
    curNodeId: "root",
    nextNodeNum: 1,
    questionOption: null,
    questionJustificationNodeId: null,
    closedAnswer: null,
    reasonChoiceId: null,
    freeTextReason: "",
  };
}

export type TreeAction =
  | {
      type: "APPEND";
      parentId: string;
      uci: string;
      san: string | null;
      input: MoveInputKind;
      strictlyLegal: boolean;
      strictFen: string | null;
      firstCorruptionPly: number | null;
      corruption: MoveCorruption | null;
      enteredAtMs: number;
    }
  | { type: "SWITCH"; nodeId: string }
  | { type: "PRUNE"; nodeId: string }
  | { type: "DECLARE_EVAL"; nodeId: string; evalCode: DeclaredEval | null }
  | { type: "SET_NOTE"; nodeId: string; note: string }
  | { type: "MARK_COMMITTED"; nodeId: string | null }
  | { type: "TRANSFER_TO_ROOT"; candidateId: string }
  | {
      type: "APPLY_LEGALITY";
      facts: Record<string, NodeLegality>;
      sans?: Record<string, string>;
    }
  | {
      type: "SET_QUESTION";
      option: "YES" | "NO" | "A" | "B";
      justificationNodeId: string | null;
    }
  | { type: "SET_CLOSED_ANSWER"; answer: SnapshotAnswer | null }
  | {
      type: "SET_REASON";
      reasonChoiceId: string | null;
      freeTextReason: string;
    }
  | { type: "RESTORE"; state: TreeState };

function collectSubtreeIds(
  nodes: Record<string, CaptureNode>,
  rootId: string,
): Set<string> {
  const visited = new Set<string>();
  const stack = [rootId];
  while (stack.length > 0) {
    const id = stack.pop()!;
    if (visited.has(id)) continue;
    visited.add(id);
    const node = nodes[id];
    if (node) {
      for (const childId of node.children) {
        stack.push(childId);
      }
    }
  }
  return visited;
}

export function treeReducer(state: TreeState, action: TreeAction): TreeState {
  switch (action.type) {
    case "RESTORE":
      return action.state;

    case "SWITCH": {
      if (!Object.hasOwn(state.nodes, action.nodeId)) return state;
      return { ...state, curNodeId: action.nodeId };
    }

    case "APPEND": {
      const parent = state.nodes[action.parentId];
      if (!parent) return state;
      const existingChildId = parent.children.find(
        (id) => state.nodes[id]?.move === action.uci,
      );
      if (existingChildId) {
        return { ...state, curNodeId: existingChildId };
      }
      if (Object.keys(state.nodes).length >= 4096 || parent.ply >= 256) {
        return state;
      }

      let num = state.nextNodeNum;
      let nodeId = `n${num}`;
      while (Object.hasOwn(state.nodes, nodeId)) {
        num += 1;
        nodeId = `n${num}`;
      }

      const nextNode: CaptureNode = {
        nodeId,
        parentId: parent.nodeId,
        ply: parent.ply + 1,
        mode: state.mode,
        move: action.uci,
        san: action.san,
        declaredEval: null,
        strictlyLegal: action.strictlyLegal,
        strictFen: action.strictFen,
        firstCorruptionPly: action.firstCorruptionPly,
        corruption: action.corruption,
        children: [],
        enteredAtMs: action.enteredAtMs,
        input: action.input,
        note: "",
      };

      const nextNodes: Record<string, CaptureNode> = {
        ...state.nodes,
        [parent.nodeId]: {
          ...parent,
          children: [...parent.children, nodeId],
        },
        [nodeId]: nextNode,
      };
      const candidateIds = nextNodes.root?.children ?? [];
      const committedNodeId =
        parent.nodeId === "root" && state.committedNodeId === null
          ? nodeId
          : state.committedNodeId;
      return {
        ...state,
        nodes: nextNodes,
        candidateIds: [...candidateIds],
        committedNodeId,
        curNodeId: nodeId,
        nextNodeNum: num + 1,
      };
    }

    case "PRUNE": {
      if (action.nodeId === "root") return state;
      const target = state.nodes[action.nodeId];
      if (!target || !target.parentId) return state;
      const parent = state.nodes[target.parentId];
      if (!parent) return state;

      const toDelete = collectSubtreeIds(state.nodes, action.nodeId);
      const nextNodes: Record<string, CaptureNode> = {};
      for (const [id, node] of Object.entries(state.nodes)) {
        if (!toDelete.has(id)) {
          nextNodes[id] = node;
        }
      }
      nextNodes[parent.nodeId] = {
        ...parent,
        children: parent.children.filter((id) => id !== action.nodeId),
      };
      const candidateIds = [...(nextNodes.root?.children ?? [])];
      const curNodeId = toDelete.has(state.curNodeId)
        ? parent.nodeId
        : state.curNodeId;
      const committedNodeId =
        state.committedNodeId && !toDelete.has(state.committedNodeId)
          ? state.committedNodeId
          : (candidateIds[0] ?? null);
      const questionJustificationNodeId =
        state.questionJustificationNodeId &&
        !toDelete.has(state.questionJustificationNodeId)
          ? state.questionJustificationNodeId
          : null;

      return {
        ...state,
        nodes: nextNodes,
        candidateIds,
        curNodeId,
        committedNodeId,
        questionJustificationNodeId,
      };
    }

    case "DECLARE_EVAL": {
      const node = state.nodes[action.nodeId];
      if (!node || action.nodeId === "root") return state;
      return {
        ...state,
        nodes: {
          ...state.nodes,
          [action.nodeId]: {
            ...node,
            declaredEval: action.evalCode,
          },
        },
      };
    }

    case "SET_NOTE": {
      const node = state.nodes[action.nodeId];
      if (!node) return state;
      return {
        ...state,
        nodes: {
          ...state.nodes,
          [action.nodeId]: {
            ...node,
            note: action.note,
          },
        },
      };
    }

    case "MARK_COMMITTED": {
      if (
        action.nodeId !== null &&
        !state.candidateIds.includes(action.nodeId)
      ) {
        return state;
      }
      return {
        ...state,
        committedNodeId: action.nodeId,
      };
    }

    case "TRANSFER_TO_ROOT": {
      if (!state.candidateIds.includes(action.candidateId)) return state;
      const current = state.candidateIds.filter(
        (id) => id !== action.candidateId,
      );
      const nextCandidates = [action.candidateId, ...current];
      const root = state.nodes.root;
      if (!root) return state;
      return {
        ...state,
        nodes: {
          ...state.nodes,
          root: { ...root, children: nextCandidates },
        },
        candidateIds: nextCandidates,
        committedNodeId: action.candidateId,
      };
    }

    case "APPLY_LEGALITY": {
      let changed = false;
      const nextNodes: Record<string, CaptureNode> = { ...state.nodes };
      for (const [id, fact] of Object.entries(action.facts)) {
        const existing = nextNodes[id];
        if (!existing) continue;
        const nextSan = action.sans?.[id] ?? existing.san;
        if (
          existing.strictlyLegal !== fact.strictlyLegal ||
          existing.strictFen !== fact.strictFen ||
          existing.firstCorruptionPly !== fact.firstCorruptionPly ||
          existing.corruption !== fact.corruption ||
          existing.san !== nextSan
        ) {
          changed = true;
          nextNodes[id] = {
            ...existing,
            strictlyLegal: fact.strictlyLegal,
            strictFen: fact.strictFen,
            firstCorruptionPly: fact.firstCorruptionPly,
            corruption: fact.corruption,
            san: nextSan,
          };
        }
      }
      return changed ? { ...state, nodes: nextNodes } : state;
    }

    case "SET_QUESTION":
      return {
        ...state,
        questionOption: action.option,
        questionJustificationNodeId: action.justificationNodeId,
      };

    case "SET_CLOSED_ANSWER":
      return { ...state, closedAnswer: action.answer };

    case "SET_REASON":
      return {
        ...state,
        reasonChoiceId: action.reasonChoiceId,
        freeTextReason: action.freeTextReason,
      };
  }
}

export function pathToNode(
  nodes: Record<string, CaptureNode>,
  nodeId: string,
): CaptureNode[] {
  const path: CaptureNode[] = [];
  let cursor = nodes[nodeId];
  let guard = 0;
  while (cursor && guard < 300) {
    path.push(cursor);
    cursor = cursor.parentId ? nodes[cursor.parentId] : undefined;
    guard += 1;
  }
  path.reverse();
  return path;
}

export function rootCandidateOf(
  nodes: Record<string, CaptureNode>,
  nodeId: string,
): string | null {
  const path = pathToNode(nodes, nodeId);
  return path[1]?.nodeId ?? null;
}

export function firstLeafInSubtree(
  nodes: Record<string, CaptureNode>,
  startId: string,
): CaptureNode | null {
  let cursor = nodes[startId];
  let guard = 0;
  while (cursor && cursor.children.length > 0 && guard < 300) {
    cursor = nodes[cursor.children[0]!];
    guard += 1;
  }
  return cursor ?? null;
}

export function displayMoveLabel(
  node: CaptureNode,
  notationFormat: "SAN" | "COORDINATES",
): string {
  if (!node.move) return "Start";
  if (notationFormat === "COORDINATES") return formatUciCoord(node.move);
  return node.san ?? formatUciCoord(node.move);
}

export function buildWireNodes(
  nodes: Record<string, CaptureNode>,
): Record<string, TrainingNode> {
  const out: Record<string, TrainingNode> = {};
  for (const [id, node] of Object.entries(nodes)) {
    out[id] = {
      nodeId: node.nodeId,
      parentId: node.parentId,
      ply: node.ply,
      mode: node.mode,
      move: node.move,
      declaredEval: node.declaredEval,
      strictlyLegal: node.strictlyLegal,
      strictFen: node.strictFen,
      firstCorruptionPly: node.firstCorruptionPly,
      corruption: node.corruption,
      children: [...node.children],
      enteredAtMs: node.enteredAtMs,
      input: node.input,
    };
  }
  return out;
}

export function toTrainingSnapshot(
  state: TreeState,
  lifecycle: "DRAFT" | "SUBMITTED",
  elapsedMs: number,
): TrainingSnapshot {
  const wireNodes = buildWireNodes(state.nodes);
  const committedNodeId =
    lifecycle === "SUBMITTED"
      ? (state.committedNodeId ?? state.candidateIds[0] ?? null)
      : state.committedNodeId;
  const question =
    state.drill === "QUESTION" && state.questionOption
      ? {
          option: state.questionOption,
          justificationNodeId:
            state.questionJustificationNodeId ??
            committedNodeId ??
            state.curNodeId,
        }
      : null;

  const basePayload = {
    schemaVersion: "2.0.0" as const,
    treeId: state.treeId,
    runId: state.runId,
    positionId: state.positionId,
    mode: state.mode,
    lifecycle,
    rootFen: state.rootFen,
    drill: state.drill === "PLAY_OUT" ? "MIXED" : state.drill,
    history: state.history,
    nodes: wireNodes,
    candidateIds: [...state.candidateIds],
    committedNodeId,
    question,
    elapsedMs: Math.max(0, Math.round(elapsedMs)),
  };

  if (
    state.closedAnswer !== null ||
    state.reasonChoiceId !== null ||
    state.freeTextReason.trim().length > 0
  ) {
    const response: SnapshotResponse =
      state.closedAnswer !== null
        ? { kind: "CLOSED_ANSWER", answer: state.closedAnswer }
        : { kind: "TREE" };
    const v21 = {
      ...basePayload,
      schemaVersion: "2.1.0" as const,
      drill: state.drill,
      response,
      ...(state.reasonChoiceId ? { reasonChoiceId: state.reasonChoiceId } : {}),
      ...(state.freeTextReason.trim()
        ? { freeTextReason: state.freeTextReason.trim() }
        : {}),
    };
    return TrainingSnapshotSchema.parse(v21);
  }

  return TrainingSnapshotSchema.parse(basePayload);
}

export function restoreFromSnapshot(
  snapshot: TrainingSnapshot,
  previousNotes: Record<string, string> = {},
  previousSans: Record<string, string | null> = {},
): TreeState {
  const nodes: Record<string, CaptureNode> = {};
  let maxNum = 0;
  for (const [id, raw] of Object.entries(snapshot.nodes)) {
    const match = /^n(\d+)$/.exec(id);
    if (match) {
      maxNum = Math.max(maxNum, Number.parseInt(match[1]!, 10));
    }
    nodes[id] = {
      ...raw,
      san: previousSans[id] ?? null,
      note: previousNotes[id] ?? "",
    };
  }
  const curNodeId =
    snapshot.committedNodeId && Object.hasOwn(nodes, snapshot.committedNodeId)
      ? snapshot.committedNodeId
      : (snapshot.candidateIds[0] ?? "root");

  const response = snapshot.response;
  const closedAnswer =
    response && response.kind === "CLOSED_ANSWER" ? response.answer : null;

  return {
    treeId: snapshot.treeId,
    runId: snapshot.runId,
    positionId: snapshot.positionId,
    mode: snapshot.mode as AssistanceMode,
    drill: snapshot.drill as ExerciseDrill,
    rootFen: snapshot.rootFen,
    history: snapshot.history,
    nodes,
    candidateIds: [...snapshot.candidateIds],
    committedNodeId: snapshot.committedNodeId,
    curNodeId,
    nextNodeNum: maxNum + 1,
    questionOption:
      (snapshot.question?.option as "YES" | "NO" | "A" | "B" | undefined) ??
      null,
    questionJustificationNodeId: snapshot.question?.justificationNodeId ?? null,
    closedAnswer,
    reasonChoiceId: snapshot.reasonChoiceId ?? null,
    freeTextReason: snapshot.freeTextReason ?? "",
  };
}
