import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import type { TrainingNode } from "@chess2gm/contracts";
import { getSiblingInfo, getTreeLineNodes, type TreeState } from "./tree.state";

const WINDOW_SIZE = 40;

export interface TreeNavigatorProps {
  readonly state: TreeState;
  readonly disabled?: boolean;
  readonly maskNotation?: boolean;
  readonly sanByNodeId?: Readonly<Record<string, string>>;
  readonly onSwitch: (nodeId: string) => void;
  readonly onForkAt: (nodeId: string) => void;
  readonly onPrune: (nodeId: string) => void;
  readonly onMarkCandidate: (nodeId: string) => void;
  readonly onCommitCandidate: (nodeId: string | null) => void;
}

function summarizeCandidateBranch(
  nodes: Readonly<Record<string, TrainingNode>>,
  candidateId: string,
): {
  readonly branchNodes: readonly TrainingNode[];
  readonly leafEval: string | null;
} {
  const branchNodes: TrainingNode[] = [];
  const visited = new Set<string>();
  let cursorId: string | undefined = candidateId;
  while (cursorId && !visited.has(cursorId) && Object.hasOwn(nodes, cursorId)) {
    visited.add(cursorId);
    const node: TrainingNode | undefined = nodes[cursorId];
    if (!node) break;
    branchNodes.push(node);
    cursorId = node.children[0];
  }
  let leafEval: string | null = null;
  for (let i = branchNodes.length - 1; i >= 0; i--) {
    const ev = branchNodes[i]!.declaredEval;
    if (ev !== null) {
      leafEval = ev;
      break;
    }
  }
  return { branchNodes, leafEval };
}

function computeWindowRange(
  total: number,
  activeIndex: number,
  manualOffset: number | null,
): { readonly start: number; readonly end: number } {
  if (total <= WINDOW_SIZE) {
    return { start: 0, end: total };
  }
  const maxStart = total - WINDOW_SIZE;
  if (manualOffset !== null) {
    const start = Math.max(0, Math.min(manualOffset, maxStart));
    return { start, end: start + WINDOW_SIZE };
  }
  const anchor = activeIndex >= 0 ? activeIndex : total - 1;
  const half = Math.floor(WINDOW_SIZE / 2);
  const start = Math.max(0, Math.min(anchor - half, maxStart));
  return { start, end: start + WINDOW_SIZE };
}

