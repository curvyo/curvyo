/**
 * The browser's copy of the CMYK profile (`specs/0022-color-management` R10, ADR p9z7 decision 5):
 * IndexedDB database `curvyo-colour`, store `profiles`, key `cmyk`, the bytes and the file name. An
 * 8 MiB profile does not fit `localStorage`. Machine-local, never synced, never in a project.
 */
const DATABASE = "curvyo-colour";
const STORE = "profiles";
const KEY = "cmyk";

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("the profile store is not available"));
  });
}

async function run<T>(mode: IDBTransactionMode, work: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const database = await open();
  try {
    return await new Promise<T>((resolve, reject) => {
      const request = work(database.transaction(STORE, mode).objectStore(STORE));
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error ?? new Error("the profile store failed"));
    });
  } finally {
    database.close();
  }
}

interface Stored {
  name: string;
  bytes: Uint8Array;
}

/** The kept profile's file name, `null` when there is none. */
export async function readStoredProfileName(): Promise<string | null> {
  const value = (await run("readonly", (store) => store.get(KEY))) as Stored | undefined;
  return value ? value.name : null;
}

/** The kept profile's bytes (empty when there is none). */
export async function readStoredProfileBytes(): Promise<ArrayBuffer> {
  const value = (await run("readonly", (store) => store.get(KEY))) as Stored | undefined;
  return value ? value.bytes.slice().buffer : new ArrayBuffer(0);
}

/** Keeps `bytes` as the profile loaded from `name`. */
export async function writeStoredProfile(name: string, bytes: Uint8Array): Promise<void> {
  await run("readwrite", (store) => store.put({ name, bytes }, KEY));
}

/** Removes the kept profile; none is no error. */
export async function removeStoredProfile(): Promise<void> {
  await run("readwrite", (store) => store.delete(KEY));
}
