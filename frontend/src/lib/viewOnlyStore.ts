// The view-only state the File tab, the rail and the notice slot share. The project hook reads it
// from the session each frame and writes it here, so the parts outside the panel follow without a
// prop chain (the same shape as `historyPreviewStore.ts`).

import { useSyncExternalStore } from "react";

import type { ViewOnlyNotice } from "@/lib/viewOnly";

interface State {
  notice: ViewOnlyNotice | null;
  /** The refusal a key press left, until it times out or the next one replaces it. */
  refusal: number;
}

let current: State = { notice: null, refusal: 0 };
const listeners = new Set<() => void>();

function emit(next: State): void {
  current = next;
  for (const listener of listeners) {
    listener();
  }
}

/** Sets why the open document is view only, `null` when it is not. */
export function setViewOnly(notice: ViewOnlyNotice | null): void {
  const a = current.notice;
  if (a?.feature === notice?.feature && a?.since === notice?.since) {
    return;
  }
  emit({ notice, refusal: 0 });
}

/** A key that would edit or save was pressed: the slot shows the refusal. */
export function refuseViewOnly(): void {
  if (current.notice !== null) {
    emit({ ...current, refusal: current.refusal + 1 });
  }
}

/** Whether the open document is view only, now. */
export function isViewOnly(): boolean {
  return current.notice !== null;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Why the open document is view only, `null` when it is not. */
export function useViewOnly(): ViewOnlyNotice | null {
  return useSyncExternalStore(subscribe, () => current.notice, () => current.notice);
}

/** The count of refusals so far; a change shows the refusal again. */
export function useViewOnlyRefusals(): number {
  return useSyncExternalStore(subscribe, () => current.refusal, () => current.refusal);
}
