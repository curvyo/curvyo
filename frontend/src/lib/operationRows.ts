/**
 * The row logic of the Operations tab (`specs/0101-laser-operations` `ux-notes.md`): the two
 * sections, the accessible names, the summary lines, the reorder limit at the section line, the
 * focus moves and the digit route. Pure functions over the decoded view (`operationsView.ts`); the
 * component only draws what these return.
 */

import { ROW_HEIGHT, entryHeight, rowHeight } from "./operationUnfold.ts";

export { ROW_HEIGHT };
import {
  operationIdKey,
  type OperationKind,
  type OperationRow,
  type OperationSection,
  type OperationsView,
  type TickState,
} from "./operationsView.ts";

/** The kind word, the row's second line and its accessible name (`ux-notes.md` section 4.2). */
export const KIND_WORDS: Record<OperationKind, string> = {
  cut: "Cut",
  score: "Score",
  engrave: "Engrave",
  engrave_outline: "Engrave + Outline",
  cut_out: "Cut-out",
  image: "Image",
  draw: "Draw",
  perforate: "Perforate",
  wavy: "Wavy",
  deboss: "Deboss",
  engrave_line: "Engrave",
  foil: "Foil",
  running_stitch: "Running stitch",
  bean_stitch: "Bean",
  manual_stitch: "Manual",
  zigzag_stitch: "Zigzag",
  e_stitch: "E-stitch",
  ripple: "Ripple",
  tatami_fill: "Tatami fill",
  satin: "Satin",
  satin_column: "Satin column",
  contour: "Contour",
  guided: "Guided",
  meander: "Meander",
  circular: "Circular",
  gradient: "Gradient",
  pattern_stitch: "Pattern stitch",
  cross_stitch: "Cross stitch",
  tartan: "Tartan",
  lettering: "Lettering",
  profile_outside: "Profile outside",
  profile_inside: "Profile inside",
  profile_on_line: "Profile on the line",
  pocket: "Pocket",
  drill: "Drill",
  v_carve: "V-carve",
  face: "Face",
  bore: "Bore",
  chamfer: "Chamfer",
  dogbone: "Dogbone slot",
  unknown: "Unknown operation",
};

/** How far Page Up and Page Down move the focus (`ux-notes.md` section 9). */
export const ROW_JUMP = 5;

/** "1 item" or "4 items". */
export function itemsText(count: number): string {
  return count === 1 ? "1 item" : `${count} items`;
}

/** The row's accessible name (`specs/0029` UX 6.1): a row that runs reads the session's "Cut 1, run 3,
 * 3 min 21 s"; any other row "Cut 1, Cut, 4 items", with ", Output off" when Output is off. */
export function rowName(row: OperationRow): string {
  if (row.run === null) return builtName(row);
  return `${row.accessibleName}${row.groupInPart === null ? "" : `, ${row.groupInPart} in part`}`;
}

function builtName(row: OperationRow): string {
  if (row.kind === "unknown") return `${row.name}, unknown operation`;
  const off = row.output ? "" : ", Output off";
  const part = row.groupInPart === null ? "" : `, ${row.groupInPart} in part`;
  return `${row.name}, ${KIND_WORDS[row.kind]}, ${itemsText(row.items)}${part}${off}`;
}

/** Line 2 of a known, non-grid row in three parts: the muted text, the semibold group words of a
 * mixed tick (`specs/0111` `ux-notes.md` 4.1, after the count) and the muted tail. */
export function rowLine2(row: OperationRow, digit: number | null): { text: string; part: string; tail: string } {
  return {
    text: `${digit} · ${row.line2 ?? `${KIND_WORDS[row.kind]} · ${itemsText(row.items)}`}`,
    part: row.groupInPart === null ? "" : ` · ${row.groupInPart} in part`,
    tail: row.output ? "" : " · Output off",
  };
}

/** Line 2 of a row that runs, after its ring (`specs/0029` UX 6.1): "Cut · 6 items", then the
 * semibold group words of a mixed tick. The digit is the ring, the time sits at the right. */
