import {
  useLayoutEffect,
  useRef,
  type HTMLAttributes,
  type RefObject,
} from "react";
import { usePresence } from "../lib/usePresence";

export interface PresenceProps extends HTMLAttributes<HTMLDivElement> {
  open: boolean;
  ref?: RefObject<HTMLDivElement | null> | undefined;
  "data-testid"?: string;
}

/** Holds on to what was inside while it leaves, because the state behind it is usually gone by then. */
function Presence({
  open,
  ref,
  className,
  children,
  style,
  kind,
  ...rest
}: PresenceProps & { kind: "pop" | "veil-in" }) {
  const own = useRef<HTMLDivElement>(null);
  const box = ref ?? own;
  const mounted = usePresence(open, box);
  const last = useRef({ children, style });
  useLayoutEffect(() => {
    if (open) last.current = { children, style };
  });
  if (!mounted) return null;
  return (
    <div
      ref={box}
      className={className ? `${className} ${kind}` : kind}
      data-shown={open}
      inert={!open}
      style={open ? style : last.current.style}
      {...rest}
    >
      {open ? children : last.current.children}
    </div>
  );
}

/** A small surface that grows out of the control that opened it. */
export function Pop(props: PresenceProps) {
  return <Presence {...props} kind="pop" />;
}

/** A dimmed page with one card on it. */
export function Veil(props: PresenceProps) {
  return <Presence {...props} kind="veil-in" />;
}
