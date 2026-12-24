export interface LocalDraftRecord {
  readonly runId: string;
  readonly draftId: string | null;
  readonly revision: number;
  readonly commandKey: string;
  readonly snapshot: string;
  readonly unsent: boolean;
  readonly updatedAtMs: number;
  readonly conflictCopy?: string;
}

export type LocalStorageErrorCode = "STORAGE_UNAVAILABLE" | "QUOTA_EXCEEDED";

export type LocalResult<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly code: LocalStorageErrorCode };

export interface LocalRepository {
  putDraft(record: LocalDraftRecord): Promise<LocalResult<void>>;
  getDraft(runId: string): Promise<LocalResult<LocalDraftRecord | null>>;
  listUnsent(): Promise<LocalResult<readonly LocalDraftRecord[]>>;
  markSent(
    runId: string,
    draftId: string,
    revision: number,
  ): Promise<LocalResult<void>>;
  isPersistent(): boolean;
}

export class MemoryLocalRepository implements LocalRepository {
  private readonly records = new Map<string, LocalDraftRecord>();
  private failure: LocalStorageErrorCode | null;

  constructor(options?: {
    readonly simulateError?: LocalStorageErrorCode | null;
  }) {
    this.failure = options?.simulateError ?? null;
  }

  simulateError(code: LocalStorageErrorCode | null): void {
    this.failure = code;
  }

  async putDraft(record: LocalDraftRecord): Promise<LocalResult<void>> {
    if (this.failure) {
      return { ok: false, code: this.failure };
    }
    this.records.set(record.runId, { ...record });
    return { ok: true, value: undefined };
  }

  async getDraft(runId: string): Promise<LocalResult<LocalDraftRecord | null>> {
    if (this.failure) {
      return { ok: false, code: this.failure };
    }
    const existing = this.records.get(runId);
    return { ok: true, value: existing ? { ...existing } : null };
  }

  async listUnsent(): Promise<LocalResult<readonly LocalDraftRecord[]>> {
    if (this.failure) {
      return { ok: false, code: this.failure };
    }
    const items = Array.from(this.records.values())
      .filter((record) => record.unsent)
      .sort((a, b) => a.updatedAtMs - b.updatedAtMs)
      .map((record) => ({ ...record }));
    return { ok: true, value: items };
  }

  async markSent(
    runId: string,
    draftId: string,
    revision: number,
  ): Promise<LocalResult<void>> {
    if (this.failure) {
      return { ok: false, code: this.failure };
    }
    const existing = this.records.get(runId);
    if (existing) {
      this.records.set(runId, {
        ...existing,
        draftId,
        revision,
        unsent: false,
        updatedAtMs: Date.now(),
      });
    }
    return { ok: true, value: undefined };
  }

  isPersistent(): boolean {
    return false;
  }
}
