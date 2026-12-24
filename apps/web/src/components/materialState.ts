export type MaterialPieceKind = "q" | "r" | "b" | "n" | "p";
export type BoardSide = "w" | "b";

export interface SideMaterialCounts {
  readonly q: number;
  readonly r: number;
  readonly b: number;
  readonly n: number;
  readonly p: number;
}

export interface MaterialSideSummary {
  /** Pieces captured by this side (i.e. missing from the opponent's starting set). */
  readonly captured: readonly MaterialPieceKind[];
  /** Net material advantage in pawns (> 0 only for the side that is ahead). */
  readonly advantage: number;
  /** Total remaining piece value on the board for this side. */
  readonly boardValue: number;
}

export interface FenMaterialState {
  readonly w: MaterialSideSummary;
  readonly b: MaterialSideSummary;
  /** White material minus Black material (positive = White ahead, negative = Black ahead). */
  readonly netWhite: number;
}

export const MATERIAL_PIECE_ORDER: readonly MaterialPieceKind[] = [
  "q",
  "r",
  "b",
  "n",
  "p",
];

const STARTING_COUNTS: Readonly<Record<MaterialPieceKind, number>> = {
  q: 1,
  r: 2,
  b: 2,
  n: 2,
  p: 8,
};

const PIECE_VALUES: Readonly<Record<MaterialPieceKind, number>> = {
  q: 9,
  r: 5,
  b: 3,
  n: 3,
  p: 1,
};

function expandCapturedList(
  opponentOnBoard: Readonly<SideMaterialCounts>,
): MaterialPieceKind[] {
  const result: MaterialPieceKind[] = [];
  for (const kind of MATERIAL_PIECE_ORDER) {
    // Clamp at 0 so pawn promotions never produce negative capture counts.
    const missing = Math.max(0, STARTING_COUNTS[kind] - opponentOnBoard[kind]);
    for (let i = 0; i < missing; i += 1) {
      result.push(kind);
    }
  }
  return result;
}

function sumBoardValue(counts: Readonly<SideMaterialCounts>): number {
  return (
    counts.q * PIECE_VALUES.q +
    counts.r * PIECE_VALUES.r +
    counts.b * PIECE_VALUES.b +
    counts.n * PIECE_VALUES.n +
    counts.p * PIECE_VALUES.p
  );
}

/**
 * Pure deterministic FEN material parser.
 * Compares remaining board pieces against standard starting material (8P, 2N, 2B, 2R, 1Q)
 * per side, clamping capture counts at 0 under promotions while computing exact board net material.
 */
export function computeMaterialState(fen: string): FenMaterialState {
  const placement = fen.trim().split(/\s+/)[0] ?? "";
  const white: Record<MaterialPieceKind, number> = {
    q: 0,
    r: 0,
    b: 0,
    n: 0,
    p: 0,
  };
  const black: Record<MaterialPieceKind, number> = {
    q: 0,
    r: 0,
    b: 0,
    n: 0,
    p: 0,
  };

  if (placement.length === 0) {
    return {
      w: { captured: [], advantage: 0, boardValue: 0 },
      b: { captured: [], advantage: 0, boardValue: 0 },
      netWhite: 0,
    };
  }

  for (let i = 0; i < placement.length; i += 1) {
    const ch = placement[i]!;
    if (ch === "/" || (ch >= "1" && ch <= "8")) continue;
    const lower = ch.toLowerCase();
    if (
      lower !== "q" &&
      lower !== "r" &&
      lower !== "b" &&
      lower !== "n" &&
      lower !== "p"
    ) {
      continue;
    }
    if (ch === lower) {
      black[lower] += 1;
    } else {
      white[lower] += 1;
    }
  }

  const whiteValue = sumBoardValue(white);
  const blackValue = sumBoardValue(black);
  const netWhite = whiteValue - blackValue;

  return {
    w: {
      captured: expandCapturedList(black),
      advantage: netWhite > 0 ? netWhite : 0,
      boardValue: whiteValue,
    },
    b: {
      captured: expandCapturedList(white),
      advantage: netWhite < 0 ? -netWhite : 0,
      boardValue: blackValue,
    },
    netWhite,
  };
}
