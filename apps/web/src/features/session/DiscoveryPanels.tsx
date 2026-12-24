import type {
  BlindCheckView,
  PinpointView,
  SelfCheckView,
  SparringView,
} from "@chess2gm/contracts";
import { useEffect, useRef, useState } from "react";
import { Button } from "../../components/Button";
import { formatLineSan } from "../../lib/domainClient";
import { HoldToRevealButton } from "../review/HoldToRevealButton";

function HintLadderPips({ activeRung }: { activeRung: 0 | 1 | 2 | 3 | 4 }) {
  const labels = [
    "Self-check",
    "Pinpoint",
    "Key squares",
    "Test idea",
    "Solution",
  ];
  return (
    <div
      className="wb-pips"
      aria-label={`Review step ${activeRung} of 4: ${labels[activeRung] ?? ""}`}
    >
      {[1, 2, 3, 4].map((rung) => (
        <span
          key={rung}
          className={rung <= activeRung ? "wb-pip is-on" : "wb-pip"}
          aria-hidden="true"
        >
          {rung <= activeRung ? "●" : "○"}
        </span>
      ))}
    </div>
  );
}

export function BlindCheckPanel({
  view,
  committedLabel,
  lineSummary,
  busy,
  onConfirm,
  onRevise,
  onGiveUp,
  onLeave,
}: {
  view: BlindCheckView;
  committedLabel: string | null;
  lineSummary: string | null;
  busy: boolean;
  onConfirm: () => void;
  onRevise: () => void;
  onGiveUp: () => void;
  onLeave: () => void;
}) {
  return (
    <div className="sb-coachcard" data-stage="BLIND_CHECK">
      <div className="voice">Attempt 1 is saved</div>
      <h2 className="sb-h3">One last look</h2>

      {committedLabel ? (
        <div className="wb-summary-quote">
          <p className="wb-quote-k">Your move</p>
          <p className="wb-quote-v">{committedLabel}</p>
          {lineSummary ? <p className="wb-quote-line">{lineSummary}</p> : null}
        </div>
      ) : null}

      <div className="row-actions">
        {view.actions.includes("CONFIRM") ? (
          <Button
            variant="primary"
            size="sm"
            disabled={busy}
            onClick={onConfirm}
          >
            Confirm and see feedback
          </Button>
        ) : null}
        {view.actions.includes("REVISE") ? (
          <Button size="sm" disabled={busy} onClick={onRevise}>
            Revise as Attempt 2
          </Button>
        ) : null}
        {view.actions.includes("GIVE_UP") ? (
          <HoldToRevealButton
            label="Hold to reveal solution"
            disabled={busy}
            onTrigger={onGiveUp}
            testId="blind-check-give-up"
          />
        ) : null}
        {view.actions.includes("LEAVE") ? (
          <Button variant="quiet" size="sm" disabled={busy} onClick={onLeave}>
            Pause
          </Button>
        ) : null}
      </div>
    </div>
  );
}

export function SelfCheckPanel({
  view,
  busy,
  onStartRevision,
  onRequestHelp,
  onGiveUp,
  onLeave,
}: {
  view: SelfCheckView;
  busy: boolean;
  onStartRevision: () => void;
  onRequestHelp: () => void;
  onGiveUp: () => void;
  onLeave: () => void;
}) {
  const isSecondPrompt = view.prompt === "TRY_AGAIN_OR_REQUEST_HELP";

  return (
    <div className="sb-coachcard" data-stage="SELF_CHECK">
      <HintLadderPips activeRung={0} />
      <h2 className="sb-h3">
        {isSecondPrompt
          ? "It still needs another look"
          : "Your analysis needs another look"}
      </h2>

      <ul className="wb-checklist">
        <li>Forcing moves for both sides</li>
        <li>Loose pieces and the back rank</li>
        <li>A first move you passed over</li>
      </ul>

      <div className="row-actions">
        {view.actions.includes("EDIT") || view.actions.includes("RETRY") ? (
          <Button
            variant="primary"
            size="sm"
            disabled={busy}
            onClick={onStartRevision}
          >
            Edit and try again
          </Button>
        ) : null}
        {view.actions.includes("REQUEST_HELP") ? (
          <HoldToRevealButton
            label="Hold to see where"
            disabled={busy}
            hotkeyHold
            onTrigger={onRequestHelp}
            testId="self-check-request-help"
          />
        ) : null}
        {view.actions.includes("GIVE_UP") ? (
          <HoldToRevealButton
            label="Hold to reveal solution"
            disabled={busy}
            onTrigger={onGiveUp}
            testId="self-check-give-up"
          />
        ) : null}
        {view.actions.includes("LEAVE") ? (
          <Button variant="quiet" size="sm" disabled={busy} onClick={onLeave}>
            Save and exit
          </Button>
        ) : null}
      </div>
    </div>
  );
}

