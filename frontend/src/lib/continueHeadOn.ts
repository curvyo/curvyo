// The press of "Head is on the point" in the Continue bar (`specs/x0k2-continue-job` ux-notes 11, criteria 28, 29):
// one point, the first of two, or the second with the distance check. It reads the last status and writes the flow.
import { type StatusMessage } from "./connectorText.ts";
import { continueFlow } from "./continueFlow.ts";
import { type Flow } from "./continueJob.ts";
import { NO_CONFIRM, type WorkpieceStep, headOnIndex, pairMap, referenceConfirm, secondConfirm } from "./continueWorkpiece.ts";
import { type ListEntry } from "./jobList.ts";

export function pressHeadOn({
  step,
  flow,
  row,
  status,
  say,
}: {
  step: WorkpieceStep | null;
  flow: Flow;
  row: ListEntry | undefined;
  status: StatusMessage | null | undefined;
  /** The bar's polite region. */
  say: (text: string) => void;
}) {
  const index = headOnIndex(step);
  if (index === null) {
    const confirm = referenceConfirm(status, false, flow.mill);
    if (confirm !== null) continueFlow.setConfirm(confirm, null);
    return;
  }
  if (index === 1) {
    const confirm = referenceConfirm(status, true, flow.mill);
    if (confirm !== null) {
      continueFlow.setConfirm(confirm, null);
      say("Reference 1 set");
    }
    return;
  }
  const confirm = secondConfirm(flow.workpiece.confirm, status);
  if (confirm === null || confirm.at === null || confirm.second == null || row?.references == null) return;
  // The distance check (criterion 29): both confirms go and the step shows the words.
  const [first, second] = row.references;
  const map = first == null || second == null ? null : pairMap([first, second], [confirm.at, confirm.second]);
  if (map !== null && "error" in map) continueFlow.setConfirm(NO_CONFIRM, map.error);
  else continueFlow.setConfirm(confirm, null);
}
