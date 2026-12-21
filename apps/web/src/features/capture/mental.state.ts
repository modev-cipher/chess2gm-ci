import type {
  ExerciseDrill,
  EvidenceMode,
  MoveCorruption,
  NodeLegality,
  TrainingHistory,
  TrainingNode,
  TrainingSnapshot,
} from "@chess2gm/contracts";
import type { PieceCode, PieceMap } from "../board/board.types";

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"] as const;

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
        const square = `${FILES[fileIndex]!}${rankNumber}`;
        pieces[square] = code;
        fileIndex += 1;
      }
    }
    if (fileIndex !== 8) {
      throw new Error(`Invalid FEN rank width in ${fen}`);
    }
  }
  return pieces;
}

export function normalizePieceCode(raw: string): PieceCode | null {
  if (raw.length !== 2) return null;
  const normalized = `${raw[0]!}${raw[1]!.toUpperCase()}`;
  const valid = new Set([
    "wK",
    "wQ",
    "wR",
    "wB",
    "wN",
    "wP",
    "bK",
    "bQ",
    "bR",
    "bB",
    "bN",
    "bP",
  ]);
  return valid.has(normalized) ? (normalized as PieceCode) : null;
}

export function applyMentalMove(
  pieces: PieceMap,
  uci: string,
  strictlyLegal: boolean,
): PieceMap {
  if (uci.length < 4) return pieces;
  const from = uci.slice(0, 2);
  const to = uci.slice(2, 4);
  const promo = uci.slice(4, 5);
  const moving = pieces[from];
  if (!moving) {
    return pieces;
  }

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

export type MentalInputKind = "DRAG" | "ORIGIN_TARGET_TAP" | "DESTINATION_TAP";

export interface MentalState {
  readonly rootFen: string;
  readonly rootPieces: PieceMap;
  readonly history: TrainingHistory;
  readonly mode: EvidenceMode;
  readonly nodes: Readonly<Record<string, TrainingNode>>;
  readonly currentId: string;
  readonly lineIds: readonly string[];
  readonly mentalPieces: PieceMap;
  readonly strictFen: string | null;
  readonly corruption: MoveCorruption | null;
  readonly nextSequence: number;
}

export interface CreateMentalStateInput {
  readonly rootFen: string;
  readonly mode: EvidenceMode;
  readonly history?: TrainingHistory;
}

export interface AppendNodeLegality {
  readonly strictlyLegal: boolean;
  readonly strictFen: string | null;
  readonly firstCorruptionPly: number | null;
  readonly corruption: MoveCorruption | null;
}

export type MentalAction =
  | {
      readonly type: "APPEND_NODE";
      readonly move: string;
      readonly input: MentalInputKind;
      readonly enteredAtMs: number;
      readonly legality: AppendNodeLegality;
      readonly nodeId?: string;
    }
  | {
      readonly type: "APPLY_DERIVED_LEGALITY";
      readonly facts: Readonly<Record<string, NodeLegality>>;
    }
  | { readonly type: "STEP_BACK" }
  | { readonly type: "SELECT_NODE"; readonly nodeId: string }
  | { readonly type: "RESET" }
  | {
      readonly type: "RESET_TO";
      readonly rootFen: string;
      readonly mode: EvidenceMode;
      readonly history?: TrainingHistory;
    };

export function createMentalState({
  rootFen,
  mode,
  history,
}: CreateMentalStateInput): MentalState {
  const rootPieces = piecesFromFen(rootFen);
  const resolvedHistory: TrainingHistory = history ?? {
    startFen: rootFen,
    moves: [],
    completeness: "COMPLETE",
  };
  const rootNode: TrainingNode = {
    nodeId: "root",
    parentId: null,
    ply: 0,
    mode,
    move: null,
    declaredEval: null,
    strictlyLegal: true,
    strictFen: rootFen,
    firstCorruptionPly: null,
    corruption: null,
    children: [],
    enteredAtMs: 0,
    input: "ROOT",
  };

  return {
    rootFen,
    rootPieces,
    history: resolvedHistory,
    mode,
    nodes: { root: rootNode },
    currentId: "root",
    lineIds: ["root"],
    mentalPieces: rootPieces,
    strictFen: rootFen,
    corruption: null,
    nextSequence: 1,
  };
}

function buildLineIds(
  nodes: Readonly<Record<string, TrainingNode>>,
  targetId: string,
): string[] {
  const reversed: string[] = [];
  let cursor: string | null = targetId;
  while (cursor !== null) {
    if (!Object.hasOwn(nodes, cursor)) break;
    const node: TrainingNode = nodes[cursor]!;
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
    const node = nodes[id];
    if (!node || !node.move) continue;
    if (node.strictlyLegal && node.strictFen) {
      pieces = piecesFromFen(node.strictFen);
    } else {
      pieces = applyMentalMove(pieces, node.move, false);
    }
  }
  return pieces;
}

export function getCurrentLineNodes(
  state: MentalState,
): readonly TrainingNode[] {
  const line: TrainingNode[] = [];
  for (const id of state.lineIds) {
    const node = state.nodes[id];
    if (node) line.push(node);
  }
  return line;
}

export function reduceMentalState(
  state: MentalState,
  action: MentalAction,
): MentalState {
  switch (action.type) {
    case "APPEND_NODE": {
      const parent = state.nodes[state.currentId];
      if (!parent) return state;

      const nodeId = action.nodeId ?? `n${state.nextSequence}`;
      if (Object.hasOwn(state.nodes, nodeId)) {
        return state;
      }

      const ply = parent.ply + 1;
      const inheritedCorruption = !parent.strictlyLegal;
      const strictlyLegal = inheritedCorruption
        ? false
        : action.legality.strictlyLegal;
      const strictFen = strictlyLegal ? action.legality.strictFen : null;
      const firstCorruptionPly = inheritedCorruption
        ? parent.firstCorruptionPly
        : strictlyLegal
          ? null
          : (action.legality.firstCorruptionPly ?? ply);
      const corruption: MoveCorruption | null = inheritedCorruption
        ? "INHERITED"
        : strictlyLegal
          ? null
          : (action.legality.corruption ?? "ILLEGAL_GEOMETRY");

      const nextNode: TrainingNode = {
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
        enteredAtMs: action.enteredAtMs,
        input: action.input,
      };

      const nextParent: TrainingNode = {
        ...parent,
        children: [...parent.children, nodeId],
      };

      const nextNodes: Record<string, TrainingNode> = {
        ...state.nodes,
        [parent.nodeId]: nextParent,
        [nodeId]: nextNode,
      };

      const nextLineIds = [...state.lineIds, nodeId];
      const nextPieces =
        strictlyLegal && strictFen
          ? piecesFromFen(strictFen)
          : applyMentalMove(state.mentalPieces, action.move, false);

      return {
        ...state,
        nodes: nextNodes,
        currentId: nodeId,
        lineIds: nextLineIds,
        mentalPieces: nextPieces,
        strictFen,
        corruption,
        nextSequence: state.nextSequence + 1,
      };
    }

    case "APPLY_DERIVED_LEGALITY": {
      const nextNodes: Record<string, TrainingNode> = { ...state.nodes };
      let changed = false;
      for (const [id, fact] of Object.entries(action.facts)) {
        if (!Object.hasOwn(nextNodes, id) || id === "root") continue;
        const existing = nextNodes[id]!;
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
      if (!changed) return state;

      const currentNode = nextNodes[state.currentId];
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
      };
    }

    case "STEP_BACK": {
      const current = state.nodes[state.currentId];
      if (!current || current.parentId === null) {
        return state;
      }
      return reduceMentalState(state, {
        type: "SELECT_NODE",
        nodeId: current.parentId,
      });
    }

    case "SELECT_NODE": {
      if (!Object.hasOwn(state.nodes, action.nodeId)) {
        return state;
      }
      const target = state.nodes[action.nodeId]!;
      const lineIds = buildLineIds(state.nodes, action.nodeId);
      const mentalPieces = computePiecesAlongLine(
        state.rootPieces,
        state.nodes,
        lineIds,
      );
      return {
        ...state,
        currentId: action.nodeId,
        lineIds,
        mentalPieces,
        strictFen: target.strictFen,
        corruption: target.corruption as MoveCorruption | null,
      };
    }

    case "RESET":
      return createMentalState({
        rootFen: state.rootFen,
        mode: state.mode,
        history: state.history,
      });

    case "RESET_TO":
      return createMentalState({
        rootFen: action.rootFen,
        mode: action.mode,
        ...(action.history !== undefined ? { history: action.history } : {}),
      });
  }
}

export interface SnapshotExportMeta {
  readonly treeId: string;
  readonly runId: string;
  readonly positionId: string;
  readonly drill?: ExerciseDrill;
  readonly lifecycle?: "DRAFT" | "SUBMITTED";
  readonly committedNodeId?: string | null;
  readonly elapsedMs?: number;
}

export function toTrainingSnapshot(
  state: MentalState,
  meta: SnapshotExportMeta,
): TrainingSnapshot {
  const root = state.nodes.root;
  const candidateIds = root ? [...root.children] : [];
  return {
    schemaVersion: "2.0.0",
    treeId: meta.treeId,
    runId: meta.runId,
    positionId: meta.positionId,
    mode: state.mode,
    lifecycle: meta.lifecycle ?? "DRAFT",
    rootFen: state.rootFen,
    drill: meta.drill ?? "MIXED",
    nodes: { ...state.nodes },
    candidateIds,
    committedNodeId: meta.committedNodeId ?? null,
    question: null,
    elapsedMs: meta.elapsedMs ?? 0,
    history: state.history,
  };
}
