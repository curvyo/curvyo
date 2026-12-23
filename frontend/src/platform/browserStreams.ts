// The browser's stored sync state of its workspaces (`specs/yccg-cloud` plan C2.4, criteria 52
// and 53): each stream's stored cursor, when a document was last opened, the Keep mark, which
// documents are on this device, and eviction within the cap. Store version 2's keys are
// `lib/workspaceStore.ts`'s; the rules are pure modules, this reads and writes them.

import { BROWSER_CAP, type Bytes, type StoredDocument, bytes, effectiveCap, planEviction } from "@/lib/storeEviction";
import { type HeldStreams, type IndexRow, evictionKeys, heldStreams, indexWithout, markerCursor, onDevice, storeKey, streamsFromMarker } from "@/lib/workspaceStore";
import { allKeys, below, get, put, writeAll } from "@/platform/workspaceDb";

interface StoredEntry {
  kind: "folder" | "document";
  path: string[];
  bytes?: Uint8Array;
}

/** The cursors a subset link of workspace `id` starts from. */
export async function heldStreamsOf(id: string): Promise<HeldStreams> {
  return heldStreams(await below<unknown>(`${id}|`), id);
}

/** What `workspace_stored_streams` handed out, `null` for "" or another shape. */
export function parseStoredStreams(json: string): { untagged: number | null; streams: [string, number][] } | null {
  if (json === "") {
    return null;
  }
  try {
    const value = JSON.parse(json) as { untagged?: unknown; streams?: unknown };
    const streams = Array.isArray(value.streams)
      ? value.streams.filter(
          (pair): pair is [string, number] => Array.isArray(pair) && typeof pair[0] === "string" && typeof pair[1] === "number",
        )
      : [];
    return { untagged: typeof value.untagged === "number" ? value.untagged : null, streams };
  } catch {
    return null;
  }
}

/** Writes the stored cursors the session handed out for workspace `id` (only from
 * `workspace_stored_streams`: each stream's catch-up ended and its file holds every record up to
 * it). One transaction. */
export async function writeStoredStreams(id: string, stored: { untagged: number | null; streams: [string, number][] }): Promise<void> {
  const puts: [string, unknown][] = stored.streams.map(([stream, cursor]) => [storeKey.stream(id, stream), { cursor }]);
  if (stored.untagged !== null) {
    puts.push([storeKey.untagged(id), stored.untagged]);
  }
  if (puts.length > 0) {
    await writeAll(puts, []);
  }
}

/** The document `document` of workspace `id` was opened now (`at`, Unix ms). */
export function markOpened(id: string, document: string, at: number): Promise<void> {
  return put(storeKey.opened(id, document), at).catch(() => undefined);
}

/** Whether the workspace `id` is kept on this device. */
export async function isKept(id: string): Promise<boolean> {
  return (await get<boolean>(storeKey.kept(id)).catch(() => undefined)) === true;
}

/** Keep on this device on or off (criterion 53). Off keeps every document (53 d): each whole file
 * gets the marker's cursor as its stored cursor, so it counts as on this device under 52's rule. */
export async function setKept(id: string, on: boolean): Promise<void> {
  if (on) {
    await put(storeKey.kept(id), true);
    return;
  }
  const records = await below<unknown>(`${id}|`);
  const byKey = new Map(records);
  const cursor = markerCursor(byKey.get(storeKey.share(id)));
  const index = (byKey.get(storeKey.index(id)) as IndexRow[] | undefined) ?? [];
  const files = records
    .filter(([key, value]) => key.startsWith(`${id}|e|`) && (value as StoredEntry).kind === "document")
    .map(([, value]) => (value as StoredEntry).path);
  await writeAll(cursor === null ? [] : streamsFromMarker(id, cursor, index, files), [storeKey.kept(id)]);
}

/** Every workspace kept on this device (`<id>|k`). */
export async function keptIds(): Promise<string[]> {
  const ids: string[] = [];
  for (const key of await allKeys()) {
    if (/^[0-9a-f]{32}\|k$/.test(key) && (await get<boolean>(key)) === true) {
      ids.push(key.slice(0, -2));
    }
  }
  return ids;
}

/** The document id at `path` in workspace `id`'s index, "" when it names none. */
export async function documentAt(id: string, path: readonly string[]): Promise<string> {
  const index = (await get<IndexRow[]>(storeKey.index(id)).catch(() => undefined)) ?? [];
  return index.find((row) => row.path.join("/") === path.join("/"))?.document ?? "";
}

/** The documents of workspace `id` that are on this device, by id. */
export async function documentsHere(id: string): Promise<Set<string>> {
  const records = await below<unknown>(`${id}|`);
  const byKey = new Map(records);
  const kept = byKey.get(storeKey.kept(id)) === true;
  const index = (byKey.get(storeKey.index(id)) as IndexRow[] | undefined) ?? [];
  const here = new Set<string>();
  for (const row of index) {
    const file = (byKey.get(storeKey.entry(id, row.path)) as StoredEntry | undefined)?.kind === "document";
    if (onDevice({ cursor: byKey.has(storeKey.stream(id, row.document)), file, kept })) {
      here.add(row.document);
    }
  }
  return here;
}

