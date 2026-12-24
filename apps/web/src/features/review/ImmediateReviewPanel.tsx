import type { ImmediateReviewView } from "@chess2gm/contracts";

export interface ImmediateReviewPanelProps {
  readonly view: ImmediateReviewView;
}

export function ImmediateReviewPanel({ view }: ImmediateReviewPanelProps) {
  return (
    <section
      className="review-card"
      aria-label="Immediate review"
      data-testid="immediate-review"
    >
      <div className="review-card-header">
        <h2>Immediate review</h2>
        <span className="review-stage-badge" data-testid="immediate-outcome">
          {view.resolutionOutcome}
        </span>
      </div>

      <div className="immediate-chips-row">
        <span
          className="immediate-level-chip"
          data-level={view.decision}
          data-testid="immediate-decision"
        >
          Decision: {view.decision}
        </span>
        {view.justification !== null ? (
          <span
            className="immediate-level-chip"
            data-level={view.justification}
            data-testid="immediate-justification"
          >
            Justification: {view.justification}
          </span>
        ) : null}
      </div>

      {view.acceptedMoves.length > 0 ? (
        <div className="immediate-meta-row">
          <span>Accepted moves:</span>
          {view.acceptedMoves.map((mv) => (
            <code key={mv} className="pinpoint-square-chip">
              {mv}
            </code>
          ))}
          {view.keyReply ? (
            <>
              <span>Key reply:</span>
              <code className="pinpoint-square-chip">{view.keyReply}</code>
            </>
          ) : null}
        </div>
      ) : null}

      <p className="review-neutral-copy" data-testid="immediate-explanation">
        {view.explanation}
      </p>

      {view.recallSoundness ? (
        <div className="receipt-strip-badge">
          Recall {view.recallSoundness.evaluatedMoveUci}:{" "}
          {view.recallSoundness.assessment}
          {view.recallSoundness.cpLoss !== null
            ? ` (${view.recallSoundness.cpLoss} cp loss)`
            : ""}
        </div>
      ) : null}
    </section>
  );
}
