export interface DemoPosition {
  id: string;
  rootFen: string;
  /** Lines that count as solved. Each one ends in checkmate. */
  lines: readonly (readonly string[])[];
  /** Where the sample player stopped on the first attempt. */
  stoppedAfter: number;
  hint: string;
  hintSquares: readonly [string, string];
  source: string;
  summary: string;
}

export const DEMO_POSITIONS = {
  opera: {
    id: "opera",
    rootFen: "4kb1r/p2n1ppp/4q3/4p1B1/4P3/1Q6/PPP2PPP/2KR4 w k - 1 16",
    lines: [["b3b8", "d7b8", "d1d8"]],
    stoppedAfter: 2,
    hint: "The knight that guarded the d-file has just left it.",
    hintSquares: ["d1", "d8"],
    source: "Morphy, Paris 1858",
    summary:
      "The queen is gone, but the knight had to leave d7 to take it. The rook mates on d8 with the bishop covering e7.",
  },
  reti: {
    id: "reti",
    rootFen: "rnb1kb1r/pp3ppp/2p5/4q3/4n3/3Q4/PPPB1PPP/2KR1BNR w kq - 0 9",
    lines: [
      ["d3d8", "e8d8", "d2g5", "d8c7", "g5d8"],
      ["d3d8", "e8d8", "d2g5", "d8e8", "d1d8"],
    ],
    stoppedAfter: 2,
    hint: "The king has been pulled onto the d-file. What stands behind the bishop?",
    hintSquares: ["d2", "d1"],
    source: "Réti against Tartakower, Vienna 1910",
    summary:
      "After the king takes, the bishop moves with a double check: from the bishop and from the rook behind it. Both king moves run into mate on d8.",
  },
  legal: {
    id: "legal",
    rootFen:
      "rn1qkbnr/ppp2p1p/3p2p1/4p3/2B1P1b1/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 0 5",
    lines: [["f3e5", "g4d1", "c4f7", "e8e7", "c3d5"]],
    stoppedAfter: 2,
    hint: "The bishop went all the way to d1. Which checks does White have now?",
    hintSquares: ["c4", "f7"],
    source: "Légal’s mate, Paris, about 1750",
    summary:
      "Taking the queen loses by force: three minor pieces mate the king on e7. Black does better to take the knight and be a pawn down.",
  },
  smothered: {
    id: "smothered",
    rootFen: "5r1k/6pp/7N/3Q4/8/8/6PP/6K1 w - - 0 1",
    lines: [["d5g8", "f8g8", "h6f7"]],
    stoppedAfter: 2,
    hint: "Count the squares the king has left once the rook stands on g8.",
    hintSquares: ["h6", "f7"],
    source: "Smothered mate",
    summary:
      "The rook has to take on g8, and that takes the king’s last square. The knight mates on f7.",
  },
  backrank: {
    id: "backrank",
    rootFen: "3r2k1/1Q3ppp/8/8/3q4/8/P4PPP/2R3K1 b - - 0 24",
    lines: [["d4d1", "c1d1", "d8d1"]],
    stoppedAfter: 2,
    hint: "White’s king has no square off the first rank.",
    hintSquares: ["d1", "g1"],
    source: "Back-rank mate",
    summary:
      "White’s own pawns shut the king in. The rook must take the queen, and the second rook mates on d1.",
  },
  evergreen: {
    id: "evergreen",
    rootFen: "1r2k1r1/pbppnp1p/1b3P2/8/Q7/B1PB1q2/P4PPP/3R2K1 w - - 0 21",
    lines: [["a4d7", "e8d7", "d3f5", "d7e8", "f5d7", "e8f8", "a3e7"]],
    stoppedAfter: 2,
    hint: "The king stands on d7 in front of the rook. Which bishop move checks twice?",
    hintSquares: ["d3", "f5"],
    source: "Anderssen’s Evergreen game, Berlin 1852",
    summary:
      "The bishop steps aside with a double check, so the king must move. From there the two bishops mate without the queen.",
  },
} satisfies Record<string, DemoPosition>;

export type DemoPositionId = keyof typeof DEMO_POSITIONS;

/** Seeing the first move is not enough: the line must reach the move after the reply. */
export const PLIES_TO_SOLVE = 3;

export function solvesDemoPosition(
  position: DemoPosition,
  played: readonly (readonly string[])[],
): boolean {
  return played.some((line) =>
    position.lines.some(
      (solution) =>
        line.length >= PLIES_TO_SOLVE &&
        line.slice(0, PLIES_TO_SOLVE).every((move, i) => move === solution[i]),
    ),
  );
}
