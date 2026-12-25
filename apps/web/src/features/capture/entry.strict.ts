import type { PieceMap } from "../board/board.types";

export type StrictPromotionPiece = "q" | "r" | "b" | "n";

export const STRICT_PROMOTION_CHOICES: readonly StrictPromotionPiece[] = [
  "q",
  "r",
  "b",
  "n",
];

export type StrictEntryState =
  | { readonly phase: "idle" }
  | { readonly phase: "originSelected"; readonly origin: string };

export type StrictEntryResult =
  | {
      readonly kind: "NONE";
      readonly state: StrictEntryState;
    }
  | {
      readonly kind: "COMMIT";
      readonly state: StrictEntryState;
      readonly uci: string;
      readonly input: "DRAG" | "ORIGIN_TARGET_TAP";
    }
  | {
      readonly kind: "PROMOTE";
      readonly state: StrictEntryState;
      readonly from: string;
      readonly to: string;
      readonly input: "DRAG" | "ORIGIN_TARGET_TAP";
      readonly choices: readonly StrictPromotionPiece[];
    };

export function createStrictEntryState(): StrictEntryState {
  return { phase: "idle" };
}

export function needsStrictPromotion(
  mentalPieces: PieceMap,
  from: string,
  to: string,
): boolean {
  const piece = mentalPieces[from];
  return (piece === "wP" && to[1] === "8") || (piece === "bP" && to[1] === "1");
}

function completeStrictPair(
  mentalPieces: PieceMap,
  from: string,
  to: string,
  input: "DRAG" | "ORIGIN_TARGET_TAP",
): StrictEntryResult {
  if (from === to) {
    return { kind: "NONE", state: { phase: "idle" } };
  }
  if (needsStrictPromotion(mentalPieces, from, to)) {
    return {
      kind: "PROMOTE",
      state: { phase: "idle" },
      from,
      to,
      input,
      choices: STRICT_PROMOTION_CHOICES,
    };
  }
  return {
    kind: "COMMIT",
    state: { phase: "idle" },
    uci: `${from}${to}`,
    input,
  };
}

export function handleStrictTap(
  state: StrictEntryState,
  mentalPieces: PieceMap,
  square: string,
): StrictEntryResult {
  if (state.phase === "idle") {
    return {
      kind: "NONE",
      state: { phase: "originSelected", origin: square },
    };
  }
  return completeStrictPair(
    mentalPieces,
    state.origin,
    square,
    "ORIGIN_TARGET_TAP",
  );
}

export function handleStrictDrag(
  mentalPieces: PieceMap,
  from: string,
  to: string,
): StrictEntryResult {
  return completeStrictPair(mentalPieces, from, to, "DRAG");
}

export function handleStrictCancel(): StrictEntryResult {
  return { kind: "NONE", state: { phase: "idle" } };
}
