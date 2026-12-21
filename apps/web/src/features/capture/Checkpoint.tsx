import { useEffect, useRef, useState, type FormEvent } from "react";
import type { DeclaredDelta, EvidenceMode } from "@chess2gm/contracts";
import type { ApiPort } from "../../platform/api";
import { capturePolicy } from "./visual.policy";

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"] as const;
const SQUARE_REGEX = /^[a-h][1-8]$/;

export interface CheckpointProps {
  readonly runId: string;
  readonly mode: EvidenceMode;
  readonly nodeId: string;
  readonly draftRevision: number;
  readonly api: ApiPort;
  readonly disabled?: boolean;
  readonly onEnsureSavedDraft?: () => Promise<number | null>;
}

type CheckpointOutcome =
  | { readonly kind: "VERIFIED"; readonly passed: boolean }
  | { readonly kind: "RECORDED" }
  | { readonly kind: "ERROR"; readonly message: string };

function parseSquareList(raw: string):
  | {
      readonly ok: true;
      readonly squares: string[];
    }
  | {
      readonly ok: false;
      readonly badToken: string;
    } {
  const tokens = raw
    .trim()
    .toLowerCase()
    .split(/[\s,]+/)
    .filter((token) => token.length > 0);
  const squares: string[] = [];
  for (const token of tokens) {
    if (!SQUARE_REGEX.test(token)) {
      return { ok: false, badToken: token };
    }
    squares.push(token);
  }
  return { ok: true, squares };
}

