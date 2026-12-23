import { useEffect, useRef } from "react";
import { mountLight } from "../lib/light";

/** The wall of lights behind the whole app. See lib/light.ts for how screens steer it. */
export function LightField() {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => (ref.current ? mountLight(ref.current) : undefined), []);
  return <canvas ref={ref} className="light" aria-hidden="true" />;
}