export function rowRunLine2(row: OperationRow): { text: string; part: string } {
  return {
    text: row.line2 ?? `${KIND_WORDS[row.kind]} · ${itemsText(row.items)}`,
    part: row.groupInPart === null ? "" : ` · ${row.groupInPart} in part`,
  };
}

/** A stable React key of a row: the node id. */
export function rowKey(row: OperationRow): string {
  return operationIdKey(row.id);
}

/** The row's section for the grouping; an unknown operation keeps the Marking place it has in the
 * run order (the session's rule). */
export function sectionOf(row: OperationRow): OperationSection {
  return row.section ?? "marking";
}

/** A group of rows: with Cuts last on, one per section; `section` is null for the flat list. */
export interface RowGroup {
  section: OperationSection | null;
  /** The row and its place in the whole list (the number of the digit route is `index + 1`). */
  rows: Array<{ row: OperationRow; index: number }>;
}

/**
 * The list's groups. With Cuts last on, Marking and Cutting, both always present (an empty
 * section keeps its header and its drop slot, `ux-notes.md` 4.1); with it off, one flat group.
 */
export function listGroups(view: OperationsView): RowGroup[] {
  const indexed = view.rows.map((row, index) => ({ row, index }));
  if (!view.cutsLast) {
    return [{ section: null, rows: indexed }];
  }
  return (["marking", "cutting"] as const).map((section) => ({
    section,
    rows: indexed.filter((entry) => sectionOf(entry.row) === section),
  }));
}

/** The height of a header row, of an operation row, and of its open details (`ux-notes.md` 4.1,
 * 4.2, 4.4): fixed, so the window and the scrollbar agree. */
export const HEADER_HEIGHT = 24;

/** One entry of the list as it is drawn: a section header, or an operation row. */
export type ListEntry =
  | { kind: "header"; section: OperationSection; height: number }
  | { kind: "row"; row: OperationRow; index: number; height: number };

/** The list flattened in drawing order (headers with Cuts last on), each with its height. */
export function listEntries(
  view: OperationsView,
  openKey: string | null = null,
  measuredBody: number | null = null,
  coarse = false,
): ListEntry[] {
  const entries: ListEntry[] = [];
  for (const group of listGroups(view)) {
    if (group.section !== null) {
      entries.push({ kind: "header", section: group.section, height: HEADER_HEIGHT });
    }
    for (const { row, index } of group.rows) {
      // The one unfolded row (`openKey`) is a single tall item: the row and its body.
      entries.push({ kind: "row", row, index, height: entryHeight(openKey === operationIdKey(row.id), measuredBody, rowHeight(row, coarse)) });
    }
  }
  return entries;
}

/** A tick press adds the selection to the operation unless every selected item is in it: a mixed
 * tick becomes full on press and is never cleared directly (`ux-notes.md` 6.2). */
export function tickPressAdds(tick: TickState): boolean {
  return tick !== "all";
}

/**
 * The row an Alt+Up (`step` -1) or Alt+Down (`step` 1) moves row `index` to, or `null` where the
 * move is refused: at the list's end, across the section line with Cuts last on, and for an
 * unknown operation (it can only be renamed or deleted).
 */
export function neighbourIndex(view: OperationsView, index: number, step: -1 | 1): number | null {
  const row = view.rows[index];
  const target = view.rows[index + step];
  if (!row || !target || row.kind === "unknown") return null;
  if (view.cutsLast && sectionOf(target) !== sectionOf(row)) return null;
  return index + step;
}

/** The row the focus goes to for a navigation key, `null` for a key that does not move it. */
export function nextFocusIndex(count: number, current: number, key: string): number | null {
  if (count === 0) return null;
  const last = count - 1;
  switch (key) {
    case "ArrowDown":
      return Math.min(current + 1, last);
    case "ArrowUp":
      return Math.max(current - 1, 0);
    case "Home":
      return 0;
    case "End":
      return last;
    case "PageDown":
      return Math.min(current + ROW_JUMP, last);
    case "PageUp":
      return Math.max(current - ROW_JUMP, 0);
    default:
      return null;
  }
}

