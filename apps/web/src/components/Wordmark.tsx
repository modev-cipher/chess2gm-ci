import type { MouseEvent } from "react";
import { navigate } from "../lib/router";

/** The 2 of chess2gm is a knight. Its eye is the player's gold. */
export function KnightMark() {
  return (
    <svg className="km" viewBox="10 3 82 90" aria-hidden="true">
      <path
        className="km-body"
        d="M42 3 54 15H68L84 31V52L60 76H92V84L83 93H19L67 45V38L61 32H52L25 59H19L10 50 42 18Z"
      />
      <rect className="km-eye" x="47" y="42" width="9" height="9" />
    </svg>
  );
}

export function Wordmark({ href }: { href: string }) {
  const onClick = (event: MouseEvent<HTMLAnchorElement>) => {
    if (
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      event.button !== 0
    ) {
      return;
    }
    event.preventDefault();
    navigate(href);
  };

  return (
    <a className="wm" href={href} onClick={onClick} aria-label="chess2gm">
      chess
      <KnightMark />
      gm
    </a>
  );
}
