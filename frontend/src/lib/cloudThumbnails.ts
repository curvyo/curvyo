// The browser's cloud thumbnails as rules (`specs/yccg-cloud` c2 stage 4, criteria 46 and 64,
// ADR 17n3 note 2026-12-22 decision 3): which picture a save sends as its blob, and which stored
// picture a document row shows. Pure and free of imports so the node tests run them.

/** A row the session shows a held picture on (`workspace_thumbnails_json`). */
export interface ShownThumbnail {
  path: string[];
  document: string;
  hash: string;
}

/** What a row shows: the `ThumbnailState` of `hooks/useWorkspace.ts`. */
type Shown = { kind: "thumbnail"; url: string | null };

/** Each shown row's picture by its path key. The session names a row only while the picture it
 * holds is the list's or a newer one is on its way, so the held picture of the document is shown
 * whatever its hash: the old one stays until the new one is stored and decoded (46 c). */
export function shownByPath(
  shown: readonly ShownThumbnail[],
  pictures: ReadonlyMap<string, { url: string }>,
  key: (path: readonly string[]) => string,
): Map<string, Shown> {
  const out = new Map<string, Shown>();
  for (const row of shown) {
    const picture = pictures.get(row.document);
    if (picture) {
      out.set(key(row.path), { kind: "thumbnail", url: picture.url });
    }
  }
  return out;
}

/** The picture a save sends as its thumbnail blob: the container's `thumbnail.png` byte for byte
 * when it `fits` (a PNG of at most 16 KiB), else its 80 x 56 drawing when that fits, else none. */
export async function blobThumbnail(
  png: Uint8Array | null,
  fits: (png: Uint8Array) => boolean,
  shrink: (png: Uint8Array) => Promise<Uint8Array | null>,
): Promise<Uint8Array | null> {
  if (!png) {
    return null;
  }
  if (fits(png)) {
    return png;
  }
  const small = await shrink(png).catch(() => null);
  return small && fits(small) ? small : null;
}
