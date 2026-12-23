import {
  TrainingSnapshotSchema,
  getAssistancePolicy,
  type EvidenceDrill,
  type EvidenceMode,
  type MoveCorruption,
  type NodeLegality,
  type TrainingHistory,
  type TrainingNode,
  type TrainingQuestion,
  type TrainingSnapshot,
} from "@chess2gm/contracts";
import type { PieceCode, PieceMap } from "../board/board.types";
import type { AppendNodeLegality } from "./mental.state";

export const TREE_LIMITS = {
  treeNodes: 4096,
  treeDepth: 256,
  maxChildren: 256,
  historyPlies: 4096,
} as const;

export type DeclaredEval = "+-" | "+/-" | "=" | "-/+" | "-+" | "UNCLEAR";

export type TreeInputKind =
  "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP" | "VOICE";

export type TreeRefusalCode =
  | "NODE_LIMIT"
  | "DEPTH_LIMIT"
  | "CHILDREN_LIMIT"
  | "MISSING_NODE"
  | "DUPLICATE_NODE_ID"
  | "CANNOT_PRUNE_ROOT"
  | "NOT_ROOT_CHILD"
  | "INVALID_SNAPSHOT"
  | "MODE_LEGALITY_VIOLATION"
  | "INVALID_INPUT_POLICY";

export interface TreeRefusal {
  readonly code: TreeRefusalCode;
  readonly message: string;
}

export interface TreeState {
  readonly schemaVersion: "2.0.0";
  readonly treeId: string;
  readonly runId: string;
  readonly positionId: string;
  readonly mode: EvidenceMode;
  readonly drill: EvidenceDrill;
  readonly rootFen: string;
  readonly rootPieces: PieceMap;
  readonly history: TrainingHistory;
  readonly nodes: Readonly<Record<string, TrainingNode>>;
  readonly candidateIds: readonly string[];
  readonly committedNodeId: string | null;
  readonly question: TrainingQuestion | null;
  readonly elapsedMs: number;
  readonly currentId: string;
  readonly lineIds: readonly string[];
  readonly mentalPieces: PieceMap;
  readonly strictFen: string | null;
  readonly corruption: MoveCorruption | null;
  readonly nextSequence: number;
  readonly lastRefusal: TreeRefusal | null;
}

export interface CreateTreeStateInput {
  readonly treeId: string;
  readonly runId: string;
  readonly positionId: string;
  readonly mode: EvidenceMode;
  readonly rootFen: string;
  readonly drill?: EvidenceDrill;
  readonly history?: TrainingHistory;
  readonly question?: TrainingQuestion | null;
  readonly elapsedMs?: number;
}

export type TreeAction =
  | {
      readonly type: "APPEND";
      readonly move: string;
      readonly input: TreeInputKind;
      readonly enteredAtMs: number;
      readonly legality: AppendNodeLegality;
      readonly nodeId?: string;
    }
  | { readonly type: "FORK_AT"; readonly nodeId: string }
  | { readonly type: "SWITCH"; readonly nodeId: string }
  | { readonly type: "PRUNE"; readonly nodeId: string }
  | {
      readonly type: "RESTORE";
      readonly snapshot: unknown;
      readonly focusNodeId?: string;
    }
  | {
      readonly type: "DECLARE";
      readonly nodeId: string;
      readonly declaredEval: DeclaredEval | null;
    }
  | { readonly type: "MARK_CANDIDATE"; readonly nodeId: string }
  | { readonly type: "COMMIT_CANDIDATE"; readonly nodeId: string | null }
  | {
      readonly type: "APPLY_DERIVED_LEGALITY";
      readonly facts: Readonly<Record<string, NodeLegality>>;
    };

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"] as const;
const UCI_REGEX = /^[a-h][1-8][a-h][1-8][qrbn]?$/;
const NODE_SEQ_REGEX = /^n(\d+)$/;

const FEN_TO_PIECE_CODE: Readonly<Record<string, PieceCode>> = {
  P: "wP",
  N: "wN",
  B: "wB",
  R: "wR",
  Q: "wQ",
  K: "wK",
  p: "bP",
  n: "bN",
  b: "bB",
  r: "bR",
  q: "bQ",
  k: "bK",
};

