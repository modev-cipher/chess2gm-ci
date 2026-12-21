export function Dots({ count, filled }: { count: number; filled: number }) {
  const safeCount = Math.max(0, Math.min(40, count));
  return (
    <div className="dots" aria-hidden="true">
      {Array.from({ length: safeCount }, (_, i) => (
        <i key={i} className={i < filled ? "on" : undefined} />
      ))}
    </div>
  );
}
