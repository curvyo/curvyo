// What greys the Continue bar's Start and what it sends (`specs/x0k2-continue-job` ux-notes 7):
// the machine's causes, then the first open step in step order (Machine, Tool, Workpiece, Entry).
// One function for the bar's action and the safety checklist's, so the press that re-reads the
// status and the label that shows the cause cannot disagree. Pure.
import { type Confirms } from "./continueJob.ts";
import { type LinkEntry } from "./connectorLink.ts";
import { type WorkpieceState, confirmGiven, workpieceCause, workpieceStep } from "./continueWorkpiece.ts";
import { type ToolRun, entryWaits, isMeasured, isSensor, STOPPED_AT_CHANGE, toolStartCause } from "./continueTool.ts";
import { type ListEntry } from "./jobList.ts";
import { continueCause, machineStep } from "./machineControls.ts";

/** The parts of the flow Start reads. */
export interface StartFlow {
  mill: boolean;
  workpiece: WorkpieceState;
  tool: ToolRun;
}

/** The Workpiece state as the step reads it: this flow's own measurement is no change of the Z
 * offset on a job without a sensor (ux-notes 11, X25). */
export function workpieceState(row: ListEntry, flow: StartFlow): WorkpieceState {
  return { ...flow.workpiece, measured: isMeasured(flow.tool), sensor: isSensor(flow.tool.scenario) || row.tool_need === "length_missing" };
}

/** Why Start waits now, `null` when a press goes out. */
export function startCause(entry: LinkEntry, row: ListEntry, flow: StartFlow): string | null {
  return (
    continueCause(entry, row, flow.mill) ??
    machineStep(entry, row, flow.mill, confirmGiven(flow.workpiece.confirm)) ??
    toolStartCause(row, flow.mill, flow.tool) ??
    workpieceCause(workpieceStep(row, flow.mill, workpieceState(row, flow))) ??
    (flow.mill && entryWaits(row, isMeasured(flow.tool)) ? STOPPED_AT_CHANGE : null)
  );
}

/** What `ContinueJob` carries of the flow. */
export function confirmsOf(row: ListEntry, flow: StartFlow): Confirms {
  return { workpiece: workpieceState(row, flow), measured: flow.mill && isMeasured(flow.tool) };
}
