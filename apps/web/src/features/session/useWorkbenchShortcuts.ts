import { useCallback, useEffect, useRef, useState } from "react";
import { fenMoveNumber, fenTurn } from "../../lib/domainClient";
import { formatNotation } from "../../lib/format";
import type { NotationStyle } from "../capture/localStore";
import {
  displayMoveLabel,
  firstLeafInSubtree,
  rootCandidateOf,
  type CaptureNode,
  type TreeState,
} from "../capture/treeState";
import { assistanceSpec } from "../capture/visualPolicy";

export const UNDO_PRUNE_TTL_MS = 5000;

export interface PruneUndoEntry {
  readonly previousState: TreeState;
  readonly plyCount: number;
  readonly label: string;
}

export interface ShortcutTargetInfo {
  readonly isEditableInput: boolean;
  readonly isMenuPopover: boolean;
  readonly isBoardGrid: boolean;
}

export function inspectShortcutTarget(
  target: EventTarget | null,
): ShortcutTargetInfo {
  if (
    !target ||
    typeof Element === "undefined" ||
    !(target instanceof Element)
  ) {
    return {
      isEditableInput: false,
      isMenuPopover: false,
      isBoardGrid: false,
    };
  }
  const isEditableInput = Boolean(
    target.closest("input, textarea, select, [contenteditable]"),
  );
  const isMenuPopover = Boolean(target.closest(".sb-menu"));
  const isBoardGrid = Boolean(target.closest(".bd-in"));
  return { isEditableInput, isMenuPopover, isBoardGrid };
}

export function isMacPlatform(): boolean {
  if (typeof navigator === "undefined") return false;
  const platform =
    (navigator as Navigator & { userAgentData?: { platform?: string } })
      .userAgentData?.platform ??
    navigator.platform ??
    navigator.userAgent ??
    "";
  return /mac|iphone|ipad|ipod/i.test(platform);
}

export function countRemovedPlies(
  nodes: Record<string, CaptureNode>,
  rootId: string,
): number {
  const visited = new Set<string>();
  const stack = [rootId];
  while (stack.length > 0) {
    const id = stack.pop()!;
    if (visited.has(id)) continue;
    const node = nodes[id];
    if (!node) continue;
    visited.add(id);
    for (const childId of node.children) {
      stack.push(childId);
    }
  }
  return visited.size;
}

function plyPrefix(
  ply: number,
  rootSide: "w" | "b",
  startMoveNum: number,
): string {
  const offset = ply - 1 + (rootSide === "b" ? 1 : 0);
  const moveNum = startMoveNum + Math.floor(offset / 2);
  const isWhite = (ply + (rootSide === "b" ? 1 : 0)) % 2 === 1;
  return isWhite ? `${moveNum}.` : `${moveNum}…`;
}

export function formatPruneUndoLabel(params: {
  state: TreeState;
  nodeId: string;
  plyCount: number;
  notationStyle: NotationStyle;
}): string {
  const spec = assistanceSpec(params.state.mode);
  const unit = params.plyCount === 1 ? "ply" : "plies";
  if (spec.visual.maskNotation) {
    return `Removed ${params.plyCount} ${unit}`;
  }
  const node = params.state.nodes[params.nodeId];
  if (!node) {
    return `Removed ${params.plyCount} ${unit}`;
  }
  const rootSide = fenTurn(params.state.rootFen);
  const startMoveNum = fenMoveNumber(params.state.rootFen);
  const prefix = plyPrefix(node.ply, rootSide, startMoveNum);
  const rawMove = displayMoveLabel(node, spec.notationFormat);
  const formattedMove =
    spec.notationFormat === "SAN"
      ? formatNotation(rawMove, params.notationStyle)
      : rawMove;
  if (params.plyCount > 1) {
    return `Removed ${prefix}${formattedMove} … (${params.plyCount} plies)`;
  }
  return `Removed ${prefix}${formattedMove}`;
}

export type WorkbenchShortcutAction =
  | { type: "NONE" }
  | { type: "CLOSE_SHORTCUT_SHEET" }
  | { type: "TOGGLE_SHORTCUT_SHEET" }
  | { type: "CLOSE_CONFIRM_MODAL" }
  | { type: "DISMISS_REMINDER" }
  | { type: "EXIT_CHECKPOINT" }
  | { type: "EXIT_ZEN" }
  | { type: "TOGGLE_ZEN" }
  | { type: "TOGGLE_FLIP" }
  | { type: "INSPECT_RETURN_ROOT" }
  | { type: "RECEIPT_PLY"; ply: number }
  | { type: "SWITCH_NODE"; nodeId: string }
  | { type: "PRUNE_LEAF"; nodeId: string }
  | { type: "UNDO_PRUNE" }
  | { type: "COMMIT" };

