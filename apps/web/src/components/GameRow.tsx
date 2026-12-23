import type { ReactNode } from "react";
import {
  formatDayMonth,
  formatPlatformLabel,
  gameVerdict,
  timeControlTitle,
} from "../lib/format";

export interface GameRowData {
  platform: string;
  timeControlClass: string;
  playerColor: string;
  gameResult: string;
  playedAt: string | null;
  playerRating?: number | null | undefined;
  opponentRating?: number | null | undefined;
}

export function GameRow({
  game,
  showPlatform = true,
  action,
  children,
}: {
  game: GameRowData;
  showPlatform?: boolean;
  action?: ReactNode;
  children?: ReactNode;
}) {
  const verdict = gameVerdict(game.gameResult, game.playerColor);
  const side = game.playerColor === "b" ? "Black" : "White";
  const meta = [
    showPlatform ? formatPlatformLabel(game.platform) : null,
    game.playedAt ? formatDayMonth(game.playedAt) : null,
    game.playerRating != null && game.opponentRating != null
      ? `${game.playerRating} vs ${game.opponentRating}`
      : null,
  ].filter((part): part is string => part !== null);
  return (
    <li>
      <div>
        <b className="co-g-t">
          {timeControlTitle(game.timeControlClass)} · {side}
        </b>
        {meta.length > 0 ? <p className="co-g-m">{meta.join(" · ")}</p> : null}
      </div>
      <span className={verdict === "Won" ? "co-g-r won" : "co-g-r"}>
        {verdict ?? "Result not recorded"}
      </span>
      {action !== undefined ? <div className="co-g-a">{action}</div> : null}
      {children}
    </li>
  );
}
