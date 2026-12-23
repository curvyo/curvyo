// The Continue job mode of this app (`specs/x0k2-continue-job` ux-notes 1): one flow at most, opened
// by the interrupted row's button in the footer and shown by the Continue bar over the canvas. A
// module store, as the Focus point mode is, so the two places need no common parent.
import { useSyncExternalStore } from "react";

import { type Flow, type Kept, beginFlow } from "./continueJob.ts";
import { type WorkpieceConfirm } from "./continueWorkpiece.ts";
import { type ToolRun } from "./continueTool.ts";

let flow: Flow | null = null;
/** What was pressed for an interrupted entry, by job id (ux-notes X29). */
const kept = new Map<string, Kept>();
const listeners = new Set<() => void>();

const publish = () => {
  for (const listener of listeners) listener();
};

/** The press of the Tool step's current row, set by the bar that owns the measurement so that the
 * footer's rows do what the bar's buttons do with one implementation (ux-notes 11). */
let rowPress: ((row: string) => void) | null = null;

export const continueFlow = {
  /** The bar registers its row press; returns the undo. */
  bindRowPress(press: (row: string) => void) {
    rowPress = press;
    return () => {
      if (rowPress === press) rowPress = null;
    };
  },
  pressRow(row: string) {
    rowPress?.(row);
  },
  get: (): Flow | null => flow,
  begin(next: Omit<Flow, "back" | "workpiece" | "tool" | "referenceOpen">) {
    flow = beginFlow(next, kept.get(next.jobId));
    publish();
  },
  /** A reference step opened or closed. */
  setReferenceOpen(open: boolean) {
    if (flow === null || flow.referenceOpen === open) return;
    flow = { ...flow, referenceOpen: open };
    publish();
  },
  /** Start was accepted or the entry left the list: what was kept for it goes. */
  forget(jobId: string) {
    kept.delete(jobId);
  },
  /** "Workpiece moved" was pressed: kept for the entry. */
  setMoved() {
    if (flow === null || flow.workpiece.moved) return;
    flow = { ...flow, workpiece: { ...flow.workpiece, moved: true } };
    kept.set(flow.jobId, { moved: true, tool: kept.get(flow.jobId)?.tool ?? flow.tool });
    publish();
  },
  /** The Workpiece confirm was given or cleared (`why` is the word the step shows after a clear). */
  setConfirm(confirm: WorkpieceConfirm, why: string | null) {
    if (flow === null) return;
    flow = { ...flow, workpiece: { ...flow.workpiece, confirm, cleared: why } };
    publish();
  },
  /** The Tool step's run changed; a press of New tool is kept for the entry. */
  setTool(tool: ToolRun) {
    if (flow === null) return;
    flow = { ...flow, tool };
    if (tool.pressed) kept.set(flow.jobId, { moved: kept.get(flow.jobId)?.moved ?? flow.workpiece.moved, tool });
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
