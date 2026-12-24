import type { ReactNode } from "react";
import { navigate } from "../lib/router";
import { NextIcon, PlayIcon } from "./Icons";

export interface ListRowProps {
  lead?: ReactNode;
  title: ReactNode;
  sub?: ReactNode;
  /** A short fact in its own column, such as a result. */
  value?: ReactNode;
  /** What pressing the row does. Without `href` or `onPress` the row only informs. */
  hint?: "open" | "play" | undefined;
  href?: string | undefined;
  onPress?: (() => void) | undefined;
  disabled?: boolean | undefined;
  /** The one row to notice first. */
  picked?: boolean | undefined;
  expanded?: boolean | undefined;
  label?: string | undefined;
  id?: string | undefined;
  testId?: string | undefined;
  /** Runs when the pointer or the keyboard rests on the row, to show it on the board. */
  onPeek?: (() => void) | undefined;
  /** Buttons of their own, for rows that are not pressed as a whole. */
  actions?: ReactNode;
  children?: ReactNode;
}

export function ListRow({
  lead,
  title,
  sub,
  value,
  hint,
  href,
  onPress,
  disabled,
  picked,
  expanded,
  label,
  id,
  testId,
  onPeek,
  actions,
  children,
}: ListRowProps) {
  const body = (
    <>
      {lead ? <span className="rw-lead">{lead}</span> : null}
      <span className="rw-txt">
        <b>{title}</b>
        {sub ? <small>{sub}</small> : null}
      </span>
      {value ? <span className="rw-val">{value}</span> : null}
      {hint ? (
        <span className="rw-hint" data-hint={hint} aria-hidden="true">
          {hint === "play" ? <PlayIcon /> : <NextIcon />}
        </span>
      ) : null}
    </>
  );
  const shared = {
    className: "rw-b",
    id,
    "aria-label": label,
    onPointerEnter: onPeek,
    onFocus: onPeek,
  };
  return (
    <li
      className={picked ? "rw is-picked" : "rw"}
      data-testid={testId}
      data-open={expanded || undefined}
    >
      <div className="rw-line">
        {href ? (
          <a
            {...shared}
            href={href}
            onClick={(event) => {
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
            }}
          >
            {body}
          </a>
        ) : onPress ? (
          <button
            {...shared}
            type="button"
            disabled={disabled}
            aria-expanded={expanded}
            onClick={onPress}
          >
            {body}
          </button>
        ) : (
          <div {...shared}>{body}</div>
        )}
        {actions ? <div className="rw-act">{actions}</div> : null}
      </div>
      {children}
    </li>
  );
}

export function List({
  label,
  testId,
  children,
}: {
  label?: string | undefined;
  testId?: string | undefined;
  children: ReactNode;
}) {
  return (
    <ul className="rws" aria-label={label} data-testid={testId}>
      {children}
    </ul>
  );
}