export function piecesFromFen(fen: string): PieceMap {
  const placement = fen.trim().split(/\s+/)[0];
  if (!placement) {
    throw new Error(`Invalid FEN placement: ${fen}`);
  }
  const ranks = placement.split("/");
  if (ranks.length !== 8) {
    throw new Error(`Invalid FEN rank count: ${fen}`);
  }
  const pieces: Record<string, PieceCode> = {};
  for (let row = 0; row < 8; row++) {
    const rankStr = ranks[row]!;
    const rankNumber = 8 - row;
    let fileIndex = 0;
    for (const ch of rankStr) {
      if (ch >= "1" && ch <= "8") {
        fileIndex += Number(ch);
      } else {
        const code = FEN_TO_PIECE_CODE[ch];
        if (!code || fileIndex > 7) {
          throw new Error(`Invalid FEN piece token "${ch}" in ${fen}`);
        }
        pieces[`${FILES[fileIndex]!}${rankNumber}`] = code;
        fileIndex += 1;
      }
    }
    if (fileIndex !== 8) {
      throw new Error(`Invalid FEN rank width in ${fen}`);
    }
  }
  return pieces;
}

function applyMentalMove(
  pieces: PieceMap,
  uci: string,
  strictlyLegal: boolean,
): PieceMap {
  if (uci.length < 4) return pieces;
  const from = uci.slice(0, 2);
  const to = uci.slice(2, 4);
  const promo = uci.slice(4, 5);
  const moving = pieces[from];
  if (!moving) return pieces;

  const next: Record<string, PieceCode | string | undefined> = { ...pieces };
  delete next[from];

  if (
    strictlyLegal &&
    (moving === "wP" || moving === "bP") &&
    from[0] !== to[0] &&
    next[to] === undefined
  ) {
    delete next[`${to[0]!}${from[1]!}`];
  }

  if (
    strictlyLegal &&
    (moving === "wK" || moving === "bK") &&
    Math.abs(from.charCodeAt(0) - to.charCodeAt(0)) === 2
  ) {
    const rank = from[1]!;
    const rookFrom = to[0] === "g" ? `h${rank}` : `a${rank}`;
    const rookTo = to[0] === "g" ? `f${rank}` : `d${rank}`;
    const rook = next[rookFrom];
    if (rook) {
      delete next[rookFrom];
      next[rookTo] = rook;
    }
  }

  next[to] = promo
    ? (`${moving[0] === "b" ? "b" : "w"}${promo.toUpperCase()}` as PieceCode)
    : moving;

  return next;
}

function getNode(
  nodes: Readonly<Record<string, TrainingNode>>,
  nodeId: string | null,
): TrainingNode | undefined {
  return nodeId !== null && Object.hasOwn(nodes, nodeId)
    ? nodes[nodeId]
    : undefined;
}

function buildLineIds(
  nodes: Readonly<Record<string, TrainingNode>>,
  targetId: string,
): string[] {
  const reversed: string[] = [];
  let cursor: string | null = targetId;
  while (cursor !== null) {
    const node = getNode(nodes, cursor);
    if (!node) break;
    reversed.push(cursor);
    cursor = node.parentId;
  }
  return reversed.reverse();
}

function computePiecesAlongLine(
  rootPieces: PieceMap,
  nodes: Readonly<Record<string, TrainingNode>>,
  lineIds: readonly string[],
): PieceMap {
  let pieces = rootPieces;
  for (const id of lineIds) {
    if (id === "root") continue;
    const node = getNode(nodes, id);
    if (!node || !node.move) continue;
    if (node.strictlyLegal && node.strictFen) {
      pieces = piecesFromFen(node.strictFen);
    } else {
      pieces = applyMentalMove(pieces, node.move, false);
    }
  }
  return pieces;
}

