// The rules of a cloud section's Recent on the page (`specs/yccg-cloud` c3, ux-notes 21.2, 21.3,
// 21.5): the rows' JSON, the hold while the pointer is over the list, the row's state, where the
// focus goes after Remove, and what a press does. Pure and free of imports so the node tests run
// it; the words are the module's (`cloud_recent_text`).

/** One row as `WasmDeviceGroup.recent_rows_json` gives it. */
export interface RecentRow {
  document: string;
  workspace: string;
  name: string;
  line: string;
  tooltip: string;
  label: string;
  remove: string;
  /** The list path (folders, then the name). */
  path: string[];
  /** The tree's file path (`.curvyo` on the last). */
  file: string[];
}

/** Reads the rows; anything malformed is left out. */
export function parseRecentRows(json: string): RecentRow[] {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return [];
  }
  if (!Array.isArray(value)) {
    return [];
  }
  const texts = ["document", "workspace", "name", "line", "tooltip", "label", "remove"] as const;
  return value.filter(
    (row): row is RecentRow =>
      typeof row === "object" &&
      row !== null &&
      texts.every((key) => typeof (row as Record<string, unknown>)[key] === "string") &&
      Array.isArray(row.path) &&
      Array.isArray(row.file),
  );
}

/** Arriving changes wait at most this long while the pointer is over the list (ux-notes 21.2,
 * **Proposal**). */
export const RECENT_HOLD_MS = 10_000;

/** The rows a section draws: arriving changes wait while the pointer is over the list, at most
 * `RECENT_HOLD_MS`; an own change (an opening, Remove, Clear list here) goes through at once. */
export class RecentHold {
  private shown: RecentRow[] = [];
  private key = "";
  private heldSince: number | null = null;

  /** Whether the last look held a change back. */
  holding(): boolean {
    return this.heldSince !== null;
  }

  /** The rows to draw now for the newest `rows`. */
  look(rows: RecentRow[], pointerOver: boolean, own: boolean, now: number): RecentRow[] {
    const key = rows.map((row) => `${row.document}|${row.name}|${row.line}`).join(",");
    if (key === this.key) {
      this.heldSince = null;
      return this.shown;
    }
    if (pointerOver && !own && this.key !== "") {
      this.heldSince ??= now;
      if (now - this.heldSince < RECENT_HOLD_MS) {
        return this.shown;
      }
    }
    this.heldSince = null;
    this.key = key;
    this.shown = rows;
    return rows;
  }
}

/** Where the focus goes after Remove of the row at `index` among `count`: the next row, else the
 * previous one, else the workspace list (ux-notes 21.5). */
export function focusAfterRemove(index: number, count: number): { row: number } | "workspaces" {
  if (index + 1 < count) {
    return { row: index };
  }
  if (index > 0) {
    return { row: index - 1 };
  }
  return "workspaces";
}

/** What a press on a row does (ux-notes 21.3). */
export type RecentPress =
  /** Its workspace is open and the tree has the row: the tree row's opening. */
  | { kind: "row" }
  /** Its workspace is open but the tree lacks the document: the entry is removed and the
   * workspace's row press runs (its newest document). */
  | { kind: "gone" }
  /** Another workspace or none is open: that workspace opens with this document. */
  | { kind: "workspace" }
  /** Browser: its list is not here, it is fetched first, then opened with this document. */
  | { kind: "fetch" };

export function recentPress(facts: { workspaceOpen: boolean; rowInTree: boolean; browser: boolean; listHere: boolean }): RecentPress {
  if (facts.workspaceOpen) {
    return facts.rowInTree ? { kind: "row" } : { kind: "gone" };
  }
  if (facts.browser && !facts.listHere) {
    return { kind: "fetch" };
  }
  return { kind: "workspace" };
}

/** A row's state (ux-notes 21.2): `receiving` while its document is being received,
 * `not-available-offline` in a browser that does not hold it while the room is unreachable,
 * `not-on-this-computer` on a desktop whose workspace is still arriving, else `normal`. */
export function recentRowState(facts: {
  receiving: boolean;
  browser: boolean;
  here: boolean;
  reachable: boolean;
  arriving: boolean;
}): "normal" | "receiving" | "not-available-offline" | "not-on-this-computer" {
  if (facts.receiving) {
    return "receiving";
  }
  if (facts.browser) {
    return !facts.here && !facts.reachable ? "not-available-offline" : "normal";
  }
  return facts.arriving ? "not-on-this-computer" : "normal";
}
