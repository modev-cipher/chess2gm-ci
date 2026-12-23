import type { ImmediateReviewView, ReceiptView } from "@chess2gm/contracts";
import { useEffect, useMemo, useState } from "react";
import { Button } from "../../components/Button";
import { CheckIcon } from "../../components/Icons";
import {
  formatLineSan,
  formatMoveSan,
  replayLine,
} from "../../lib/domainClient";
import { formatNotation, modeLabel } from "../../lib/format";
import type { NotationStyle } from "../capture/localStore";
import { formatUciCoord } from "../capture/treeState";
import {
  formatCausalTakeaway,
  formatElapsedSeconds,
} from "../review/review.state";
import {
  buildDivergenceDiffModel,
  computeReceiptImpact,
  deriveReceiptErrorClass,
  deriveReceiptSkills,
  formatSourceGameProvenance,
  type ReceiptTrack,
  type SourceGameMeta,
} from "./receiptModel";

function outcomeTitle(outcome: ReceiptView["resolution"]["outcome"]): string {
  switch (outcome) {
    case "INITIAL_SUCCESS":
      return "Solved on your first attempt";
    case "INITIAL_ASSISTED_SUCCESS":
      return "Solved with help";
    case "UNASSISTED_CORRECTION":
      return "You found the fix yourself";
    case "ASSISTED_CORRECTION":
      return "Fixed with a hint";
    case "GIVEN_UP":
      return "Solution reviewed";
    case "CLOSED_WITHOUT_CORRECTION":
      return "Saved for review";
    case "CLOSED_NOT_ASSESSED":
      return "Recorded";
    case "ABANDONED":
      return "Left early";
  }
}