/** What this browser holds of each workspace `ids` names, from the store's keys (no file is
 * read): its list (marker), whether it is kept and how many of its documents are here. */
export async function copiesOf(ids: readonly string[]): Promise<Map<string, { listHere: boolean; kept: boolean; documentsHere: number }>> {
  const keys = new Set(await allKeys());
  const out = new Map<string, { listHere: boolean; kept: boolean; documentsHere: number }>();
  for (const id of ids) {
    const kept = keys.has(storeKey.kept(id)) && (await get<boolean>(storeKey.kept(id))) === true;
    const index = keys.has(storeKey.index(id)) ? ((await get<IndexRow[]>(storeKey.index(id))) ?? []) : [];
    const documentsHere = index.filter((row) =>
      onDevice({ cursor: keys.has(storeKey.stream(id, row.document)), file: keys.has(storeKey.entry(id, row.path)), kept }),
    ).length;
    out.set(id, { listHere: keys.has(storeKey.share(id)), kept, documentsHere });
  }
  return out;
}

/** Every stored document of every workspace with its bytes and last opening. */
async function storedDocuments(): Promise<(StoredDocument & { path: string[] })[]> {
  const workspaces = (await below<{ id: string }>("w|")).map(([, w]) => w.id);
  const out: (StoredDocument & { path: string[] })[] = [];
  for (const id of workspaces) {
    const records = await below<unknown>(`${id}|`);
    const byKey = new Map(records);
    for (const row of (byKey.get(storeKey.index(id)) as IndexRow[] | undefined) ?? []) {
      const entry = byKey.get(storeKey.entry(id, row.path)) as StoredEntry | undefined;
      if (entry?.kind !== "document") {
        continue;
      }
      const opened = byKey.get(storeKey.opened(id, row.document));
      out.push({
        workspace: id,
        document: row.document,
        path: row.path,
        bytes: bytes(entry.bytes?.byteLength ?? 0),
        openedAt: typeof opened === "number" ? opened : 0,
      });
    }
  }
  return out;
}

/** The browser's own quota, `null` when it does not say. */
async function browserQuota(): Promise<Bytes | null> {
  try {
    const estimate = await navigator.storage?.estimate?.();
    return typeof estimate?.quota === "number" ? bytes(estimate.quota) : null;
  } catch {
    return null;
  }
}

/** The workspaces with a live link on this page beside the open one (background runners); set by
 * `lib/backgroundWorkspace.ts`, which this module must not import. */
let linkedSource: () => Iterable<string> = () => [];

/** Names where `evictWithinCap` learns the workspaces with a live link. */
export function setLinkedWorkspaces(source: () => Iterable<string>): void {
  linkedSource = source;
}

/** Evicts the least recently opened documents until the stored ones fit the cap (criterion 52):
 * never the open document, one whose file holds changes the room has not acknowledged
 * (`unacknowledged`), a kept workspace's, or one of a workspace with a live link on this page. An eviction deletes the document's file, its stored
 * cursor, its last opening and its workspace's untagged cursor (`evictionKeys`); its thumbnail,
 * the index and the list stay. Silent. */
export async function evictWithinCap(
  open: { workspace: string; document: string } | null,
  unacknowledged: (file: Uint8Array) => boolean,
): Promise<number> {
  const docs = await storedDocuments();
  // The open workspace is not evicted while open, beyond its open document (**Proposal**): its
  // link holds the documents it fetched and would write their next records into a missing file.
  const kept = new Set<string>(open ? [open.workspace] : []);
  for (const id of new Set(docs.map((d) => d.workspace))) {
    if (await isKept(id)) {
      kept.add(id);
    }
  }
  const cap = effectiveCap(BROWSER_CAP, await browserQuota());
  // A background link's session holds the cursors of what it fetched and would write them back
  // over an eviction (architect review 3 M2): its workspace is linked, never planned.
  const linked = new Set<string>(linkedSource());
  const plan = await planEviction(docs, cap, { open, kept, linked }, async (d) => {
    const entry = await get<StoredEntry>(storeKey.entry(d.workspace, (d as StoredDocument & { path: string[] }).path));
    return entry?.bytes ? unacknowledged(entry.bytes) : false;
  });
  for (const d of plan as (StoredDocument & { path: string[] })[]) {
    await writeAll([], evictionKeys(d.workspace, d.path, d.document)).catch(() => undefined);
  }
  return plan.length;
}

/** Drops what a cancelled opening wrote of `document` (criterion 47 d): its partial file and its
 * index row in one transaction, unless the document is on this device after all. */
export async function dropPartial(id: string, document: string, path: readonly string[]): Promise<void> {
  if ((await documentsHere(id)).has(document)) {
    return;
  }
  const index = await get<IndexRow[]>(storeKey.index(id));
  const puts: [string, unknown][] = Array.isArray(index) ? [[storeKey.index(id), indexWithout(index, document)]] : [];
  await writeAll(puts, [storeKey.entry(id, path)]).catch(() => undefined);
}
