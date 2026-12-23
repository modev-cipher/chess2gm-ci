import { useEffect, useState } from "react";
import type {
  EvidenceMode as AssistanceMode,
  RunStartView,
} from "@chess2gm/contracts";
import { clearAllIdbDrafts } from "../../platform/local.idb";
import { LocalStoragePreferences } from "../../platform/preferences";
import {
  normalizeDailyReviewCap,
  type DailyReviewCap,
} from "../study/studyPrefs";

export type { DailyReviewCap };

export interface ActiveBenchmarkSession {
  blockId: string;
  currentOrdinal: number;
  totalItems: number;
  currentRunId: string | null;
  mode?: AssistanceMode | undefined;
}

export interface LocalDraftBackup {
  runId: string;
  draftId: string | null;
  revision: number;
  snapshot: string;
  notes?: Record<string, string> | undefined;
  dirty: boolean;
  savedAtMs: number;
}

export interface SessionQueueEntry {
  runId: string | null;
  positionId: string | null;
  exerciseVersionId: string | null;
  drill: string;
  purpose: "PRACTICE" | "REVIEW";
  label: string;
  source: "plan" | "personal" | "lesson" | "curated";
  minutes: number | null;
  planId?: string | undefined;
  ordinal?: number | undefined;
  done?: boolean | undefined;
  outcome?: string | undefined;
  initialFault?: string | null | undefined;
  mode?: AssistanceMode | undefined;
}

export interface SessionQueueState {
  sessionId: string;
  mode: AssistanceMode;
  planId: string | null;
  minutes: number | null;
  currentIndex: number;
  entries: SessionQueueEntry[];
  startedAtMs: number;
}

export type BoardSurfaceType = "flat" | "wood" | "ebony";
export type BoardSwatch =
  "walnut" | "tan" | "leaf" | "vinyl" | "green" | "slate" | "diagram";
export type PieceSet = "hall" | "club" | "book";
export type BoardCoordsMode = "frame" | "inside" | "none";
export type NotationStyle = "figurine" | "letters";
export type MoveInputPref = "both" | "click" | "drag";
export type MotionPref = "system" | "off";

export interface WorkbenchPrefs {
  showClock: boolean;
  streakIntroSeen: boolean;
  defaultMode: AssistanceMode;
  boardType: BoardSurfaceType;
  boardTheme: BoardSwatch;
  boardSwatch: BoardSwatch;
  pieceSet: PieceSet;
  coordsMode: BoardCoordsMode;
  notationStyle: NotationStyle;
  moveInput: MoveInputPref;
  destFirst: boolean;
  motionPref: MotionPref;
  sessionMinutes: 15 | 25 | 45;
  eyeBreaks: boolean;
  soundEnabled: boolean;
  hapticsEnabled: boolean;
  dailyReviewCap: DailyReviewCap;
  hideStreaks: boolean;
  hideRatings: boolean;
}

export interface CheckpointAnchor {
  nodeId: string;
  ply: number;
  squares: string[];
  verified: boolean | null;
}

export const DEFAULT_PREFS: WorkbenchPrefs = {
  showClock: false,
  streakIntroSeen: false,
  defaultMode: "STANDARD",
  boardType: "wood",
  boardTheme: "walnut",
  boardSwatch: "walnut",
  pieceSet: "hall",
  coordsMode: "frame",
  notationStyle: "figurine",
  moveInput: "both",
  destFirst: true,
  motionPref: "system",
  sessionMinutes: 25,
  eyeBreaks: true,
  soundEnabled: false,
  hapticsEnabled: true,
  dailyReviewCap: 12,
  hideStreaks: false,
  hideRatings: false,
};

const PREFS_KEY = "c2gm:workbench-prefs";
const WIPE_CHANNEL = "c2gm:auth-wipe";
const WIPE_STORAGE_KEY = "c2gm:auth-wipe-ts";
const MAX_CACHED_RECORDS = 50;
const RECORD_TTL_MS = 14 * 24 * 60 * 60 * 1000;

let activePrincipalScope = "anon";

export function setActivePrincipalScope(
  principalId: string | null | undefined,
): void {
  const normalized =
    typeof principalId === "string" && principalId.trim().length > 0
      ? principalId.trim()
      : "anon";
  activePrincipalScope = normalized;
}

