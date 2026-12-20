import type {
  LocalDraftRecord,
  LocalRepository,
  LocalResult,
  LocalStorageErrorCode,
} from "./local";

const DEFAULT_DB_NAME = "chess2gm.local";
const DB_VERSION = 1;
const DRAFTS_STORE = "drafts";

export interface IndexedDbLocalRepositoryOptions {
  readonly dbName?: string;
  readonly idbFactory?: IDBFactory | null;
}

function classifyIndexedDbError(error: unknown): LocalStorageErrorCode {
  if (error && typeof error === "object") {
    const maybeErr = error as {
      readonly name?: unknown;
      readonly code?: unknown;
    };
    if (
      maybeErr.name === "QuotaExceededError" ||
      maybeErr.name === "NS_ERROR_DOM_QUOTA_REACHED" ||
      maybeErr.code === 22
    ) {
      return "QUOTA_EXCEEDED";
    }
  }
  return "STORAGE_UNAVAILABLE";
}

function defaultIdbFactory(): IDBFactory | null {
  try {
    if (typeof globalThis !== "undefined" && "indexedDB" in globalThis) {
      return globalThis.indexedDB ?? null;
    }
  } catch {
    return null;
  }
  return null;
}

export class IndexedDbLocalRepository implements LocalRepository {
  private readonly dbName: string;
  private readonly idbFactory: IDBFactory | null;
  private dbPromise: Promise<IDBDatabase> | null = null;
  private persistent: boolean;

  constructor(options: IndexedDbLocalRepositoryOptions = {}) {
    this.dbName = options.dbName ?? DEFAULT_DB_NAME;
    this.idbFactory =
      options.idbFactory !== undefined
        ? options.idbFactory
        : defaultIdbFactory();
    this.persistent = this.idbFactory !== null;
  }

