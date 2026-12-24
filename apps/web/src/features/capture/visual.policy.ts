import {
  ASSISTANCE_POLICY,
  getAssistancePolicy,
  type AssistancePolicyEntry,
  type EvidenceMode,
  type TrainingNode,
  type VisualAssistance,
} from "@chess2gm/contracts";
import type { BoardOverlay, PieceCode, PieceMap } from "../board/board.types";

export const TRACE_FADE_MS = 600;

export const ASSISTANCE_MODES: readonly EvidenceMode[] = Object.keys(
  ASSISTANCE_POLICY,
) as EvidenceMode[];

export const MODE_LABELS: Readonly<Record<EvidenceMode, string>> = {
  GUIDED: "Guided",
  STANDARD: "Standard",
  STRICT_OTB: "Strict OTB",
};

export type { VisualAssistance };
export type CapturePolicy = AssistancePolicyEntry;

export function capturePolicy(mode: string): CapturePolicy {
  return getAssistancePolicy(mode);
}

export function overlayPolicy(mode: string): VisualAssistance {
  return capturePolicy(mode).visualAssistance;
}

export interface LastEnteredMove {
  readonly from: string;
  readonly to: string;
}

export interface BuildMentalOverlaysInput {
  readonly rootPieces: PieceMap;
  readonly lineNodes: readonly TrainingNode[];
  readonly lastEnteredMove: LastEnteredMove | null;
  readonly traceVisible: boolean;
  readonly legalTargets?: readonly string[];
}

function promotedPieceCode(
  movingPiece: PieceCode | string,
  promoChar: string,
): string {
  const color = movingPiece[0] === "b" ? "b" : "w";
  return `${color}${promoChar.toUpperCase()}`;
}

interface ReplayMove {
  readonly from: string;
  readonly to: string;
  readonly ply: number;
}

function replayOverlayState(
  rootPieces: PieceMap,
  lineNodes: readonly TrainingNode[],
): {
  readonly movedPieces: ReadonlyArray<{
    readonly square: string;
    readonly piece: PieceCode | string;
  }>;
  readonly recentMoves: readonly ReplayMove[];
} {
  const board: Record<string, PieceCode | string | undefined> = {
    ...rootPieces,
  };
  const movedSquares = new Set<string>();
  const validMoves: ReplayMove[] = [];

  for (const node of lineNodes) {
    if (!node.move || node.move.length < 4) continue;
    const from = node.move.slice(0, 2);
    const to = node.move.slice(2, 4);
    const promo = node.move.slice(4, 5);
    const moving = board[from];

    validMoves.push({ from, to, ply: node.ply });

    if (!moving) {
      continue;
    }

    delete board[from];
    movedSquares.delete(from);

    if (
      (moving === "wP" || moving === "bP") &&
      from[0] !== to[0] &&
      board[to] === undefined
    ) {
      const capturedSq = `${to[0]!}${from[1]!}`;
      delete board[capturedSq];
      movedSquares.delete(capturedSq);
    }

    if (
      (moving === "wK" || moving === "bK") &&
      Math.abs(from.charCodeAt(0) - to.charCodeAt(0)) === 2
    ) {
      const rank = from[1]!;
      const rookFrom = to[0] === "g" ? `h${rank}` : `a${rank}`;
      const rookTo = to[0] === "g" ? `f${rank}` : `d${rank}`;
      const rook = board[rookFrom];
      if (rook) {
        delete board[rookFrom];
        movedSquares.delete(rookFrom);
        board[rookTo] = rook;
        movedSquares.add(rookTo);
      }
    }

    board[to] = promo ? promotedPieceCode(moving, promo) : moving;
    movedSquares.add(to);
  }

  const movedPieces = Array.from(movedSquares)
    .sort()
    .flatMap((square) => {
      const piece = board[square];
      return piece ? [{ square, piece }] : [];
    });

  return { movedPieces, recentMoves: validMoves.slice(-2) };
}

function buildTransientNeutralHighlights(
  lastEnteredMove: LastEnteredMove | null,
  traceVisible: boolean,
): readonly BoardOverlay[] {
  if (!traceVisible || !lastEnteredMove) {
    return [];
  }
  if (lastEnteredMove.from === lastEnteredMove.to) {
    return [
      { kind: "highlight", square: lastEnteredMove.from, tone: "neutral" },
    ];
  }
  return [
    { kind: "highlight", square: lastEnteredMove.from, tone: "neutral" },
    { kind: "highlight", square: lastEnteredMove.to, tone: "neutral" },
  ];
}

export function buildMentalOverlays(
  policy: VisualAssistance,
  input: BuildMentalOverlaysInput,
): readonly BoardOverlay[] {
  switch (policy) {
    case "LEARNING_AIDS": {
      const { movedPieces, recentMoves } = replayOverlayState(
        input.rootPieces,
        input.lineNodes,
      );
      const overlays: BoardOverlay[] = movedPieces.map(({ square, piece }) => ({
        kind: "ghost",
        square,
        piece,
      }));
      if (recentMoves.length === 2) {
        const [older, latest] = recentMoves as readonly [
          ReplayMove,
          ReplayMove,
        ];
        overlays.push({
          kind: "arrow",
          from: older.from,
          to: older.to,
          tone: older.ply % 2 === 1 ? "you" : "them",
          label: String(older.ply),
          faded: true,
        });
        overlays.push({
          kind: "arrow",
          from: latest.from,
          to: latest.to,
          tone: latest.ply % 2 === 1 ? "you" : "them",
          label: String(latest.ply),
          faded: false,
        });
      } else if (recentMoves.length === 1) {
        const [latest] = recentMoves as readonly [ReplayMove];
        overlays.push({
          kind: "arrow",
          from: latest.from,
          to: latest.to,
          tone: latest.ply % 2 === 1 ? "you" : "them",
          label: String(latest.ply),
        });
      }
      if (input.legalTargets && input.legalTargets.length > 0) {
        for (const square of input.legalTargets) {
          overlays.push({ kind: "highlight", square, tone: "target" });
        }
      }
      return overlays;
    }

    case "TRANSIENT_TRACE": {
      if (
        !input.traceVisible ||
        !input.lastEnteredMove ||
        input.lastEnteredMove.from === input.lastEnteredMove.to
      ) {
        return [];
      }
      return [
        {
          kind: "arrow",
          from: input.lastEnteredMove.from,
          to: input.lastEnteredMove.to,
          tone: "neutral",
        },
      ];
    }

    case "REGISTRATION_ONLY":
      return buildTransientNeutralHighlights(
        input.lastEnteredMove,
        input.traceVisible,
      );
  }
}
