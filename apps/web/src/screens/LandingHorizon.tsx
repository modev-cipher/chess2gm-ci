import { useEffect, useRef, useState } from "react";
import { Board, type BoardArrow, type PlacedPiece } from "../components/Board";
import { Horizon, HorizonKnight } from "../components/Horizon";
import { pulse } from "../lib/light";

const START: readonly PlacedPiece[] = [
  { id: "bR", code: "bR", square: "d8" },
  { id: "bK", code: "bK", square: "g8" },
  { id: "bPb", code: "bP", square: "b7" },
  { id: "bPf", code: "bP", square: "f7" },
  { id: "bPg", code: "bP", square: "g7" },
  { id: "bPh", code: "bP", square: "h7" },
  { id: "bQ", code: "bQ", square: "d4" },
  { id: "wQ", code: "wQ", square: "b3" },
  { id: "wPa", code: "wP", square: "a2" },
  { id: "wPf", code: "wP", square: "f2" },
  { id: "wPg", code: "wP", square: "g2" },
  { id: "wPh", code: "wP", square: "h2" },
  { id: "wR", code: "wR", square: "c1" },
  { id: "wK", code: "wK", square: "g1" },
];

interface Step {
  no: string;
  san: string;
  text: string;
  move: { id: string; from: string; to: string; takes?: string } | null;
}

const STEPS: readonly Step[] = [
  {
    no: "",
    san: "White to move",
    text: "The pawn on b7 looks free.",
    move: null,
  },
  {
    no: "24.",
    san: "Qxb7",
    text: "You take it, and stop looking here.",
    move: { id: "wQ", from: "b3", to: "b7", takes: "bPb" },
  },
  {
    no: "24…",
    san: "Qd1+",
    text: "One move past your horizon.",
    move: { id: "bQ", from: "d4", to: "d1" },
  },
  {
    no: "25.",
    san: "Rxd1",
    text: "The only legal move.",
    move: { id: "wR", from: "c1", to: "d1", takes: "bQ" },
  },
  {
    no: "25…",
    san: "Rxd1#",
    text: "Checkmate. The pawn was never free.",
    move: { id: "bR", from: "d8", to: "d1", takes: "wR" },
  },
];

const LAST = STEPS.length - 1;
const SEEN = 1;
const PLAY_AT_MS = [900, 2400, 3500, 4600];

function piecesAfter(step: number): PlacedPiece[] {
  let pieces = [...START];
  for (const { move } of STEPS.slice(0, step + 1)) {
    if (!move) continue;
    pieces = pieces
      .filter((p) => p.id !== move.takes)
      .map((p) => (p.id === move.id ? { ...p, square: move.to } : p));
  }
  return pieces;
}

function arrowFor(step: number): BoardArrow[] {
  const move = STEPS[step]?.move;
  if (!move) return [];
  return [
    { from: move.from, to: move.to, kind: step <= SEEN ? "you" : "coach" },
  ];
}

export function useHorizonDemo() {
  const [step, setStep] = useState(0);
  const touched = useRef(false);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setStep(SEEN + 1);
      return;
    }
    const timers = PLAY_AT_MS.map((ms, i) =>
      window.setTimeout(() => {
        if (!touched.current) setStep(i + 1);
      }, ms),
    );
    return () => timers.forEach((id) => window.clearTimeout(id));
  }, []);

  const choose = (next: number) => {
    touched.current = true;
    setStep(next);
  };
  return { step, choose };
}

/**
 * The line around the board: what the player saw on one side, what lay past
 * their horizon on the other.
 */
export function HorizonStage({
  step,
  onChoose,
}: {
  step: number;
  onChoose: (step: number) => void;
}) {
  const board = useRef<HTMLElement>(null);
  const current = STEPS[step] ?? STEPS[0]!;
  const past = step > SEEN;

  useEffect(() => {
    if (step === SEEN) pulse(board.current, "player");
    if (step === LAST) pulse(board.current);
  }, [step]);

  const side = (title: string, from: number, to: number, here: boolean) => (
    <div className={from > SEEN ? "lh-side is-past" : "lh-side is-seen"}>
      <h2>{title}</h2>
      <ol>
        {STEPS.slice(from, to + 1).map((s, n) => {
          const i = from + n;
          return (
            <li key={s.san}>
              <button
                type="button"
                aria-pressed={i === step}
                data-reached={i <= step}
                onClick={() => onChoose(i)}
              >
                <span className="lh-no">{s.no}</span>
                {s.san}
              </button>
            </li>
          );
        })}
      </ol>
      <p className="lh-text">{here ? current.text : ""}</p>
    </div>
  );
  return (
    <div className={past ? "lh is-past" : "lh"}>
      <Horizon />
      <HorizonKnight
        past={past}
        onPress={() => onChoose(past ? SEEN : SEEN + 1)}
      />
      {side("You saw", 1, SEEN, !past)}
      <figure className="lh-board" ref={board}>
        <Board
          fen=""
          placed={piecesAfter(step)}
          arrows={arrowFor(step)}
          label={`Example position. ${current.no}${current.san}. ${current.text}`}
        />
      </figure>
      {side("Past your horizon", SEEN + 1, LAST, past)}
    </div>
  );
}
