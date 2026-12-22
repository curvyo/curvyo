// The bytes a save writes over a document's file (`specs/yccg-cloud` c1 fix round 12, UX pass 10
// N47): a workspace's background runner may have written records into the file that the open
// document lacks and the marker's cursor has passed, so the file goes into the document before it is
// packed, and the pack counts only while the file is still the one that was joined. Pure and free
// of imports so the node tests run it.

/** How often a file that changes meanwhile is joined again. */
const TRIES = 3;

export interface JoinedPackSteps {
  /** The file the save is about to replace; `null` when there is none. */
  read: () => Promise<Uint8Array | null>;
  /** Joins it into the document; `false` when it holds changes that cannot go in. */
  join: (file: Uint8Array) => boolean;
  pack: () => Promise<Uint8Array>;
}

function same(a: Uint8Array | null, b: Uint8Array | null): boolean {
  return a === null || b === null ? a === b : a.length === b.length && a.every((byte, i) => byte === b[i]);
}

/** The packed document, holding everything its file holds; `null`: the file must stay. */
export async function joinedPack(steps: JoinedPackSteps): Promise<Uint8Array | null> {
  let file = await steps.read();
  for (let tries = 0; tries < TRIES; tries += 1) {
    if (file && !steps.join(file)) {
      return null;
    }
    const packed = await steps.pack();
    const now = await steps.read();
    if (same(file, now)) {
      return packed;
    }
    file = now;
  }
  return null;
}
