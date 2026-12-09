/**
 * The key and pointer rules of the colour block's strips and swatch grids
 * (`specs/0022-color-management/ux-notes` U3, U4, U9): pure, so a test reads them without a DOM.
 */

/** Cells per row of a swatch grid (criterion 9). */
export const GRID_COLUMNS = 10;
/** Rows of a palette's viewport (criterion 51). */
export const VIEW_ROWS = 5;
/** One cell's hit area, px (criterion 9). */
export const CELL = 24;
/** Where the first cell starts inside the 244 px column, px. */
export const GRID_LEFT = 2;

/** The strip cell a key moves to: Left and Right without wrapping, Home and End; `null` for any
 * other key. */
export function stripTarget(key: string, index: number, count: number): number | null {
  switch (key) {
    case "ArrowLeft":
      return Math.max(0, index - 1);
    case "ArrowRight":
      return Math.min(count - 1, index + 1);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

/** The grid entry a key moves the roving position to (UX notes U4): Left and Right run across
 * rows and stop at the ends; Up and Down keep the column, Down with no cell below goes to the last
 * entry, Up on the first row stays; Home and End. `null` for any other key. */
export function gridTarget(key: string, index: number, count: number): number | null {
  if (count === 0) {
    return null;
  }
  switch (key) {
    case "ArrowLeft":
      return Math.max(0, index - 1);
    case "ArrowRight":
      return Math.min(count - 1, index + 1);
    case "ArrowUp":
      return index < GRID_COLUMNS ? index : index - GRID_COLUMNS;
    case "ArrowDown":
      return index + GRID_COLUMNS < count ? index + GRID_COLUMNS : count - 1;
    case "PageUp":
      // One view of five rows up, the same column, clamped on the first row like Up.
      return Math.max(index - VIEW_ROWS * GRID_COLUMNS, index % GRID_COLUMNS);
    case "PageDown":
      return index + VIEW_ROWS * GRID_COLUMNS < count ? index + VIEW_ROWS * GRID_COLUMNS : count - 1;
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}

/** The place Alt+arrow moves the entry at `index` to, clamped at the ends (UX notes U9): one place
 * left or right, one row (ten places) up or down; `null` for any other key. */
export function altMoveTarget(key: string, index: number, count: number): number | null {
  const by: Record<string, number> = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -GRID_COLUMNS,
    ArrowDown: GRID_COLUMNS,
  };
  const step = by[key];
  if (step === undefined) {
    return null;
  }
  return Math.min(count - 1, Math.max(0, index + step));
}

/** The insertion boundary under a pointer at (`x`, `y`) in grid coordinates (px from the grid
 * box's top left): the entry index the dragged entry would be put before, `count` for "at the
 * end". `null` more than 12 px outside the grid (UX notes U9). */
export function insertionAt(x: number, y: number, count: number, rows: number): number | null {
  const width = GRID_LEFT * 2 + CELL * GRID_COLUMNS;
  if (x < -12 || x > width + 12 || y < -12 || y > rows * CELL + 12) {
    return null;
  }
  const row = Math.min(rows - 1, Math.max(0, Math.floor(y / CELL)));
  const boundary = Math.min(GRID_COLUMNS, Math.max(0, Math.round((x - GRID_LEFT) / CELL)));
  return Math.min(count, row * GRID_COLUMNS + boundary);
}

/** The place entry `from` ends at when it is dropped before `insertion`; `null` when that is
 * where it already is (a drop at its own two boundaries is no move). */
export function dropTarget(from: number, insertion: number): number | null {
  const to = insertion > from ? insertion - 1 : insertion;
  return to === from ? null : to;
}

/** The roving position after the entries changed: the entry stays (`index` when it still fits). */
export function clampPosition(index: number, count: number): number {
  return Math.max(0, Math.min(index, count - 1));
}

/** Rows of the palette list's viewport (UX notes U22). */
export const LIST_VIEW_ROWS = 6;

/** The index a key moves the focused row to, `null` for any other key. */
export function listTarget(key: string, index: number, count: number): number | null {
  switch (key) {
    case "ArrowUp":
      return Math.max(0, index - 1);
    case "ArrowDown":
      return Math.min(count - 1, index + 1);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    case "PageUp":
      return Math.max(0, index - LIST_VIEW_ROWS);
    case "PageDown":
      return Math.min(count - 1, index + LIST_VIEW_ROWS);
    default:
      return null;
  }
}