export function getActivePrincipalScope(): string {
  return activePrincipalScope;
}

function scopedPrefix(principalId?: string | null): string {
  const scope =
    typeof principalId === "string" && principalId.trim().length > 0
      ? principalId.trim()
      : activePrincipalScope;
  return `c2gm:p:${scope}:`;
}

function scopedKey(category: string, id?: string): string {
  const base = `${scopedPrefix()}${category}`;
  return id ? `${base}:${id}` : base;
}

interface StoredEnvelope<T> {
  v: 1;
  ts: number;
  data: T;
}

function readStorage(): Storage | null {
  try {
    return typeof window !== "undefined" ? window.localStorage : null;
  } catch {
    return null;
  }
}

function pruneCategory(storage: Storage, categoryPrefix: string): void {
  const now = Date.now();
  const entries: { key: string; ts: number }[] = [];
  for (let i = 0; i < storage.length; i += 1) {
    const key = storage.key(i);
    if (!key || !key.startsWith(categoryPrefix)) continue;
    try {
      const raw = storage.getItem(key);
      if (!raw) continue;
      const parsed = JSON.parse(raw) as Partial<StoredEnvelope<unknown>>;
      const ts = typeof parsed.ts === "number" ? parsed.ts : 0;
      if (ts > 0 && now - ts > RECORD_TTL_MS) {
        storage.removeItem(key);
      } else {
        entries.push({ key, ts });
      }
    } catch {
      storage.removeItem(key);
    }
  }
  if (entries.length > MAX_CACHED_RECORDS) {
    entries.sort((a, b) => a.ts - b.ts);
    const excess = entries.length - MAX_CACHED_RECORDS;
    for (let i = 0; i < excess; i += 1) {
      const target = entries[i];
      if (target) storage.removeItem(target.key);
    }
  }
}

function writeEnvelope<T>(
  category: string,
  id: string | undefined,
  data: T,
): void {
  const storage = readStorage();
  if (!storage) return;
  const key = scopedKey(category, id);
  const payload = JSON.stringify({
    v: 1,
    ts: Date.now(),
    data,
  } satisfies StoredEnvelope<T>);
  try {
    storage.setItem(key, payload);
    if (id) {
      pruneCategory(storage, `${scopedPrefix()}${category}:`);
    }
  } catch {
    pruneCategory(storage, `${scopedPrefix()}${category}:`);
    try {
      storage.setItem(key, payload);
    } catch {
      // Quota still full; best-effort cache.
    }
  }
}

function readEnvelope<T>(category: string, id?: string): T | null {
  const storage = readStorage();
  if (!storage) return null;
  const key = scopedKey(category, id);
  try {
    const raw = storage.getItem(key);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<StoredEnvelope<T>>;
    if (parsed.v === 1 && "data" in parsed) {
      if (
        typeof parsed.ts === "number" &&
        Date.now() - parsed.ts > RECORD_TTL_MS
      ) {
        storage.removeItem(key);
        return null;
      }
      return (parsed.data as T) ?? null;
    }
    return parsed as T;
  } catch {
    return null;
  }
}

function removeKey(category: string, id?: string): void {
  const storage = readStorage();
  if (!storage) return;
  try {
    storage.removeItem(scopedKey(category, id));
  } catch {
    // Ignore.
  }
}

