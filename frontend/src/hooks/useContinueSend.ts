import { useRef } from "react";

import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { continueFlow } from "@/lib/continueFlow";
import { type Flow, continueCall } from "@/lib/continueJob";
import { confirmsOf, startCause } from "@/lib/continueStart";
import { NO_CONFIRM, isFailureWord } from "@/lib/continueWorkpiece";
import { refusesTool, refused } from "@/lib/continueTool";
import { type ListEntry } from "@/lib/jobList";

/** The refusals the Workpiece step shows again (the connector's words, ux-notes 7). */
const STEP_WORDS: readonly string[] = ["Work offset changed", "Head moved from the reference point"];

/**
 * The press that starts a continue (`specs/x0k2-continue-job` ux-notes 7): re-reads the last status,
 * sends `ContinueJob` with what the flow confirmed and brings the step back that the connector's
 * refusal names. One implementation for the bar's action and the safety checklist's.
 */
export function useContinueSend(model: MachineControlsModel, mill: boolean) {
  const pending = useRef(false);
  return {
    /** Whether a continue waits for its answer. */
    pending: () => pending.current,
    /** Sends the continue of `row` at `line`; `settled` is called with the answer's kind, `onStepBack` when a refusal brings a step back (the focus goes to that step's first button, ux-notes 7, 10). */
    send(row: ListEntry, line: number, flow: Flow, settled: (kind: string) => void, onStepBack?: (step: "tool" | "workpiece") => void): boolean {
      // The press reads the last status again: a cause that applies by now sends nothing.
      if (pending.current || startCause(model.entry, row, { ...flow, mill }) !== null) return false;
      pending.current = true;
      void model
        .listPress(continueCall(row, line, confirmsOf(row, { ...flow, mill })), (cause) => {
          if (refusesTool(cause)) {
            continueFlow.setTool(refused(flow.tool, cause));
            onStepBack?.("tool");
          } else if (STEP_WORDS.includes(cause) || isFailureWord(cause)) {
            continueFlow.setConfirm(NO_CONFIRM, cause);
            onStepBack?.("workpiece");
          }
        })
        .then((kind) => {
          pending.current = false;
          if (kind === "done") continueFlow.forget(row.job_id);
          settled(kind);
        });
      return true;
    },
  };
}
