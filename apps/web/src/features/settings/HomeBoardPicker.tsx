import { Board } from "../../components/Board";
import { useWorkbenchPrefs } from "../capture/localStore";
import { activeHomeBoard, chooseHomeBoard, HOME_BOARDS } from "./homeBoards";

const SAMPLE_FEN =
  "r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1";

export function HomeBoardPicker({ label }: { label: string }) {
  const prefs = useWorkbenchPrefs();
  const active = activeHomeBoard(prefs);
  return (
    <div className="hb" role="group" aria-label={label}>
      {HOME_BOARDS.map(({ id, name, about, look }) => (
        <button
          key={id}
          type="button"
          className="hb-o"
          aria-pressed={active === id}
          data-testid={`home-board-${id}`}
          onClick={() => chooseHomeBoard(id)}
        >
          <span
            className="hb-b"
            data-board-type={look.boardType}
            data-board={look.boardTheme}
            data-coords={look.coordsMode}
            aria-hidden="true"
          >
            <Board fen={SAMPLE_FEN} pieceSet={look.pieceSet} label="" />
          </span>
          <span className="hb-n">{name}</span>
          <span className="hb-a">{about}</span>
        </button>
      ))}
    </div>
  );
}
