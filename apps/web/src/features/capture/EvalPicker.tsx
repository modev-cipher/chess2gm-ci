import { useRef, type KeyboardEvent } from "react";
import type { DeclaredEval } from "./tree.state";

export interface EvalOption {
  readonly value: DeclaredEval | null;
  readonly symbol: string;
  readonly label: string;
}

export const EVAL_OPTIONS: readonly EvalOption[] = [
  { value: "+-", symbol: "+-", label: "White winning" },
  { value: "+/-", symbol: "+/-", label: "White better" },
  { value: "=", symbol: "=", label: "Equal" },
  { value: "-/+", symbol: "-/+", label: "Black better" },
  { value: "-+", symbol: "-+", label: "Black winning" },
  { value: "UNCLEAR", symbol: "∞", label: "Unclear" },
  { value: null, symbol: "Clear", label: "Clear verdict" },
];

export interface EvalPickerProps {
  readonly value: DeclaredEval | null;
  readonly targetLabel?: string;
  readonly disabled?: boolean;
  readonly onChange: (value: DeclaredEval | null) => void;
}

export function EvalPicker({
  value,
  targetLabel,
  disabled = false,
  onChange,
}: EvalPickerProps) {
  const buttonRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const handleKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    const count = EVAL_OPTIONS.length;
    let nextIndex: number | null = null;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      nextIndex = (index + 1) % count;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      nextIndex = (index - 1 + count) % count;
    } else if (event.key === "Home") {
      nextIndex = 0;
    } else if (event.key === "End") {
      nextIndex = count - 1;
    }
    if (nextIndex !== null) {
      event.preventDefault();
      buttonRefs.current[nextIndex]?.focus();
    }
  };

  return (
    <div
      className="eval-picker-card"
      role="group"
      aria-label={
        targetLabel
          ? `Declared evaluation for ${targetLabel}`
          : "Declared evaluation"
      }
      data-testid="eval-picker"
    >
      <div className="eval-picker-header">
        <span className="eval-picker-title">Declared verdict</span>
        {targetLabel ? (
          <span className="eval-picker-target">{targetLabel}</span>
        ) : null}
      </div>

      <div className="eval-picker-grid">
        {EVAL_OPTIONS.map((option, index) => {
          const active = value === option.value;
          const isClear = option.value === null;
          return (
            <button
              key={option.value ?? "CLEAR"}
              ref={(el) => {
                buttonRefs.current[index] = el;
              }}
              type="button"
              className={`eval-picker-btn${isClear ? " eval-picker-clear" : ""}`}
              aria-pressed={active}
              disabled={disabled}
              data-testid={`eval-option-${option.value ?? "CLEAR"}`}
              data-eval-value={option.value ?? "CLEAR"}
              onClick={() => onChange(option.value)}
              onKeyDown={(event) => handleKeyDown(event, index)}
            >
              <span className="eval-picker-symbol">{option.symbol}</span>
              <span className="eval-picker-label">{option.label}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
