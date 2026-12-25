import type { CSSProperties, ReactNode } from "react";
import { DownVerdictIcon, UpVerdictIcon } from "../../components/Icons";
import type { Fraction } from "../../dev/fixtures";

export type MeterTone = "good" | "steady" | "work";

const ENOUGH = 5;

function share({ n, of }: Fraction): number {
  return of > 0 ? Math.max(0, Math.min(1, n / of)) : 0;
}

export function percent(value: Fraction): number {
  return Math.round(share(value) * 100);
}

/**
 * The one way Progress shows a figure. A fuller bar is always better, and the
 * colour only says whether it needs you: green is going well, coral is what to
 * work on. Too few positions show their count and no percentage.
 */
export function Meter({
  title,
  value,
  tone = "steady",
  word,
  note,
  early = value.of < ENOUGH,
  drawn,
}: {
  title: string;
  value: Fraction;
  tone?: MeterTone;
  word?: string | undefined;
  note?: ReactNode;
  /** Too little to judge: the count is shown and nothing is claimed. */
  early?: boolean;
  /** False until the page has been seen once, so the bars can fill. */
  drawn: boolean;
}) {
  return (
    <li className="mt" data-tone={early ? "early" : tone}>
      <span className="mt-t">
        {title}
        {!early && word ? (
          <em>
            {tone === "good" ? <UpVerdictIcon /> : null}
            {tone === "work" ? <DownVerdictIcon /> : null}
            {word}
          </em>
        ) : null}
      </span>
      <span className="mt-v">
        <small>
          {value.n} of {value.of}
        </small>
        <b>{early ? "Early" : `${percent(value)}%`}</b>
      </span>
      <span className="mt-bar" aria-hidden="true">
        <i
          style={
            { "--mt": drawn && !early ? share(value) : 0 } as CSSProperties
          }
        />
      </span>
      {note ? <span className="mt-n">{note}</span> : null}
    </li>
  );
}
