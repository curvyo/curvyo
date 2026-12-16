// The Advanced fold of the picture block (`specs/cb8k-image-sharpen` criteria 41 to 47,
// `ux-notes.md` §9): one open-or-folded state for the whole app session, kept above the block,
// and the rules that decide what the block shows.
import { useSyncExternalStore } from "react";

import type { AdjustmentsView } from "@/lib/adjustmentsView";

/** Open or folded for every picture; folded at every start of the app (criterion 44). Never
 * stored, never an undo step. */
let open = false;
const listeners = new Set<() => void>();

/** The app-session state. */
export function advancedOpen(): boolean {
  return open;
}

/** Writes the app-session state: only a press on the disclosure calls it (criterion 45). */
export function setAdvancedOpen(next: boolean): void {
  if (next === open) return;
  open = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The app-session state as React state, shared by every block. */
export function useAdvancedOpen(): boolean {
  return useSyncExternalStore(subscribe, advancedOpen, advancedOpen);
}

/** Whether the shown picture's Preset is Expert. */
export function isExpert(view: AdjustmentsView): boolean {
  return view.presets.some((preset) => preset.pressed && preset.key === "expert");
}

/**
 * Whether the block opens Advanced by itself (criterion 45), without writing the session state:
 * on mount for an Expert picture (`before` is `null`), and when the shown picture becomes Expert
 * from outside the strip (Restore, Paste adjustments, undo, the clone's Original's). A pick in the
 * strip (`fromStrip`) never changes it; leaving Expert never folds (`current` is kept).
 */
export function autoOpen(before: boolean | null, expert: boolean, current: boolean, fromStrip: boolean): boolean {
  if (before === null) return expert;
  if (expert && !before && !fromStrip) return true;
  return current;
}

/** The step rows the folded block shows (criterion 46): the busy ones and the one holding the
 * focus until it blurs, in stack order; never a row the stack no longer has. */
export function foldedRows(view: AdjustmentsView, focused: number | null): AdjustmentsView["steps"] {
  return view.steps.filter((row) => row.index !== null && (view.busyRows.includes(row.index) || row.index === focused));
}

/** The changed marker while folded (criterion 43): the description, `null` for no dot. */
export function changedMarker(view: AdjustmentsView, advanced: boolean): string | null {
  return advanced ? null : view.changed;
}
