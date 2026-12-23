export interface WeekBarEntry {
  label: string;
  activeDays: number;
  targetDays: number;
  now?: boolean | undefined;
}

export function WeekBars({
  weeks,
  targetDays,
}: {
  weeks: WeekBarEntry[];
  targetDays: number;
}) {
  return (
    <div
      className="weeks"
      role="img"
      aria-label={`Training days per week against a target of ${targetDays}`}
    >
      {weeks.map((w, idx) => {
        const denom = Math.max(1, w.targetDays || targetDays || 3);
        const fill = Math.min(1, w.activeDays / denom) * 100;
        return (
          <div key={`${w.label}-${idx}`} className={w.now ? "now" : undefined}>
            <i>
              <b style={{ height: `${fill}%` }} />
            </i>
            <span>{w.label}</span>
          </div>
        );
      })}
    </div>
  );
}