function nextSequenceForNodes(
  nodes: Readonly<Record<string, TrainingNode>>,
): number {
  let maxSeq = 0;
  for (const id of Object.keys(nodes)) {
    const match = NODE_SEQ_REGEX.exec(id);
    if (!match) continue;
    const parsed = Number(match[1]);
    if (Number.isSafeInteger(parsed) && parsed > maxSeq) {
      maxSeq = parsed;
    }
  }
  return maxSeq + 1;
}

function allocateNodeId(
  nodes: Readonly<Record<string, TrainingNode>>,
  startSeq: number,
): { readonly nodeId: string; readonly nextSequence: number } {
  let seq = Math.max(1, startSeq);
  while (Object.hasOwn(nodes, `n${seq}`)) {
    seq += 1;
  }
  return { nodeId: `n${seq}`, nextSequence: seq + 1 };
}

function refuse(
  state: TreeState,
  code: TreeRefusalCode,
  message: string,
): TreeState {
  return {
    ...state,
    lastRefusal: { code, message },
  };
}

function focusNode(state: TreeState, nodeId: string): TreeState {
  const target = getNode(state.nodes, nodeId);
  if (!target) {
    return refuse(state, "MISSING_NODE", `Node "${nodeId}" does not exist.`);
  }
  const lineIds = buildLineIds(state.nodes, nodeId);
  const mentalPieces = computePiecesAlongLine(
    state.rootPieces,
    state.nodes,
    lineIds,
  );
  return {
    ...state,
    currentId: nodeId,
    lineIds,
    mentalPieces,
    strictFen: target.strictFen,
    corruption: target.corruption as MoveCorruption | null,
    lastRefusal: null,
  };
}

export function createTreeState(input: CreateTreeStateInput): TreeState {
  getAssistancePolicy(input.mode);
  const rootPieces = piecesFromFen(input.rootFen);
  const history: TrainingHistory = input.history ?? {
    startFen: input.rootFen,
    moves: [],
    completeness: "PARTIAL",
  };
  const rootNode: TrainingNode = {
    nodeId: "root",
    parentId: null,
    ply: 0,
    mode: input.mode,
    move: null,
    declaredEval: null,
    strictlyLegal: true,
    strictFen: input.rootFen,
    firstCorruptionPly: null,
    corruption: null,
    children: [],
    enteredAtMs: 0,
    input: "ROOT",
  };

  return {
    schemaVersion: "2.0.0",
    treeId: input.treeId,
    runId: input.runId,
    positionId: input.positionId,
    mode: input.mode,
    drill: input.drill ?? "MIXED",
    rootFen: input.rootFen,
    rootPieces,
    history,
    nodes: { root: rootNode },
    candidateIds: [],
    committedNodeId: null,
    question: input.question ?? null,
    elapsedMs: Math.max(0, Math.trunc(input.elapsedMs ?? 0)),
    currentId: "root",
    lineIds: ["root"],
    mentalPieces: rootPieces,
    strictFen: input.rootFen,
    corruption: null,
    nextSequence: 1,
    lastRefusal: null,
  };
}

