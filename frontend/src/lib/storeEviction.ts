// What leaves the browser's workspace store when its documents pass the cap (`specs/yccg-cloud`
// plan C2.4, criteria 52 a and b, 53 c): the least recently opened document first, never the open
// one, one with changes the room has not acknowledged, or a kept or linked workspace's. Pure and free of
// imports so the node tests run it; the store's side is `platform/browserStreams.ts`.

/** A count of bytes; never mixed with other numbers. */
export type Bytes = number & { readonly unit: "bytes" };

/** `n` as bytes (whole, at least 0). */
export function bytes(n: number): Bytes {
  return Math.max(0, Math.floor(n)) as Bytes;
}

/** The cap of the browser's stored documents (ADR 17n3 decision 4): 500 MB. */
export const BROWSER_CAP: Bytes = bytes(500_000_000);

/** The cap in force: `cap`, or the browser's own quota where that is smaller (criterion 52 a,
 * **Proposal**). */
export function effectiveCap(cap: Bytes, quota: Bytes | null): Bytes {
  return quota !== null && quota < cap ? quota : cap;
}

/** One stored document: its file's bytes (`<id>|e|`) and when it was last opened (`<id>|a|`,
 * Unix ms). */
export interface StoredDocument {
  workspace: string;
  document: string;
  bytes: Bytes;
  openedAt: number;
}

/** What is never evicted beside unacknowledged changes: the open document, and every document of
 * a kept workspace or of one with a live link on this page (`linked`: its session holds the cursors
 * of what it fetched and would write them back over an eviction, architect review 3 M2). */
export interface Protected {
  open: { workspace: string; document: string } | null;
  kept: ReadonlySet<string>;
  linked: ReadonlySet<string>;
}

/** The documents' bytes together (kept workspaces' too: they count in the first number). */
export function storedTotal(docs: readonly StoredDocument[]): Bytes {
  return bytes(docs.reduce((sum, d) => sum + d.bytes, 0));
}

/** The documents to evict so the stored total is at most `cap`, oldest opening first; a tie goes
 * by workspace and document id. `unacknowledged` is asked only of candidates, in that order, and
 * only until enough is free. With everything protected the total may stay above the cap. */
export async function planEviction(
  docs: readonly StoredDocument[],
  cap: Bytes,
  protect: Protected,
  unacknowledged: (doc: StoredDocument) => Promise<boolean>,
): Promise<StoredDocument[]> {
  let total: number = storedTotal(docs);
  const isOpen = (d: StoredDocument) =>
    protect.open !== null && d.workspace === protect.open.workspace && d.document === protect.open.document;
  const candidates = docs
    .filter((d) => !isOpen(d) && !protect.kept.has(d.workspace) && !protect.linked.has(d.workspace))
    .sort(
      (a, b) =>
        a.openedAt - b.openedAt || a.workspace.localeCompare(b.workspace) || a.document.localeCompare(b.document),
    );
  const evicted: StoredDocument[] = [];
  for (const candidate of candidates) {
    if (total <= cap) {
      break;
    }
    if (await unacknowledged(candidate)) {
      continue;
    }
    evicted.push(candidate);
    total -= candidate.bytes;
  }
  return evicted;
}
