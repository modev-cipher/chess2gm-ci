import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type FocusEvent,
  type MouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

export interface HintButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  tip: string;
  children: ReactNode;
}

export function HintButton({
  tip,
  children,
  onClick,
  onPointerEnter,
  onPointerLeave,
  onFocus,
  onBlur,
  ...rest
}: HintButtonProps) {
  const [open, setOpen] = useState(false);
  const [coords, setCoords] = useState<{ left: number; top: number }>({
    left: 12,
    top: 12,
  });
  const btnRef = useRef<HTMLButtonElement>(null);
  const tipRef = useRef<HTMLDivElement>(null);
  const tipId = useId();

  const updatePosition = useCallback(() => {
    const btn = btnRef.current;
    const tipEl = tipRef.current;
    if (!btn || !tipEl) return;
    const r = btn.getBoundingClientRect();
    const w = tipEl.offsetWidth;
    const h = tipEl.offsetHeight;
    const below = r.bottom + 8 + h < window.innerHeight;
    const top = below
      ? r.bottom + 8
      : Math.max(12, Math.min(window.innerHeight - h - 12, r.top - h - 8));
    const left = Math.max(12, Math.min(r.left, window.innerWidth - w - 12));
    setCoords({ left, top });
  }, []);

  useLayoutEffect(() => {
    if (open) updatePosition();
  }, [open, tip, updatePosition]);

  useEffect(() => {
    if (!open) return;
    const hide = () => setOpen(false);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (target instanceof Node && btnRef.current?.contains(target)) return;
      setOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("scroll", hide, { passive: true, capture: true });
    window.addEventListener("resize", updatePosition);
    document.addEventListener("pointerdown", onPointerDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("scroll", hide, { capture: true });
      window.removeEventListener("resize", updatePosition);
      document.removeEventListener("pointerdown", onPointerDown);
    };
  }, [open, updatePosition]);

  const portalTarget = btnRef.current?.closest(".pf") ?? document.body;

  return (
    <>
      <button
        ref={btnRef}
        type="button"
        aria-describedby={open ? tipId : undefined}
        onPointerEnter={(event: ReactPointerEvent<HTMLButtonElement>) => {
          onPointerEnter?.(event);
          if (event.pointerType === "mouse") setOpen(true);
        }}
        onPointerLeave={(event: ReactPointerEvent<HTMLButtonElement>) => {
          onPointerLeave?.(event);
          if (
            event.pointerType === "mouse" &&
            document.activeElement !== btnRef.current
          ) {
            setOpen(false);
          }
        }}
        onFocus={(event: FocusEvent<HTMLButtonElement>) => {
          onFocus?.(event);
          setOpen(true);
        }}
        onBlur={(event: FocusEvent<HTMLButtonElement>) => {
          onBlur?.(event);
          setOpen(false);
        }}
        onClick={(event: MouseEvent<HTMLButtonElement>) => {
          onClick?.(event);
          setOpen(true);
        }}
        {...rest}
      >
        {children}
      </button>
      {open
        ? createPortal(
            <div
              ref={tipRef}
              id={tipId}
              role="tooltip"
              className="pf-tip"
              style={{ left: `${coords.left}px`, top: `${coords.top}px` }}
            >
              {tip}
            </div>,
            portalTarget,
          )
        : null}
    </>
  );
}