export function reduceTreeState(
  state: TreeState,
  action: TreeAction,
): TreeState {
  switch (action.type) {
    case "APPEND": {
      const parent = getNode(state.nodes, state.currentId);
      if (!parent) {
        return refuse(
          state,
          "MISSING_NODE",
          `Current node "${state.currentId}" does not exist.`,
        );
      }

      if (!UCI_REGEX.test(action.move)) {
        return refuse(
          state,
          "INVALID_INPUT_POLICY",
          `Invalid UCI move "${action.move}".`,
        );
      }

      for (const childId of parent.children) {
        const existingChild = getNode(state.nodes, childId);
        if (existingChild && existingChild.move === action.move) {
          return focusNode(state, childId);
        }
      }

      if (Object.keys(state.nodes).length >= TREE_LIMITS.treeNodes) {
        return refuse(
          state,
          "NODE_LIMIT",
          `Tree node limit of ${TREE_LIMITS.treeNodes} reached.`,
        );
      }

      const ply = parent.ply + 1;
      if (ply > TREE_LIMITS.treeDepth) {
        return refuse(
          state,
          "DEPTH_LIMIT",
          `Tree depth limit of ${TREE_LIMITS.treeDepth} reached.`,
        );
      }

      if (parent.children.length >= TREE_LIMITS.maxChildren) {
        return refuse(
          state,
          "CHILDREN_LIMIT",
          `Branch limit of ${TREE_LIMITS.maxChildren} children reached.`,
        );
      }

      const policy = getAssistancePolicy(state.mode);
      if (!policy.destinationAuto && action.input === "DESTINATION_TAP") {
        return refuse(
          state,
          "INVALID_INPUT_POLICY",
          "Current assistance policy requires explicit coordinates.",
        );
      }

      const inheritedCorruption = !parent.strictlyLegal;
      const strictlyLegal = inheritedCorruption
        ? false
        : action.legality.strictlyLegal;

      if (policy.validateLegality && !strictlyLegal) {
        return refuse(
          state,
          "MODE_LEGALITY_VIOLATION",
          "Assisted mode does not allow recording an illegal node.",
        );
      }

      const strictFen = strictlyLegal ? action.legality.strictFen : null;
      if (strictlyLegal && !strictFen) {
        return refuse(
          state,
          "MODE_LEGALITY_VIOLATION",
          "A legal node requires a valid strictFen.",
        );
      }

      const firstCorruptionPly = inheritedCorruption
        ? parent.firstCorruptionPly
        : strictlyLegal
          ? null
          : Math.max(
              1,
              Math.min(action.legality.firstCorruptionPly ?? ply, ply),
            );
      const corruption: MoveCorruption | null = inheritedCorruption
        ? "INHERITED"
        : strictlyLegal
          ? null
          : (action.legality.corruption ?? "ILLEGAL_GEOMETRY");

      let nodeId: string;
      let nextSequence = state.nextSequence;
      if (action.nodeId !== undefined) {
        if (action.nodeId.length === 0 || action.nodeId.length > 128) {
          return refuse(
            state,
            "INVALID_INPUT_POLICY",
            "Node identifier length out of bounds.",
          );
        }
        if (Object.hasOwn(state.nodes, action.nodeId)) {
          return refuse(
            state,
            "DUPLICATE_NODE_ID",
            `Node "${action.nodeId}" already exists.`,
          );
        }
        nodeId = action.nodeId;
        const match = NODE_SEQ_REGEX.exec(nodeId);
        if (match) {
          const parsed = Number(match[1]);
          if (Number.isSafeInteger(parsed) && parsed >= nextSequence) {
            nextSequence = parsed + 1;
          }
        }
      } else {
        const allocated = allocateNodeId(state.nodes, state.nextSequence);
        nodeId = allocated.nodeId;
        nextSequence = allocated.nextSequence;
      }

      const newNode: TrainingNode = {
        nodeId,
        parentId: parent.nodeId,
        ply,
        mode: state.mode,
        move: action.move,
        declaredEval: null,
        strictlyLegal,
        strictFen,
        firstCorruptionPly,
        corruption,
        children: [],
        enteredAtMs: Math.max(0, Math.trunc(action.enteredAtMs)),
        input: action.input,
      };

      const nextParent: TrainingNode = {
        ...parent,
        children: [...parent.children, nodeId],
      };

      const nextNodes: Record<string, TrainingNode> = {
        ...state.nodes,
        [parent.nodeId]: nextParent,
        [nodeId]: newNode,
      };

      const nextCandidateIds = [...nextNodes.root!.children];
      const nextLineIds = [...state.lineIds, nodeId];
      const nextPieces =
        strictlyLegal && strictFen
          ? piecesFromFen(strictFen)
          : applyMentalMove(state.mentalPieces, action.move, false);

      return {
        ...state,
        nodes: nextNodes,
        candidateIds: nextCandidateIds,
        currentId: nodeId,
        lineIds: nextLineIds,
        mentalPieces: nextPieces,
        strictFen,
        corruption,
        nextSequence,
        lastRefusal: null,
      };
    }

    case "FORK_AT":
    case "SWITCH":
      return focusNode(state, action.nodeId);

    case "PRUNE": {
      if (action.nodeId === "root") {
        return refuse(
          state,
          "CANNOT_PRUNE_ROOT",
          "Cannot prune the root node.",
        );
      }
      const target = getNode(state.nodes, action.nodeId);
      if (!target || target.parentId === null) {
        return refuse(
          state,
          "MISSING_NODE",
          `Node "${action.nodeId}" does not exist.`,
        );
      }
      const parent = getNode(state.nodes, target.parentId);
      if (!parent) {
        return refuse(
          state,
          "MISSING_NODE",
          `Parent node "${target.parentId}" does not exist.`,
        );
      }

      const toDelete = new Set<string>();
      const queue: string[] = [action.nodeId];
      while (queue.length > 0) {
        const id = queue.pop()!;
        if (toDelete.has(id)) continue;
        toDelete.add(id);
        const node = getNode(state.nodes, id);
        if (node) {
          for (const childId of node.children) {
            if (!toDelete.has(childId)) {
              queue.push(childId);
            }
          }
        }
      }

      const nextNodes: Record<string, TrainingNode> = {};
      for (const [id, node] of Object.entries(state.nodes)) {
        if (!toDelete.has(id)) {
          nextNodes[id] = node;
        }
      }

      nextNodes[parent.nodeId] = {
        ...parent,
        children: parent.children.filter((id) => id !== action.nodeId),
      };

      const nextCandidateIds = [...nextNodes.root!.children];
      const nextCommittedNodeId =
        state.committedNodeId !== null && toDelete.has(state.committedNodeId)
          ? null
          : state.committedNodeId;
      const nextQuestion =
        state.question !== null &&
        toDelete.has(state.question.justificationNodeId)
          ? null
          : state.question;

      const nextCurrentId = toDelete.has(state.currentId)
        ? parent.nodeId
        : state.currentId;
      const nextLineIds = buildLineIds(nextNodes, nextCurrentId);
      const nextPieces = computePiecesAlongLine(
        state.rootPieces,
        nextNodes,
        nextLineIds,
      );
      const currentNode = getNode(nextNodes, nextCurrentId);

      return {
        ...state,
        nodes: nextNodes,
        candidateIds: nextCandidateIds,
        committedNodeId: nextCommittedNodeId,
        question: nextQuestion,
        currentId: nextCurrentId,
        lineIds: nextLineIds,
        mentalPieces: nextPieces,
        strictFen: currentNode ? currentNode.strictFen : state.rootFen,
        corruption: currentNode
          ? (currentNode.corruption as MoveCorruption | null)
          : null,
        lastRefusal: null,
      };
    }

    case "RESTORE": {
      const parsed = TrainingSnapshotSchema.safeParse(action.snapshot);
      if (!parsed.success) {
        return refuse(
          state,
          "INVALID_SNAPSHOT",
          "Snapshot failed schema validation.",
        );
      }
      const snap = parsed.data;
      const mode = snap.mode as EvidenceMode;
      getAssistancePolicy(mode);

      if (snap.drill === "PLAY_OUT") {
        return refuse(
          state,
          "INVALID_SNAPSHOT",
          "Play-out snapshots cannot restore into a variation tree.",
        );
      }

      const rootPieces = piecesFromFen(snap.rootFen);
      const rootNode = getNode(snap.nodes, "root");
      let targetId = "root";
      if (
        action.focusNodeId !== undefined &&
        Object.hasOwn(snap.nodes, action.focusNodeId)
      ) {
        targetId = action.focusNodeId;
      } else if (
        snap.committedNodeId !== null &&
        Object.hasOwn(snap.nodes, snap.committedNodeId)
      ) {
        targetId = snap.committedNodeId;
      } else if (rootNode && rootNode.children.length > 0) {
        const visited = new Set<string>(["root"]);
        let cursor: string | undefined = rootNode.children[0];
        while (
          cursor !== undefined &&
          !visited.has(cursor) &&
          Object.hasOwn(snap.nodes, cursor)
        ) {
          visited.add(cursor);
          targetId = cursor;
          cursor = snap.nodes[cursor]?.children[0];
        }
      }
      const lineIds = buildLineIds(snap.nodes, targetId);
      const mentalPieces = computePiecesAlongLine(
        rootPieces,
        snap.nodes,
        lineIds,
      );
      const targetNode = getNode(snap.nodes, targetId);

      return {
        schemaVersion: "2.0.0",
        treeId: snap.treeId,
        runId: snap.runId,
        positionId: snap.positionId,
        mode,
        drill: snap.drill as EvidenceDrill,
        rootFen: snap.rootFen,
        rootPieces,
        history: snap.history,
        nodes: { ...snap.nodes },
        candidateIds: rootNode
          ? [...rootNode.children]
          : [...snap.candidateIds],
        committedNodeId: snap.committedNodeId,
        question: snap.question,
        elapsedMs: snap.elapsedMs,
        currentId: targetId,
        lineIds,
        mentalPieces,
        strictFen: targetNode ? targetNode.strictFen : snap.rootFen,
        corruption: targetNode
          ? (targetNode.corruption as MoveCorruption | null)
          : null,
        nextSequence: nextSequenceForNodes(snap.nodes),
        lastRefusal: null,
      };
    }

    case "DECLARE": {
      const node = getNode(state.nodes, action.nodeId);
      if (!node) {
        return refuse(
          state,
          "MISSING_NODE",
          `Node "${action.nodeId}" does not exist.`,
        );
      }
      return {
        ...state,
        nodes: {
          ...state.nodes,
          [action.nodeId]: {
            ...node,
            declaredEval: action.declaredEval,
          },
        },
        lastRefusal: null,
      };
    }

    case "MARK_CANDIDATE": {
      const node = getNode(state.nodes, action.nodeId);
      if (!node) {
        return refuse(
          state,
          "MISSING_NODE",
          `Node "${action.nodeId}" does not exist.`,
        );
      }
      if (node.parentId !== "root" || node.ply !== 1) {
        return refuse(
          state,
          "NOT_ROOT_CHILD",
          "Only first-ply moves from root can be candidates.",
        );
      }
      const root = getNode(state.nodes, "root");
      const candidateIds = root ? [...root.children] : [...state.candidateIds];
      if (!candidateIds.includes(action.nodeId)) {
        candidateIds.push(action.nodeId);
      }
      return {
        ...state,
        candidateIds,
        lastRefusal: null,
      };
    }

    case "COMMIT_CANDIDATE": {
      if (action.nodeId === null) {
        return {
          ...state,
          committedNodeId: null,
          lastRefusal: null,
        };
      }
      const node = getNode(state.nodes, action.nodeId);
      if (!node) {
        return refuse(
          state,
          "MISSING_NODE",
          `Node "${action.nodeId}" does not exist.`,
        );
      }
      if (node.parentId !== "root" || node.ply !== 1) {
        return refuse(
          state,
          "NOT_ROOT_CHILD",
          "Only a first-ply candidate move can be committed.",
        );
      }
      return {
        ...state,
        committedNodeId: action.nodeId,
        lastRefusal: null,
      };
    }

    case "APPLY_DERIVED_LEGALITY": {
      const policy = getAssistancePolicy(state.mode);
      const nextNodes: Record<string, TrainingNode> = { ...state.nodes };
      let changed = false;

      for (const [id, fact] of Object.entries(action.facts)) {
        if (id === "root") continue;
        const existing = getNode(nextNodes, id);
        if (!existing) continue;

        if (
          policy.validateLegality &&
          (!fact.strictlyLegal || !fact.strictFen)
        ) {
          return refuse(
            state,
            "MODE_LEGALITY_VIOLATION",
            "Assisted mode cannot apply illegal node facts.",
          );
        }
        if (
          !fact.strictlyLegal &&
          (fact.strictFen !== null ||
            fact.firstCorruptionPly === null ||
            fact.firstCorruptionPly < 1 ||
            fact.firstCorruptionPly > existing.ply ||
            fact.corruption === null)
        ) {
          return refuse(
            state,
            "MODE_LEGALITY_VIOLATION",
            "Invalid relaxed legality fact.",
          );
        }

        if (
          existing.strictlyLegal !== fact.strictlyLegal ||
          existing.strictFen !== fact.strictFen ||
          existing.firstCorruptionPly !== fact.firstCorruptionPly ||
          existing.corruption !== fact.corruption
        ) {
          nextNodes[id] = {
            ...existing,
            strictlyLegal: fact.strictlyLegal,
            strictFen: fact.strictFen,
            firstCorruptionPly: fact.firstCorruptionPly,
            corruption: fact.corruption,
          };
          changed = true;
        }
      }

      if (!changed) {
        return state.lastRefusal === null
          ? state
          : { ...state, lastRefusal: null };
      }

      const currentNode = getNode(nextNodes, state.currentId);
      const nextPieces = computePiecesAlongLine(
        state.rootPieces,
        nextNodes,
        state.lineIds,
      );

      return {
        ...state,
        nodes: nextNodes,
        mentalPieces: nextPieces,
        strictFen: currentNode ? currentNode.strictFen : state.strictFen,
        corruption: currentNode
          ? (currentNode.corruption as MoveCorruption | null)
          : state.corruption,
        lastRefusal: null,
      };
    }
  }
}

