import {
  formatDayMonth,
  formatPlatformLabel,
  gameVerdict,
  timeControlTitle,
} from "../lib/format";
import { usePieceSet, useWorkbenchPrefs } from "../features/capture/localStore";
import { ListRow, type ListRowProps } from "./ListRow";

export interface GameRowData {
  platform: string;
  timeControlClass: string;
  playerColor: string;
  gameResult: string;
  playedAt: string | null;
  playerRating?: number | null | undefined;
  opponentRating?: number | null | undefined;
}

/** The side the player had: the king they defended, on its own square. */
export function SideTile({ side }: { side: "w" | "b" }) {
  const pieces = usePieceSet();
  return (
    <span className="tile is-side" data-side={side}>
      <img src={`/pieces/${pieces}/${side}K.svg`} alt="" />
    </span>
  );
}

export function GameRow({
  game,
  note,
  onPress,
  ...row
}: {
  game: GameRowData;
  /** What is still happening to this game. */
  note?: string | undefined;
} & Pick<
  ListRowProps,
  "actions" | "children" | "disabled" | "expanded" | "onPress"
>) {
  const { hideRatings } = useWorkbenchPrefs();
  const verdict = gameVerdict(game.gameResult, game.playerColor);
  const side = game.playerColor === "b" ? "b" : "w";
  const meta = [
    formatPlatformLabel(game.platform),
    game.playedAt ? formatDayMonth(game.playedAt) : null,
    note ?? null,
  ].filter((part): part is string => part !== null);
  return (
    <ListRow
      lead={<SideTile side={side} />}
      title={`${timeControlTitle(game.timeControlClass)}, ${side === "b" ? "Black" : "White"}`}
      sub={meta.join(", ")}
      value={
        <>
          {!hideRatings &&
          game.playerRating != null &&
          game.opponentRating != null ? (
            <span className="gm-vs">
              {game.playerRating} vs {game.opponentRating}
            </span>
          ) : null}
          <span className="gm-res" data-res={verdict ?? undefined}>
            {verdict ?? "No result"}
          </span>
        </>
      }
      hint={onPress ? "open" : undefined}
      onPress={onPress}
      {...row}
    />
  );
}