export interface ShortcutKeyInput {
  readonly key: string;
  readonly metaKey: boolean;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly repeat?: boolean;
}

export interface ShortcutDecisionContext {
  readonly target: ShortcutTargetInfo;
  readonly shortcutSheetOpen: boolean;
  readonly confirmModalOpen: boolean;
  readonly singleCandReminder: boolean;
  readonly checkpointMode: boolean;
  readonly zenMode: boolean;
  readonly paused: boolean;
  readonly eyeBreakOpen: boolean;
  readonly editable: boolean;
  readonly isClosedPrompt: boolean;
  readonly commitEnabled: boolean;
  readonly hasUndoPrune: boolean;
  readonly currentStage: string;
  readonly seeingPinpointBoard: boolean;
  readonly replayPly: number;
  readonly receiptBestLineLength: number;
  readonly treeState: TreeState;
}

export function resolveWorkbenchShortcut(
  event: ShortcutKeyInput,
  ctx: ShortcutDecisionContext,
): WorkbenchShortcutAction {
  const { key, metaKey, ctrlKey, altKey } = event;
  const hasPrimaryMod = metaKey || ctrlKey;

  if (key === "Escape") {
    if (ctx.shortcutSheetOpen) return { type: "CLOSE_SHORTCUT_SHEET" };
    if (ctx.confirmModalOpen) return { type: "CLOSE_CONFIRM_MODAL" };
    if (ctx.singleCandReminder) return { type: "DISMISS_REMINDER" };
    if (ctx.checkpointMode) return { type: "EXIT_CHECKPOINT" };
    if (ctx.zenMode) return { type: "EXIT_ZEN" };
    if (ctx.currentStage === "RECEIPT" && ctx.replayPly > 0) {
      return { type: "INSPECT_RETURN_ROOT" };
    }
    if (ctx.currentStage === "PINPOINT" && ctx.seeingPinpointBoard) {
      return { type: "INSPECT_RETURN_ROOT" };
    }
    if (
      ctx.editable &&
      !ctx.isClosedPrompt &&
      ctx.treeState.curNodeId !== "root"
    ) {
      return { type: "INSPECT_RETURN_ROOT" };
    }
    return { type: "NONE" };
  }

  if (ctx.target.isEditableInput || ctx.target.isMenuPopover) {
    return { type: "NONE" };
  }

  if (ctx.paused || ctx.eyeBreakOpen) {
    return { type: "NONE" };
  }

  // Toggle shortcut sheet with `?` (never hijack Tab).
  if (key === "?" && !hasPrimaryMod && !altKey) {
    return { type: "TOGGLE_SHORTCUT_SHEET" };
  }

  if (ctx.shortcutSheetOpen || ctx.confirmModalOpen) {
    return { type: "NONE" };
  }

  // Cmd/Ctrl+Enter commits calculation when editable and enabled.
  if (key === "Enter" && hasPrimaryMod && !altKey) {
    if (ctx.editable && ctx.commitEnabled) {
      return { type: "COMMIT" };
    }
    return { type: "NONE" };
  }

  // Cmd/Ctrl+Z restores the most recently pruned node/branch.
  if (
    (key === "z" || key === "Z") &&
    hasPrimaryMod &&
    !altKey &&
    !event.shiftKey
  ) {
    if (ctx.editable && ctx.hasUndoPrune) {
      return { type: "UNDO_PRUNE" };
    }
    return { type: "NONE" };
  }

  // All remaining shortcuts require no modifier keys.
  if (hasPrimaryMod || altKey) {
    return { type: "NONE" };
  }

  if (key === "Tab") {
    return { type: "NONE" };
  }

  if (key === "z" || key === "Z") {
    return { type: "TOGGLE_ZEN" };
  }

  if (key === "f" || key === "F") {
    return { type: "TOGGLE_FLIP" };
  }

  // Receipt scrubbing (ArrowLeft / ArrowRight / Home / End).
  if (ctx.currentStage === "RECEIPT" && ctx.receiptBestLineLength > 0) {
    if (key === "ArrowLeft" && !ctx.target.isBoardGrid) {
      return { type: "RECEIPT_PLY", ply: Math.max(0, ctx.replayPly - 1) };
    }
    if (key === "ArrowRight" && !ctx.target.isBoardGrid) {
      return {
        type: "RECEIPT_PLY",
        ply: Math.min(ctx.receiptBestLineLength, ctx.replayPly + 1),
      };
    }
    if (key === "Home") {
      return { type: "RECEIPT_PLY", ply: 0 };
    }
    if (key === "End") {
      return { type: "RECEIPT_PLY", ply: ctx.receiptBestLineLength };
    }
    return { type: "NONE" };
  }

  if (!ctx.editable || ctx.isClosedPrompt) {
    return { type: "NONE" };
  }

  const cur = ctx.treeState.nodes[ctx.treeState.curNodeId];
  if (!cur) return { type: "NONE" };

  if (key === "ArrowLeft" && !ctx.target.isBoardGrid && cur.parentId) {
    return { type: "SWITCH_NODE", nodeId: cur.parentId };
  }
  if (
    key === "ArrowRight" &&
    !ctx.target.isBoardGrid &&
    cur.children.length > 0
  ) {
    return { type: "SWITCH_NODE", nodeId: cur.children[0]! };
  }
  if (key === "Home") {
    return { type: "SWITCH_NODE", nodeId: "root" };
  }
  if (key === "End") {
    const leaf = firstLeafInSubtree(ctx.treeState.nodes, cur.nodeId);
    if (leaf) {
      return { type: "SWITCH_NODE", nodeId: leaf.nodeId };
    }
    return { type: "NONE" };
  }

  // Candidate branch cycling: `[` / `]` and `1`–`9`.
  const candidates = ctx.treeState.candidateIds;
  if (candidates.length > 0) {
    if (key === "[" || key === "]") {
      const activeCand = rootCandidateOf(
        ctx.treeState.nodes,
        ctx.treeState.curNodeId,
      );
      const idx = activeCand ? candidates.indexOf(activeCand) : -1;
      const nextIdx =
        key === "]"
          ? idx < 0
            ? 0
            : (idx + 1) % candidates.length
          : idx <= 0
            ? candidates.length - 1
            : idx - 1;
      const targetCand = candidates[nextIdx];
      if (targetCand) {
        return { type: "SWITCH_NODE", nodeId: targetCand };
      }
    }
    if (key >= "1" && key <= "9") {
      const numIdx = Number.parseInt(key, 10) - 1;
      const targetCand = candidates[numIdx];
      if (targetCand) {
        return { type: "SWITCH_NODE", nodeId: targetCand };
      }
    }
  }

  // Leaf-only Backspace prune.
  if (
    key === "Backspace" &&
    cur.nodeId !== "root" &&
    cur.children.length === 0
  ) {
    return { type: "PRUNE_LEAF", nodeId: cur.nodeId };
  }

  return { type: "NONE" };
}

