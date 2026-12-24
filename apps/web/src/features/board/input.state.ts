import type { BoardOrientation } from "./board.types";

export type InputKind = "TAP" | "DRAG" | "KEYBOARD";

export type BoardInputEvent =
  | {
      readonly type: "TAP";
      readonly square: string;
      readonly inputKind: InputKind;
      readonly timestampMs: number;
    }
  | {
      readonly type: "DRAG";
      readonly from: string;
      readonly to: string;
      readonly inputKind: "DRAG";
      readonly timestampMs: number;
    }
  | {
      readonly type: "CANCEL";
      readonly inputKind: InputKind;
      readonly timestampMs: number;
    };

export interface BoardInputState {
  readonly activePointerId: number | null;
  readonly originSquare: string | null;
  readonly currentSquare: string | null;
  readonly hasMoved: boolean;
  readonly focusedSquare: string;
}

export type BoardInputAction =
  | {
      readonly type: "POINTER_DOWN";
      readonly pointerId: number;
      readonly square: string;
      readonly timestampMs: number;
    }
  | {
      readonly type: "POINTER_MOVE";
      readonly pointerId: number;
      readonly square: string | null;
      readonly timestampMs: number;
    }
  | {
      readonly type: "POINTER_UP";
      readonly pointerId: number;
      readonly square: string | null;
      readonly timestampMs: number;
    }
  | {
      readonly type: "POINTER_CANCEL";
      readonly pointerId: number;
      readonly timestampMs: number;
    }
  | {
      readonly type: "KEY_DOWN";
      readonly key: string;
      readonly orientation: BoardOrientation;
      readonly timestampMs: number;
    }
  | {
      readonly type: "FOCUS_SQUARE";
      readonly square: string;
    };

export interface BoardInputTransition {
  readonly state: BoardInputState;
  readonly event: BoardInputEvent | null;
}

export const INITIAL_FOCUSED_SQUARE = "e2";

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"] as const;
const RANKS = ["1", "2", "3", "4", "5", "6", "7", "8"] as const;

export function isValidSquare(square: string): boolean {
  if (square.length !== 2) return false;
  const fileIndex = square.charCodeAt(0) - 97;
  const rankIndex = square.charCodeAt(1) - 49;
  return fileIndex >= 0 && fileIndex <= 7 && rankIndex >= 0 && rankIndex <= 7;
}

export function createBoardInputState(
  initialFocusedSquare = INITIAL_FOCUSED_SQUARE,
): BoardInputState {
  return {
    activePointerId: null,
    originSquare: null,
    currentSquare: null,
    hasMoved: false,
    focusedSquare: isValidSquare(initialFocusedSquare)
      ? initialFocusedSquare
      : INITIAL_FOCUSED_SQUARE,
  };
}

export function moveFocusedSquare(
  square: string,
  key: string,
  orientation: BoardOrientation,
): string {
  if (!isValidSquare(square)) return INITIAL_FOCUSED_SQUARE;
  let fileIndex = square.charCodeAt(0) - 97;
  let rankIndex = square.charCodeAt(1) - 49;
  const sign = orientation === "white" ? 1 : -1;

  switch (key) {
    case "ArrowUp":
      rankIndex += sign;
      break;
    case "ArrowDown":
      rankIndex -= sign;
      break;
    case "ArrowRight":
      fileIndex += sign;
      break;
    case "ArrowLeft":
      fileIndex -= sign;
      break;
    default:
      return square;
  }

  const clampedFile = Math.min(7, Math.max(0, fileIndex));
  const clampedRank = Math.min(7, Math.max(0, rankIndex));
  return `${FILES[clampedFile]!}${RANKS[clampedRank]!}`;
}