export function ReceiptPanel({
  receipt,
  canPlayOut,
  kept,
  mastered = false,
  busy,
  replayPly,
  activeTrack = "CRITICAL",
  activeAltIndex = 0,
  elapsedMs = null,
  drill = null,
  notationStyle = "figurine",
  sourceGameMeta = null,
  onReplayPlyChange,
  onTrackChange,
  onPreviewFenChange,
  onKeep,
  onToggleMastered,
  onStartPlayOut,
  onTestMyIdea,
}: {
  receipt: ReceiptView;
  canPlayOut: boolean;
  kept: boolean;
  mastered?: boolean | undefined;
  busy: boolean;
  replayPly: number;
  activeTrack?: ReceiptTrack | undefined;
  activeAltIndex?: number | undefined;
  elapsedMs?: number | null | undefined;
  drill?: string | null | undefined;
  notationStyle?: NotationStyle | undefined;
  sourceGameMeta?: SourceGameMeta | null | undefined;
  onReplayPlyChange: (ply: number) => void;
  onTrackChange?:
    ((track: ReceiptTrack, altIndex?: number) => void) | undefined;
  onPreviewFenChange: (fen: string) => void;
  onKeep: () => void;
  onToggleMastered?: (() => void) | undefined;
  onStartPlayOut: () => void;
  onTestMyIdea?: (() => void) | undefined;
}) {
  const attemptLine = useMemo(
    () => receipt.playerLines[0] ?? [],
    [receipt.playerLines],
  );
  const criticalLine = useMemo(
    () => receipt.bestLine ?? [],
    [receipt.bestLine],
  );

  const [attemptSans, setAttemptSans] = useState<string[]>([]);
  const [criticalSans, setCriticalSans] = useState<string[]>([]);
  const [altSans, setAltSans] = useState<string[][]>([]);

  const [attemptFens, setAttemptFens] = useState<string[]>([receipt.rootFen]);
  const [criticalFens, setCriticalFens] = useState<string[]>([receipt.rootFen]);
  const [altFens, setAltFens] = useState<string[][]>([]);

  useEffect(() => {
    onReplayPlyChange(0);
  }, [receipt.runId, onReplayPlyChange]);

  useEffect(() => {
    let active = true;
    setAttemptFens([receipt.rootFen]);
    setCriticalFens([receipt.rootFen]);
    setAltFens([]);
    setAttemptSans([]);
    setCriticalSans([]);
    setAltSans([]);

    async function computeReplays() {
      try {
        const [
          attReplay,
          critReplay,
          attSanList,
          critSanList,
          altReplayList,
          altSanList,
        ] = await Promise.all([
          attemptLine.length > 0
            ? replayLine(receipt.rootFen, attemptLine).catch(() => ({
                legalFens: [receipt.rootFen],
              }))
            : Promise.resolve({ legalFens: [receipt.rootFen] }),
          criticalLine.length > 0
            ? replayLine(receipt.rootFen, criticalLine).catch(() => ({
                legalFens: [receipt.rootFen],
              }))
            : Promise.resolve({ legalFens: [receipt.rootFen] }),
          attemptLine.length > 0
            ? formatLineSan(receipt.rootFen, attemptLine).catch(() =>
                attemptLine.map(formatUciCoord),
              )
            : Promise.resolve([]),
          criticalLine.length > 0
            ? formatLineSan(receipt.rootFen, criticalLine).catch(() =>
                criticalLine.map(formatUciCoord),
              )
            : Promise.resolve([]),
          Promise.all(
            receipt.alternatives.map((alt) =>
              replayLine(receipt.rootFen, alt.moves)
                .then((r) => r.legalFens)
                .catch(() => [receipt.rootFen]),
            ),
          ),
          Promise.all(
            receipt.alternatives.map((alt) =>
              formatLineSan(receipt.rootFen, alt.moves).catch(() =>
                alt.moves.map(formatUciCoord),
              ),
            ),
          ),
        ]);
        if (!active) return;
        setAttemptFens(attReplay.legalFens);
        setCriticalFens(critReplay.legalFens);
        setAltFens(altReplayList);
        setAttemptSans(attSanList);
        setCriticalSans(critSanList);
        setAltSans(altSanList);
      } catch {
        if (!active) return;
        setAttemptFens([receipt.rootFen]);
        setCriticalFens([receipt.rootFen]);
        setAltFens([]);
        setAttemptSans(attemptLine.map(formatUciCoord));
        setCriticalSans(criticalLine.map(formatUciCoord));
        setAltSans(
          receipt.alternatives.map((a) => a.moves.map(formatUciCoord)),
        );
      }
    }

    void computeReplays();
    return () => {
      active = false;
    };
  }, [
    receipt.runId,
    receipt.rootFen,
    attemptLine,
    criticalLine,
    receipt.alternatives,
  ]);

  // Synchronize live preview FEN with whichever track + ply is active.
  useEffect(() => {
    if (replayPly <= 0) {
      onPreviewFenChange(receipt.rootFen);
      return;
    }
    const activeFens =
      activeTrack === "ATTEMPT"
        ? attemptFens
        : activeTrack === "ALT"
          ? (altFens[activeAltIndex] ?? [receipt.rootFen])
          : criticalFens;
    const safeIdx = Math.max(0, Math.min(replayPly, activeFens.length - 1));
    onPreviewFenChange(activeFens[safeIdx] ?? receipt.rootFen);
  }, [
    replayPly,
    activeTrack,
    activeAltIndex,
    attemptFens,
    criticalFens,
    altFens,
    receipt.rootFen,
    onPreviewFenChange,
  ]);

  const provenance = useMemo(
    () => formatSourceGameProvenance(receipt.sourceGame, sourceGameMeta),
    [receipt.sourceGame, sourceGameMeta],
  );
  const impact = useMemo(() => computeReceiptImpact(receipt), [receipt]);
  const errorClass = useMemo(() => deriveReceiptErrorClass(receipt), [receipt]);
  const takeaway = useMemo(() => formatCausalTakeaway(receipt), [receipt]);
  const skills = useMemo(
    () => deriveReceiptSkills(receipt, drill),
    [receipt, drill],
  );
  const diffModel = useMemo(
    () =>
      buildDivergenceDiffModel({
        rootFen: receipt.rootFen,
        attemptLine,
        criticalLine,
        hasInitialFault: Boolean(receipt.initialAudit?.faults.length),
      }),
    [
      receipt.rootFen,
      attemptLine,
      criticalLine,
      receipt.initialAudit?.faults.length,
    ],
  );

  const selectScrub = (track: ReceiptTrack, ply: number, altIdx?: number) => {
    onTrackChange?.(track, altIdx);
    onReplayPlyChange(ply);
  };

  const formatMove = (san: string | undefined, uci: string) =>
    san ? formatNotation(san, notationStyle) : formatUciCoord(uci);

  const isSound = errorClass === "Sound Calculation";
  const comparisonTitle = isSound
    ? "Your line held up"
    : (diffModel.divergenceCallout ?? "Your line and the checked line");

  return (
    <div
      className="sb-receipt"
      data-stage="RECEIPT"
      data-testid="analysis-receipt"
    >
      {/* Post-Resolution Personal-Game Provenance Strip (strictly post-commit only) */}
      {provenance ? (
        <div className="rcpt-provenance" data-testid="receipt-provenance">
          <span>{provenance}</span>
        </div>
      ) : null}

      {/* Band 1: Precision & Impact Header */}
      <section
        className="rcpt-band rcpt-band-impact"
        aria-label="Precision and impact"
        data-testid="receipt-band-impact"
      >
        <p
          className={`rcpt-verdict is-${impact.outcomeTone}`}
          data-outcome={receipt.resolution.outcome}
          data-testid="receipt-outcome-chip"
        >
          {outcomeTitle(receipt.resolution.outcome)}
        </p>
        <dl className="rcpt-metrics">
          <div className="rcpt-metric">
            <dt>Your chances</dt>
            <dd data-testid="receipt-win-prob">
              {impact.winPct !== null
                ? `${impact.winPct.toFixed(0)}%`
                : "Not assessed"}
              {impact.winDeltaPp !== null && impact.winDeltaPp !== 0 ? (
                <span
                  className={
                    impact.winDeltaPp > 0
                      ? "rcpt-delta is-up"
                      : "rcpt-delta is-down"
                  }
                >
                  {" "}
                  {impact.winDeltaPp > 0 ? "+" : "−"}
                  {Math.abs(impact.winDeltaPp).toFixed(0)} points
                </span>
              ) : null}
            </dd>
          </div>
          {impact.cleanDepth !== null ? (
            <div className="rcpt-metric">
              <dt>Sound for</dt>
              <dd data-testid="receipt-clean-depth">
                {impact.cleanDepth}{" "}
                {impact.cleanDepth === 1 ? "half-move" : "half-moves"}
              </dd>
            </div>
          ) : null}
          {elapsedMs !== null ? (
            <div className="rcpt-metric">
              <dt>Think time</dt>
              <dd data-testid="receipt-elapsed-time">
                {formatElapsedSeconds(elapsedMs)}
              </dd>
            </div>
          ) : null}
          <div className="rcpt-metric">
            <dt>Mode</dt>
            <dd>{modeLabel(receipt.mode)}</dd>
          </div>
        </dl>
      </section>

      {/* Band 2: Synchronized Two-Track Divergence Diff */}
      <section
        className="rcpt-band rcpt-band-diff"
        aria-label="Synchronized line comparison"
        data-testid="receipt-band-diff"
      >
        <div className="rcpt-diff-head">
          <h3 className="rcpt-band-label" data-testid="divergence-callout">
            {comparisonTitle}
          </h3>
          {replayPly > 0 ? (
            <button
              type="button"
              className="rcpt-root-pill"
              data-testid="receipt-return-root"
              onClick={() => onReplayPlyChange(0)}
            >
              <span>Back to the position</span>
              <kbd className="ui-kbd" aria-hidden="true">
                Esc
              </kbd>
            </button>
          ) : null}
        </div>

        {diffModel.maxPlies > 0 ? (
          <div className="rcpt-tracks">
            {/* Track 1: Your Attempt 1 */}
            <div
              className={
                activeTrack === "ATTEMPT" && replayPly > 0
                  ? "rcpt-track is-scrubbing"
                  : "rcpt-track"
              }
              data-testid="receipt-track-attempt"
            >
              <span className="rcpt-track-label is-mine">You saw</span>
              {attemptLine.length === 0 ? (
                <span className="rcpt-track-empty">No moves recorded</span>
              ) : (
                <div className="rcpt-track-moves" role="list">
                  {diffModel.cells.map((cell) => {
                    if (!cell.attemptUci) {
                      return cell.isDivergence ? (
                        <span
                          key={`att-gap-${cell.ply}`}
                          className="rcpt-ply-gap is-divergence"
                          data-divergence-ply="true"
                          title="Your calculation stopped before this move"
                        >
                          <span className="rcpt-ply-no sb-num">
                            {cell.movePrefix}
                          </span>
                          <span>—</span>
                        </span>
                      ) : null;
                    }
                    const isActive =
                      activeTrack === "ATTEMPT" && replayPly === cell.ply;
                    return (
                      <button
                        key={`att-${cell.ply}-${cell.attemptUci}`}
                        type="button"
                        role="listitem"
                        className={[
                          "rcpt-ply",
                          cell.isDivergence && !isSound ? "is-divergence" : "",
                          isActive ? "is-active" : "",
                        ]
                          .filter(Boolean)
                          .join(" ")}
                        aria-pressed={isActive}
                        data-divergence-ply={
                          cell.isDivergence ? "true" : undefined
                        }
                        data-testid={`receipt-attempt-ply-${cell.ply}`}
                        onClick={() => selectScrub("ATTEMPT", cell.ply)}
                      >
                        <span className="rcpt-ply-no sb-num">
                          {cell.movePrefix}
                        </span>
                        <span className="rcpt-ply-san">
                          {formatMove(
                            attemptSans[cell.ply - 1],
                            cell.attemptUci,
                          )}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Track 2: Verified Critical Line */}
            <div
              className={
                activeTrack === "CRITICAL" && replayPly > 0
                  ? "rcpt-track is-scrubbing"
                  : "rcpt-track"
              }
              data-testid="receipt-track-critical"
            >
              <span className="rcpt-track-label is-checked">Checked line</span>
              {criticalLine.length === 0 ? (
                <span className="rcpt-track-empty">Not available</span>
              ) : (
                <div className="rcpt-track-moves" role="list">
                  {diffModel.cells.map((cell) => {
                    if (!cell.criticalUci) return null;
                    const isActive =
                      activeTrack === "CRITICAL" && replayPly === cell.ply;
                    return (
                      <button
                        key={`crit-${cell.ply}-${cell.criticalUci}`}
                        type="button"
                        role="listitem"
                        className={[
                          "rcpt-ply",
                          cell.isDivergence && !isSound ? "is-divergence" : "",
                          isActive ? "is-active" : "",
                        ]
                          .filter(Boolean)
                          .join(" ")}
                        aria-pressed={isActive}
                        data-divergence-ply={
                          cell.isDivergence ? "true" : undefined
                        }
                        data-testid={`receipt-critical-ply-${cell.ply}`}
                        onClick={() => selectScrub("CRITICAL", cell.ply)}
                      >
                        <span className="rcpt-ply-no sb-num">
                          {cell.movePrefix}
                        </span>
                        <span className="rcpt-ply-san">
                          {formatMove(
                            criticalSans[cell.ply - 1],
                            cell.criticalUci,
                          )}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        ) : (
          <p className="rcpt-track-empty">No move sequence available.</p>
        )}

        {receipt.alternatives.length > 0 ? (
          <div className="rcpt-alts">
            <span className="rcpt-track-label">Other moves that work</span>
            <div className="rcpt-alt-list">
              {receipt.alternatives.map((alt, altIdx) => (
                <div key={altIdx} className="rcpt-alt-item">
                  <div className="rcpt-track-moves">
                    {alt.moves.map((uci, moveIdx) => {
                      const ply = moveIdx + 1;
                      const isActive =
                        activeTrack === "ALT" &&
                        activeAltIndex === altIdx &&
                        replayPly === ply;
                      return (
                        <button
                          key={`alt-${altIdx}-${ply}-${uci}`}
                          type="button"
                          className={
                            isActive ? "rcpt-ply is-active" : "rcpt-ply"
                          }
                          aria-pressed={isActive}
                          onClick={() => selectScrub("ALT", ply, altIdx)}
                        >
                          <span className="rcpt-ply-san">
                            {formatMove(altSans[altIdx]?.[moveIdx], uci)}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                  {alt.label ? (
                    <span className="rcpt-alt-note">{alt.label}</span>
                  ) : null}
                </div>
              ))}
            </div>
          </div>
        ) : null}
      </section>

      {/* Band 3: Single Causal Takeaway */}
      <section
        className="rcpt-band rcpt-band-takeaway"
        aria-label="Causal takeaway"
        data-testid="receipt-band-takeaway"
      >
        <h3
          className={isSound ? "rcpt-error-pill is-sound" : "rcpt-error-pill"}
          data-testid="receipt-error-class"
        >
          {isSound ? "What went right" : errorClass}
        </h3>
        <p className="rcpt-takeaway-line">{takeaway.detail}</p>
      </section>

      {/* Band 4: Six-Skill & Motif Strip */}
      <section
        className="rcpt-band rcpt-band-skills"
        aria-label="Skills and motifs"
        data-testid="receipt-band-skills"
      >
        <div className="rcpt-skill-strip">
          {skills.tags.map((tag) => (
            <span key={tag} className="rcpt-skill-item">
              {tag}
            </span>
          ))}
          {skills.recurrenceText ? (
            <span className="rcpt-skill-item rcpt-recurrence">
              {skills.recurrenceText}
            </span>
          ) : null}
        </div>

        {receipt.gradeBreakdown && receipt.gradeBreakdown.length > 0 ? (
          <details className="rcpt-rubric">
            <summary>
              How each branch was graded ({receipt.gradeBreakdown.length})
            </summary>
            <ul className="wb-rubric-list">
              {receipt.gradeBreakdown.map((slot, idx) => (
                <li key={slot.slotId}>
                  Branch {idx + 1}:{" "}
                  {slot.status.toLowerCase().replaceAll("_", " ")}
                  {slot.limitation ? ` (${slot.limitation})` : ""}
                </li>
              ))}
            </ul>
          </details>
        ) : null}
      </section>

      {/* Band 5: Secondary Study Actions (paired with Next Position plunger in docked footer) */}
      <section
        className="rcpt-band rcpt-band-actions"
        aria-label="Follow-up actions"
        data-testid="receipt-band-actions"
      >
        <div className="rcpt-action-row">
          <Button
            size="sm"
            disabled={busy}
            data-testid={kept ? "receipt-mastered-btn" : "receipt-keep-btn"}
            onClick={() => {
              if (!kept) {
                onKeep();
              } else {
                onToggleMastered?.();
              }
            }}
          >
            {kept ? (
              mastered ? (
                <>
                  <span className="sb-i sb-i-15">
                    <CheckIcon />
                  </span>
                  Mastered
                </>
              ) : (
                <>
                  <span className="sb-i sb-i-15">
                    <CheckIcon />
                  </span>
                  Kept for review
                </>
              )
            ) : (
              "Keep for review"
            )}
          </Button>
          {canPlayOut ? (
            <Button
              size="sm"
              disabled={busy}
              data-testid="receipt-playout-btn"
              onClick={onStartPlayOut}
            >
              Play it out
            </Button>
          ) : null}
          {onTestMyIdea ? (
            <Button size="sm" disabled={busy} onClick={onTestMyIdea}>
              Test my idea
            </Button>
          ) : null}
        </div>
      </section>
    </div>
  );
}

function outcomeLevelLabel(level: ImmediateReviewView["decision"]): string {
  switch (level) {
    case "FULL":
      return "Full";
    case "PARTIAL":
      return "Partial";
    case "NOT_YET":
      return "Not yet";
    case "NOT_ASSESSED":
      return "Not assessed";
  }
}

function correctAnswerLabel(
  answer: NonNullable<ImmediateReviewView["correctAnswer"]>,
): string {
  switch (answer.type) {
    case "BAND":
      return answer.band === "WHITE_BETTER"
        ? "White is better"
        : answer.band === "BLACK_BETTER"
          ? "Black is better"
          : "Equal";
    case "SQUARE":
    case "PIECE":
      return answer.square;
    case "PAWN_MOVE":
      return formatUciCoord(answer.move);
    case "PLAN":
      return answer.optionId.replaceAll("_", " ");
  }
}

export function ImmediateReviewPanel({
  review,
  rootFen,
  kept,
  busy,
  onKeep,
}: {
  review: ImmediateReviewView;
  rootFen: string;
  kept: boolean;
  busy: boolean;
  onKeep: () => void;
}) {
  const [acceptedSans, setAcceptedSans] = useState<string[] | null>(null);
  const [keyReplySan, setKeyReplySan] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setAcceptedSans(null);
    setKeyReplySan(null);
    Promise.all(review.acceptedMoves.map((uci) => formatMoveSan(rootFen, uci)))
      .then((sans) => {
        if (active) setAcceptedSans(sans);
      })
      .catch(() => {
        if (active) setAcceptedSans(review.acceptedMoves.map(formatUciCoord));
      });
    if (review.keyReply) {
      formatMoveSan(rootFen, review.keyReply)
        .then((san) => {
          if (active) setKeyReplySan(san);
        })
        .catch(() => {
          if (active) setKeyReplySan(formatUciCoord(review.keyReply!));
        });
    }
    return () => {
      active = false;
    };
  }, [review.acceptedMoves, review.keyReply, rootFen]);

  return (
    <div className="sb-receipt" data-stage="IMMEDIATE_REVIEW">
      <div>
        <p className="sb-kicker">Immediate check</p>
        <h2 className="sb-h2 mt-4">
          {review.decision === "FULL"
            ? "Accurate decision"
            : review.decision === "PARTIAL"
              ? "Partially accurate"
              : review.decision === "NOT_ASSESSED"
                ? "Recorded (not assessed)"
                : "Not quite"}
        </h2>
        <p className="muted mt-4">{review.explanation}</p>
      </div>

      <dl className="wb-receipt-facts m-0">
        <div>
          <dt>Decision</dt>
          <dd>{outcomeLevelLabel(review.decision)}</dd>
        </div>
        {review.justification ? (
          <div>
            <dt>Reason</dt>
            <dd>{outcomeLevelLabel(review.justification)}</dd>
          </div>
        ) : null}
        {review.acceptedMoves.length > 0 ? (
          <div>
            <dt>Accepted moves</dt>
            <dd>
              {(acceptedSans ?? review.acceptedMoves.map(formatUciCoord)).join(
                ", ",
              )}
            </dd>
          </div>
        ) : null}
        {review.correctAnswer ? (
          <div>
            <dt>Answer</dt>
            <dd>{correctAnswerLabel(review.correctAnswer)}</dd>
          </div>
        ) : null}
        {review.keyReply ? (
          <div>
            <dt>Key reply</dt>
            <dd>{keyReplySan ?? formatUciCoord(review.keyReply)}</dd>
          </div>
        ) : null}
      </dl>

      <div className="row-actions">
        <Button size="sm" disabled={busy || kept} onClick={onKeep}>
          {kept ? "Kept" : "Keep position"}
        </Button>
      </div>
    </div>
  );
}