export interface UseWorkbenchShortcutsOptions {
  readonly runId: string | null;
  readonly treeState: TreeState;
  readonly notationStyle: NotationStyle;
  readonly editable: boolean;
  readonly isClosedPrompt: boolean;
  readonly commitEnabled: boolean;
  readonly currentStage: string;
  readonly seeingPinpointBoard: boolean;
  readonly replayPly: number;
  readonly receiptBestLineLength: number;
  readonly confirmModalOpen: boolean;
  readonly singleCandReminder: boolean;
  readonly checkpointMode: boolean;
  readonly zenMode: boolean;
  readonly shortcutSheetOpen: boolean;
  readonly paused: boolean;
  readonly eyeBreakOpen: boolean;
  readonly onSelectNode: (nodeId: string) => void;
  readonly onPruneNode: (nodeId: string) => void;
  readonly onRestoreTree: (state: TreeState) => void;
  readonly onCommit: () => void;
  readonly onReplayPlyChange: (ply: number) => void;
  readonly onReturnPinpointToRoot: () => void;
  readonly onCloseConfirmModal: () => void;
  readonly onDismissReminder: () => void;
  readonly onExitCheckpoint: () => void;
  readonly onToggleZen: () => void;
  readonly onExitZen: () => void;
  readonly onToggleFlip: () => void;
  readonly onToggleShortcutSheet: () => void;
  readonly onCloseShortcutSheet: () => void;
  readonly onAnnounce: (msg: string) => void;
}

