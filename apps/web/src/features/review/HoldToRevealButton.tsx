import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent,
} from "react";
import { HOLD_TO_REVEAL_MS } from "./review.state";

export interface HoldToRevealButtonProps {
  readonly label: string;
  readonly holdMs?: number;
  readonly disabled?: boolean;
  readonly hotkeyHold?: boolean;
  readonly className?: string;
  readonly testId?: string;
  readonly ariaLabel?: string;
  readonly onTrigger: () => void;
}

const RING_RADIUS = 8.5;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;

function isReducedMotionActive(): boolean {
  if (typeof document !== "undefined") {
    if (document.documentElement.dataset.motion === "off") return true;
  }
  if (
    typeof window === "undefined" ||
    typeof window.matchMedia !== "function"
  ) {
    return false;
  }
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function isInteractiveInputTarget(target: EventTarget | null): boolean {
  if (
    !target ||
    typeof Element === "undefined" ||
    !(target instanceof Element)
  ) {
    return false;
  }
  return Boolean(
    target.closest('input, textarea, select, [contenteditable], [role="menu"]'),
  );
}

export function HoldToRevealButton({
  label,
  holdMs = HOLD_TO_REVEAL_MS,
  disabled = false,
  hotkeyHold = false,
  className,
  testId,
  ariaLabel,
  onTrigger,
}: HoldToRevealButtonProps) {
  const [holding, setHolding] = useState(false);
  const [progress, setProgress] = useState(0);
  const [reducedMotion, setReducedMotion] = useState(isReducedMotionActive);

  const timerRef = useRef<number | null>(null);
  const rafRef = useRef<number | null>(null);
  const startMsRef = useRef<number>(0);
  const activePointerIdRef = useRef<number | null>(null);
  const holdingKeyboardRef = useRef(false);
  const holdingHotkeyRef = useRef(false);
  const onTriggerRef = useRef(onTrigger);
  onTriggerRef.current = onTrigger;

  useEffect(() => {
    if (
      typeof window === "undefined" ||
      typeof window.matchMedia !== "function"
    ) {
      return;
    }
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => setReducedMotion(isReducedMotionActive());
    media.addEventListener?.("change", update);
    window.addEventListener("c2gm:prefs-change", update);
    return () => {
      media.removeEventListener?.("change", update);
      window.removeEventListener("c2gm:prefs-change", update);
    };
  }, []);

  const cancelHold = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    if (rafRef.current !== null) {
      window.cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    activePointerIdRef.current = null;
    holdingKeyboardRef.current = false;
    holdingHotkeyRef.current = false;
    setHolding(false);
    setProgress(0);
  }, []);

  useEffect(() => cancelHold, [cancelHold]);

  useEffect(() => {
    if (disabled) {
      cancelHold();
    }
  }, [cancelHold, disabled]);

  const startHold = useCallback(() => {
    if (disabled || timerRef.current !== null) {
      return;
    }
    startMsRef.current = performance.now();
    setHolding(true);
    setProgress(reducedMotion ? 1 : 0.02);

    if (!reducedMotion) {
      const tick = (now: number) => {
        const ratio = Math.min(1, (now - startMsRef.current) / holdMs);
        setProgress(ratio);
        if (ratio < 1 && timerRef.current !== null) {
          rafRef.current = window.requestAnimationFrame(tick);
        }
      };
      rafRef.current = window.requestAnimationFrame(tick);
    }

    timerRef.current = window.setTimeout(() => {
      cancelHold();
      onTriggerRef.current();
    }, holdMs);
  }, [cancelHold, disabled, holdMs, reducedMotion]);

  // Post-commit global H hold (450ms hold only — NEVER fires on single tap).
  useEffect(() => {
    if (!hotkeyHold || disabled) return;
    const onWindowKeyDown = (event: KeyboardEvent) => {
      if (
        (event.key !== "h" && event.key !== "H") ||
        event.ctrlKey ||
        event.metaKey ||
        event.altKey ||
        event.repeat
      ) {
        return;
      }
      if (isInteractiveInputTarget(event.target)) return;
      event.preventDefault();
      holdingHotkeyRef.current = true;
      startHold();
    };
    const onWindowKeyUp = (event: KeyboardEvent) => {
      if (
        holdingHotkeyRef.current &&
        (event.key === "h" || event.key === "H")
      ) {
        event.preventDefault();
        cancelHold();
      }
    };
    const onWindowBlur = () => {
      if (holdingHotkeyRef.current) cancelHold();
    };
    const onVisibilityChange = () => {
      if (document.hidden && holdingHotkeyRef.current) cancelHold();
    };
    window.addEventListener("keydown", onWindowKeyDown);
    window.addEventListener("keyup", onWindowKeyUp);
    window.addEventListener("blur", onWindowBlur);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.removeEventListener("keydown", onWindowKeyDown);
      window.removeEventListener("keyup", onWindowKeyUp);
      window.removeEventListener("blur", onWindowBlur);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [hotkeyHold, disabled, startHold, cancelHold]);

  const handlePointerDown = (event: PointerEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    activePointerIdRef.current = event.pointerId;
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // Synthetic pointer events in tests may not support pointer capture.
    }
    startHold();
  };

  const handlePointerUpOrCancel = (event: PointerEvent<HTMLButtonElement>) => {
    if (
      activePointerIdRef.current !== null &&
      event.pointerId !== activePointerIdRef.current
    ) {
      return;
    }
    cancelHold();
  };

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (disabled || event.repeat) return;
    if (
      (event.key === "h" || event.key === "H") &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey
    ) {
      event.preventDefault();
      holdingKeyboardRef.current = true;
      startHold();
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      holdingKeyboardRef.current = true;
      startHold();
    }
  };

  const handleKeyUp = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (
      holdingKeyboardRef.current &&
      (event.key === "Enter" ||
        event.key === " " ||
        event.key === "h" ||
        event.key === "H")
    ) {
      event.preventDefault();
      cancelHold();
    }
  };

  const strokeDashoffset = RING_CIRCUMFERENCE * (1 - progress);
  const classes = [
    "b",
    "sm",
    "control-btn",
    "hold-reveal-btn",
    holding ? "is-holding" : null,
    className,
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <button
      type="button"
      className={classes}
      disabled={disabled}
      aria-label={
        ariaLabel ??
        (hotkeyHold
          ? `${label} (hold ${holdMs}ms or hold H)`
          : `${label} (hold ${holdMs}ms)`)
      }
      data-testid={testId}
      data-holding={holding ? "true" : "false"}
      data-hold-ms={holdMs}
      onPointerDown={handlePointerDown}
      onPointerUp={handlePointerUpOrCancel}
      onPointerCancel={handlePointerUpOrCancel}
      onPointerLeave={cancelHold}
      onBlur={cancelHold}
      onKeyDown={handleKeyDown}
      onKeyUp={handleKeyUp}
    >
      <svg
        className="hold-reveal-ring"
        viewBox="0 0 24 24"
        width="18"
        height="18"
        aria-hidden="true"
      >
        <circle className="hold-reveal-track" cx="12" cy="12" r={RING_RADIUS} />
        <circle
          className="hold-reveal-fill"
          cx="12"
          cy="12"
          r={RING_RADIUS}
          strokeDasharray={RING_CIRCUMFERENCE}
          strokeDashoffset={strokeDashoffset}
        />
      </svg>
      <span>{label}</span>
      {hotkeyHold ? (
        <kbd className="ui-kbd" aria-hidden="true">
          H
        </kbd>
      ) : null}
    </button>
  );
}
