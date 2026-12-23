import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { EvidenceMode } from "@chess2gm/contracts";
import { ASSISTANCE_MODES, MODE_LABELS } from "../capture/visual.policy";

export interface ModeChipProps {
  readonly mode: EvidenceMode;
  readonly locked: boolean;
  readonly disabled?: boolean;
  readonly switching?: boolean;
  readonly errorMessage?: string | null;
  readonly onConfirmModeChange: (
    targetMode: EvidenceMode,
  ) => Promise<void> | void;
}

export function ModeChip({
  mode,
  locked,
  disabled = false,
  switching = false,
  errorMessage = null,
  onConfirmModeChange,
}: ModeChipProps) {
  const [pendingMode, setPendingMode] = useState<EvidenceMode | null>(null);
  const confirmRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (pendingMode !== null) {
      confirmRef.current?.focus();
    }
  }, [pendingMode]);

  useEffect(() => {
    setPendingMode(null);
  }, [mode]);

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && pendingMode !== null && !switching) {
      event.preventDefault();
      setPendingMode(null);
    }
  };

  return (
    <div
      className="mode-chip-bar"
      data-testid="mode-chip"
      data-mode={mode}
      data-locked={locked ? "true" : "false"}
      onKeyDown={handleKeyDown}
    >
      <div className="mode-chip-status">
        <span className="mode-chip-label">Mode</span>
        <span
          className="mode-chip-badge"
          {...(locked ? { "aria-readonly": "true" as const } : {})}
          data-testid="mode-chip-current"
        >
          {MODE_LABELS[mode]}
        </span>
        {locked ? (
          <span className="mode-chip-lock" data-testid="mode-chip-locked">
            Fixed for this run
          </span>
        ) : null}
      </div>

      <div
        className="mode-chip-options"
        role="group"
        aria-label="Start linked run in another mode"
      >
        {ASSISTANCE_MODES.map((candidateMode) => {
          const isCurrent = candidateMode === mode;
          return (
            <button
              key={candidateMode}
              type="button"
              className="control-btn"
              aria-pressed={isCurrent}
              disabled={disabled || switching || isCurrent}
              data-testid={`mode-switch-${candidateMode}`}
              data-mode-option={candidateMode}
              onClick={() => {
                if (!isCurrent) {
                  setPendingMode(candidateMode);
                }
              }}
            >
              {MODE_LABELS[candidateMode]}
            </button>
          );
        })}
      </div>

      {pendingMode !== null ? (
        <div
          className="mode-change-confirm"
          role="alertdialog"
          aria-label={`Confirm switching to ${MODE_LABELS[pendingMode]}`}
          data-testid="mode-change-confirm"
        >
          <p className="mode-change-copy">
            Switch to <strong>{MODE_LABELS[pendingMode]}</strong>? A new linked
            run will start and your current draft will stay untouched.
          </p>
          <div className="mode-change-actions">
            <button
              ref={confirmRef}
              type="button"
              className="control-btn mode-confirm-btn"
              disabled={switching}
              data-testid="mode-change-confirm-btn"
              onClick={() => {
                const target = pendingMode;
                setPendingMode(null);
                void onConfirmModeChange(target);
              }}
            >
              {switching ? "Starting…" : "Start new run"}
            </button>
            <button
              type="button"
              className="control-btn"
              disabled={switching}
              data-testid="mode-change-cancel-btn"
              onClick={() => setPendingMode(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}

      {errorMessage ? (
        <div
          className="session-inline-error"
          role="status"
          data-testid="mode-change-error"
        >
          {errorMessage}
        </div>
      ) : null}
    </div>
  );
}