export function useWorkbenchShortcuts(opts: UseWorkbenchShortcutsOptions) {
  const [undoPrune, setUndoPrune] = useState<PruneUndoEntry | null>(null);
  const undoTimerRef = useRef<number | null>(null);

  const clearUndoPrune = useCallback(() => {
    if (undoTimerRef.current !== null) {
      window.clearTimeout(undoTimerRef.current);
      undoTimerRef.current = null;
    }
    setUndoPrune(null);
  }, []);

  useEffect(() => {
    clearUndoPrune();
  }, [opts.runId, clearUndoPrune]);

  useEffect(() => {
    if (!opts.editable) {
      clearUndoPrune();
    }
  }, [opts.editable, clearUndoPrune]);

  useEffect(() => () => clearUndoPrune(), [clearUndoPrune]);

  const pruneWithUndo = useCallback(
    (nodeId: string) => {
      if (nodeId === "root" || !opts.treeState.nodes[nodeId]) return;
      const plyCount = countRemovedPlies(opts.treeState.nodes, nodeId);
      const label = formatPruneUndoLabel({
        state: opts.treeState,
        nodeId,
        plyCount,
        notationStyle: opts.notationStyle,
      });
      const snapshot = opts.treeState;
      opts.onPruneNode(nodeId);
      if (undoTimerRef.current !== null) {
        window.clearTimeout(undoTimerRef.current);
      }
      setUndoPrune({
        previousState: snapshot,
        plyCount,
        label,
      });
      opts.onAnnounce(`${label}. Press Undo to restore.`);
      undoTimerRef.current = window.setTimeout(() => {
        undoTimerRef.current = null;
        setUndoPrune(null);
      }, UNDO_PRUNE_TTL_MS);
    },
    [opts],
  );

  const handleUndoPrune = useCallback(() => {
    if (!undoPrune) return;
    const toRestore = undoPrune.previousState;
    clearUndoPrune();
    opts.onRestoreTree(toRestore);
    opts.onAnnounce("Restored removed variation.");
  }, [clearUndoPrune, opts, undoPrune]);

  const optsRef = useRef(opts);
  optsRef.current = opts;
  const pruneWithUndoRef = useRef(pruneWithUndo);
  pruneWithUndoRef.current = pruneWithUndo;
  const handleUndoPruneRef = useRef(handleUndoPrune);
  handleUndoPruneRef.current = handleUndoPrune;
  const hasUndoRef = useRef(Boolean(undoPrune));
  hasUndoRef.current = Boolean(undoPrune);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const o = optsRef.current;
      const action = resolveWorkbenchShortcut(
        {
          key: event.key,
          metaKey: event.metaKey,
          ctrlKey: event.ctrlKey,
          altKey: event.altKey,
          shiftKey: event.shiftKey,
          repeat: event.repeat,
        },
        {
          target: inspectShortcutTarget(event.target),
          shortcutSheetOpen: o.shortcutSheetOpen,
          confirmModalOpen: o.confirmModalOpen,
          singleCandReminder: o.singleCandReminder,
          checkpointMode: o.checkpointMode,
          zenMode: o.zenMode,
          paused: o.paused,
          eyeBreakOpen: o.eyeBreakOpen,
          editable: o.editable,
          isClosedPrompt: o.isClosedPrompt,
          commitEnabled: o.commitEnabled,
          hasUndoPrune: hasUndoRef.current,
          currentStage: o.currentStage,
          seeingPinpointBoard: o.seeingPinpointBoard,
          replayPly: o.replayPly,
          receiptBestLineLength: o.receiptBestLineLength,
          treeState: o.treeState,
        },
      );

      if (action.type === "NONE") return;
      event.preventDefault();

      switch (action.type) {
        case "CLOSE_SHORTCUT_SHEET":
          o.onCloseShortcutSheet();
          break;
        case "TOGGLE_SHORTCUT_SHEET":
          o.onToggleShortcutSheet();
          break;
        case "CLOSE_CONFIRM_MODAL":
          o.onCloseConfirmModal();
          break;
        case "DISMISS_REMINDER":
          o.onDismissReminder();
          break;
        case "EXIT_CHECKPOINT":
          o.onExitCheckpoint();
          break;
        case "EXIT_ZEN":
          o.onExitZen();
          break;
        case "TOGGLE_ZEN":
          o.onToggleZen();
          break;
        case "TOGGLE_FLIP":
          o.onToggleFlip();
          break;
        case "INSPECT_RETURN_ROOT":
          if (o.currentStage === "RECEIPT") {
            o.onReplayPlyChange(0);
          } else if (o.currentStage === "PINPOINT") {
            o.onReturnPinpointToRoot();
          } else {
            o.onSelectNode("root");
          }
          break;
        case "RECEIPT_PLY":
          o.onReplayPlyChange(action.ply);
          break;
        case "SWITCH_NODE":
          o.onSelectNode(action.nodeId);
          break;
        case "PRUNE_LEAF":
          pruneWithUndoRef.current(action.nodeId);
          break;
        case "UNDO_PRUNE":
          handleUndoPruneRef.current();
          break;
        case "COMMIT":
          o.onCommit();
          break;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return {
    undoPrune,
    pruneWithUndo,
    handleUndoPrune,
    clearUndoPrune,
  };
}
