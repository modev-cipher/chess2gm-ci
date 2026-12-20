import { useCallback, useEffect, useState } from "react";

export type AppRoute =
  | "/"
  | "/today"
  | "/drills"
  | "/drills/repertoire"
  | "/train"
  | "/games"
  | "/progress"
  | "/archive"
  | "/about"
  | "/settings"
  | "/plan"
  | "/start"
  | "/auth/complete"
  | "/session"
  | "/sessions/summary"
  | "/dev/foundation"
  | "/dev/board"
  | "/dev/capture";

export type AssistanceMode = "GUIDED" | "STANDARD" | "STRICT_OTB";

export type FixturePreset =
  | "signed"
  | "guest"
  | "forming"
  | "signedout"
  | "train"
  | "games"
  | "settings"
  | "plan"
  | "start"
  | "guest-decision"
  | "parked"
  | "workbench-guided"
  | "workbench-standard"
  | "workbench-strict"
  | "workbench-closed"
  | "auditing"
  | "blind-check"
  | "self-check"
  | "pinpoint"
  | "sparring"
  | "receipt"
  | "immediate"
  | "playout"
  | "summary";

export interface ParsedRoute {
  route: AppRoute | null;
  runId: string | null;
  sessionId: string | null;
  isSummary: boolean;
  authProvider: string | null;
}

export interface LocationSnapshot {
  pathname: string;
  search: string;
  hash: string;
}

const NAVIGATE_EVENT = "c2gm:navigate";

function readLocation(): LocationSnapshot {
  return {
    pathname: window.location.pathname,
    search: window.location.search,
    hash: window.location.hash,
  };
}

function safeDecodeSegment(raw: string): string | null {
  try {
    const decoded = decodeURIComponent(raw);
    return decoded && !decoded.includes("/") ? decoded : null;
  } catch {
    return null;
  }
}

export function parseRoute(pathname: string): ParsedRoute {
  const empty: Omit<ParsedRoute, "route"> = {
    runId: null,
    sessionId: null,
    isSummary: false,
    authProvider: null,
  };
  if (pathname === "/" || pathname === "") {
    return { route: "/", ...empty };
  }
  if (pathname === "/today") {
    return { route: "/today", ...empty };
  }
  if (pathname === "/drills") {
    return { route: "/drills", ...empty };
  }
  if (pathname === "/drills/repertoire") {
    return { route: "/drills/repertoire", ...empty };
  }
  if (pathname === "/train") {
    return { route: "/train", ...empty };
  }
  if (pathname === "/games") {
    return { route: "/games", ...empty };
  }
  if (pathname === "/progress") {
    return { route: "/progress", ...empty };
  }
  if (pathname === "/archive") {
    return { route: "/archive", ...empty };
  }
  if (pathname === "/about") {
    return { route: "/about", ...empty };
  }
  if (pathname === "/settings") {
    return { route: "/settings", ...empty };
  }
  if (pathname === "/plan") {
    return { route: "/plan", ...empty };
  }
  if (pathname === "/start") {
    return { route: "/start", ...empty };
  }
  if (pathname === "/dev/foundation") {
    return { route: "/dev/foundation", ...empty };
  }
  if (pathname === "/dev/board") {
    return { route: "/dev/board", ...empty };
  }
  if (pathname === "/dev/capture") {
    return { route: "/dev/capture", ...empty };
  }
  if (pathname === "/session" || pathname === "/session/new") {
    return { route: "/session", ...empty };
  }
  if (pathname === "/session/summary") {
    return {
      route: "/session",
      runId: null,
      sessionId: null,
      isSummary: true,
      authProvider: null,
    };
  }
  if (pathname.startsWith("/session/")) {
    const rest = safeDecodeSegment(pathname.slice("/session/".length));
    if (rest) {
      return {
        route: "/session",
        runId: rest,
        sessionId: null,
        isSummary: false,
        authProvider: null,
      };
    }
  }
  if (pathname.startsWith("/sessions/") && pathname.endsWith("/summary")) {
    const sid = safeDecodeSegment(
      pathname.slice("/sessions/".length, -"/summary".length),
    );
    if (sid) {
      return {
        route: "/sessions/summary",
        runId: null,
        sessionId: sid,
        isSummary: true,
        authProvider: null,
      };
    }
  }
  if (pathname.startsWith("/auth/") && pathname.endsWith("/complete")) {
    const provider = safeDecodeSegment(
      pathname.slice("/auth/".length, -"/complete".length),
    );
    if (provider) {
      return {
        route: "/auth/complete",
        runId: null,
        sessionId: null,
        isSummary: false,
        authProvider: provider,
      };
    }
  }
  return { route: null, ...empty };
}

export function normalizeRoute(pathname: string): AppRoute | null {
  return parseRoute(pathname).route;
}

export function navigate(
  to: string,
  options?: { replace?: boolean | undefined },
): void {
  const target = new URL(to, window.location.origin);
  const next = `${target.pathname}${target.search}${target.hash}`;
  const current = `${window.location.pathname}${window.location.search}${window.location.hash}`;
  if (next === current) {
    if (target.hash) {
      const el = document.getElementById(target.hash.slice(1));
      el?.scrollIntoView();
    }
    return;
  }
  if (options?.replace) {
    window.history.replaceState(null, "", next);
  } else {
    window.history.pushState(null, "", next);
  }
  window.dispatchEvent(new Event(NAVIGATE_EVENT));
  if (target.hash) {
    requestAnimationFrame(() => {
      const el = document.getElementById(target.hash.slice(1));
      el?.scrollIntoView();
    });
  } else {
    window.scrollTo(0, 0);
  }
}

export function useLocation(): LocationSnapshot {
  const [loc, setLoc] = useState<LocationSnapshot>(readLocation);

  const sync = useCallback(() => {
    setLoc(readLocation());
  }, []);

  useEffect(() => {
    window.addEventListener("popstate", sync);
    window.addEventListener(NAVIGATE_EVENT, sync);
    return () => {
      window.removeEventListener("popstate", sync);
      window.removeEventListener(NAVIGATE_EVENT, sync);
    };
  }, [sync]);

  return loc;
}

export function parseAssistanceMode(search: string): AssistanceMode {
  const mode = new URLSearchParams(search).get("mode");
  if (mode === "GUIDED" || mode === "STANDARD" || mode === "STRICT_OTB") {
    return mode;
  }
  return "STANDARD";
}

export function parseFixturePreset(search: string): FixturePreset | null {
  if (!import.meta.env.DEV) return null;
  const raw = new URLSearchParams(search).get("fixtures");
  switch (raw) {
    case "signed":
    case "guest":
    case "forming":
    case "signedout":
    case "train":
    case "games":
    case "settings":
    case "plan":
    case "start":
    case "guest-decision":
    case "parked":
    case "workbench-guided":
    case "workbench-standard":
    case "workbench-strict":
    case "workbench-closed":
    case "auditing":
    case "blind-check":
    case "self-check":
    case "pinpoint":
    case "sparring":
    case "receipt":
    case "immediate":
    case "playout":
    case "summary":
      return raw;
    default:
      return null;
  }
}

export function buildAppHref(path: string, search: string): string {
  const fixture = parseFixturePreset(search);
  if (!fixture) return path;
  return path.includes("?")
    ? `${path}&fixtures=${fixture}`
    : `${path}?fixtures=${fixture}`;
}