export function TreeNavigator({
  state,
  disabled = false,
  maskNotation = false,
  sanByNodeId,
  onSwitch,
  onForkAt,
  onPrune,
  onMarkCandidate,
  onCommitCandidate,
}: TreeNavigatorProps) {
  const [confirmPruneNodeId, setConfirmPruneNodeId] = useState<string | null>(
    null,
  );
  const [manualWindowStart, setManualWindowStart] = useState<number | null>(
    null,
  );
  const [microscope, setMicroscope] = useState(false);
  const confirmButtonRef = useRef<HTMLButtonElement | null>(null);

  const displayMove = (node: TrainingNode): string => {
    if (maskNotation) return "•••";
    return sanByNodeId?.[node.nodeId] ?? node.move ?? "";
  };

  const lineNodes = useMemo(() => getTreeLineNodes(state), [state]);
  const moveNodes = useMemo(
    () =>
      lineNodes.filter(
        (node): node is TrainingNode & { readonly move: string } =>
          node.nodeId !== "root" && node.move !== null,
      ),
    [lineNodes],
  );

  const currentNode = Object.hasOwn(state.nodes, state.currentId)
    ? state.nodes[state.currentId]
    : undefined;

  const activeMoveIndex = useMemo(
    () => moveNodes.findIndex((node) => node.nodeId === state.currentId),
    [moveNodes, state.currentId],
  );

  useEffect(() => {
    setManualWindowStart(null);
  }, [state.currentId, moveNodes.length]);

  useEffect(() => {
    if (
      confirmPruneNodeId !== null &&
      !Object.hasOwn(state.nodes, confirmPruneNodeId)
    ) {
      setConfirmPruneNodeId(null);
    }
  }, [confirmPruneNodeId, state.nodes]);

  useEffect(() => {
    if (confirmPruneNodeId !== null) {
      confirmButtonRef.current?.focus();
    }
  }, [confirmPruneNodeId]);

  const { start, end } = useMemo(
    () =>
      computeWindowRange(moveNodes.length, activeMoveIndex, manualWindowStart),
    [moveNodes.length, activeMoveIndex, manualWindowStart],
  );
  const visibleNodes = useMemo(
    () => moveNodes.slice(start, end),
    [moveNodes, start, end],
  );

  const candidateNodes = useMemo(() => {
    const items: TrainingNode[] = [];
    for (const id of state.candidateIds) {
      const node = Object.hasOwn(state.nodes, id) ? state.nodes[id] : undefined;
      if (node) items.push(node);
    }
    return items;
  }, [state.candidateIds, state.nodes]);

  const currentSiblingInfo = useMemo(
    () => getSiblingInfo(state, state.currentId),
    [state],
  );

  const forwardTargetId = useMemo(() => {
    if (!currentNode || currentNode.children.length === 0) return null;
    const nextInLine =
      activeMoveIndex >= 0
        ? moveNodes[activeMoveIndex + 1]?.nodeId
        : moveNodes[0]?.nodeId;
    if (nextInLine && currentNode.children.includes(nextInLine)) {
      return nextInLine;
    }
    return currentNode.children[0] ?? null;
  }, [activeMoveIndex, currentNode, moveNodes]);

  const stepBack = () => {
    if (!currentNode || currentNode.parentId === null) return;
    onSwitch(currentNode.parentId);
  };

  const stepForward = () => {
    if (forwardTargetId) {
      onSwitch(forwardTargetId);
    }
  };

  const switchSibling = (delta: -1 | 1) => {
    if (!currentSiblingInfo || currentSiblingInfo.siblings.length <= 1) return;
    const count = currentSiblingInfo.siblings.length;
    const nextIdx = (currentSiblingInfo.index + delta + count) % count;
    const target = currentSiblingInfo.siblings[nextIdx];
    if (target) {
      onSwitch(target.nodeId);
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const targetTag = (event.target as HTMLElement | null)?.tagName;
    if (
      targetTag === "INPUT" ||
      targetTag === "TEXTAREA" ||
      targetTag === "SELECT"
    ) {
      return;
    }

    if (event.key === "Escape" && confirmPruneNodeId !== null) {
      event.preventDefault();
      event.stopPropagation();
      setConfirmPruneNodeId(null);
      return;
    }

    if (disabled) return;

    if (event.altKey && !event.ctrlKey && !event.metaKey) {
      if (event.key === "ArrowLeft") {
        if (currentSiblingInfo && currentSiblingInfo.siblings.length > 1) {
          event.preventDefault();
          switchSibling(-1);
        }
        return;
      }
      if (event.key === "ArrowRight") {
        if (currentSiblingInfo && currentSiblingInfo.siblings.length > 1) {
          event.preventDefault();
          switchSibling(1);
        }
        return;
      }
    }

    if (event.key === "ArrowLeft") {
      event.preventDefault();
      stepBack();
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      stepForward();
    } else if (event.key === "ArrowUp") {
      if (currentSiblingInfo && currentSiblingInfo.siblings.length > 1) {
        event.preventDefault();
        switchSibling(-1);
      }
    } else if (event.key === "ArrowDown") {
      if (currentSiblingInfo && currentSiblingInfo.siblings.length > 1) {
        event.preventDefault();
        switchSibling(1);
      }
    } else if (
      event.key === "Tab" &&
      !event.altKey &&
      event.target === event.currentTarget &&
      currentSiblingInfo &&
      currentSiblingInfo.siblings.length > 1
    ) {
      event.preventDefault();
      switchSibling(event.shiftKey ? -1 : 1);
    }
  };

  const pendingPruneNode =
    confirmPruneNodeId !== null &&
    Object.hasOwn(state.nodes, confirmPruneNodeId)
      ? state.nodes[confirmPruneNodeId]
      : undefined;
  const pendingPruneLabel = pendingPruneNode
    ? displayMove(pendingPruneNode) || "branch"
    : "branch";

  const nodeCount = Object.keys(state.nodes).length;

  return (
    <section
      className="tree-nav-card"
      aria-label="Analysis tree navigator"
      tabIndex={0}
      data-testid="tree-navigator"
      onKeyDown={handleKeyDown}
    >
      <div className="tree-nav-header">
        <div className="tree-nav-title-group">
          <h2>Analysis tree</h2>
          <span className="tree-nav-meta" data-testid="tree-node-count">
            {nodeCount - 1} {nodeCount - 1 === 1 ? "move" : "moves"} ·{" "}
            {candidateNodes.length}{" "}
            {candidateNodes.length === 1 ? "candidate" : "candidates"}
          </span>
        </div>

        <div className="tree-nav-controls">
          <button
            type="button"
            className="control-btn"
            disabled={disabled || state.currentId === "root"}
            onClick={stepBack}
            data-testid="tree-step-back"
          >
            Back
          </button>
          <button
            type="button"
            className="control-btn"
            disabled={disabled || forwardTargetId === null}
            onClick={stepForward}
            data-testid="tree-step-forward"
          >
            Forward
          </button>
          <button
            type="button"
            className="control-btn"
            disabled={
              disabled ||
              !currentSiblingInfo ||
              currentSiblingInfo.siblings.length <= 1
            }
            onClick={() => switchSibling(-1)}
            data-testid="tree-prev-sibling"
          >
            Prev branch
          </button>
          <button
            type="button"
            className="control-btn"
            disabled={
              disabled ||
              !currentSiblingInfo ||
              currentSiblingInfo.siblings.length <= 1
            }
            onClick={() => switchSibling(1)}
            data-testid="tree-next-sibling"
          >
            Next branch
          </button>
          <button
            type="button"
            className="control-btn"
            disabled={disabled || state.currentId === "root"}
            onClick={() => onForkAt("root")}
            data-testid="tree-fork-root"
          >
            New candidate
          </button>
          <button
            type="button"
            className="control-btn"
            aria-pressed={microscope}
            onClick={() => setMicroscope((prev) => !prev)}
            data-testid="tree-microscope-toggle"
          >
            Microscope
          </button>
        </div>
      </div>

      {candidateNodes.length > 0 ? (
        <div className="tree-candidates-bar" data-testid="tree-candidates">
          <span className="tree-candidates-label">Candidates</span>
          <div className="tree-candidates-list">
            {candidateNodes.map((candidate, idx) => {
              const inCurrentLine = state.lineIds.includes(candidate.nodeId);
              const isCommitted = state.committedNodeId === candidate.nodeId;
              const folded = microscope && !inCurrentLine;
              const { branchNodes, leafEval } = summarizeCandidateBranch(
                state.nodes,
                candidate.nodeId,
              );
              const badgeEval = leafEval ?? candidate.declaredEval;
              const cardClass = [
                "tree-candidate-card",
                "tree-candidate-pill",
                inCurrentLine ? "active" : null,
                isCommitted ? "committed" : null,
                folded ? "is-folded" : null,
              ]
                .filter(Boolean)
                .join(" ");
              return (
                <div
                  key={candidate.nodeId}
                  className={cardClass}
                  data-testid={`tree-candidate-${candidate.nodeId}`}
                >
                  <div className="tree-candidate-card-row">
                    <button
                      type="button"
                      className="tree-candidate-switch"
                      disabled={disabled}
                      aria-pressed={inCurrentLine}
                      onClick={() => onSwitch(candidate.nodeId)}
                    >
                      <span>1.{displayMove(candidate)}</span>
                      <span className="tree-sibling-badge">
                        {idx + 1}/{candidateNodes.length}
                      </span>
                      {badgeEval ? (
                        <span className="tree-eval-badge">{badgeEval}</span>
                      ) : null}
                    </button>
                    <button
                      type="button"
                      className="tree-candidate-commit-btn"
                      disabled={disabled}
                      aria-pressed={isCommitted}
                      data-testid={`tree-commit-candidate-${candidate.nodeId}`}
                      onClick={() => {
                        onMarkCandidate(candidate.nodeId);
                        onCommitCandidate(
                          isCommitted ? null : candidate.nodeId,
                        );
                      }}
                    >
                      {isCommitted ? "Committed" : "Play this"}
                    </button>
                  </div>
                  {!folded && branchNodes.length > 1 ? (
                    <div className="tree-candidate-preview">
                      {branchNodes
                        .slice(0, 6)
                        .map((n) => `${n.ply}.${displayMove(n)}`)
                        .join(" ")}
                      {branchNodes.length > 6 ? " …" : ""}
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>
        </div>
      ) : null}

      {confirmPruneNodeId !== null && pendingPruneNode ? (
        <div
          className="tree-prune-confirm"
          role="alertdialog"
          aria-label={`Confirm pruning ${pendingPruneLabel}`}
          data-testid="tree-prune-confirm"
        >
          <span>
            Prune branch from ply {pendingPruneNode.ply} (
            <code>{displayMove(pendingPruneNode)}</code>)?
          </span>
          <div className="tree-prune-confirm-actions">
            <button
              ref={confirmButtonRef}
              type="button"
              className="control-btn tree-prune-danger"
              disabled={disabled}
              data-testid="tree-prune-confirm-btn"
              onClick={() => {
                const targetId = confirmPruneNodeId;
                setConfirmPruneNodeId(null);
                onPrune(targetId);
              }}
            >
              Confirm prune
            </button>
            <button
              type="button"
              className="control-btn"
              data-testid="tree-prune-cancel-btn"
              onClick={() => setConfirmPruneNodeId(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}

      {moveNodes.length === 0 ? (
        <p className="capture-empty" data-testid="tree-empty">
          No moves entered yet. Enter a move on the board to begin a candidate
          line.
        </p>
      ) : (
        <>
          {moveNodes.length > WINDOW_SIZE ? (
            <div className="tree-window-bar" data-testid="tree-window-bar">
              <span>
                Showing plies {start + 1}–{end} of {moveNodes.length}
              </span>
              <div className="tree-window-actions">
                <button
                  type="button"
                  className="control-btn"
                  disabled={start === 0}
                  onClick={() =>
                    setManualWindowStart(Math.max(0, start - WINDOW_SIZE))
                  }
                  data-testid="tree-window-prev"
                >
                  Earlier
                </button>
                <button
                  type="button"
                  className="control-btn"
                  disabled={end >= moveNodes.length}
                  onClick={() =>
                    setManualWindowStart(
                      Math.min(
                        moveNodes.length - WINDOW_SIZE,
                        start + WINDOW_SIZE,
                      ),
                    )
                  }
                  data-testid="tree-window-next"
                >
                  Later
                </button>
              </div>
            </div>
          ) : null}

          <ol className="tree-line-list" data-testid="tree-line-list">
            {visibleNodes.map((node) => {
              const isCurrent = node.nodeId === state.currentId;
              const isCommitted = node.nodeId === state.committedNodeId;
              const siblingInfo = getSiblingInfo(state, node.nodeId);
              const siblingBadge =
                siblingInfo && siblingInfo.siblings.length > 1
                  ? `${siblingInfo.index + 1}/${siblingInfo.siblings.length}`
                  : null;
              return (
                <li
                  key={node.nodeId}
                  className={`tree-line-node${isCurrent ? " active" : ""}${isCommitted ? " committed" : ""}`}
                  data-node-id={node.nodeId}
                  data-ply={node.ply}
                  {...(maskNotation ? {} : { "data-move-uci": node.move })}
                >
                  <button
                    type="button"
                    className="tree-node-select"
                    disabled={disabled}
                    {...(isCurrent ? { "aria-current": "step" as const } : {})}
                    data-testid={`tree-node-select-${node.nodeId}`}
                    onClick={() => onSwitch(node.nodeId)}
                  >
                    <span className="capture-line-ply">{node.ply}.</span>
                    <span className="capture-line-move">
                      {displayMove(node)}
                    </span>
                    {siblingBadge ? (
                      <span
                        className="tree-sibling-badge"
                        data-testid={`tree-sibling-badge-${node.nodeId}`}
                      >
                        {siblingBadge}
                      </span>
                    ) : null}
                    {node.declaredEval ? (
                      <span
                        className="tree-eval-badge"
                        data-testid={`tree-node-eval-${node.nodeId}`}
                      >
                        {node.declaredEval}
                      </span>
                    ) : null}
                  </button>

                  <div className="tree-node-actions">
                    <button
                      type="button"
                      className="tree-node-action-btn"
                      disabled={disabled}
                      title={`Fork from ply ${node.ply}`}
                      data-testid={`tree-node-fork-${node.nodeId}`}
                      onClick={() => onForkAt(node.nodeId)}
                    >
                      Fork
                    </button>
                    {node.ply === 1 ? (
                      <button
                        type="button"
                        className="tree-node-action-btn"
                        disabled={disabled}
                        data-testid={`tree-node-commit-${node.nodeId}`}
                        onClick={() => {
                          onMarkCandidate(node.nodeId);
                          onCommitCandidate(isCommitted ? null : node.nodeId);
                        }}
                      >
                        {isCommitted ? "Committed" : "Commit"}
                      </button>
                    ) : null}
                    <button
                      type="button"
                      className="tree-node-action-btn tree-node-prune-btn"
                      disabled={disabled}
                      data-testid={`tree-node-prune-${node.nodeId}`}
                      onClick={() => setConfirmPruneNodeId(node.nodeId)}
                    >
                      Prune
                    </button>
                  </div>
                </li>
              );
            })}
          </ol>
        </>
      )}
    </section>
  );
}
