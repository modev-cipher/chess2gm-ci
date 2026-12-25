import {
  ReplayResultSchema,
  type ReplayResult,
  type Terminal,
  type TrainingHistory,
  type TrainingNode,
} from "@chess2gm/contracts";
import { z } from "zod";

export type PositionHistory = TrainingHistory;

export const MoveCorruptionSchema = z
  .enum([
    "GHOST_ORIGIN",
    "PIN_BREACH",
    "BLOCKED_RAY",
    "UNRESOLVED_CHECK",
    "ILLEGAL_GEOMETRY",
    "INHERITED",
  ])
  .nullable();

export type MoveCorruption = Exclude<
  z.infer<typeof MoveCorruptionSchema>,
  null
>;

export type NodeLegality = {
  strictlyLegal: boolean;
  strictFen: string | null;
  firstCorruptionPly: number | null;
  corruption: MoveCorruption | null;
};

export const ALL_SQUARES: readonly string[] = Array.from(
  { length: 64 },
  (_, index) => {
    const file = String.fromCharCode(97 + (index % 8));
    const rank = String(8 - Math.floor(index / 8));
    return `${file}${rank}`;
  },
);

const NodeLegalityMapSchema = z.record(
  z.string(),
  z.object({
    strictlyLegal: z.boolean(),
    strictFen: z.string().nullable(),
    firstCorruptionPly: z.number().int().min(1).nullable(),
    corruption: MoveCorruptionSchema,
  }),
);

const LegalMovesResponseSchema = z.object({
  moves: z.array(z.string()),
});

const ApplyMoveResponseSchema = z.object({
  san: z.string().nullable().optional(),
  fen: z.string(),
  terminal: z.enum(["CHECKMATE", "STALEMATE", "DRAW", "NONE"]),
  pieces: z.record(z.string(), z.string()),
});

const SnapshotValidatedSchema = z.object({
  snapshotSha256: z.string(),
  canonicalJson: z.string(),
});

const SanLineResponseSchema = z.object({
  moves: z.array(
    z.object({
      uci: z.string(),
      san: z.string(),
      check: z.boolean(),
      checkmate: z.boolean(),
    }),
  ),
  firstIllegalPly: z.number().int().positive().nullable(),
});

export interface LegalMoveResult {
  uci: string;
  lastLegalFen: string;
  terminal: Terminal;
  pieces: Record<string, string>;
  san?: string;
}

export interface LegalMoverOption {
  from: string;
  to: string;
  piece: string;
  uci: string;
  fen: string;
  isPromotion: boolean;
  lastLegalFen: string;
  terminal: Terminal;
  pieces: Record<string, string>;
}

export type TryMoveResult =
  | {
      kind: "legal";
      uci: string;
      fen: string;
      terminal: Terminal;
      pieces: Record<string, string>;
      san?: string;
      move: LegalMoveResult;
    }
  | { kind: "needs_promotion"; from: string; to: string; options: string[] }
  | { kind: "illegal"; reason: MoveCorruption };

interface PendingRequest {
  resolve: (payload: string) => void;
  reject: (reason: Error) => void;
}

export class DomainWorkerError extends Error {
  readonly code: string;
  constructor(code: string) {
    super(`Domain worker error: ${code}`);
    this.code = code;
  }
}

let workerInstance: Worker | null = null;
let nextRequestId = 1;
const pending = new Map<number, PendingRequest>();

const legalMovesCache = new Map<string, string[]>();
const applyCache = new Map<string, LegalMoveResult>();
const sanCache = new Map<string, string>();

function setBoundedCache<T>(map: Map<string, T>, key: string, value: T): T {
  if (map.size >= 500) {
    const oldest = map.keys().next().value;
    if (oldest !== undefined) map.delete(oldest);
  }
  map.set(key, value);
  return value;
}

function resetWorker(reason: string): void {
  const w = workerInstance;
  workerInstance = null;
  if (w) {
    try {
      w.terminate();
    } catch {
      // Ignore termination errors.
    }
  }
  const err = new DomainWorkerError(reason);
  for (const [, waiter] of pending) {
    waiter.reject(err);
  }
  pending.clear();
}

