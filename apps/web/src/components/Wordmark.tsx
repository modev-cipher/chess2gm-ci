import type { MouseEvent } from "react";
import { navigate } from "../lib/router";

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
    <a className="wm" href={href} onClick={onClick}>
      <span className="wm-mark" aria-hidden="true">
        <i />
        <i />
        <i />
        <i />
      </span>
      chess2gm
    </a>
  );
}
