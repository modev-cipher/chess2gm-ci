import { useEffect, useRef } from "react";
import { motionAllowed } from "../lib/motion";

/**
 * Marks where the horizon stands on this screen. The wall of lights draws it,
 * so arriving and finishing are the same light as everywhere else, risen.
 */
export function Horizon() {
  return <i className="crest" data-crest aria-hidden="true" />;
}

const GAZE = 4;
const GAZE_FULL_PX = 80;
const GATHER_AND_LAND: Keyframe[] = [
  { transform: "none", easing: "ease-out" },
  { transform: "scale(1.07, 0.86)", offset: 0.13, easing: "ease-in" },
  { transform: "scale(0.95, 1.06)", offset: 0.24 },
  { transform: "none", offset: 0.5 },
  { transform: "none", offset: 0.84, easing: "ease-out" },
  { transform: "scale(1.07, 0.88)", offset: 0.9, easing: "ease-in-out" },
  { transform: "none" },
];

/**
 * The logo's knight as a piece, on the horizon. It waits on the near side while the
 * player's own line lasts, and jumps the board when the line goes on without them.
 */
export function HorizonKnight({
  past,
  onPress,
}: {
  past: boolean;
  onPress?: () => void;
}) {
  const body = useRef<SVGSVGElement>(null);
  const stoodPast = useRef(past);

  useEffect(() => {
    if (stoodPast.current === past) return;
    stoodPast.current = past;
    if (motionAllowed()) body.current?.animate(GATHER_AND_LAND, 860);
  }, [past]);

  useEffect(() => {
    const look = (e: PointerEvent) => {
      const el = body.current;
      if (!el || e.pointerType !== "mouse" || !motionAllowed()) return;
      const box = el.getBoundingClientRect();
      const x = e.clientX - (box.left + box.width / 2);
      const y = e.clientY - (box.top + box.height / 3);
      const reach = GAZE / Math.max(GAZE_FULL_PX, Math.hypot(x, y));
      el.style.setProperty("--gx", `${(x * reach).toFixed(1)}px`);
      el.style.setProperty("--gy", `${(y * reach).toFixed(1)}px`);
    };
    window.addEventListener("pointermove", look, { passive: true });
    return () => window.removeEventListener("pointermove", look);
  }, []);

  return (
    <span className="hk" data-past={past} aria-hidden="true">
      <span className="hk-jump" onClick={onPress}>
        <svg ref={body} className="hk-body" viewBox="8 3 84 90">
          <g>
            <path d="M24 93V84L32 76V70L52 50H38L29 59H19L10 50 42 18V3L54 15H68L84 31V76L92 84V93" />
            <rect x="44" y="30" width="9" height="9" />
          </g>
        </svg>
      </span>
    </span>
  );
}
