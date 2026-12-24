import type { ReactNode } from "react";

/**
 * The two page shapes. A table has the board on the left and the choices on the
 * right, as Chess.com, Lichess and our own session screen do. A sheet has a wide
 * column to read and a narrow one that stays in view.
 */
export function TableLayout({
  board,
  children,
}: {
  board: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="tb">
      {board}
      <div className="tb-side" data-part>
        {children}
      </div>
    </div>
  );
}

export function SheetLayout({
  side,
  lead = "side",
  children,
}: {
  side: ReactNode;
  /** Which column's first panel comes first when there is one column. The other's follows it. */
  lead?: "main" | "side";
  children: ReactNode;
}) {
  return (
    <div className="sh" data-lead={lead}>
      <div className="sh-main">{children}</div>
      <div className="sh-side">{side}</div>
    </div>
  );
}

/** One surface: a heading, what it holds, and the action that belongs to it. */
export function Panel({
  id,
  title,
  aside,
  foot,
  children,
  testId,
}: {
  id: string;
  title: ReactNode;
  aside?: ReactNode;
  foot?: ReactNode;
  children?: ReactNode;
  testId?: string | undefined;
}) {
  return (
    <section className="pn" aria-labelledby={id} data-testid={testId}>
      <header className="pn-h">
        <h2 id={id}>{title}</h2>
        {aside ? <div className="pn-aside">{aside}</div> : null}
      </header>
      {children ? <div className="pn-b">{children}</div> : null}
      {foot ? <div className="pn-f">{foot}</div> : null}
    </section>
  );
}