/** The operation a digit 1 to 9 names (the number column of the rows); `null` past the rows. */
export function digitRow(view: OperationsView, digit: number): OperationRow | null {
  if (!Number.isInteger(digit) || digit < 1 || digit > 9) return null;
  return view.rows.at(digit - 1) ?? null;
}

/** The number shown on row `index`; `null` for no row. */
export function rowDigit(view: OperationsView, index: number): number | null {
  return view.rows[index] === undefined ? null : index + 1;
}

/** A run of consecutive entries drawn in one section group (`ux-notes.md` 4.3). */
export interface SectionRun {
  /** The section's name, or `null` with Cuts last off (one flat list, no groups). */
  section: OperationSection | null;
  entries: ListEntry[];
}

/** The entries split into the runs of one section each, so each run is one group of the list. An
 * unknown operation's row stays in the Marking run, as in `listGroups`. A window that starts
 * inside a section keeps each row's own section. */
export function sectionRuns(entries: ListEntry[], grouped: boolean): SectionRun[] {
  if (!grouped) {
    return entries.length === 0 ? [] : [{ section: null, entries }];
  }
  const runs: SectionRun[] = [];
  for (const entry of entries) {
    const section: OperationSection = entry.kind === "header" ? entry.section : sectionOf(entry.row);
    const last = runs[runs.length - 1];
    if (last && last.section === section && entry.kind === "row") {
      last.entries.push(entry);
    } else if (last && last.section === section && entry.kind === "header" && last.entries.length === 0) {
      last.entries.push(entry);
    } else {
      runs.push({ section, entries: [entry] });
    }
  }
  return runs;
}

/** The word of the drop badge of a canvas drag over an operation row (`ux-notes.md` 6.3). */
export function assignWord(name: string): string {
  return `Assign to ${name}`;
}

/** Whether the Δ move readout is drawn: never while the pointer is over an operation row
 * (`ux-notes.md` 6.3). */
export function liveReadoutVisible<T>(readout: T | null, overRow: boolean): boolean {
  return readout !== null && !overRow;
}

/** Where the 2 px insertion line of a reorder drag sits (ux-notes 4.6): the top edge of the landing
 * row when the row moves up, its bottom edge when it moves down; none where it already is. */
export function insertionEdge(source: number, target: number): "top" | "bottom" | null {
  if (target === source) return null;
  return target < source ? "top" : "bottom";
}

/** The ghost's top in CSS pixels: it follows the pointer vertically, keeping the grab point, and
 * stays inside the list's box (ux-notes 4.6). */
export function ghostTop(
  pointerY: number,
  grabOffset: number,
  listTop: number,
  listBottom: number,
  height: number,
): number {
  return Math.min(Math.max(pointerY - grabOffset, listTop), listBottom - height);
}

/** What a key on a row's name does (ux-notes 4.4, 4.5, 9): Alt+arrows move the row, F2 renames,
 * Delete arms the trash and, on the armed row, removes it; Enter removes only the armed row. */
export type NameKeyAction = "step-up" | "step-down" | "rename" | "arm" | "remove" | "none";

export function nameKeyAction(key: string, altKey: boolean, armed: boolean): NameKeyAction {
  if (altKey && key === "ArrowUp") return "step-up";
  if (altKey && key === "ArrowDown") return "step-down";
  if (key === "F2") return "rename";
  if (key === "Delete") return armed ? "remove" : "arm";
  if (key === "Enter" && armed) return "remove";
  return "none";
}

/** Whether the focus goes back to the row when a rename ends (ux-notes 4.4, 15): Enter and Escape
 * keep it on the row; leaving the field by a press elsewhere (a blur) does not take it back. */
export function focusAfterRename(reason: "enter" | "escape" | "blur"): boolean {
  return reason !== "blur";
}

/** The index of the first row of `after` appended behind every row of `before`, when `before`'s
 * rows are all still there in the same order and at least one is; else `null`. */
export function firstAppended(before: string[], after: string[]): number | null {
  if (before.length === 0 || after.length <= before.length) return null;
  return before.every((key, index) => after[index] === key) ? before.length : null;
}