export function PinpointPanel({
  view,
  seeingBoard,
  busy,
  onToggleSeeBoard,
  onAcknowledge,
  onStartRevision,
  onRequestStrongerHint,
  onStartSparring,
  onGiveUp,
}: {
  view: PinpointView;
  seeingBoard: boolean;
  busy: boolean;
  onToggleSeeBoard: () => void;
  onAcknowledge: (eventId: string) => void | Promise<void>;
  onStartRevision: () => void;
  onRequestStrongerHint: () => void;
  onStartSparring?: (() => void) | undefined;
  onGiveUp: () => void;
}) {
  const ackedRef = useRef<string | null>(null);

  useEffect(() => {
    if (ackedRef.current === view.assistanceEventId) return;
    ackedRef.current = view.assistanceEventId;
    Promise.resolve(onAcknowledge(view.assistanceEventId)).catch(() => {
      if (ackedRef.current === view.assistanceEventId) {
        ackedRef.current = null;
      }
    });
  }, [view.assistanceEventId, onAcknowledge]);

  const hasGeometric =
    view.assistanceTier === "GEOMETRIC_HINT" &&
    view.highlightSquares.length > 0;

  return (
    <div className="sb-coachcard" data-stage="PINPOINT">
      <div className="voice">
        {hasGeometric
          ? "Second hint: the key squares"
          : "First hint: where to look"}
      </div>
      <HintLadderPips activeRung={hasGeometric ? 2 : 1} />
      <h2 className="sb-h3">{view.question}</h2>
      <p className="sb-small">
        {hasGeometric
          ? `Watch ${view.highlightSquares.join(" and ")}.`
          : "This is the position where your line and the checked line part."}
      </p>

      <div className="row-actions">
        <Button
          variant="coach"
          size="sm"
          disabled={busy}
          onClick={onToggleSeeBoard}
        >
          {seeingBoard ? "Back to the position" : "Show that position"}
        </Button>
        <Button size="sm" disabled={busy} onClick={onStartRevision}>
          Edit my line
        </Button>
        {onStartSparring ? (
          <Button
            variant="coach"
            size="sm"
            disabled={busy}
            onClick={onStartSparring}
          >
            Test my idea
          </Button>
        ) : null}
        {view.assistanceTier === "PINPOINT" ? (
          <HoldToRevealButton
            label="Hold for key squares"
            disabled={busy}
            hotkeyHold
            onTrigger={onRequestStrongerHint}
            testId="pinpoint-stronger-hint"
          />
        ) : null}
        <HoldToRevealButton
          label="Hold to reveal solution"
          disabled={busy}
          onTrigger={onGiveUp}
          testId="pinpoint-give-up"
        />
      </div>
    </div>
  );
}

export function SparringPanel({
  view,
  stagedMoves,
  feedback,
  busy,
  onUndoMove,
  onClearMoves,
  onSubmitAttempt,
  onRequestHint,
  onGiveUp,
  onLeave,
}: {
  view: SparringView;
  stagedMoves: string[];
  feedback: string | null;
  busy: boolean;
  onUndoMove: () => void;
  onClearMoves: () => void;
  onSubmitAttempt: () => void;
  onRequestHint: () => void;
  onGiveUp: () => void;
  onLeave?: (() => void) | undefined;
}) {
  const [stagedSans, setStagedSans] = useState<string[]>([]);

  useEffect(() => {
    let active = true;
    if (stagedMoves.length === 0) {
      setStagedSans([]);
      return;
    }
    formatLineSan(view.currentFen, stagedMoves)
      .then((sans) => {
        if (active) setStagedSans(sans);
      })
      .catch(() => {
        if (active) setStagedSans(stagedMoves);
      });
    return () => {
      active = false;
    };
  }, [view.currentFen, stagedMoves]);

  const moveDisplay =
    stagedSans.length === stagedMoves.length ? stagedSans : stagedMoves;

  return (
    <div className="sb-coachcard" data-stage="SPARRING">
      <div className="voice">Third hint: test your idea</div>
      <HintLadderPips activeRung={3} />
      <h2 className="sb-h3">{view.question}</h2>
      <p>
        Play your answer on the board, then check it against the best reply.
      </p>

      <div className="wb-sparring-moves">
        <span className="wb-quote-k">Moves entered</span>
        <p className="wb-sparring-line">
          {moveDisplay.length > 0
            ? moveDisplay.join("  ")
            : "Move a piece on the board to begin."}
        </p>
      </div>

      {feedback ? (
        <p className="wb-feedback-note" role="status">
          {feedback}
        </p>
      ) : null}

      <div className="row-actions">
        <Button
          variant="primary"
          size="sm"
          disabled={busy || stagedMoves.length === 0}
          onClick={onSubmitAttempt}
        >
          Check my answer
        </Button>
        {stagedMoves.length > 0 ? (
          <>
            <Button size="sm" disabled={busy} onClick={onUndoMove}>
              Undo move
            </Button>
            <Button size="sm" disabled={busy} onClick={onClearMoves}>
              Clear
            </Button>
          </>
        ) : null}
        {view.actions.includes("REQUEST_HINT") ? (
          <HoldToRevealButton
            label="Hold for stronger hint"
            disabled={busy}
            hotkeyHold
            onTrigger={onRequestHint}
            testId="sparring-request-hint"
          />
        ) : null}
        {view.actions.includes("GIVE_UP") ? (
          <HoldToRevealButton
            label="Hold to reveal solution"
            disabled={busy}
            onTrigger={onGiveUp}
            testId="sparring-give-up"
          />
        ) : null}
        {view.actions.includes("LEAVE") && onLeave ? (
          <Button variant="quiet" size="sm" disabled={busy} onClick={onLeave}>
            Return
          </Button>
        ) : null}
      </div>
    </div>
  );
}
