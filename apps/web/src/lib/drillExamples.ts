import type { Position } from "../components/Scene";

export interface DrillExample {
  position: Position;
  /** The part of the board that tells the story at the size of a list picture. */
  from: string;
  size: number;
}

const ARROW_AFTER_PIECES_MS = 440;

function move(from: string, to: string) {
  return [{ from, to, kind: "you" as const, delay: ARROW_AFTER_PIECES_MS }];
}

export const DRILL_EXAMPLES = {
  /** A normal middlegame with nothing to find: it could be anything. */
  MIXED: {
    position: {
      fen: "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2PP1N2/PP3PPP/RNBQ1RK1 w - - 0 7",
    },
    from: "a8",
    size: 8,
  },
  /** One move decides it: the knight forks the king and the rook. */
  NEXT_MOVE: {
    position: {
      fen: "r3k2r/pp3ppp/2n5/3Np3/4P3/8/PPP2PPP/R3K2R w KQkq - 0 15",
      arrows: move("d5", "c7"),
    },
    from: "a8",
    size: 5,
  },
  /** Mate on g7, held by the pawn. */
  FIND_THE_WIN: {
    position: {
      fen: "r4rk1/pp3p1p/5QpP/q7/8/8/PP3PP1/2R3K1 w - - 0 26",
      arrows: move("f6", "g7"),
    },
    from: "e8",
    size: 4,
  },
  /** In check with one legal move left: the knight steps in between. */
  RESOURCE_HUNT: {
    position: {
      fen: "6k1/5ppp/8/8/8/8/4N1PP/5r1K w - - 0 34",
      arrows: move("e2", "g1"),
      check: "h1",
    },
    from: "e4",
    size: 4,
  },
  /** A passed pawn and its king, one step from a queen. */
  CLEAN_CONVERSION: {
    position: {
      fen: "8/1k1PK3/8/p7/P7/8/6r1/3R4 w - - 0 48",
      arrows: move("d7", "d8"),
    },
    from: "b8",
    size: 4,
  },
} as const satisfies Record<string, DrillExample>;

export type DrillExampleId = keyof typeof DRILL_EXAMPLES;
