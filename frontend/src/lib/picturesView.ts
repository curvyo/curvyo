// The Pictures part of an unfolded Image row and the Style tab's pointer as the host reads them
// (`specs/cb8k-image-sharpen` criteria 31, 32, 37; `ux-notes.md` §8). The session decides every
// row, text and state; this only checks the shapes.
import { isObject } from "./operationSettingsView.ts";

/** One picture row (`ux-notes.md` §8.1). */
export interface PictureRow {
  /** Line 1: the Layers name. */
  name: string;
  /** Line 2: the summary, or "Cannot be read". */
  summary: string;
  /** An Out of date AI result: the warning glyph before the summary. */
  stale: boolean;
  /** No chevron while `false`; a press only selects it. */
  readable: boolean;
  /** The open row, whose block shows under it. */
  open: boolean;
  /** Reached through a placed page: no Crop on the canvas. */
  placed: boolean;
}

/** The Pictures part (criterion 31). */
export interface PicturesPart {
  /** "Pictures in Image 1", the list's accessible name. */
  name: string;
  rows: PictureRow[];
  /** "Stored results 120 MB of 512 MB", once as the part's last line. */
  storedResults: { line: string; warns: boolean } | null;
}

/** The Style tab's read-only pointer (criterion 37). */
export interface AdjustPointer {
  summary: string;
  stale: boolean;
  /** "Image 1 on Laser 1", "Image 1", "… and 2 more" or "Not in an Image operation". */
  line: string;
  /** The jump; `null` while the picture is in no Image operation. */
  button: { text: string; name: string } | null;
}

function asRow(value: unknown): PictureRow | null {
  if (
    !isObject(value) ||
    typeof value.name !== "string" ||
    typeof value.summary !== "string" ||
    typeof value.stale !== "boolean" ||
    typeof value.readable !== "boolean" ||
    typeof value.open !== "boolean" ||
    typeof value.placed !== "boolean"
  ) {
    return null;
  }
  return {
    name: value.name,
    summary: value.summary,
    stale: value.stale,
    readable: value.readable,
    open: value.open,
    placed: value.placed,
  };
}

/** The part from its parsed JSON: `null` when absent, `undefined` for a wrong shape. */
export function decodePicturesPart(value: unknown): PicturesPart | null | undefined {
  if (value === undefined || value === null) return null;
  if (!isObject(value) || typeof value.name !== "string" || !Array.isArray(value.rows)) return undefined;
  const rows = value.rows.map(asRow);
  if (rows.some((row) => row === null)) return undefined;
  const budget = value.stored_results;
  let storedResults: PicturesPart["storedResults"] = null;
  if (budget !== null) {
    if (!isObject(budget) || typeof budget.line !== "string" || typeof budget.warns !== "boolean") return undefined;
    storedResults = { line: budget.line, warns: budget.warns };
  }
  return { name: value.name, rows: rows as PictureRow[], storedResults };
}

/** The pointer from `adjust_pointer_view_json`; `null` when absent or of the wrong shape. */
export function decodePointerText(text: string): AdjustPointer | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (
    !isObject(value) ||
    typeof value.summary !== "string" ||
    typeof value.stale !== "boolean" ||
    typeof value.line !== "string"
  ) {
    return null;
  }
  const button = value.button;
  if (button !== null && !(isObject(button) && typeof button.text === "string" && typeof button.name === "string")) return null;
  return {
    summary: value.summary,
    stale: value.stale,
    line: value.line,
    button: button === null ? null : { text: button.text as string, name: button.name as string },
  };
}

/** What a key on a picture row does (`ux-notes.md` §8.7): move the roving stop, open, fold, or
 * hand the focus to the operation row (Escape); `null` for any other key. */
export type PictureRowKey =
  | { kind: "move"; to: number }
  | { kind: "open" }
  | { kind: "fold" }
  | { kind: "toOperation" };

export function pictureRowKey(key: string, at: number, count: number): PictureRowKey | null {
  switch (key) {
    case "ArrowDown":
      return at + 1 < count ? { kind: "move", to: at + 1 } : null;
    case "ArrowUp":
      return at > 0 ? { kind: "move", to: at - 1 } : null;
    case "Home":
      return { kind: "move", to: 0 };
    case "End":
      return { kind: "move", to: count - 1 };
    case "Enter":
    case " ":
    case "ArrowRight":
      return { kind: "open" };
    case "ArrowLeft":
      return { kind: "fold" };
    case "Escape":
      return { kind: "toOperation" };
    default:
      return null;
  }
}

/** The roving stop of the list: the open row, else the first. */
export function pictureStop(rows: readonly PictureRow[]): number {
  const open = rows.findIndex((row) => row.open);
  return open < 0 ? 0 : open;
}

/** Where the focus goes when the focused picture row `at` of `before` rows is gone (criterion
 * 38): the next row, else the previous one, else the operation row (`null`). */
export function focusAfterLeave(at: number, after: number): number | null {
  if (after === 0) return null;
  return Math.min(at, after - 1);
}
