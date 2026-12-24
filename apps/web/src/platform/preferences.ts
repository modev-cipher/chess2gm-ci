export const PREFERENCE_KEYS = {
  soundEnabled: "soundEnabled",
  hapticsEnabled: "hapticsEnabled",
  theme: "theme",
  hideStreaks: "hideStreaks",
  hideRatings: "hideRatings",
  dailyReviewCap: "dailyReviewCap",
} as const;

export type StudyTheme = "dark" | "light";

export function resolveStudyTheme(raw: unknown): StudyTheme {
  return raw === "light" ? "light" : "dark";
}

export function applyStudyTheme(theme: StudyTheme): void {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.theme = theme === "light" ? "light" : "dark";
}

export interface PreferencesPort {
  get<T>(key: string): T | null;
  set<T>(key: string, value: T): boolean;
  isPersistent(): boolean;
}

export class MemoryPreferences implements PreferencesPort {
  private readonly store = new Map<string, string>();

  constructor(initial?: Readonly<Record<string, unknown>>) {
    if (initial) {
      for (const [key, value] of Object.entries(initial)) {
        this.store.set(key, JSON.stringify(value));
      }
    }
  }

  get<T>(key: string): T | null {
    const raw = this.store.get(key);
    if (raw === undefined) return null;
    try {
      return JSON.parse(raw) as T;
    } catch {
      return null;
    }
  }

  set<T>(key: string, value: T): boolean {
    this.store.set(key, JSON.stringify(value));
    return true;
  }

  isPersistent(): boolean {
    return false;
  }
}

const DEFAULT_PREFIX = "chess2gm.pref.";
const PROBE_KEY = "__chess2gm_storage_probe__";

export class LocalStoragePreferences implements PreferencesPort {
  private readonly memory = new Map<string, string>();
  private readonly prefix: string;
  private persistent: boolean;

  constructor(prefix = DEFAULT_PREFIX) {
    this.prefix = prefix;
    this.persistent = this.probeStorage();
  }

  private getStorage(): Storage | null {
    if (typeof window === "undefined") return null;
    return window.localStorage;
  }

  private probeStorage(): boolean {
    try {
      const storage = this.getStorage();
      if (!storage) return false;
      const probe = `${this.prefix}${PROBE_KEY}`;
      storage.setItem(probe, "1");
      const readBack = storage.getItem(probe);
      storage.removeItem(probe);
      return readBack === "1";
    } catch {
      return false;
    }
  }

  get<T>(key: string): T | null {
    if (this.persistent) {
      try {
        const storage = this.getStorage();
        if (storage) {
          const raw = storage.getItem(`${this.prefix}${key}`);
          if (raw === null) return null;
          this.memory.set(key, raw);
          return JSON.parse(raw) as T;
        }
      } catch {
        this.persistent = false;
      }
    }

    const fallback = this.memory.get(key);
    if (fallback === undefined) return null;
    try {
      return JSON.parse(fallback) as T;
    } catch {
      return null;
    }
  }

  set<T>(key: string, value: T): boolean {
    const serialized = JSON.stringify(value);
    this.memory.set(key, serialized);
    if (!this.persistent) {
      return false;
    }
    try {
      const storage = this.getStorage();
      if (!storage) {
        this.persistent = false;
        return false;
      }
      storage.setItem(`${this.prefix}${key}`, serialized);
      return true;
    } catch {
      this.persistent = false;
      return false;
    }
  }

  isPersistent(): boolean {
    return this.persistent;
  }
}
