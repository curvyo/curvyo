// The keys of a listbox with one Tab stop and roving focus (`specs/yccg-cloud` `ux-notes.md`
// 18.3 and 18.8): Up, Down, Home, End, PageUp, PageDown and type-ahead. Pure and free of imports
// so the node tests run it.

/** Rows a Page key moves. */
export const PAGE_ROWS = 5;
/** A pause longer than this starts a new type-ahead word (ms). */
export const TYPE_RESET_MS = 700;

/** The row a key moves to from row `from` of `count`, or `null` when the key is not a move. */
export function moveTarget(key: string, from: number, count: number): number | null {
  if (count <= 0) {
    return null;
  }
  const clamp = (index: number) => Math.max(0, Math.min(count - 1, index));
  switch (key) {
    case "ArrowDown":
      return clamp(from + 1);
    case "ArrowUp":
      return clamp(from - 1);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    case "PageDown":
      return clamp(from + PAGE_ROWS);
    case "PageUp":
      return clamp(from - PAGE_ROWS);
    default:
      return null;
  }
}

/** The type-ahead word after `key`: it grows while the keys come quickly, else it starts again;
 * `null` for a key that is not a letter or digit (or a modifier combination). */
export function typedWord(previous: string, key: string, sinceMs: number, modified: boolean): string | null {
  if (modified || [...key].length !== 1 || key === " ") {
    return null;
  }
  return sinceMs > TYPE_RESET_MS ? key : previous + key;
}

/** The next row whose label starts with `word` (case aside), looking from the row after `from`
 * round to `from` itself; a repeated single letter steps on to the next row of that letter;
 * `-1` when none. */
export function typeAheadTarget(labels: readonly string[], from: number, word: string): number {
  const lower = word.toLowerCase();
  const repeated = lower.length > 1 && [...lower].every((c) => c === lower[0]);
  const wanted = repeated ? (lower[0] ?? "") : lower;
  const start = wanted.length === 1 ? from + 1 : from;
  for (let step = 0; step < labels.length; step += 1) {
    const index = (((start + step) % labels.length) + labels.length) % labels.length;
    if ((labels[index] ?? "").toLowerCase().startsWith(wanted)) {
      return index;
    }
  }
  return -1;
}

/** The row that holds the one Tab stop: the one last focused, else the open one, else the first. */
export function tabStop(ids: readonly string[], focused: string | null, open: string | null): number {
  for (const wanted of [focused, open]) {
    const index = wanted === null ? -1 : ids.indexOf(wanted);
    if (index >= 0) {
      return index;
    }
  }
  return 0;
}