function getWorker(): Worker {
  if (!workerInstance) {
    const w = new Worker(new URL("../domain.worker.ts", import.meta.url), {
      type: "module",
    });
    w.onmessage = (event: MessageEvent<unknown>) => {
      const msg = event.data as
        | { requestId: number; status: "ok"; payload: string }
        | { requestId: number; status: "error"; code?: string };
      if (!msg || typeof msg.requestId !== "number") return;
      const waiter = pending.get(msg.requestId);
      if (!waiter) return;
      pending.delete(msg.requestId);
      if (msg.status === "ok") {
        waiter.resolve(msg.payload);
      } else {
        waiter.reject(new DomainWorkerError(msg.code ?? "INVALID_REPLAY"));
      }
    };
    w.onerror = () => {
      resetWorker("WORKER_FAILED");
    };
    w.onmessageerror = () => {
      resetWorker("WORKER_MESSAGE_ERROR");
    };
    workerInstance = w;
  }
  return workerInstance;
}

function callWorker(operation: string, payload: string): Promise<string> {
  const requestId = nextRequestId++;
  return new Promise((resolve, reject) => {
    pending.set(requestId, { resolve, reject });
    try {
      getWorker().postMessage({ requestId, operation, payload });
    } catch {
      pending.delete(requestId);
      resetWorker("WORKER_POST_FAILED");
      reject(new DomainWorkerError("WORKER_POST_FAILED"));
    }
  });
}

export function fenTurn(fen: string): "w" | "b" {
  const parts = fen.trim().split(/\s+/);
  return parts[1] === "b" ? "b" : "w";
}

export function fenMoveNumber(fen: string): number {
  const parts = fen.trim().split(/\s+/);
  const parsed = Number.parseInt(parts[5] ?? "1", 10);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 1;
}

export function fenPieces(fen: string): Map<string, string> {
  const placement = fen.trim().split(/\s+/)[0] ?? "";
  const map = new Map<string, string>();
  const ranks = placement.split("/");
  for (let r = 0; r < ranks.length && r < 8; r += 1) {
    const row = ranks[r] ?? "";
    let file = 0;
    for (const ch of row) {
      if (ch >= "1" && ch <= "8") {
        file += Number.parseInt(ch, 10);
      } else if (file < 8) {
        const sq = `${String.fromCharCode(97 + file)}${8 - r}`;
        const color = ch === ch.toUpperCase() ? "w" : "b";
        map.set(sq, `${color}${ch.toLowerCase()}`);
        file += 1;
      }
    }
  }
  return map;
}

export async function replayLine(
  rootFen: string,
  moves: readonly string[],
): Promise<ReplayResult> {
  const raw = await callWorker("replay", JSON.stringify({ rootFen, moves }));
  return ReplayResultSchema.parse(JSON.parse(raw));
}

export async function replayWithHistory(
  rootFen: string,
  history: PositionHistory,
  moves: readonly string[],
): Promise<ReplayResult> {
  const raw = await callWorker(
    "history",
    JSON.stringify({ rootFen, history, moves }),
  );
  return ReplayResultSchema.parse(JSON.parse(raw));
}

export async function validateSnapshot(
  snapshot: unknown,
): Promise<{ snapshotSha256: string; canonicalJson: string }> {
  const payload =
    typeof snapshot === "string" ? snapshot : JSON.stringify(snapshot);
  const raw = await callWorker("snapshot", payload);
  return SnapshotValidatedSchema.parse(JSON.parse(raw));
}

export async function deriveTreeLegality(
  rootFen: string,
  history: PositionHistory,
  nodes: Readonly<Record<string, unknown>> | readonly TrainingNode[],
): Promise<Record<string, NodeLegality>> {
  const raw = await callWorker(
    "deriveLegality",
    JSON.stringify({ rootFen, history, nodes }),
  );
  return NodeLegalityMapSchema.parse(JSON.parse(raw));
}

export async function classifyIllegalMove(
  fen: string,
  uci: string,
): Promise<MoveCorruption> {
  const raw = await callWorker("classifyIllegal", JSON.stringify({ fen, uci }));
  const parsed = z
    .object({ corruption: MoveCorruptionSchema })
    .parse(JSON.parse(raw));
  return parsed.corruption ?? "ILLEGAL_GEOMETRY";
}

export async function legalMoves(fen: string): Promise<readonly string[]> {
  const cached = legalMovesCache.get(fen);
  if (cached) return cached;
  const raw = await callWorker("legalMoves", JSON.stringify({ fen }));
  const parsed = LegalMovesResponseSchema.parse(JSON.parse(raw));
  return setBoundedCache(legalMovesCache, fen, parsed.moves);
}