  private openDatabase(): Promise<IDBDatabase> {
    if (!this.idbFactory) {
      this.persistent = false;
      return Promise.reject(new Error("STORAGE_UNAVAILABLE"));
    }
    if (this.dbPromise) {
      return this.dbPromise;
    }

    const factory = this.idbFactory;
    this.dbPromise = new Promise<IDBDatabase>((resolve, reject) => {
      let request: IDBOpenDBRequest;
      try {
        request = factory.open(this.dbName, DB_VERSION);
      } catch (error) {
        this.dbPromise = null;
        this.persistent = false;
        reject(error);
        return;
      }

      request.onupgradeneeded = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains(DRAFTS_STORE)) {
          db.createObjectStore(DRAFTS_STORE, { keyPath: "runId" });
        }
      };

      request.onsuccess = () => {
        const db = request.result;
        db.onversionchange = () => {
          db.close();
          this.dbPromise = null;
        };
        this.persistent = true;
        resolve(db);
      };

      request.onerror = () => {
        this.dbPromise = null;
        this.persistent = false;
        reject(request.error ?? new Error("STORAGE_UNAVAILABLE"));
      };

      request.onblocked = () => {
        this.dbPromise = null;
        this.persistent = false;
        reject(new Error("STORAGE_UNAVAILABLE"));
      };
    });

    return this.dbPromise;
  }

  private async runTransaction<T>(
    mode: IDBTransactionMode,
    executor: (store: IDBObjectStore, setValue: (value: T) => void) => void,
    initialValue: T,
  ): Promise<LocalResult<T>> {
    let db: IDBDatabase;
    try {
      db = await this.openDatabase();
    } catch (error) {
      return { ok: false, code: classifyIndexedDbError(error) };
    }

    return new Promise<LocalResult<T>>((resolve) => {
      let resultValue = initialValue;
      let settled = false;
      const finish = (res: LocalResult<T>) => {
        if (!settled) {
          settled = true;
          resolve(res);
        }
      };

      let tx: IDBTransaction;
      try {
        tx = db.transaction(DRAFTS_STORE, mode);
      } catch (error) {
        const code = classifyIndexedDbError(error);
        if (code === "STORAGE_UNAVAILABLE") {
          this.dbPromise = null;
          this.persistent = false;
        }
        finish({ ok: false, code });
        return;
      }

      tx.oncomplete = () => finish({ ok: true, value: resultValue });
      tx.onabort = () =>
        finish({ ok: false, code: classifyIndexedDbError(tx.error) });
      tx.onerror = () =>
        finish({ ok: false, code: classifyIndexedDbError(tx.error) });

      try {
        const store = tx.objectStore(DRAFTS_STORE);
        executor(store, (value) => {
          resultValue = value;
        });
      } catch (error) {
        finish({ ok: false, code: classifyIndexedDbError(error) });
        try {
          tx.abort();
        } catch {
          // Transaction may already be inactive.
        }
      }
    });
  }

  putDraft(record: LocalDraftRecord): Promise<LocalResult<void>> {
    return this.runTransaction<void>(
      "readwrite",
      (store) => {
        store.put({ ...record });
      },
      undefined,
    );
  }

  getDraft(runId: string): Promise<LocalResult<LocalDraftRecord | null>> {
    return this.runTransaction<LocalDraftRecord | null>(
      "readonly",
      (store, setValue) => {
        const req = store.get(runId);
        req.onsuccess = () => {
          const raw = req.result as LocalDraftRecord | undefined;
          setValue(raw ?? null);
        };
      },
      null,
    );
  }

  listUnsent(): Promise<LocalResult<readonly LocalDraftRecord[]>> {
    return this.runTransaction<readonly LocalDraftRecord[]>(
      "readonly",
      (store, setValue) => {
        const req = store.getAll();
        req.onsuccess = () => {
          const all = (req.result as LocalDraftRecord[] | undefined) ?? [];
          const unsent = all
            .filter((record) => record.unsent)
            .sort((a, b) => a.updatedAtMs - b.updatedAtMs);
          setValue(unsent);
        };
      },
      [],
    );
  }

  markSent(
    runId: string,
    draftId: string,
    revision: number,
  ): Promise<LocalResult<void>> {
    return this.runTransaction<void>(
      "readwrite",
      (store) => {
        const req = store.get(runId);
        req.onsuccess = () => {
          const existing = req.result as LocalDraftRecord | undefined;
          if (!existing) return;
          store.put({
            ...existing,
            draftId,
            revision,
            unsent: false,
            updatedAtMs: Date.now(),
          });
        };
      },
      undefined,
    );
  }

  isPersistent(): boolean {
    return this.persistent;
  }
}

export function createLocalRepository(
  options?: IndexedDbLocalRepositoryOptions,
): LocalRepository {
  return new IndexedDbLocalRepository(options);
}

export async function clearAllIdbDrafts(
  options?: IndexedDbLocalRepositoryOptions,
): Promise<void> {
  const factory =
    options?.idbFactory !== undefined
      ? options.idbFactory
      : defaultIdbFactory();
  if (!factory) return;
  const dbName = options?.dbName ?? DEFAULT_DB_NAME;
  await new Promise<void>((resolve) => {
    try {
      const req = factory.open(dbName, DB_VERSION);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(DRAFTS_STORE)) {
          db.createObjectStore(DRAFTS_STORE, { keyPath: "runId" });
        }
      };
      req.onsuccess = () => {
        const db = req.result;
        try {
          if (!db.objectStoreNames.contains(DRAFTS_STORE)) {
            db.close();
            resolve();
            return;
          }
          const tx = db.transaction(DRAFTS_STORE, "readwrite");
          tx.objectStore(DRAFTS_STORE).clear();
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            resolve();
          };
          tx.onabort = () => {
            db.close();
            resolve();
          };
        } catch {
          db.close();
          resolve();
        }
      };
      req.onerror = () => resolve();
      req.onblocked = () => resolve();
    } catch {
      resolve();
    }
  });
}
