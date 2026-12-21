import { useEffect, useRef } from "react";
import type { PinpointView, TrainingNode } from "@chess2gm/contracts";
import { HintLadder } from "./HintLadder";

export interface PinpointPanelProps {
  readonly view: PinpointView & { readonly stage: "PINPOINT" };
  readonly lineNodes?: readonly TrainingNode[];
  readonly sanByNodeId?: Readonly<Record<string, string>>;
  readonly maskNotation?: boolean;
  readonly busy?: boolean;
  readonly errorMessage?: string | null;
  readonly onAcknowledgeHelp: (eventId: string) => void;
  readonly onRequestGeometric: () => void;
  readonly onStartSparring: () => void;
  readonly onEditTree: () => void;
  readonly onGiveUp: () => void;
}

export function PinpointPanel({
  view,
  lineNodes = [],
  sanByNodeId = {},
  maskNotation = false,
  busy = false,
  errorMessage = null,
  onAcknowledgeHelp,
  onRequestGeometric,
  onStartSparring,
  onEditTree,
  onGiveUp,
}: PinpointPanelProps) {
  const ackedIdsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    if (ackedIdsRef.current.has(view.assistanceEventId)) {
      return;
    }
    ackedIdsRef.current.add(view.assistanceEventId);
    onAcknowledgeHelp(view.assistanceEventId);
  }, [onAcknowledgeHelp, view.assistanceEventId]);

  const moveNodes = lineNodes.filter(
    (node): node is TrainingNode & { readonly move: string } =>
      node.nodeId !== "root" && node.move !== null,
  );
  const hasMatchingMoveNode = moveNodes.some(
    (node) => node.nodeId === view.breakdownNodeId,
  );
  const isGeometric = view.assistanceTier === "GEOMETRIC_HINT";

  return (
    <section
      className="review-card"
      aria-label="Pinpoint divergence"
      data-testid="review-pinpoint"
      data-tier={view.assistanceTier}
    >
      <div className="review-card-header">
        <h2>{isGeometric ? "Geometric nudge" : "Pinpoint divergence"}</h2>
        <span className="review-stage-badge">
          {isGeometric ? "Pip 2" : "Pip 1"}
        </span>
      </div>

      <p className="review-question" data-testid="pinpoint-question">
        {view.question}
      </p>

      {isGeometric && view.highlightSquares.length > 0 ? (
        <div
          className="pinpoint-squares"
          data-testid="pinpoint-highlight-squares"
        >
          <span>Focus squares:</span>
          {view.highlightSquares.map((sq) => (
            <code key={sq} className="pinpoint-square-chip">
              {sq}
            </code>
          ))}
        </div>
      ) : null}

      {moveNodes.length > 0 ? (
        <ol className="pinpoint-line" data-testid="pinpoint-line">
          {moveNodes.map((node) => {
            const isDivergence = node.nodeId === view.breakdownNodeId;
            const moveText = maskNotation
              ? "•••"
              : (sanByNodeId[node.nodeId] ?? node.move);
            return (
              <li
                key={node.nodeId}
                className={`pinpoint-move-chip${isDivergence ? " is-divergence-ply" : ""}`}
                data-node-id={node.nodeId}
                {...(isDivergence ? { "data-divergence-ply": "true" } : {})}
              >
                <span className="capture-line-ply">{node.ply}.</span>
                <span>{moveText}</span>
              </li>
            );
          })}
        </ol>
      ) : null}

      {!hasMatchingMoveNode ? (
        <div
          className="pinpoint-move-chip is-divergence-ply"
          data-divergence-ply="true"
        >
          Divergence target: <code>{view.breakdownNodeId}</code>
        </div>
      ) : null}

      <div className="review-actions-row">
        <button
          type="button"
          className="control-btn"
          disabled={busy}
          data-testid="pinpoint-edit"
          onClick={onEditTree}
        >
          Edit tree
        </button>
      </div>

      <HintLadder
        activeRung={isGeometric ? 2 : 1}
        busy={busy}
        errorMessage={errorMessage}
        canGeometric={!isGeometric}
        canSparring={true}
        canGiveUp={true}
        onRequestGeometric={onRequestGeometric}
        onStartSparring={onStartSparring}
        onConfirmGiveUp={onGiveUp}
      />
    </section>
  );
}