async function applyLegalMove(
  fen: string,
  uci: string,
): Promise<LegalMoveResult> {
  const cacheKey = `${fen}|${uci}`;
  const cached = applyCache.get(cacheKey);
  if (cached) return cached;
  const raw = await callWorker("applyMove", JSON.stringify({ fen, uci }));
  const parsed = ApplyMoveResponseSchema.parse(JSON.parse(raw));
  return setBoundedCache(applyCache, cacheKey, {
    uci,
    lastLegalFen: parsed.fen,
    terminal: parsed.terminal,
    pieces: parsed.pieces,
    ...(parsed.san ? { san: parsed.san } : {}),
  });
}

export async function tryMove(
  fen: string,
  from: string,
  to: string,
  promotion?: string,
): Promise<TryMoveResult> {
  const allLegal = await legalMoves(fen);
  const prefix = `${from}${to}`;
  const matches = allLegal.filter(
    (uci) => uci === prefix || (uci.length === 5 && uci.startsWith(prefix)),
  );
  if (matches.length === 0) {
    const reason = await classifyIllegalMove(
      fen,
      `${prefix}${promotion ?? ""}`,
    );
    return { kind: "illegal", reason };
  }
  const promoMoves = matches.filter((uci) => uci.length === 5);
  if (promoMoves.length > 0 && !promotion) {
    return {
      kind: "needs_promotion",
      from,
      to,
      options: promoMoves.map((uci) => uci.slice(4)),
    };
  }
  const targetUci = promotion ? `${prefix}${promotion}` : prefix;
  if (!matches.includes(targetUci)) {
    const reason = await classifyIllegalMove(fen, targetUci);
    return { kind: "illegal", reason };
  }
  const applied = await applyLegalMove(fen, targetUci);
  return {
    kind: "legal",
    uci: applied.uci,
    fen: applied.lastLegalFen,
    terminal: applied.terminal,
    pieces: applied.pieces,
    ...(applied.san !== undefined ? { san: applied.san } : {}),
    move: applied,
  };
}

export async function legalDestsFrom(
  fen: string,
  origin: string,
): Promise<LegalMoveResult[]> {
  const allLegal = await legalMoves(fen);
  const matching = allLegal.filter((uci) => uci.startsWith(origin));
  const byDest = new Map<string, string>();
  for (const uci of matching) {
    const dest = uci.slice(2, 4);
    const existing = byDest.get(dest);
    if (!existing || uci.endsWith("q")) {
      byDest.set(dest, uci);
    }
  }
  const results = await Promise.all(
    Array.from(byDest.values()).map((uci) => applyLegalMove(fen, uci)),
  );
  return results;
}

export async function legalMoversTo(
  fen: string,
  dest: string,
): Promise<LegalMoverOption[]> {
  const allLegal = await legalMoves(fen);
  const pieces = fenPieces(fen);
  const byOrigin = new Map<string, { uci: string; isPromotion: boolean }>();
  for (const uci of allLegal) {
    if (uci.slice(2, 4) !== dest) continue;
    const from = uci.slice(0, 2);
    const isPromotion = uci.length === 5;
    const existing = byOrigin.get(from);
    if (!existing || uci.endsWith("q")) {
      byOrigin.set(from, { uci, isPromotion });
    }
  }
  const out: LegalMoverOption[] = [];
  for (const [from, entry] of byOrigin) {
    const applied = await applyLegalMove(fen, entry.uci);
    out.push({
      from,
      to: dest,
      piece: pieces.get(from) ?? "",
      uci: entry.uci,
      fen: applied.lastLegalFen,
      isPromotion: entry.isPromotion,
      lastLegalFen: applied.lastLegalFen,
      terminal: applied.terminal,
      pieces: applied.pieces,
    });
  }
  return out;
}

export async function formatMoveSan(fen: string, uci: string): Promise<string> {
  const key = `${fen}|${uci}`;
  const cached = sanCache.get(key);
  if (cached) return cached;
  try {
    const raw = await callWorker(
      "sanLine",
      JSON.stringify({ fen, moves: [uci] }),
    );
    const parsed = SanLineResponseSchema.parse(JSON.parse(raw));
    const first = parsed.moves[0];
    if (first?.san) {
      return setBoundedCache(sanCache, key, first.san);
    }
  } catch {
    // Fall back to UCI on malformed positions/moves.
  }
  return uci;
}

export async function formatLineSan(
  fen: string,
  moves: readonly string[],
): Promise<string[]> {
  if (moves.length === 0) return [];
  try {
    const raw = await callWorker("sanLine", JSON.stringify({ fen, moves }));
    const parsed = SanLineResponseSchema.parse(JSON.parse(raw));
    return moves.map((uci, idx) => parsed.moves[idx]?.san ?? uci);
  } catch {
    return [...moves];
  }
}
