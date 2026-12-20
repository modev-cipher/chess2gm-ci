import type { AssistanceMode } from "./router";

const MODE_LABELS: Record<AssistanceMode, string> = {
  GUIDED: "Guided",
  STANDARD: "Standard",
  STRICT_OTB: "Strict OTB",
};

export const ASSISTANCE_MODES: readonly AssistanceMode[] = [
  "GUIDED",
  "STANDARD",
  "STRICT_OTB",
];

export const MODE_ABOUT: Record<AssistanceMode, string> = {
  GUIDED: "Moves checked; destinations and your last moves drawn.",
  STANDARD: "Moves checked; each move flashes once.",
  STRICT_OTB: "Nothing checked or drawn until you submit.",
};

export function modeLabel(mode: AssistanceMode | string): string {
  if (mode === "GUIDED" || mode === "STANDARD" || mode === "STRICT_OTB") {
    return MODE_LABELS[mode];
  }
  return mode;
}

export function formatLongDate(date: Date): string {
  const weekday = new Intl.DateTimeFormat("en-GB", { weekday: "long" }).format(
    date,
  );
  const day = new Intl.DateTimeFormat("en-GB", { day: "numeric" }).format(date);
  const month = new Intl.DateTimeFormat("en-GB", { month: "long" }).format(
    date,
  );
  return `${weekday}, ${day} ${month}`;
}

export function formatShortWeek(isoDate: string): string {
  const parsed = new Date(`${isoDate}T00:00:00Z`);
  if (Number.isNaN(parsed.getTime())) return isoDate;
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    timeZone: "UTC",
  }).format(parsed);
}

export function formatBaselinePeriod(
  startIso: string | null,
  endIso: string | null,
): string | null {
  if (!startIso || !endIso) return null;
  const start = new Date(startIso);
  const end = new Date(endIso);
  if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) return null;
  const fmt = new Intl.DateTimeFormat("en-GB", {
    month: "short",
    timeZone: "UTC",
  });
  const s = fmt.format(start);
  const e = fmt.format(end);
  return s === e ? s : `${s}–${e}`;
}

export function formatPlanPrice(amountCents: number, currency: string): string {
  const code = currency.trim().toUpperCase() || "USD";
  const amount = amountCents / 100;
  try {
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: code,
      minimumFractionDigits: amountCents % 100 === 0 ? 0 : 2,
      maximumFractionDigits: 2,
    }).format(amount);
  } catch {
    return `${amount} ${code}`;
  }
}

export function formatTimeControlLabel(tc: string): string {
  switch (tc.toUpperCase()) {
    case "BULLET":
      return "bullet";
    case "BLITZ":
      return "blitz";
    case "RAPID":
      return "rapid";
    case "CLASSICAL":
      return "classical";
    default:
      return tc.toLowerCase();
  }
}

export function formatPlatformLabel(platform: string): string {
  switch (platform.toUpperCase()) {
    case "LICHESS":
      return "Lichess";
    case "CHESS_COM":
      return "Chess.com";
    default:
      return platform;
  }
}

export function formatShortDateTime(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso;
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  }).format(parsed);
}

export function skillLabel(skill: string): string {
  const lower = skill.toLowerCase().replace(/_/g, " ");
  return lower.charAt(0).toUpperCase() + lower.slice(1);
}

export function pluralize(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

export function formatDayMonth(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso.slice(0, 10);
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    timeZone: "UTC",
  }).format(parsed);
}

export function timeControlTitle(tcClass: string): string {
  const label = formatTimeControlLabel(tcClass);
  return label.charAt(0).toUpperCase() + label.slice(1);
}

export type GameVerdict = "Won" | "Lost" | "Draw";

export function gameVerdict(
  gameResult: string,
  playerColor: string,
): GameVerdict | null {
  if (gameResult === "1/2-1/2" || gameResult === "½-½") return "Draw";
  const white = gameResult === "1-0";
  const black = gameResult === "0-1";
  if (!white && !black) return null;
  if (playerColor === "w") return white ? "Won" : "Lost";
  if (playerColor === "b") return black ? "Won" : "Lost";
  return null;
}

const FIGURINE_MAP: Record<string, string> = {
  K: "♔",
  Q: "♕",
  R: "♖",
  B: "♗",
  N: "♘",
};

export function formatNotation(
  san: string,
  style: "figurine" | "letters",
): string {
  if (style !== "figurine" || !san) return san;
  return san.replace(/^([KQRBN])|=([KQRBN])/g, (match, lead, promo) => {
    if (lead && FIGURINE_MAP[lead]) return FIGURINE_MAP[lead];
    if (promo && FIGURINE_MAP[promo]) return `=${FIGURINE_MAP[promo]}`;
    return match;
  });
}
