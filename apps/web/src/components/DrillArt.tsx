export type DrillArtId =
  | "MIXED"
  | "NEXT_MOVE"
  | "FIND_THE_WIN"
  | "RESOURCE_HUNT"
  | "CLEAN_CONVERSION"
  | "QUESTION"
  | "CHECKPOINT_369"
  | "TIMED_MIXED_BLOCK"
  | "ASSISTED_EVAL_BAR"
  | "PLAY_OUT"
  | "LESSON"
  | "KEPT"
  | "BENCHMARK"
  | "OPENINGS";

function MiniGrid({ x, y, s }: { x: number; y: number; s: number }) {
  const c = s / 4;
  return (
    <g>
      <rect
        className="sb-ln sb-paper"
        x={x}
        y={y}
        width={s}
        height={s}
        rx="2"
      />
      {[1, 2, 3].map((i) => (
        <path
          key={i}
          className="sb-ln sb-fine"
          d={`M${x + i * c} ${y} V${y + s} M${x} ${y + i * c} H${x + s}`}
        />
      ))}
    </g>
  );
}

export function DrillArt({
  id,
  className = "sb-il sb-dr-art",
}: {
  id: DrillArtId;
  className?: string | undefined;
}) {
  return (
    <svg className={className} viewBox="0 0 104 80" aria-hidden="true">
      {id === "MIXED" ? (
        <>
          <MiniGrid x={14} y={22} s={44} />
          <MiniGrid x={30} y={14} s={44} />
          <MiniGrid x={46} y={6} s={44} />
        </>
      ) : null}

      {id === "NEXT_MOVE" ? (
        <>
          <MiniGrid x={18} y={10} s={64} />
          <path className="sb-ln sb-you" d="M34 66 L58 34" />
          <circle className="sb-you-f" cx={58} cy={34} r={3.5} />
        </>
      ) : null}

      {id === "FIND_THE_WIN" ? (
        <>
          <MiniGrid x={10} y={14} s={60} />
          <path
            className="sb-ln sb-you"
            d="M22 64 C 34 52, 44 50, 50 36 S 66 22, 82 18"
          />
          <path className="sb-ln sb-co" d="M76 12 l6 6 -6 6" />
        </>
      ) : null}

      {id === "RESOURCE_HUNT" ? (
        <>
          <MiniGrid x={10} y={14} s={60} />
          <path
            className="sb-ln sb-co"
            d="M84 14 l12 4 v8 c0 8 -5 12 -12 15 c-7 -3 -12 -7 -12 -15 v-8 z"
          />
          <path className="sb-ln sb-you" d="M50 64 L60 44" />
        </>
      ) : null}

      {id === "CLEAN_CONVERSION" ? (
        <>
          <path className="sb-ln sb-fine" d="M8 70 H96" />
          <path
            className="sb-ln sb-you"
            d="M12 64 L30 58 L42 60 L56 46 L70 40 L84 22"
          />
          <path className="sb-ln" d="M84 22 V6" />
          <path className="sb-ln sb-co" d="M84 6 h12 l-4 4 4 4 h-12" />
        </>
      ) : null}

      {id === "QUESTION" ? (
        <>
          <rect
            className="sb-ln sb-paper"
            x={12}
            y={12}
            width={40}
            height={22}
            rx={11}
          />
          <text x={27} y={27}>
            Yes
          </text>
          <rect
            className="sb-ln sb-paper"
            x={12}
            y={42}
            width={40}
            height={22}
            rx={11}
          />
          <text x={28} y={57}>
            No
          </text>
          <path className="sb-ln sb-co" d="M60 53 l4 4 8 -9" />
          <path className="sb-ln sb-you" d="M60 30 C 72 30, 80 20, 94 22" />
        </>
      ) : null}

      {id === "CHECKPOINT_369" ? (
        <>
          <circle className="sb-ln" cx={52} cy={40} r={30} />
          {[3, 6, 9].map((m) => {
            const a = (m / 12) * 2 * Math.PI - Math.PI / 2;
            return (
              <circle
                key={m}
                className="sb-you-f"
                cx={52 + 30 * Math.cos(a)}
                cy={40 + 30 * Math.sin(a)}
                r={4}
              />
            );
          })}
          <path className="sb-ln" d="M52 40 V18 M52 40 L66 48" />
        </>
      ) : null}

      {id === "TIMED_MIXED_BLOCK" ? (
        <>
          {[0, 1, 2, 3].map((i) => (
            <rect
              key={i}
              className="sb-ln sb-paper"
              x={10 + i * 22}
              y={16 + (i % 2) * 6}
              width={18}
              height={24}
              rx={2}
            />
          ))}
          <path className="sb-ln sb-fine" d="M10 62 H96" />
          <path className="sb-ln sb-you" d="M10 62 H54" />
        </>
      ) : null}

      {id === "ASSISTED_EVAL_BAR" ? (
        <>
          <rect className="sb-ln" x={12} y={10} width={10} height={62} rx={2} />
          <rect className="sb-paper" x={13} y={38} width={8} height={33} />
          <path className="sb-ln sb-co" d="M8 38 H26" />
          <MiniGrid x={32} y={10} s={62} />
        </>
      ) : null}

      {id === "PLAY_OUT" ? (
        <>
          <MiniGrid x={10} y={14} s={58} />
          <path className="sb-ln sb-you" d="M26 58 L44 46 L60 48 L82 28" />
          <path className="sb-ln" d="M82 28 V10" />
          <path className="sb-ln sb-co" d="M82 10 h12 l-4 4 4 4 h-12" />
        </>
      ) : null}

      {id === "LESSON" ? (
        <>
          <rect
            className="sb-ln sb-paper"
            x={16}
            y={14}
            width={72}
            height={52}
            rx={4}
          />
          <path className="sb-ln sb-fine" d="M52 14 V66" />
          <path className="sb-ln sb-you" d="M24 30 H44 M24 40 H40" />
          <MiniGrid x={58} y={24} s={24} />
        </>
      ) : null}

      {id === "KEPT" ? (
        <>
          <rect
            className="sb-ln sb-paper"
            x={22}
            y={18}
            width={60}
            height={48}
            rx={4}
          />
          <path className="sb-ln sb-you" d="M40 18 V10 H64 V18" />
          <path className="sb-ln sb-co" d="M38 42 L48 52 L66 32" />
        </>
      ) : null}

      {id === "BENCHMARK" ? (
        <>
          <MiniGrid x={14} y={16} s={48} />
          <path className="sb-ln sb-co" d="M70 52 H92 M70 40 H88 M70 28 H94" />
          <circle className="sb-you-f" cx={74} cy={28} r={3} />
        </>
      ) : null}

      {id === "OPENINGS" ? (
        <>
          <MiniGrid x={14} y={16} s={48} />
          <path className="sb-ln sb-you" d="M68 52 L78 40 L90 42" />
          <path className="sb-ln sb-co" d="M68 28 L80 22 L92 26" />
        </>
      ) : null}
    </svg>
  );
}
