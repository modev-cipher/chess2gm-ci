import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { motionAllowed } from "../lib/motion";

/**
 * A heading that reads itself in the first time it is seen: each word arrives
 * as dots cut from its own letters, then fills. The words are plain text
 * throughout, and stay readable without motion or script.
 */
export function LitHeading({ children }: { children: string }) {
  const ref = useRef<HTMLHeadingElement>(null);
  const [state, setState] = useState<"plain" | "waiting" | "lit">("plain");

  useEffect(() => {
    const el = ref.current;
    if (!el || !motionAllowed()) return;
    if (el.getBoundingClientRect().top < window.innerHeight) return;
    setState("waiting");
    const seen = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        seen.disconnect();
        setState("lit");
      },
      { rootMargin: "0px 0px -12% 0px" },
    );
    seen.observe(el);
    return () => seen.disconnect();
  }, []);

  return (
    <h2 ref={ref} className="led" data-led={state}>
      {children.split(" ").map((word, i) => (
        <Fragment key={i}>
          {i > 0 ? " " : null}
          <span style={{ "--i": i } as CSSProperties}>{word}</span>
        </Fragment>
      ))}
    </h2>
  );
}
