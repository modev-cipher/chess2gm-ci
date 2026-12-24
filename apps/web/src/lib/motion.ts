/** The player's own setting, or the system's. */
export function motionAllowed(): boolean {
  return (
    document.documentElement.dataset.motion !== "off" &&
    !window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}
