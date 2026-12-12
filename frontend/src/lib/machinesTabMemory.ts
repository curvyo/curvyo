// The Machines tab's memory across a render or a tab switch (UX unify 4.2, 4.4; `specs/0171`
// criteria 6 and 7): the row whose Name field opens next, the row the "…" of the Document tab
// asked for, and which machine rows are open (a per-user preference, not in the project and not
// synced). Pure, so the tests load it without a bundler.

/** The row whose Name field opens on its next render ("+ Machine", Duplicate). */
let nameRequest: string | null = null;

/** Asks the row `id` to open its Name field on its next render. */
export function requestName(id: string): void {
  nameRequest = id;
}

/** Whether row `id` was asked to open its Name field, the request kept (a render may repeat). */
export function nameRequested(id: string): boolean {
  return nameRequest === id;
}

/** Whether row `id` was asked to open its Name field; the request is used up. */
export function takeNameRequest(id: string): boolean {
  if (nameRequest !== id) return false;
  nameRequest = null;
  return true;
}

/** The storage key of the open machine rows (`specs/0171` UX 2.1): the set of open ids; a
 * machine without an entry is closed. */
export const MACHINE_ROWS_OPEN_KEY = "curvyo.machine-rows-open";

/** What the open rows need of the webview's `localStorage`. */
export interface RowsStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

function defaultStorage(): RowsStorage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

/** The ids of the open machine rows; none when nothing is kept or the storage cannot be read. */
export function readOpenRows(storage: RowsStorage | undefined = defaultStorage()): Set<string> {
  try {
    const value: unknown = JSON.parse(storage?.getItem(MACHINE_ROWS_OPEN_KEY) ?? "[]");
    return new Set(Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : []);
  } catch {
    return new Set();
  }
}

/** Keeps the open rows, only those still in `listed` (a deleted machine's entry goes at the next
 * write). A failing write is ignored: the next start shows every row closed. */
export function writeOpenRows(
  open: ReadonlySet<string>,
  listed: readonly string[],
  storage: RowsStorage | undefined = defaultStorage(),
): void {
  try {
    storage?.setItem(MACHINE_ROWS_OPEN_KEY, JSON.stringify(listed.filter((id) => open.has(id))));
  } catch {
    /* Not kept. */
  }
}

/** `open` with row `id` opened or closed. */
export function withRow(open: ReadonlySet<string>, id: string, isOpen: boolean): Set<string> {
  const next = new Set(open);
  if (isOpen) next.add(id);
  else next.delete(id);
  return next;
}

/** Collapse all / Expand all (`specs/0171` criterion 7): while any of `ids` is open the button
 * closes every row, once all are closed it opens them all. */
export function collapseAll(ids: readonly string[], open: ReadonlySet<string>): { label: "Collapse all" | "Expand all"; next: Set<string> } {
  const anyOpen = ids.some((id) => open.has(id));
  return anyOpen ? { label: "Collapse all", next: new Set() } : { label: "Expand all", next: new Set(ids) };
}

/** The row the "…" of the Document tab asked to open, across the tab switch. */
let rowRequest: string | null = null;

/** Asks the tab to show the row `id` with its name focused ("…", UX unify 4.1); `null` asks
 * for none (a page copy with no record). */
export function requestRow(id: string | null): void {
  rowRequest = id;
}

/** The row the "…" asked for, the request kept. */
export function requestedRow(): string | null {
  return rowRequest;
}

/** Whether the "…" asked for row `id`; the request is used up. */
export function takeRowRequest(id: string): boolean {
  if (rowRequest !== id) return false;
  rowRequest = null;
  return true;
}

/** The open-rows key of a maintenance task's History fold (`specs/zxzg-machine-maintenance` UX
 * notes 14, MU22): kept with the open machine rows, per machine and task. */
export function historyRowKey(machineId: string, taskId: string): string {
  return `history:${machineId}:${taskId}`;
}

/** The History folds in `open` whose machine is still listed, so a write keeps them. */
export function historyKeysOf(open: ReadonlySet<string>, machineIds: readonly string[]): string[] {
  return [...open].filter((key) => key.startsWith("history:") && machineIds.includes(key.split(":")[1] ?? ""));
}
