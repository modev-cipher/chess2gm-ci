import { useEffect, useState, type RefObject } from "react";

/**
 * Keeps something on screen until it has finished leaving. The element carries
 * `data-shown`, and CSS transitions do the rest, so opening again half way
 * through simply turns round.
 */
export function usePresence(
  open: boolean,
  ref: RefObject<HTMLElement | null>,
): boolean {
  const [mounted, setMounted] = useState(open);
  if (open && !mounted) setMounted(true);

  useEffect(() => {
    if (open || !mounted) return;
    let current = true;
    const leaving = (
      ref.current?.getAnimations({ subtree: true }) ?? []
    ).filter((a) => a instanceof CSSTransition);
    void Promise.allSettled(leaving.map((a) => a.finished)).then(() => {
      if (current) setMounted(false);
    });
    return () => {
      current = false;
    };
  }, [open, mounted, ref]);

  return mounted;
}
