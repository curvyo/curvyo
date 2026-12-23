// The files a workspace snapshot is built from (`specs/yccg-cloud` c2, architect review 2 must 3):
// a snapshot replaces the room's history up to what it covers, so it is built from every listed
// document's file or not at all. Pure and free of imports so the node tests run it.

/** One document the session names for the snapshot (`workspace_snapshot_documents_json`). */
export interface SnapshotEntry {
  document: string;
  path?: string[];
}

/** How long a refused build waits before the next try (a missing file arrives with the room's
 * records, an evicted one with a read from 0). */
export const SNAPSHOT_RETRY_MS = 60_000;

/** Every entry's file as `[document, bytes]` in the session's order, or `null` when one of them
 * cannot be read: then no snapshot goes out, since it would drop that document from the room. */
export async function snapshotFiles<B>(
  entries: readonly SnapshotEntry[],
  read: (entry: SnapshotEntry) => Promise<B | null | undefined>,
): Promise<[string, B][] | null> {
  const files: [string, B][] = [];
  for (const entry of entries) {
    const bytes = await read(entry);
    if (!bytes) {
      return null;
    }
    files.push([entry.document, bytes]);
  }
  return files;
}