export function clearPrincipalLocalState(
  principalId?: string | null,
  options?: { eraseLinkedHandles?: boolean; broadcast?: boolean },
): void {
  const storage = readStorage();
  if (storage) {
    const prefixes = [
      "c2gm:run:",
      "c2gm:draft:",
      "c2gm:anchors:",
      "c2gm:cmd:",
      "c2gm:session-queue",
      "c2gm:benchmark-active",
      "c2gm:progress-seen",
      scopedPrefix(principalId),
    ];
    if (!principalId) {
      prefixes.push("c2gm:p:");
    }
    const toRemove: string[] = [];
    for (let i = 0; i < storage.length; i += 1) {
      const key = storage.key(i);
      if (!key) continue;
      if (prefixes.some((p) => key.startsWith(p))) {
        toRemove.push(key);
      } else if (
        options?.eraseLinkedHandles &&
        key.startsWith("chess2gm.pref.linkedHandle.")
      ) {
        toRemove.push(key);
      }
    }
    for (const key of toRemove) {
      try {
        storage.removeItem(key);
      } catch {
        // Ignore.
      }
    }
  }
  try {
    if (typeof window !== "undefined" && window.sessionStorage) {
      const ss = window.sessionStorage;
      const toRemove: string[] = [];
      for (let i = 0; i < ss.length; i += 1) {
        const key = ss.key(i);
        if (
          key &&
          (key.startsWith("c2gm.home.plan.") ||
            key.startsWith("c2gm:auth-redirect:"))
        ) {
          toRemove.push(key);
        }
      }
      for (const key of toRemove) ss.removeItem(key);
    }
  } catch {
    // Ignore.
  }
  void clearAllIdbDrafts().catch(() => {});

  if (options?.broadcast !== false && typeof window !== "undefined") {
    try {
      if (typeof BroadcastChannel !== "undefined") {
        const ch = new BroadcastChannel(WIPE_CHANNEL);
        ch.postMessage({
          type: "wipe",
          principalId: principalId ?? null,
          ts: Date.now(),
        });
        ch.close();
      }
    } catch {
      // BroadcastChannel unavailable.
    }
    try {
      storage?.setItem(WIPE_STORAGE_KEY, String(Date.now()));
    } catch {
      // Ignore.
    }
  }
}

export function subscribeCrossTabAuthWipe(onWipe: () => void): () => void {
  if (typeof window === "undefined") return () => {};
  let channel: BroadcastChannel | null = null;
  const onStorage = (ev: StorageEvent) => {
    if (ev.key === WIPE_STORAGE_KEY) {
      onWipe();
    }
  };
  window.addEventListener("storage", onStorage);
  try {
    if (typeof BroadcastChannel !== "undefined") {
      channel = new BroadcastChannel(WIPE_CHANNEL);
      channel.onmessage = () => {
        onWipe();
      };
    }
  } catch {
    channel = null;
  }
  return () => {
    window.removeEventListener("storage", onStorage);
    try {
      channel?.close();
    } catch {
      // Ignore.
    }
  };
}

export function saveRunStart(view: RunStartView): void {
  writeEnvelope("run", view.runId, view);
}

export function loadRunStart(runId: string): RunStartView | null {
  return readEnvelope<RunStartView>("run", runId);
}

export function saveLocalDraft(backup: LocalDraftBackup): void {
  writeEnvelope("draft", backup.runId, backup);
}

export function loadLocalDraft(runId: string): LocalDraftBackup | null {
  return readEnvelope<LocalDraftBackup>("draft", runId);
}

export function clearLocalDraft(runId: string): void {
  removeKey("draft", runId);
}

export function saveSessionQueue(queue: SessionQueueState): void {
  writeEnvelope("session-queue", undefined, queue);
}

export function loadSessionQueue(): SessionQueueState | null {
  return readEnvelope<SessionQueueState>("session-queue");
}

export function clearSessionQueue(): void {
  removeKey("session-queue");
}

