// The Continue job mode of this app (`specs/x0k2-continue-job` ux-notes 1): one flow at most, opened
// by the interrupted row's button in the footer and shown by the Continue bar over the canvas. A
// module store, as the Focus point mode is, so the two places need no common parent.
import { useSyncExternalStore } from "react";

import { type Flow } from "./continueJob.ts";

let flow: Flow | null = null;
const listeners = new Set<() => void>();

const publish = () => {
  for (const listener of listeners) listener();
};

export const continueFlow = {
  get: (): Flow | null => flow,
  begin(next: Omit<Flow, "back">) {
    flow = { ...next, back: 0 };
    publish();
  },
  end() {
    if (flow === null) return;
    flow = null;
    publish();
  },
  /** Moves the entry to `back` steps before the proposed one. */
  setBack(back: number) {
    if (flow === null || flow.back === back) return;
    flow = { ...flow, back };
    publish();
  },
  subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
};

/** The open flow, `null` while none is. */
export function useContinueFlow(): Flow | null {
  return useSyncExternalStore(continueFlow.subscribe, continueFlow.get, continueFlow.get);
}
