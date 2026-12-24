/** One piece with a name that survives a move, so it can glide instead of vanishing and reappearing. */
export interface TrackedPiece {
  id: string;
  code: string;
  square: string;
}

function distance(a: string, b: string): number {
  return Math.max(
    Math.abs(a.charCodeAt(0) - b.charCodeAt(0)),
    Math.abs(a.charCodeAt(1) - b.charCodeAt(1)),
  );
}

/**
 * Carries names over from one position to the next. A piece that stayed keeps
 * its name, a piece that left a square and arrived on another takes its name
 * with it, and a promoted pawn arrives as the new piece.
 */
export function trackPieces(
  before: readonly TrackedPiece[],
  after: ReadonlyMap<string, string>,
  nextId: () => string,
): TrackedPiece[] {
  const free = new Map(before.map((p) => [p.square, p]));
  const placed: TrackedPiece[] = [];
  const arrived: { square: string; code: string }[] = [];

  for (const [square, code] of after) {
    const same = free.get(square);
    if (same?.code === code) {
      free.delete(square);
      placed.push(same);
    } else {
      arrived.push({ square, code });
    }
  }

  for (const { square, code } of arrived) {
    const from = [...free.values()]
      .filter((p) => p.code === code)
      .sort((a, b) => distance(a.square, square) - distance(b.square, square))
      .at(0);
    if (from) free.delete(from.square);
    placed.push({ id: from?.id ?? nextId(), code, square });
  }

  return placed.sort((a, b) => (a.id < b.id ? -1 : 1));
}
