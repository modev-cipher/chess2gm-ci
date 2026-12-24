import type {
  AppliedMove,
  MoveCorruption,
  NodeLegality,
  TrainingHistory,
  TrainingNode,
} from "@chess2gm/contracts";

export interface DomainAdapter {
  legalMoves(fen: string): Promise<readonly string[]>;
  applyMove(fen: string, uci: string): Promise<AppliedMove>;
  classifyIllegal(fen: string, uci: string): Promise<MoveCorruption | null>;
  deriveLegality(
    rootFen: string,
    history: TrainingHistory,
    nodes: Readonly<Record<string, TrainingNode>>,
  ): Promise<Record<string, NodeLegality>>;
  validateSnapshot?(snapshotJson: string): Promise<{
    readonly snapshotSha256: string;
    readonly canonicalJson: string;
  }>;
  dispose(): void;
}

interface WorkerResponse {
  readonly requestId: number;
  readonly status: "ok" | "error";
  readonly payload?: string;
  readonly code?: string;
}

const DEFAULT_WORKER_TIMEOUT_MS = 10_000;

export class WorkerDomainAdapter implements DomainAdapter {
  private worker: Worker | null = null;
  private nextRequestId = 1;
  private readonly timeoutMs: number;
  private readonly pending = new Map<
    number,
    {
      resolve: (payload: string) => void;
      reject: (error: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();

  constructor(options: { readonly timeoutMs?: number } = {}) {
    this.timeoutMs = options.timeoutMs ?? DEFAULT_WORKER_TIMEOUT_MS;
  }

  private resetWorker(reason: Error): void {
    const worker = this.worker;
    this.worker = null;
    if (worker) {
      worker.onmessage = null;
      worker.onerror = null;
      worker.onmessageerror = null;
      worker.terminate();
    }
    const entries = Array.from(this.pending.values());
    this.pending.clear();
    for (const entry of entries) {
      clearTimeout(entry.timer);
      entry.reject(reason);
    }
  }

  private ensureWorker(): Worker {
    if (this.worker) return this.worker;
    const worker = new Worker(
      new URL("../../domain.worker.ts", import.meta.url),
      { type: "module" },
    );
    worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
      const msg = event.data;
      const entry = this.pending.get(msg.requestId);
      if (!entry) return;
      clearTimeout(entry.timer);
      this.pending.delete(msg.requestId);
      if (msg.status === "ok" && typeof msg.payload === "string") {
        entry.resolve(msg.payload);
      } else {
        entry.reject(new Error(msg.code ?? "DOMAIN_WORKER_ERROR"));
      }
    };
    worker.onerror = () => {
      this.resetWorker(new Error("DOMAIN_WORKER_FAILED"));
    };
    worker.onmessageerror = () => {
      this.resetWorker(new Error("DOMAIN_WORKER_MESSAGE_ERROR"));
    };
    this.worker = worker;
    return worker;
  }

  private callRaw<T>(operation: string, rawPayload: string): Promise<T> {
    const requestId = this.nextRequestId++;
    const worker = this.ensureWorker();
    return new Promise<T>((resolve, reject) => {
      const timer = setTimeout(() => {
        if (!this.pending.has(requestId)) return;
        this.resetWorker(new Error("DOMAIN_WORKER_TIMEOUT"));
      }, this.timeoutMs);
      this.pending.set(requestId, {
        resolve: (raw) => {
          try {
            resolve(JSON.parse(raw) as T);
          } catch (error) {
            reject(
              error instanceof Error
                ? error
                : new Error("DOMAIN_WORKER_PARSE_ERROR"),
            );
          }
        },
        reject,
        timer,
      });
      try {
        worker.postMessage({
          requestId,
          operation,
          payload: rawPayload,
        });
      } catch (error) {
        this.resetWorker(
          error instanceof Error
            ? error
            : new Error("DOMAIN_WORKER_POST_FAILED"),
        );
      }
    });
  }

  private call<T>(operation: string, payload: unknown): Promise<T> {
    return this.callRaw<T>(operation, JSON.stringify(payload));
  }

  async legalMoves(fen: string): Promise<readonly string[]> {
    const res = await this.call<{ moves: string[] }>("legalMoves", { fen });
    return res.moves;
  }

  async applyMove(fen: string, uci: string): Promise<AppliedMove> {
    return this.call<AppliedMove>("applyMove", { fen, uci });
  }

  async classifyIllegal(
    fen: string,
    uci: string,
  ): Promise<MoveCorruption | null> {
    const res = await this.call<{ corruption: MoveCorruption | null }>(
      "classifyIllegal",
      { fen, uci },
    );
    return res.corruption;
  }

  async deriveLegality(
    rootFen: string,
    history: TrainingHistory,
    nodes: Readonly<Record<string, TrainingNode>>,
  ): Promise<Record<string, NodeLegality>> {
    return this.call<Record<string, NodeLegality>>("deriveLegality", {
      rootFen,
      history,
      nodes,
    });
  }

  validateSnapshot(snapshotJson: string): Promise<{
    readonly snapshotSha256: string;
    readonly canonicalJson: string;
  }> {
    return this.callRaw<{
      readonly snapshotSha256: string;
      readonly canonicalJson: string;
    }>("snapshot", snapshotJson);
  }

  dispose(): void {
    this.resetWorker(new Error("DOMAIN_WORKER_DISPOSED"));
  }
}
