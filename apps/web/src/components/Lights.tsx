import type { CSSProperties } from "react";
import { LIGHT_ORDER } from "../lib/bayer";

/** The 64 squares as lights, with one light running across them while something is being worked out. */
export function Lights({
  still = false,
  className,
}: {
  still?: boolean;
  className?: string | undefined;
}) {
  return (
    <svg
      className={className ? `lw ${className}` : "lw"}
      data-scan={still ? undefined : "true"}
      viewBox="0 0 80 80"
      aria-hidden="true"
    >
      {LIGHT_ORDER.map((order, i) => (
        <circle
          key={i}
          cx={(i % 8) * 10 + 5}
          cy={(i >> 3) * 10 + 5}
          r={2.9}
          data-l={((i % 8) + (i >> 3)) % 2}
          style={{ "--o": order } as CSSProperties}
        />
      ))}
    </svg>
  );
}
