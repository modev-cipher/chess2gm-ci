import { Button, LinkButton } from "./Button";
import { Figure } from "./Figure";
import { Verdict, type VerdictData } from "./Verdict";

export interface StripPoint {
  v: number;
  display?: string | undefined;
  lo?: number | undefined;
  hi?: number | undefined;
}

export interface StripRowData {
  kind: "strip";
  title: string;
  sub: string;
  scale: [number, number];
  then: StripPoint;
  now: StripPoint;
  goal?: { v: number; tag: string } | undefined;
  unit?: string | undefined;
  verdict: VerdictData;
}

export interface SharesRowData {
  kind: "shares";
  title: string;
  sub: string;
  shares: Array<{ n: number; of: number; nm: string }>;
  verdict: VerdictData;
}

export interface FormingRowData {
  kind: "forming";
  title: string;
  sub: string;
  fig: string;
  unit?: string | undefined;
  count?: [number, number] | undefined;
  action?: { label: string; href: string } | undefined;
  verdict: VerdictData;
}

export type LedgerRowData = StripRowData | SharesRowData | FormingRowData;

function pct(v: number, [a, b]: [number, number]): string {
  if (b === a) return "0%";
  const clamped = Math.max(a, Math.min(b, v));
  return `${((clamped - a) / (b - a)) * 100}%`;
}

function StripTrack({
  cls,
  point,
  scale,
}: {
  cls: "then" | "now";
  point: StripPoint;
  scale: [number, number];
}) {
  const hasRange = point.lo !== undefined && point.hi !== undefined;
  const loPct = hasRange ? pct(point.lo as number, scale) : null;
  const hiPct = hasRange ? pct(point.hi as number, scale) : null;

  return (
    <div className={`track ${cls}`}>
      {loPct !== null && hiPct !== null ? (
        <span
          className="rng"
          style={{ left: loPct, width: `calc(${hiPct} - ${loPct})` }}
        />
      ) : null}
      <span className="tick" style={{ left: pct(point.v, scale) }} />
    </div>
  );
}

export function RangeStrip({ row }: { row: StripRowData }) {
  const { scale, then, now, goal } = row;
  const thenRange =
    then.lo !== undefined && then.hi !== undefined
      ? ` (range ${then.lo} to ${then.hi})`
      : "";
  const nowRange =
    now.lo !== undefined && now.hi !== undefined
      ? ` (range ${now.lo} to ${now.hi})`
      : "";

  return (
    <div
      className="strip"
      role="img"
      aria-label={`${row.title}: then ${then.display ?? then.v}${thenRange}, now ${now.display ?? now.v}${nowRange}.`}
    >
      <span className="lab">
        Then <b>{then.display ?? then.v}</b>
      </span>
      <StripTrack cls="then" point={then} scale={scale} />
      <span className="lab now">
        Now <b>{now.display ?? now.v}</b>
      </span>
      <StripTrack cls="now" point={now} scale={scale} />
      {goal ? (
        <div className="field">
          <span className="goal" style={{ left: pct(goal.v, scale) }}>
            <span>{goal.tag}</span>
          </span>
        </div>
      ) : null}
      <div className="ends">
        <span>{scale[0]}</span>
        <span>{scale[1]}</span>
      </div>
    </div>
  );
}

export function LedgerRow({ row }: { row: LedgerRowData }) {
  let ev = null;
  if (row.kind === "strip") {
    ev = (
      <div className="ev">
        <Figure
          value={row.then.display ?? row.then.v}
          to={row.now.display ?? row.now.v}
          unit={row.unit}
        />
        <RangeStrip row={row} />
      </div>
    );
  } else if (row.kind === "shares") {
    ev = (
      <div className="ev">
        <div className="shares">
          {row.shares.map((s) => (
            <div key={s.nm} className="share">
              <Figure value={s.n} unit={`of ${s.of}`} />
              <div className="nm">{s.nm}</div>
              <div className="bar">
                <i
                  style={{
                    width: `${s.of > 0 ? Math.min(100, (s.n / s.of) * 100) : 0}%`,
                  }}
                />
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  } else {
    ev = (
      <div className="ev forming">
        <Figure value={row.fig} unit={row.unit} />
        {row.count ? (
          <div className="count" aria-hidden="true">
            {Array.from({ length: row.count[1] }, (_, i) => (
              <i
                key={i}
                className={i < (row.count?.[0] ?? 0) ? "on" : undefined}
              />
            ))}
          </div>
        ) : null}
        {row.action ? (
          <div>
            {row.action.href.startsWith("/") ? (
              <LinkButton size="sm" href={row.action.href}>
                {row.action.label}
              </LinkButton>
            ) : (
              <Button size="sm" disabled>
                {row.action.label}
              </Button>
            )}
          </div>
        ) : null}
      </div>
    );
  }

  return (
    <div className="lrow">
      <div className="what">
        <h3>{row.title}</h3>
        <p>{row.sub}</p>
      </div>
      {ev}
      <Verdict verdict={row.verdict} />
    </div>
  );
}

export function Ledger({ rows }: { rows: LedgerRowData[] }) {
  return (
    <div className="ledger">
      {rows.map((row) => (
        <LedgerRow key={`${row.title}-${row.sub}`} row={row} />
      ))}
    </div>
  );
}