export function getOrCreateCommandKey(scope: string, prefix: string): string {
  const existing = readEnvelope<string>("cmd", scope);
  if (existing) return existing;
  const key = `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
  writeEnvelope("cmd", scope, key);
  return key;
}

export function clearStoredCommandKey(scope: string): void {
  removeKey("cmd", scope);
}

export function loadAnchors(runId: string): CheckpointAnchor[] {
  return readEnvelope<CheckpointAnchor[]>("anchors", runId) ?? [];
}

export function saveAnchors(runId: string, anchors: CheckpointAnchor[]): void {
  writeEnvelope("anchors", runId, anchors);
}

export function loadActiveBenchmark(): ActiveBenchmarkSession | null {
  return readEnvelope<ActiveBenchmarkSession>("benchmark-active");
}

export function saveActiveBenchmark(
  session: ActiveBenchmarkSession | null,
): void {
  if (!session) {
    removeKey("benchmark-active");
    return;
  }
  writeEnvelope("benchmark-active", undefined, session);
}

const VALID_MODES = new Set<AssistanceMode>([
  "GUIDED",
  "STANDARD",
  "STRICT_OTB",
]);
const VALID_BOARD_TYPES = new Set<BoardSurfaceType>(["flat", "wood", "ebony"]);
const VALID_SWATCHES = new Set<BoardSwatch>([
  "walnut",
  "tan",
  "leaf",
  "vinyl",
  "green",
  "slate",
  "diagram",
]);
const VALID_PIECES = new Set<PieceSet>(["hall", "club", "book"]);
const VALID_COORDS = new Set<BoardCoordsMode>(["frame", "inside", "none"]);
const VALID_NOTATION = new Set<NotationStyle>(["figurine", "letters"]);
const VALID_INPUT = new Set<MoveInputPref>(["both", "click", "drag"]);
const VALID_MOTION = new Set<MotionPref>(["system", "off"]);
const VALID_MINUTES = new Set<15 | 25 | 45>([15, 25, 45]);

function parsePrefs(raw: unknown): WorkbenchPrefs {
  if (!raw || typeof raw !== "object") return { ...DEFAULT_PREFS };
  const obj = raw as Record<string, unknown>;
  const boardType = VALID_BOARD_TYPES.has(obj.boardType as BoardSurfaceType)
    ? (obj.boardType as BoardSurfaceType)
    : DEFAULT_PREFS.boardType;
  const boardSwatch = VALID_SWATCHES.has(obj.boardTheme as BoardSwatch)
    ? (obj.boardTheme as BoardSwatch)
    : VALID_SWATCHES.has(obj.boardSwatch as BoardSwatch)
      ? (obj.boardSwatch as BoardSwatch)
      : DEFAULT_PREFS.boardSwatch;
  return {
    showClock:
      typeof obj.showClock === "boolean"
        ? obj.showClock
        : DEFAULT_PREFS.showClock,
    streakIntroSeen:
      typeof obj.streakIntroSeen === "boolean"
        ? obj.streakIntroSeen
        : DEFAULT_PREFS.streakIntroSeen,
    defaultMode: VALID_MODES.has(obj.defaultMode as AssistanceMode)
      ? (obj.defaultMode as AssistanceMode)
      : DEFAULT_PREFS.defaultMode,
    boardType,
    boardTheme: boardSwatch,
    boardSwatch,
    pieceSet: VALID_PIECES.has(obj.pieceSet as PieceSet)
      ? (obj.pieceSet as PieceSet)
      : DEFAULT_PREFS.pieceSet,
    coordsMode: VALID_COORDS.has(obj.coordsMode as BoardCoordsMode)
      ? (obj.coordsMode as BoardCoordsMode)
      : DEFAULT_PREFS.coordsMode,
    notationStyle: VALID_NOTATION.has(obj.notationStyle as NotationStyle)
      ? (obj.notationStyle as NotationStyle)
      : DEFAULT_PREFS.notationStyle,
    moveInput: VALID_INPUT.has(obj.moveInput as MoveInputPref)
      ? (obj.moveInput as MoveInputPref)
      : DEFAULT_PREFS.moveInput,
    destFirst:
      typeof obj.destFirst === "boolean"
        ? obj.destFirst
        : DEFAULT_PREFS.destFirst,
    motionPref: VALID_MOTION.has(obj.motionPref as MotionPref)
      ? (obj.motionPref as MotionPref)
      : DEFAULT_PREFS.motionPref,
    sessionMinutes: VALID_MINUTES.has(obj.sessionMinutes as 15 | 25 | 45)
      ? (obj.sessionMinutes as 15 | 25 | 45)
      : DEFAULT_PREFS.sessionMinutes,
    eyeBreaks:
      typeof obj.eyeBreaks === "boolean"
        ? obj.eyeBreaks
        : DEFAULT_PREFS.eyeBreaks,
    soundEnabled:
      typeof obj.soundEnabled === "boolean"
        ? obj.soundEnabled
        : DEFAULT_PREFS.soundEnabled,
    hapticsEnabled:
      typeof obj.hapticsEnabled === "boolean"
        ? obj.hapticsEnabled
        : DEFAULT_PREFS.hapticsEnabled,
    dailyReviewCap: normalizeDailyReviewCap(
      "dailyReviewCap" in obj
        ? obj.dailyReviewCap
        : DEFAULT_PREFS.dailyReviewCap,
    ),
    hideStreaks:
      typeof obj.hideStreaks === "boolean"
        ? obj.hideStreaks
        : DEFAULT_PREFS.hideStreaks,
    hideRatings:
      typeof obj.hideRatings === "boolean"
        ? obj.hideRatings
        : DEFAULT_PREFS.hideRatings,
  };
}

export function applyBoardAndMotionPrefs(prefs: WorkbenchPrefs): void {
  if (typeof document === "undefined") return;
  const html = document.documentElement;
  if (prefs.boardType === "wood") {
    delete html.dataset.boardType;
  } else {
    html.dataset.boardType = prefs.boardType;
  }
  if (prefs.boardSwatch === "walnut") {
    delete html.dataset.board;
  } else {
    html.dataset.board = prefs.boardSwatch;
  }
  if (prefs.coordsMode === "frame") {
    delete html.dataset.coords;
  } else {
    html.dataset.coords = prefs.coordsMode;
  }
  if (prefs.motionPref === "off") {
    html.dataset.motion = "off";
  } else {
    delete html.dataset.motion;
  }
}

let memoryPrefs: WorkbenchPrefs | null = null;

export function loadWorkbenchPrefs(): WorkbenchPrefs {
  const storage = readStorage();
  if (!storage) {
    return memoryPrefs ? { ...memoryPrefs } : { ...DEFAULT_PREFS };
  }
  try {
    const raw = storage.getItem(PREFS_KEY);
    if (!raw) {
      return memoryPrefs ? { ...memoryPrefs } : { ...DEFAULT_PREFS };
    }
    const parsed = parsePrefs(JSON.parse(raw));
    memoryPrefs = parsed;
    return parsed;
  } catch {
    return memoryPrefs ? { ...memoryPrefs } : { ...DEFAULT_PREFS };
  }
}

export function saveWorkbenchPrefs(prefs: WorkbenchPrefs): void {
  const normalized = parsePrefs(prefs);
  memoryPrefs = normalized;
  const storage = readStorage();
  if (storage) {
    try {
      storage.setItem(PREFS_KEY, JSON.stringify(normalized));
      const platformPrefs = new LocalStoragePreferences();
      platformPrefs.set("soundEnabled", normalized.soundEnabled);
      platformPrefs.set("hapticsEnabled", normalized.hapticsEnabled);
    } catch {
      // Ignore.
    }
  }
  applyBoardAndMotionPrefs(normalized);
  if (typeof window !== "undefined") {
    window.dispatchEvent(
      new CustomEvent("c2gm:prefs-change", { detail: normalized }),
    );
  }
}

export function updateWorkbenchPrefs(patch: Partial<WorkbenchPrefs>): void {
  saveWorkbenchPrefs({ ...loadWorkbenchPrefs(), ...patch });
}

export function resetWorkbenchPrefs(): WorkbenchPrefs {
  const fresh = { ...DEFAULT_PREFS };
  saveWorkbenchPrefs(fresh);
  return fresh;
}

export function useWorkbenchPrefs(): WorkbenchPrefs {
  const [prefs, setPrefs] = useState<WorkbenchPrefs>(() =>
    loadWorkbenchPrefs(),
  );
  useEffect(() => {
    const onPrefsChange = (ev: Event) => {
      const detail = (ev as CustomEvent<WorkbenchPrefs | undefined>).detail;
      const next = detail ? parsePrefs(detail) : loadWorkbenchPrefs();
      applyBoardAndMotionPrefs(next);
      setPrefs(next);
    };
    const onStorage = (ev: StorageEvent) => {
      if (ev.key === PREFS_KEY || ev.key === null) {
        const next = loadWorkbenchPrefs();
        applyBoardAndMotionPrefs(next);
        setPrefs(next);
      }
    };
    window.addEventListener("c2gm:prefs-change", onPrefsChange);
    window.addEventListener("storage", onStorage);
    return () => {
      window.removeEventListener("c2gm:prefs-change", onPrefsChange);
      window.removeEventListener("storage", onStorage);
    };
  }, []);
  return prefs;
}

export function usePieceSet(): PieceSet {
  return useWorkbenchPrefs().pieceSet;
}
