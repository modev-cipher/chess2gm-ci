import {
  updateWorkbenchPrefs,
  type WorkbenchPrefs,
} from "../capture/localStore";

export type HomeBoardId = "chess2gm" | "chesscom" | "lichess" | "tournament";

export type HomeBoardLook = Pick<
  WorkbenchPrefs,
  "boardType" | "boardTheme" | "coordsMode" | "pieceSet"
>;

export interface HomeBoard {
  id: HomeBoardId;
  name: string;
  about: string;
  look: HomeBoardLook;
}

/**
 * Where a player usually plays decides what their eye already reads fluently.
 * Only colours and coordinate placement are matched; every piece is our own artwork.
 */
export const HOME_BOARDS: readonly HomeBoard[] = [
  {
    id: "chess2gm",
    name: "chess2gm",
    about: "Walnut, coordinates on the frame",
    look: {
      boardType: "wood",
      boardTheme: "walnut",
      coordsMode: "frame",
      pieceSet: "hall",
    },
  },
  {
    id: "chesscom",
    name: "Like Chess.com",
    about: "Green, coordinates on the squares",
    look: {
      boardType: "flat",
      boardTheme: "leaf",
      coordsMode: "inside",
      pieceSet: "club",
    },
  },
  {
    id: "lichess",
    name: "Like Lichess",
    about: "Tan, coordinates on the squares",
    look: {
      boardType: "flat",
      boardTheme: "tan",
      coordsMode: "inside",
      pieceSet: "hall",
    },
  },
  {
    id: "tournament",
    name: "Tournament",
    about: "Club vinyl, coordinates on the border",
    look: {
      boardType: "flat",
      boardTheme: "vinyl",
      coordsMode: "frame",
      pieceSet: "hall",
    },
  },
];

export function activeHomeBoard(prefs: HomeBoardLook): HomeBoardId | null {
  const match = HOME_BOARDS.find(
    ({ look }) =>
      look.boardType === prefs.boardType &&
      (look.boardType !== "flat" || look.boardTheme === prefs.boardTheme) &&
      look.coordsMode === prefs.coordsMode &&
      look.pieceSet === prefs.pieceSet,
  );
  return match?.id ?? null;
}

export function chooseHomeBoard(id: HomeBoardId): void {
  const board = HOME_BOARDS.find((b) => b.id === id);
  if (!board) return;
  updateWorkbenchPrefs({ ...board.look, boardSwatch: board.look.boardTheme });
}
