import type { ReactNode } from "react";
import { Info } from "./Info";

export function SectionHead({
  title,
  tip,
  sub,
  right,
}: {
  title: string;
  tip?: string | undefined;
  sub?: string | undefined;
  right?: ReactNode | undefined;
}) {
  if (!sub && !right) {
    return (
      <h2 className="sec-h">
        {title}
        {tip ? <Info text={tip} /> : null}
      </h2>
    );
  }
  return (
    <div className="sec-h-wrap">
      <div>
        <h2 className="sec-h">
          {title}
          {tip ? <Info text={tip} /> : null}
        </h2>
        {sub ? <p className="sec-sub">{sub}</p> : null}
      </div>
      {right ? <div className="sec-h-right">{right}</div> : null}
    </div>
  );
}
