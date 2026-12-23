// The browser's workspace store version 2 as rules (`specs/yccg-cloud` plan C2.4, criteria 52 and
// 53): the keys it adds to version 1, the upgrade from version 1, the cursors a subset link starts
// from and what counts as on this device. Pure and free of imports so the node tests run it; the
// IndexedDB side is `platform/workspaceDb.ts`.
//
// Version 1 keys stay as they were: `w|<id>` (name), `<id>|e|<path>` (entries), `<id>|m|<file>`
// (marker), `<id>|d|<document>` (kept copies of deleted documents), `<id>|i` (index), `p|<id>`,
// `group`, `l|index`. Version 2 adds, per workspace `<id>` and document `<doc>` (32 hex each):
// `<id>|s|<doc>` a stream's stored cursor `{cursor}` (the list's stream is `<id>|s|<id>`),
// `<id>|u` the untagged part's stored cursor, `<id>|t|<doc>` a thumbnail (stage 4),
// `<id>|a|<doc>` when the document was last opened (Unix ms), `<id>|k` the Keep mark (`true`) and
// `<id>|tagged` (`true`: the room is known to be tagged).

/** The IndexedDB version of `curvyo-workspaces` this build opens. */
export const STORE_VERSION = 2;

/** The keys of store version 2. */
export const storeKey = {
  entry: (id: string, path: readonly string[]) => `${id}|e|${path.join("/")}`,
  index: (id: string) => `${id}|i`,
  share: (id: string) => `${id}|m|share.json`,
  stream: (id: string, stream: string) => `${id}|s|${stream}`,
  untagged: (id: string) => `${id}|u`,
  thumbnail: (id: string, document: string) => `${id}|t|${document}`,
  opened: (id: string, document: string) => `${id}|a|${document}`,
  kept: (id: string) => `${id}|k`,
  tagged: (id: string) => `${id}|tagged`,
};

/** The keys an eviction of `document` at `path` in workspace `id` deletes, in one transaction:
 * its file, its stream's stored cursor, its last opening, and the untagged part's stored cursor
 * (`<id>|u`), which promises every untagged record up to it is in the files; the untagged part
 * may hold the evicted document's records (safety rule E), so the next connection reads it from 0
 * again (architect review 2 of c2, must 2). Its thumbnail, the index and the list stay. */
export function evictionKeys(id: string, path: readonly string[], document: string): string[] {
  return [storeKey.entry(id, path), storeKey.stream(id, document), storeKey.opened(id, document), storeKey.untagged(id)];
}

/** The index `<id>|i` without `document`: a cancelled opening's partial file leaves with its row,
 * so the next scan does not take the document for one whose file went missing (UX review of
 * c2/c3, M5). */
export function indexWithout(index: readonly IndexRow[], document: string): IndexRow[] {
  return index.filter((row) => row.document !== document);
}

/** A stream's stored cursor (`<id>|s|<doc>`): every record of it up to `cursor` is in its file,
 * written only from `workspace_stored_streams`, i.e. after that stream's catch-up ended. */
export interface StoredCursor {
  cursor: number;
}

/** One row of the index `<id>|i`. */
export interface IndexRow {
  document: string;
  path: string[];
}

/** What `workspace_use_subset` and `workspace_keep` take. */
export interface HeldStreams {
  untagged: number;
  streams: [string, number][];
  /** The documents whose file is here (by the index): Keep fetches only the others (c2 fault 1 c). */
  here?: string[];
}

/** The marker cursor of a `share.json` (`server_seq`), `null` for a damaged one. */
export function markerCursor(shareJson: unknown): number | null {
  if (!(shareJson instanceof Uint8Array)) {
    return null;
  }
  try {
    const seq = (JSON.parse(new TextDecoder().decode(shareJson)) as { server_seq?: unknown }).server_seq;
    return typeof seq === "number" && Number.isSafeInteger(seq) && seq >= 0 ? seq : null;
  } catch {
    return null;
  }
}

