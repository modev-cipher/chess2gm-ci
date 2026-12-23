import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";
import { ASSISTANCE_MODES, MODE_ABOUT, modeLabel } from "../lib/format";
import type { AssistanceMode } from "../lib/router";
import { ModeLevel } from "./Controls";
import { CaretIcon, CheckIcon } from "./Icons";
import { Pop } from "./Presence";

const EDGE_PX = 12;

/** The mode as a small menu, for the session bar. Everywhere else there is room to show all three with `ModeChoice`. */
export function ModeMenu({
  value,
  onChange,
  label,
  note,
  unavailable,
  disabled = false,
}: {
  value: AssistanceMode;
  onChange: (mode: AssistanceMode) => void;
  label: string;
  note?: string | undefined;
  unavailable?: ((mode: AssistanceMode) => boolean) | undefined;
  disabled?: boolean | undefined;
}) {
  const [open, setOpen] = useState(false);
  const [room, setRoom] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();

  useLayoutEffect(() => {
    if (!open) return;
    const measure = () => {
      const box = trigger.current?.getBoundingClientRect();
      if (box) setRoom(window.innerHeight - box.bottom - EDGE_PX);
    };
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    document
      .getElementById(menuId)
      ?.querySelector<HTMLElement>('[aria-checked="true"]')
      ?.focus({ preventScroll: true });
    const onPointerDown = (event: PointerEvent) => {
      if (
        event.target instanceof Node &&
        !root.current?.contains(event.target)
      ) {
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open, menuId]);

  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (event.key === "Tab") {
      setOpen(false);
      return;
    }
    const step =
      event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const items = Array.from(
      event.currentTarget.querySelectorAll<HTMLElement>(
        "button:not(:disabled)",
      ),
    );
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[(at + step + items.length) % items.length]?.focus();
  };

  return (
    <div className="mn-root" ref={root}>
      <button
        ref={trigger}
        type="button"
        className="mn-b"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        aria-label={`${label}: ${modeLabel(value)}`}
        disabled={disabled}
        onClick={() => setOpen((v) => !v)}
      >
        <ModeLevel mode={value} />
        <span className="mn-l">{modeLabel(value)}</span>
        <CaretIcon />
      </button>
      <Pop
        open={open}
        id={menuId}
        className="mn"
        role="menu"
        aria-label={label}
        style={{ "--mn-room": `${room}px` } as CSSProperties}
        onKeyDown={handleKeyDown}
      >
        {ASSISTANCE_MODES.map((mode) => {
          const blocked = unavailable?.(mode) ?? false;
          return (
            <button
              key={mode}
              type="button"
              role="menuitemradio"
              aria-checked={mode === value}
              disabled={blocked}
              onClick={() => {
                close();
                onChange(mode);
              }}
            >
              <ModeLevel mode={mode} />
              <span>
                <b>{modeLabel(mode)}</b>
                <small>
                  {blocked ? "Not in this drill." : MODE_ABOUT[mode]}
                </small>
              </span>
              {mode === value ? <CheckIcon /> : null}
            </button>
          );
        })}
        {note ? <p>{note}</p> : null}
      </Pop>
    </div>
  );
}
