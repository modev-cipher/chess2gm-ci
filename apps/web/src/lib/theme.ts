import { crossFade } from "./transition";

export type ThemePreference = "dark" | "light" | "system";

const PREF_KEY = "chess2gm.pref.theme";
const LEGACY_KEY = "c2gm-annotated-theme";

function normalizeTheme(raw: unknown): ThemePreference | null {
  if (raw === "light" || raw === "day") return "light";
  if (raw === "dark" || raw === "evening") return "dark";
  if (raw === "system") return "system";
  return null;
}

export function getTheme(): ThemePreference {
  try {
    const raw = window.localStorage.getItem(PREF_KEY);
    if (raw !== null) {
      try {
        const parsed = normalizeTheme(JSON.parse(raw));
        if (parsed) return parsed;
      } catch {
        const parsed = normalizeTheme(raw);
        if (parsed) return parsed;
      }
    }
    const legacy = normalizeTheme(window.localStorage.getItem(LEGACY_KEY));
    if (legacy) {
      window.localStorage.setItem(PREF_KEY, JSON.stringify(legacy));
      return legacy;
    }
  } catch {
    // Storage unavailable.
  }
  return "system";
}

export function resolveEffectiveTheme(pref: ThemePreference): "dark" | "light" {
  if (pref === "light") return "light";
  if (pref === "system") {
    if (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-color-scheme: light)").matches
    ) {
      return "light";
    }
  }
  return "dark";
}

/** The browser's own bar follows the device, so a theme chosen by hand has to be set on it too. */
function tintBrowserBar(pref: ThemePreference): void {
  const bars = Array.from(
    document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]'),
  );
  for (const bar of bars) bar.dataset.own ??= bar.content;
  const chosen = bars.find((bar) => bar.media.includes(pref))?.dataset.own;
  for (const bar of bars) bar.content = chosen ?? bar.dataset.own ?? "";
}

export function applyTheme(pref: ThemePreference): void {
  if (typeof document === "undefined") return;
  tintBrowserBar(pref);
  if (pref === "system") {
    delete document.documentElement.dataset.theme;
    return;
  }
  document.documentElement.dataset.theme = pref;
}

export function setTheme(pref: ThemePreference): void {
  try {
    window.localStorage.setItem(PREF_KEY, JSON.stringify(pref));
    window.localStorage.removeItem(LEGACY_KEY);
  } catch {
    // Storage unavailable.
  }
  crossFade(() => applyTheme(pref));
  if (typeof window !== "undefined") {
    window.dispatchEvent(
      new CustomEvent("c2gm:theme-change", { detail: pref }),
    );
  }
}

export function initTheme(): () => void {
  applyTheme(getTheme());
  if (typeof window === "undefined") return () => {};
  const mql =
    typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-color-scheme: light)")
      : null;
  const onMediaChange = () => {
    if (getTheme() === "system") applyTheme("system");
  };
  const onStorage = (ev: StorageEvent) => {
    if (ev.key === PREF_KEY || ev.key === LEGACY_KEY || ev.key === null) {
      applyTheme(getTheme());
    }
  };
  mql?.addEventListener?.("change", onMediaChange);
  window.addEventListener("storage", onStorage);
  return () => {
    mql?.removeEventListener?.("change", onMediaChange);
    window.removeEventListener("storage", onStorage);
  };
}

import { useCallback, useEffect, useState } from "react";

export type ThemeMode = ThemePreference;

export function useTheme(): [ThemeMode, (next: ThemeMode) => void] {
  const [mode, setModeState] = useState<ThemeMode>(() => getTheme());
  useEffect(() => {
    const sync = () => setModeState(getTheme());
    const onStorage = (ev: StorageEvent) => {
      if (ev.key === PREF_KEY || ev.key === LEGACY_KEY || ev.key === null)
        sync();
    };
    window.addEventListener("c2gm:theme-change", sync);
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener("c2gm:theme-change", sync);
      window.removeEventListener("storage", onStorage);
    };
  }, []);
  const update = useCallback((next: ThemeMode) => {
    setTheme(next);
    setModeState(next);
  }, []);
  return [mode, update];
}
