import { useCallback, useEffect, useState } from "react";
import {
  hasPlace,
  settleAt,
  showScreen,
  swapScreen,
  type NavKind,
  type Place,
} from "./transition";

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

function announce(): void {
  window.dispatchEvent(new Event(NAVIGATE_EVENT));
}

const isWorkbench = (pathname: string) =>
  pathname.startsWith("/session") && !pathname.endsWith("/summary");

function navKind(from: string, to: string): NavKind {
  if (isWorkbench(to)) return isWorkbench(from) ? "page" : "open";
  return isWorkbench(from) ? "leave" : "page";
}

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
      showScreen(() => undefined, target.hash.slice(1));
    }
    return;
  }
  const from = window.location.pathname;
  remember();
  const place: Place = target.hash ? target.hash.slice(1) : 0;
  if (options?.replace) {
    window.history.replaceState(window.history.state, "", next);
    announce();
    settleAt(from === target.pathname && !target.hash ? null : place);
  } else {
    window.history.pushState({ at: nextEntry() }, "", next);
    if (from === target.pathname && target.hash) showScreen(announce, place);
    else swapScreen(navKind(from, target.pathname), announce, place);
  }
}

const here = () => `${window.location.pathname}${window.location.search}`;

/** Where each visit was scrolled to, so Back returns to the same place even when one screen was opened twice. */
const scrolls = new Map<string, number>();
let shownUrl = "";
let shownEntry = "";

const nextEntry = () => `${Date.now()}-${Math.random()}`;

function entry(): string {
  const state: unknown = window.history.state;
  return state !== null &&
    typeof state === "object" &&
    "at" in state &&
    typeof state.at === "string"
    ? state.at
    : `${here()}${window.location.hash}`;
}

function remember(): void {
  if (hasPlace()) scrolls.set(shownEntry, window.scrollY);
}

export function useLocation(): LocationSnapshot {
  const [loc, setLoc] = useState<LocationSnapshot>(readLocation);

  const sync = useCallback(() => {
    shownUrl = here();
    shownEntry = entry();
    setLoc(readLocation());
  }, []);

  useEffect(() => {
    window.addEventListener(NAVIGATE_EVENT, sync);
    return () => window.removeEventListener(NAVIGATE_EVENT, sync);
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

const RELOAD_KEY = "c2gm:scroll";

/** Where the first screen should stand: its part in the address, or where a reload left it. */
export function openingPlace(): Place {
  const saved = scrolls.get(entry());
  if (saved !== undefined) return saved;
  return window.location.hash ? window.location.hash.slice(1) : 0;
}

/** Back and forward move the same way as a click, unless the browser already drew the swipe itself. */
export function followHistory(): void {
  shownUrl = here();
  shownEntry = entry();
  // The first screen waits for its data, so the browser would restore a page that is not there yet.
  window.history.scrollRestoration = "manual";
  try {
    const left: unknown = JSON.parse(
      window.sessionStorage.getItem(RELOAD_KEY) ?? "null",
    );
    window.sessionStorage.removeItem(RELOAD_KEY);
    if (
      Array.isArray(left) &&
      left[0] === shownEntry &&
      typeof left[1] === "number"
    ) {
      scrolls.set(shownEntry, left[1]);
    }
  } catch {
    // Storage unavailable: the page opens at its top.
  }
  window.addEventListener("pagehide", () => {
    if (!hasPlace()) return;
    try {
      window.sessionStorage.setItem(
        RELOAD_KEY,
        JSON.stringify([shownEntry, window.scrollY]),
      );
    } catch {
      // Storage unavailable.
    }
  });
  // A link to a part of this page is a visit like any other, so Back can undo it.
  window.addEventListener("click", (event) => {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    ) {
      return;
    }
    const link =
      event.target instanceof Element
        ? event.target.closest<HTMLAnchorElement>('.scr a[href^="#"]')
        : null;
    if (!link || link.target) return;
    event.preventDefault();
    navigate(`${here()}${link.hash}`);
  });
  window.addEventListener("popstate", (event) => {
    const from = shownUrl.split("?")[0] ?? "";
    const to = window.location.pathname;
    remember();
    const place = openingPlace();
    if (event.hasUAVisualTransition || to === from) {
      showScreen(announce, place);
      return;
    }
    swapScreen(navKind(from, to), announce, place);
  });
}
