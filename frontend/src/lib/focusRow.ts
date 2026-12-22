// Where the keyboard lands on a tree row after a document opened (`specs/yccg-cloud` c1 UX
// pass 2, finding 11): the row of the OPEN document, found by its selection, not the first row
// that happens to be the roving Tab stop; and a row the tree has not drawn yet is waited for.
// Pure and free of imports so the node tests run it.

/** What the tree says of one row. */
export interface RowFacts {
  selected: boolean;
  tabStop: boolean;
}

/** The index of the row to focus: the selected one, else the Tab stop, else none. */
export function rowToFocus(rows: readonly RowFacts[]): number {
  const selected = rows.findIndex((row) => row.selected);
  return selected >= 0 ? selected : rows.findIndex((row) => row.tabStop);
}

/** How often and how long the selected row is waited for (frames). */
export const ROW_TRIES = 60;

/** Focuses the selected row as soon as the tree shows it: `selected()` runs on every frame
 * (`later` schedules the next) up to [`ROW_TRIES`] times; then `fallback()` (the Tab stop). */
export function focusSelectedRow(selected: () => (() => void) | null, fallback: () => void, later: (step: () => void) => void): void {
  let tries = 0;
  const step = () => {
    const focus = selected();
    if (focus) {
      focus();
      return;
    }
    tries += 1;
    if (tries >= ROW_TRIES) {
      fallback();
      return;
    }
    later(step);
  };
  later(step);
}
