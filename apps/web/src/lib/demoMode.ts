const KEY = "chess2gm.demo";
export const DEMO_STATE_KEY = "chess2gm.demo.state";

/** Sample data for looking around a local build. Production builds never read it. */
export function isDemoOn(): boolean {
  if (!import.meta.env.DEV) return false;
  try {
    return window.localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

export function enterDemo(): void {
  window.localStorage.setItem(KEY, "on");
  window.localStorage.removeItem(DEMO_STATE_KEY);
  window.location.assign("/today");
}

export function leaveDemo(): void {
  window.localStorage.removeItem(KEY);
  window.localStorage.removeItem(DEMO_STATE_KEY);
  window.location.assign("/today");
}
