export type PieceCode =
  | "wK"
  | "wQ"
  | "wR"
  | "wB"
  | "wN"
  | "wP"
  | "bK"
  | "bQ"
  | "bR"
  | "bB"
  | "bN"
  | "bP";

export type PieceSet = "hall" | "club" | "book";

export type BoardTheme = "wood" | "ebony";

export type BoardOrientation = "white" | "black";

export type OverlayTone =
  "you" | "them" | "coach" | "ok" | "best" | "miss" | "neutral" | "target";

export type BoardOverlay =
  | {
      readonly kind: "highlight";
      readonly square: string;
      readonly tone: OverlayTone;
    }
  | {
      readonly kind: "ghost";
      readonly square: string;
      readonly piece: PieceCode | string;
    }
  | {
      readonly kind: "arrow";
      readonly from: string;
      readonly to: string;
      readonly tone: OverlayTone;
      readonly label?: string;
      readonly faded?: boolean;
    };

export type PieceMap = Readonly<Record<string, PieceCode | string | undefined>>;

import type { BoardInputEvent } from "./input.state";

export interface BoardProps {
  readonly pieces: PieceMap;
  readonly orientation?: BoardOrientation;
  readonly pieceSet?: PieceSet;
  readonly theme?: BoardTheme;
  readonly overlays?: readonly BoardOverlay[];
  readonly label?: string;
  readonly showCoordinates?: boolean;
  readonly className?: string;
  readonly dimmed?: boolean;
  readonly interactive?: boolean;
  readonly onInput?: (event: BoardInputEvent) => void;
}
