export type RouteMatch =
  | { kind: "home" }
  | { kind: "session"; runId: string }
  | { kind: "sessionSummary"; sessionId: string }
  | { kind: "progress" }
  | { kind: "games" }
  | { kind: "archive" }
  | { kind: "settings" }
  | { kind: "foundation" }
  | { kind: "boardPreview" }
  | { kind: "capturePreview" }
  | { kind: "notFound"; pathname: string };

const STATIC_ROUTES: Readonly<Record<string, RouteMatch>> = {
  "/": { kind: "home" },
  "/progress": { kind: "progress" },
  "/games": { kind: "games" },
  "/archive": { kind: "archive" },
  "/settings": { kind: "settings" },
  "/dev/foundation": { kind: "foundation" },
  "/dev/board": { kind: "boardPreview" },
  "/dev/capture": { kind: "capturePreview" },
};

export interface NavItem {
  readonly to: string;
  readonly label: string;
  readonly matchKind: RouteMatch["kind"];
}

export const PRIMARY_NAV_ITEMS: readonly NavItem[] = [
  { to: "/", label: "Today", matchKind: "home" },
  { to: "/progress", label: "Progress", matchKind: "progress" },
  { to: "/games", label: "Games", matchKind: "games" },
  { to: "/archive", label: "Archive", matchKind: "archive" },
  { to: "/settings", label: "Settings", matchKind: "settings" },
];

export function normalizePathname(pathname: string): string {
  if (pathname.length > 1 && pathname.endsWith("/")) {
    return pathname.slice(0, -1);
  }
  return pathname || "/";
}

export function matchRoute(pathname: string): RouteMatch {
  const normalized = normalizePathname(pathname);
  const staticMatch = STATIC_ROUTES[normalized];
  if (staticMatch) {
    return staticMatch;
  }
  if (normalized.startsWith("/session/")) {
    const segment = normalized.slice("/session/".length);
    if (segment.length > 0 && !segment.includes("/")) {
      try {
        const runId = decodeURIComponent(segment);
        if (runId.length > 0) {
          return { kind: "session", runId };
        }
      } catch {
        return { kind: "notFound", pathname: normalized };
      }
    }
  }
  if (normalized.startsWith("/sessions/") && normalized.endsWith("/summary")) {
    const segment = normalized.slice(
      "/sessions/".length,
      normalized.length - "/summary".length,
    );
    if (segment.length > 0 && !segment.includes("/")) {
      try {
        const sessionId = decodeURIComponent(segment);
        if (sessionId.length > 0) {
          return { kind: "sessionSummary", sessionId };
        }
      } catch {
        return { kind: "notFound", pathname: normalized };
      }
    }
  }
  return { kind: "notFound", pathname: normalized };
}
