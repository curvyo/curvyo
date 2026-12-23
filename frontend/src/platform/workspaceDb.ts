// The IndexedDB of the browser's workspaces, `curvyo-workspaces` (`specs/0096-own-devices-sync`
// criteria 35 to 39, `specs/yccg-cloud` plan C2.4): one key-value store `files`, opened at
// version 2, the upgrade from version 1 in the version change itself, and the reads and writes
// every caller shares. The keys are `lib/workspaceStore.ts`'s.

import { STORE_VERSION, upgradeFromV1 } from "@/lib/workspaceStore";

const DATABASE = "curvyo-workspaces";
const FILES = "files";

/** What a full store answers: the browser's numbers for the alert (criterion 37). */
export class StorageFull extends Error {
  constructor() {
    super("full");
  }
}

let database: Promise<IDBDatabase> | null = null;
const fullListeners = new Set<(name: string) => void>();

/** Calls `listener` with a document's name when the browser refused to store it. */
export function onStorageFull(listener: (name: string) => void): () => void {
  fullListeners.add(listener);
  return () => fullListeners.delete(listener);
}

export function request<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("indexeddb"));
  });
}

/** Version 1 to 2 inside the version change: every record is read and `upgradeFromV1`'s are
 * added in the same transaction, so a reload never sees half an upgrade. A page of an older
 * build then gets `VersionError` and stops (plan C2.4). */
function upgrade(open: IDBOpenDBRequest, oldVersion: number): void {
  if (oldVersion < 1) {
    open.result.createObjectStore(FILES);
    return;
  }
  const store = open.transaction?.objectStore(FILES);
  if (!store) {
    return;
  }
  const keys = store.getAllKeys();
  const values = store.getAll();
  values.onsuccess = () => {
    const records = keys.result.map((key, index): [string, unknown] => [String(key), values.result[index]]);
    for (const [key, value] of upgradeFromV1(records)) {
      store.put(value, key);
    }
  };
}

export function db(): Promise<IDBDatabase> {
  database ??= (() => {
    const open = indexedDB.open(DATABASE, STORE_VERSION);
    open.onupgradeneeded = (event) => upgrade(open, event.oldVersion);
    return request(open);
  })();
  return database;
}

export async function get<T>(key: string): Promise<T | undefined> {
  const store = (await db()).transaction(FILES).objectStore(FILES);
  return request(store.get(key) as IDBRequest<T | undefined>);
}

/** Resolves once `tx` committed; a refused write (also a quota abort) rejects. */
export function committed(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error ?? new Error("aborted"));
    tx.onerror = () => reject(tx.error ?? new Error("indexeddb"));
  });
}

function isQuota(error: unknown): boolean {
  return (error instanceof DOMException || error instanceof Error) && error.name === "QuotaExceededError";
}

export async function put(key: string, value: unknown, name = ""): Promise<void> {
  const tx = (await db()).transaction(FILES, "readwrite");
  const done = committed(tx);
  try {
    tx.objectStore(FILES).put(value, key);
    await done;
  } catch (error) {
    if (isQuota(error)) {
      for (const listener of fullListeners) {
        listener(name);
      }
      throw new StorageFull();
    }
    throw error;
  }
}

/** Writes `puts` and removes `deletes` in one transaction: all of it or none (a reload or a closed
 * tab between two writes never leaves a marker torn, `specs/yccg-cloud` c1 fix round 7). */
export async function writeAll(puts: [string, unknown][], deletes: string[]): Promise<void> {
  const tx = (await db()).transaction(FILES, "readwrite");
  const done = committed(tx);
  try {
    const store = tx.objectStore(FILES);
    for (const [key, value] of puts) {
      store.put(value, key);
    }
    for (const key of deletes) {
      store.delete(key);
    }
    await done;
  } catch (error) {
    if (isQuota(error)) {
      for (const listener of fullListeners) {
        listener("");
      }
      throw new StorageFull();
    }
    throw error;
  }
}

/** Writes a cache value; a full store only loses the cache, with no storage-full alert. */
export async function putQuietly(key: string, value: unknown): Promise<void> {
  try {
    const tx = (await db()).transaction(FILES, "readwrite");
    const done = committed(tx);
    tx.objectStore(FILES).put(value, key);
    await done;
  } catch {
    // A cache that cannot be kept is rebuilt next time.
  }
}

export async function remove(key: string): Promise<void> {
  const tx = (await db()).transaction(FILES, "readwrite");
  const done = committed(tx);
  tx.objectStore(FILES).delete(key);
  await done;
}

/** Every key and value under `prefix`. */
export async function below<T>(prefix: string): Promise<[string, T][]> {
  const store = (await db()).transaction(FILES).objectStore(FILES);
  const range = IDBKeyRange.bound(prefix, `${prefix}￿`);
  const [keys, values] = await Promise.all([
    request(store.getAllKeys(range)),
    request(store.getAll(range) as IDBRequest<T[]>),
  ]);
  return keys.map((key, index) => [String(key), values[index] as T]);
}

/** Every key of the store. */
export async function allKeys(): Promise<string[]> {
  const store = (await db()).transaction(FILES).objectStore(FILES);
  return (await request(store.getAllKeys())).map(String);
}

/** Removes `keys` in one transaction. */
export async function removeAll(keys: readonly string[]): Promise<void> {
  const tx = (await db()).transaction(FILES, "readwrite");
  const done = committed(tx);
  const store = tx.objectStore(FILES);
  for (const key of keys) {
    store.delete(key);
  }
  await done;
}
