export type GamePlatform = "LICHESS" | "CHESS_COM";

export const HANDLE_RE = /^[a-zA-Z0-9_-]{2,30}$/;

const PROFILE_LINKS: ReadonlyArray<[RegExp, GamePlatform]> = [
  [/^(?:https?:\/\/)?(?:www\.)?lichess\.org\/@\/([^/?#\s]+)/i, "LICHESS"],
  [
    /^(?:https?:\/\/)?(?:www\.)?chess\.com\/(?:[a-z]{2}(?:-[a-z]{2})?\/)?member\/([^/?#\s]+)/i,
    "CHESS_COM",
  ],
];

/** Accepts a username or a pasted profile link; a link also says which site it is. */
export function readPlayerHandle(raw: string): {
  handle: string;
  platform: GamePlatform | null;
} {
  const text = raw.trim();
  for (const [pattern, platform] of PROFILE_LINKS) {
    const handle = pattern.exec(text)?.[1];
    if (handle) return { handle, platform };
  }
  return { handle: text.replace(/^@/, ""), platform: null };
}
