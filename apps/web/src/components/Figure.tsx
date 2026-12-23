import type { ReactNode } from "react";

export function Figure({
  value,
  to,
  unit,
  was,
}: {
  value: ReactNode;
  to?: ReactNode | undefined;
  unit?: string | undefined;
  was?: string | undefined;
}) {
  return (
    <div className="fig">
      {value}
      {to !== undefined ? (
        <>
          <span className="to">→</span>
          {to}
        </>
      ) : null}
      {unit ? <span className="of">{unit}</span> : null}
      {was ? <span className="was">{was}</span> : null}
    </div>
  );
}