export function Checkpoint({
  runId,
  mode,
  nodeId,
  draftRevision,
  api,
  disabled = false,
  onEnsureSavedDraft,
}: CheckpointProps) {
  const policy = capturePolicy(mode);
  const [movedPieces, setMovedPieces] = useState<
    ReadonlyArray<{ readonly from: string; readonly to: string }>
  >([]);
  const [fromSquare, setFromSquare] = useState("");
  const [toSquare, setToSquare] = useState("");
  const [removedInput, setRemovedInput] = useState("");
  const [pawnFiles, setPawnFiles] = useState<readonly string[]>([]);
  const [submitting, setSubmitting] = useState(false);
  const [outcome, setOutcome] = useState<CheckpointOutcome | null>(null);
  const seqRef = useRef(1);

  useEffect(() => {
    setOutcome(null);
  }, [runId, nodeId]);

  const handleAddMovedPiece = () => {
    const from = fromSquare.trim().toLowerCase();
    const to = toSquare.trim().toLowerCase();
    if (!SQUARE_REGEX.test(from) || !SQUARE_REGEX.test(to) || from === to) {
      setOutcome({
        kind: "ERROR",
        message: "Enter two distinct valid squares (e.g. e2 and e4).",
      });
      return;
    }
    setMovedPieces((prev) => [...prev, { from, to }]);
    setFromSquare("");
    setToSquare("");
    setOutcome(null);
  };

  const handleRemoveMovedPiece = (index: number) => {
    setMovedPieces((prev) => prev.filter((_, i) => i !== index));
    setOutcome(null);
  };

  const togglePawnFile = (file: string) => {
    setPawnFiles((prev) =>
      prev.includes(file)
        ? prev.filter((item) => item !== file)
        : [...prev, file].sort(),
    );
    setOutcome(null);
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (disabled || submitting) return;

    let finalMoved = [...movedPieces];
    const trimmedFrom = fromSquare.trim().toLowerCase();
    const trimmedTo = toSquare.trim().toLowerCase();
    if (trimmedFrom.length > 0 || trimmedTo.length > 0) {
      if (
        !SQUARE_REGEX.test(trimmedFrom) ||
        !SQUARE_REGEX.test(trimmedTo) ||
        trimmedFrom === trimmedTo
      ) {
        setOutcome({
          kind: "ERROR",
          message: "Enter two distinct valid squares (e.g. e2 and e4).",
        });
        return;
      }
      finalMoved = [...finalMoved, { from: trimmedFrom, to: trimmedTo }];
    }

    const parsedRemoved = parseSquareList(removedInput);
    if (!parsedRemoved.ok) {
      setOutcome({
        kind: "ERROR",
        message: `Invalid removed square "${parsedRemoved.badToken}". Use algebraic squares like d5.`,
      });
      return;
    }

    setSubmitting(true);
    setOutcome(null);

    try {
      let effectiveRevision = draftRevision;
      if (onEnsureSavedDraft) {
        const savedRev = await onEnsureSavedDraft();
        if (savedRev === null) {
          setOutcome({
            kind: "ERROR",
            message: "Save the current draft before declaring a checkpoint.",
          });
          return;
        }
        effectiveRevision = savedRev;
      }

      const declaredDelta: DeclaredDelta = {
        movedPieces: finalMoved.map((item) => ({
          from: item.from,
          to: item.to,
        })),
        removedSquares: parsedRemoved.squares,
        pawnFilesChanged: [...pawnFiles],
      };

      const commandKey = `cp-${runId}-${nodeId}-${seqRef.current++}-${Date.now()}`;
      const res = await api.declareCheckpoint(runId, {
        commandKey,
        nodeId,
        draftRevision: effectiveRevision,
        declaredDelta,
      });

      if (!res.ok) {
        setOutcome({
          kind: "ERROR",
          message: `Checkpoint failed (${res.error.code}).`,
        });
        return;
      }

      if (trimmedFrom.length > 0 && trimmedTo.length > 0) {
        setMovedPieces(finalMoved);
        setFromSquare("");
        setToSquare("");
      }

      if (policy.verifyCheckpoint && "passed" in res.data) {
        setOutcome({ kind: "VERIFIED", passed: res.data.passed });
      } else {
        setOutcome({ kind: "RECORDED" });
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section
      className="checkpoint-card"
      aria-label="Position checkpoint"
      data-testid="checkpoint-panel"
    >
      <div className="checkpoint-header">
        <h2>Checkpoint</h2>
        <span className="checkpoint-node-ref">Node: {nodeId}</span>
      </div>

      <form className="checkpoint-form" onSubmit={(e) => void handleSubmit(e)}>
        <div className="checkpoint-field">
          <span className="checkpoint-label">Moved pieces (from → to)</span>
          <div className="checkpoint-move-entry">
            <input
              type="text"
              className="checkpoint-square-input"
              placeholder="from (e2)"
              aria-label="Moved piece from square"
              maxLength={2}
              value={fromSquare}
              disabled={disabled || submitting}
              data-testid="checkpoint-moved-from"
              onChange={(e) => setFromSquare(e.target.value)}
            />
            <span aria-hidden="true">→</span>
            <input
              type="text"
              className="checkpoint-square-input"
              placeholder="to (e4)"
              aria-label="Moved piece to square"
              maxLength={2}
              value={toSquare}
              disabled={disabled || submitting}
              data-testid="checkpoint-moved-to"
              onChange={(e) => setToSquare(e.target.value)}
            />
            <button
              type="button"
              className="control-btn"
              disabled={disabled || submitting}
              data-testid="checkpoint-add-moved"
              onClick={handleAddMovedPiece}
            >
              Add
            </button>
          </div>

          {movedPieces.length > 0 ? (
            <ul className="checkpoint-chip-list">
              {movedPieces.map((item, idx) => (
                <li
                  key={`${item.from}-${item.to}-${idx}`}
                  className="checkpoint-chip"
                >
                  <span>
                    {item.from}→{item.to}
                  </span>
                  <button
                    type="button"
                    className="checkpoint-chip-remove"
                    aria-label={`Remove ${item.from} to ${item.to}`}
                    onClick={() => handleRemoveMovedPiece(idx)}
                  >
                    ×
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>

        <label className="checkpoint-field">
          <span className="checkpoint-label">Removed squares</span>
          <input
            type="text"
            className="checkpoint-text-input"
            placeholder="e.g. d5, e2"
            value={removedInput}
            disabled={disabled || submitting}
            data-testid="checkpoint-removed-input"
            onChange={(e) => setRemovedInput(e.target.value)}
          />
        </label>

        <div className="checkpoint-field">
          <span className="checkpoint-label">Pawn files changed</span>
          <div
            className="checkpoint-files-row"
            role="group"
            aria-label="Pawn files changed"
          >
            {FILES.map((file) => {
              const selected = pawnFiles.includes(file);
              return (
                <button
                  key={file}
                  type="button"
                  className="checkpoint-file-btn"
                  aria-pressed={selected}
                  disabled={disabled || submitting}
                  data-testid={`checkpoint-pawn-file-${file}`}
                  onClick={() => togglePawnFile(file)}
                >
                  {file}
                </button>
              );
            })}
          </div>
        </div>

        <div className="checkpoint-actions">
          <button
            type="submit"
            className="control-btn"
            disabled={disabled || submitting}
            data-testid="checkpoint-submit"
          >
            {submitting ? "Submitting…" : "Declare checkpoint"}
          </button>
        </div>
      </form>

      {outcome ? (
        <div
          className={`checkpoint-result ${
            outcome.kind === "ERROR"
              ? "error"
              : outcome.kind === "VERIFIED"
                ? outcome.passed
                  ? "passed"
                  : "failed"
                : "recorded"
          }`}
          role="status"
          aria-live="polite"
          data-testid="checkpoint-result"
          data-checkpoint-outcome={outcome.kind}
          {...(outcome.kind === "VERIFIED"
            ? { "data-checkpoint-passed": String(outcome.passed) }
            : {})}
          {...(outcome.kind === "RECORDED"
            ? { "data-checkpoint-recorded": "true" }
            : {})}
        >
          {outcome.kind === "VERIFIED"
            ? outcome.passed
              ? "Checkpoint verified: matches position."
              : "Checkpoint verified: does not match position."
            : outcome.kind === "RECORDED"
              ? "Checkpoint recorded."
              : outcome.message}
        </div>
      ) : null}
    </section>
  );
}