export interface BoardRect {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

export function squareFromPoint(
  rect: BoardRect,
  clientX: number,
  clientY: number,
  orientation: BoardOrientation,
): string | null {
  if (rect.width <= 0 || rect.height <= 0) return null;
  if (
    clientX < rect.left ||
    clientX >= rect.left + rect.width ||
    clientY < rect.top ||
    clientY >= rect.top + rect.height
  ) {
    return null;
  }
  const col = Math.min(
    7,
    Math.max(0, Math.floor(((clientX - rect.left) / rect.width) * 8)),
  );
  const row = Math.min(
    7,
    Math.max(0, Math.floor(((clientY - rect.top) / rect.height) * 8)),
  );
  const fileIndex = orientation === "white" ? col : 7 - col;
  const rankIndex = orientation === "white" ? 7 - row : row;
  return `${FILES[fileIndex]!}${RANKS[rankIndex]!}`;
}

function clearPointer(state: BoardInputState): BoardInputState {
  return {
    ...state,
    activePointerId: null,
    originSquare: null,
    currentSquare: null,
    hasMoved: false,
  };
}

export function reduceBoardInput(
  state: BoardInputState,
  action: BoardInputAction,
): BoardInputTransition {
  switch (action.type) {
    case "POINTER_DOWN": {
      if (state.activePointerId !== null || !isValidSquare(action.square)) {
        return { state, event: null };
      }
      return {
        state: {
          activePointerId: action.pointerId,
          originSquare: action.square,
          currentSquare: action.square,
          hasMoved: false,
          focusedSquare: action.square,
        },
        event: null,
      };
    }

    case "POINTER_MOVE": {
      if (state.activePointerId !== action.pointerId) {
        return { state, event: null };
      }
      const nextSquare =
        action.square !== null && isValidSquare(action.square)
          ? action.square
          : null;
      return {
        state: {
          ...state,
          currentSquare: nextSquare,
          hasMoved: state.hasMoved || nextSquare !== state.originSquare,
        },
        event: null,
      };
    }

    case "POINTER_UP": {
      if (
        state.activePointerId !== action.pointerId ||
        state.originSquare === null
      ) {
        return { state, event: null };
      }
      const origin = state.originSquare;
      const target =
        action.square !== null && isValidSquare(action.square)
          ? action.square
          : null;
      const cleared = clearPointer(state);

      if (target === null) {
        return {
          state: cleared,
          event: {
            type: "CANCEL",
            inputKind: "DRAG",
            timestampMs: action.timestampMs,
          },
        };
      }

      if (target === origin) {
        return {
          state: { ...cleared, focusedSquare: target },
          event: {
            type: "TAP",
            square: target,
            inputKind: "TAP",
            timestampMs: action.timestampMs,
          },
        };
      }

      return {
        state: { ...cleared, focusedSquare: target },
        event: {
          type: "DRAG",
          from: origin,
          to: target,
          inputKind: "DRAG",
          timestampMs: action.timestampMs,
        },
      };
    }

    case "POINTER_CANCEL": {
      if (state.activePointerId !== action.pointerId) {
        return { state, event: null };
      }
      const inputKind: InputKind = state.hasMoved ? "DRAG" : "TAP";
      return {
        state: clearPointer(state),
        event: {
          type: "CANCEL",
          inputKind,
          timestampMs: action.timestampMs,
        },
      };
    }

    case "KEY_DOWN": {
      if (
        action.key === "ArrowUp" ||
        action.key === "ArrowDown" ||
        action.key === "ArrowLeft" ||
        action.key === "ArrowRight"
      ) {
        const nextFocus = moveFocusedSquare(
          state.focusedSquare,
          action.key,
          action.orientation,
        );
        return {
          state:
            nextFocus === state.focusedSquare
              ? state
              : { ...state, focusedSquare: nextFocus },
          event: null,
        };
      }

      if (action.key === "Enter" || action.key === " ") {
        return {
          state,
          event: {
            type: "TAP",
            square: state.focusedSquare,
            inputKind: "KEYBOARD",
            timestampMs: action.timestampMs,
          },
        };
      }

      if (action.key === "Escape") {
        return {
          state: clearPointer(state),
          event: {
            type: "CANCEL",
            inputKind: "KEYBOARD",
            timestampMs: action.timestampMs,
          },
        };
      }

      return { state, event: null };
    }

    case "FOCUS_SQUARE": {
      if (
        !isValidSquare(action.square) ||
        action.square === state.focusedSquare
      ) {
        return { state, event: null };
      }
      return {
        state: { ...state, focusedSquare: action.square },
        event: null,
      };
    }
  }
}