function indexRows(value: unknown): IndexRow[] {
  return Array.isArray(value)
    ? value.filter(
        (row): row is IndexRow =>
          typeof row?.document === "string" && Array.isArray(row?.path) && row.path.every((p: unknown) => typeof p === "string"),
      )
    : [];
}

/** The stored cursors of a workspace held whole up to the marker's `cursor` (the upgrade, Keep
 * off): its list, its untagged part, and each indexed document whose file is among `files`. */
export function streamsFromMarker(id: string, cursor: number, index: readonly IndexRow[], files: readonly (readonly string[])[]): [string, unknown][] {
  const present = new Set(files.map((path) => path.join("/")));
  const puts: [string, unknown][] = [
    [storeKey.stream(id, id), { cursor } satisfies StoredCursor],
    [storeKey.untagged(id), cursor],
  ];
  for (const row of index) {
    if (present.has(row.path.join("/"))) {
      puts.push([storeKey.stream(id, row.document), { cursor } satisfies StoredCursor]);
    }
  }
  return puts;
}

/** The records version 2 adds to a version 1 store (`records`, every key and value): each
 * stored document counts as opened at its stored `modified` and as held up to its workspace's
 * marker cursor; none is kept (criterion 52 e). A workspace without a readable marker gets
 * nothing (its documents are fetched when opened). Nothing of version 1 is changed. */
export function upgradeFromV1(records: readonly [string, unknown][]): [string, unknown][] {
  const byKey = new Map(records);
  const puts: [string, unknown][] = [];
  for (const [key, value] of records) {
    if (!key.startsWith("w|")) {
      continue;
    }
    const id = (value as { id?: unknown })?.id;
    if (typeof id !== "string") {
      continue;
    }
    const cursor = markerCursor(byKey.get(storeKey.share(id)));
    if (cursor === null) {
      continue;
    }
    const index = indexRows(byKey.get(storeKey.index(id)));
    const files: string[][] = [];
    for (const row of index) {
      const entry = byKey.get(storeKey.entry(id, row.path)) as { kind?: string; modified?: unknown } | undefined;
      if (entry?.kind === "document" && typeof entry.modified === "number") {
        files.push(row.path);
        puts.push([storeKey.opened(id, row.document), entry.modified * 1000]);
      }
    }
    puts.push(...streamsFromMarker(id, cursor, index, files));
  }
  return puts;
}

/** The stored cursors of workspace `id` among `records`, as a subset link takes them. */
export function heldStreams(records: readonly [string, unknown][], id: string): HeldStreams {
  const prefix = `${id}|s|`;
  const streams: [string, number][] = [];
  let untagged = 0;
  let index: IndexRow[] = [];
  const files = new Set<string>();
  for (const [key, value] of records) {
    if (key === storeKey.untagged(id) && typeof value === "number") {
      untagged = value;
    } else if (key === storeKey.index(id)) {
      index = indexRows(value);
    } else if (key.startsWith(`${id}|e|`) && (value as { kind?: unknown } | undefined)?.kind === "document") {
      files.add(key.slice(`${id}|e|`.length));
    } else if (key.startsWith(prefix)) {
      const cursor = (value as { cursor?: unknown } | undefined)?.cursor;
      if (typeof cursor === "number" && Number.isSafeInteger(cursor) && cursor >= 0) {
        streams.push([key.slice(prefix.length), cursor]);
      }
    }
  }
  streams.sort((a, b) => a[0].localeCompare(b[0]));
  const here = index.filter((row) => files.has(row.path.join("/"))).map((row) => row.document);
  return here.length > 0 ? { untagged, streams, here: [...new Set(here)].sort() } : { untagged, streams };
}

/** Whether a document is on this device: its stream's cursor is stored and its file is there,
 * or its workspace is kept and its file is there (all mode holds the room whole). */
export function onDevice(facts: { cursor: boolean; file: boolean; kept: boolean }): boolean {
  return facts.file && (facts.cursor || facts.kept);
}