export function toDraftSnapshot(
  state: TreeState,
  elapsedMs = state.elapsedMs,
): TrainingSnapshot {
  const root = getNode(state.nodes, "root");
  const candidateIds = root ? [...root.children] : [...state.candidateIds];
  return {
    schemaVersion: "2.0.0",
    treeId: state.treeId,
    runId: state.runId,
    positionId: state.positionId,
    mode: state.mode,
    lifecycle: "DRAFT",
    rootFen: state.rootFen,
    drill: state.drill,
    nodes: { ...state.nodes },
    candidateIds,
    committedNodeId: state.committedNodeId,
    question: state.question,
    elapsedMs: Math.max(0, Math.trunc(elapsedMs)),
    history: state.history,
  };
}

export function toSubmittedSnapshot(
  state: TreeState,
  elapsedMs: number,
): TrainingSnapshot {
  const root = getNode(state.nodes, "root");
  const candidateIds = root ? [...root.children] : [...state.candidateIds];
  return TrainingSnapshotSchema.parse({
    schemaVersion: "2.0.0",
    treeId: state.treeId,
    runId: state.runId,
    positionId: state.positionId,
    mode: state.mode,
    lifecycle: "SUBMITTED",
    rootFen: state.rootFen,
    drill: state.drill,
    nodes: { ...state.nodes },
    candidateIds,
    committedNodeId: state.committedNodeId,
    question: state.question,
    elapsedMs: Math.max(0, Math.trunc(elapsedMs)),
    history: state.history,
  });
}

export function getTreeLineNodes(state: TreeState): readonly TrainingNode[] {
  const line: TrainingNode[] = [];
  for (const id of state.lineIds) {
    const node = getNode(state.nodes, id);
    if (node) line.push(node);
  }
  return line;
}

export function getSiblingInfo(
  state: TreeState,
  nodeId: string,
): {
  readonly index: number;
  readonly siblings: readonly TrainingNode[];
} | null {
  const node = getNode(state.nodes, nodeId);
  if (!node || node.parentId === null) return null;
  const parent = getNode(state.nodes, node.parentId);
  if (!parent) return null;
  const siblings: TrainingNode[] = [];
  for (const childId of parent.children) {
    const child = getNode(state.nodes, childId);
    if (child) siblings.push(child);
  }
  const index = siblings.findIndex((s) => s.nodeId === nodeId);
  if (index === -1) return null;
  return { index, siblings };
}

export function hasNonRootNodes(state: TreeState): boolean {
  return Object.keys(state.nodes).length > 1;
}

export function isPlyOneCandidate(state: TreeState, nodeId: string): boolean {
  const node = getNode(state.nodes, nodeId);
  return node !== undefined && node.parentId === "root" && node.ply === 1;
}
