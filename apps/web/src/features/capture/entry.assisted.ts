export const ILLEGAL_MOVE_MESSAGE =
  "That move is not legal from this position.";

export type PromotionPiece = "q" | "r" | "b" | "n";

export const PROMOTION_CHOICES: readonly PromotionPiece[] = [
  "q",
  "r",
  "b",
  "n",
];

export type AssistedResolution =
  | { readonly kind: "MOVE"; readonly uci: string }
  | {
      readonly kind: "PROMOTE";
      readonly from: string;
      readonly to: string;
      readonly choices: readonly PromotionPiece[];
    }
  | {
      readonly kind: "DISAMBIGUATE";
      readonly to: string;
      readonly origins: readonly string[];
    }
  | { readonly kind: "REJECT"; readonly message: string };

export function resolveAssisted(
  mentalFen: string,
  legalMoves: readonly string[],
  from: string | null,
  to: string,
): AssistedResolution {
  if (!mentalFen || legalMoves.length === 0) {
    return { kind: "REJECT", message: ILLEGAL_MOVE_MESSAGE };
  }

  if (from !== null) {
    const prefix = `${from}${to}`;
    const matches = legalMoves.filter((uci) => uci.slice(0, 4) === prefix);
    if (matches.length === 0) {
      return { kind: "REJECT", message: ILLEGAL_MOVE_MESSAGE };
    }
    if (matches.length === 1) {
      return { kind: "MOVE", uci: matches[0]! };
    }
    return {
      kind: "PROMOTE",
      from,
      to,
      choices: PROMOTION_CHOICES,
    };
  }

  const targetMatches = legalMoves.filter((uci) => uci.slice(2, 4) === to);
  if (targetMatches.length === 0) {
    return { kind: "REJECT", message: ILLEGAL_MOVE_MESSAGE };
  }

  const origins = Array.from(
    new Set(targetMatches.map((uci) => uci.slice(0, 2))),
  ).sort();

  if (origins.length === 1) {
    const uniqueOrigin = origins[0]!;
    if (targetMatches.length === 1) {
      return { kind: "MOVE", uci: targetMatches[0]! };
    }
    return {
      kind: "PROMOTE",
      from: uniqueOrigin,
      to,
      choices: PROMOTION_CHOICES,
    };
  }

  return {
    kind: "DISAMBIGUATE",
    to,
    origins,
  };
}
