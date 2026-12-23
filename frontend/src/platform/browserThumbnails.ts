// The browser's thumbnails of its cloud workspaces' documents (`specs/yccg-cloud` c2 stage 4,
// criteria 46 and 48, store version 2 key `<id>|t|<doc>`): each a `{hash, png}` record, written
// when a sealed blob arrived and its hash matched the list's `thumb`, never evicted. The page's
// rows read them through `hooks/useCloudThumbnails.ts`, which hears of every write here.

import { storeKey } from "@/lib/workspaceStore";
import { below, put } from "@/platform/workspaceDb";

/** One stored thumbnail. */
export interface StoredThumbnail {
  /** The PNG's hash as the list's `thumb` names it (32 hex). */
  hash: string;
  png: Uint8Array;
}

const listeners = new Set<(workspace: string) => void>();

/** Hears of every thumbnail written; returns the unsubscribe. */
export function onThumbnailStored(listener: (workspace: string) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function isStored(value: unknown): value is StoredThumbnail {
  const v = value as Partial<StoredThumbnail> | null;
  return typeof v?.hash === "string" && v.png instanceof Uint8Array;
}

/** Every stored thumbnail of workspace `id`, by document (hex). */
export async function storedThumbnails(id: string): Promise<Map<string, StoredThumbnail>> {
  const prefix = storeKey.thumbnail(id, "");
  const rows = await below<unknown>(prefix);
  const out = new Map<string, StoredThumbnail>();
  for (const [key, value] of rows) {
    if (isStored(value)) {
      out.set(key.slice(prefix.length), value);
    }
  }
  return out;
}

/** The held pictures' `[document, hash]` the session takes at a link's start. */
export async function heldThumbnails(id: string): Promise<[string, string][]> {
  return [...(await storedThumbnails(id))].map(([document, stored]) => [document, stored.hash]);
}

/** Stores a thumbnail that arrived (replacing the document's earlier one) and tells the rows. */
export async function storeThumbnail(id: string, document: string, hash: string, png: Uint8Array): Promise<void> {
  await put(storeKey.thumbnail(id, document), { hash, png } satisfies StoredThumbnail);
  for (const listener of listeners) {
    listener(id);
  }
}
