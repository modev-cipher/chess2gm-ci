import { useEffect, type RefObject } from "react";

/** Marks a row that scrolls sideways with `data-more` while some of it is still out of sight. */
export function useMoreCue(ref: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const row = ref.current;
    if (!row) return;
    const look = () => {
      const left = row.scrollWidth - row.clientWidth - row.scrollLeft;
      row.toggleAttribute("data-more", left > 4);
    };
    const sized = new ResizeObserver(look);
    sized.observe(row);
    const filled = new MutationObserver(look);
    filled.observe(row, {
      childList: true,
      characterData: true,
      subtree: true,
    });
    row.addEventListener("scroll", look, { passive: true });
    look();
    return () => {
      sized.disconnect();
      filled.disconnect();
      row.removeEventListener("scroll", look);
    };
  }, [ref]);
}
