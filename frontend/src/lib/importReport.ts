// The report after a LightBurn import with something to act on (`specs/0179-lbrn2-import`
// `ux-notes.md` section 3, L2): one persistent notice in the canvas slot until OK, the next Open,
// Import or drop, or an undo or redo.
import { useSyncExternalStore } from "react";

let current: string | null = null;
const listeners = new Set<() => void>();

/** Shows the report (lines separated by `\n`), or with null or an empty text closes it. */
export function setImportReport(next: string | null): void {
  const value = next === "" ? null : next;
  if (current === value) {
    return;
  }
  current = value;
  for (const listener of listeners) {
    listener();
  }
}

/** The report the canvas notice slot shows. */
export function useImportReport(): string | null {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => current,
  );
}

/** Whether `fileName` names a LightBurn project (by extension, case-insensitive). */
export function isLbrn2Name(fileName: string): boolean {
  return /\.lbrn2$/i.test(fileName);
}
