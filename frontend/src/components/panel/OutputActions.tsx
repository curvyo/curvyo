import { useState } from "react";

import { SafetyChecklist } from "@/components/panel/SafetyChecklist";
import { SendToMachine } from "@/components/panel/SendToMachine";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { connectorMachine } from "@/lib/connectorMachine";
import { machineNamed } from "@/lib/connectorViews";
import type { OutputApi } from "@/hooks/useOutput";
import type { OutputGroup } from "@/lib/outputView";
import { armEnds, sendPress } from "@/lib/sendArm";
import { sendCauseText } from "@/lib/sendText";

/** Puts the keyboard back on the Send button once the row is drawn again. */
function focusSend(): void {
  requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-send-job]")?.focus());
}

/**
 * The last row of the Output group: Export job file and Send to machine. While the family's
 * safety checklist is due, the press of Send that would arm opens the checklist in the row's
 * place (`specs/bjx3-safety-notices` ux-notes 2); its Confirm sends and starts in one action. It
 * closes, sending nothing, when the job changes or Send can no longer start.
 */
export function OutputActions({
  api,
  view,
  starting,
  willStart,
  exportButton,
  exportReason,
  onReturnFocus,
}: {
  api: OutputApi;
  view: OutputGroup;
  /** A send that asked for a start runs, until the connector's answer to the start. */
  starting: boolean;
  willStart: (profileId: string) => boolean;
  /** The Export job file button and its sr-only reason, drawn by the group. */
  exportButton: React.ReactNode;
  exportReason: React.ReactNode;
  onReturnFocus: () => void;
}) {
  const send = view.send;
  const entry = useLinkEntry(send?.profileId ?? null, send?.address ?? "", false, false);
  const machine = send === null ? null : machineNamed(entry.machines, connectorMachine(send.profileId));
  const safety = useSafetyNotices();
  const [open, setOpen] = useState<{ job: number } | null>(null);
  const notice = send === null ? null : safety.due(send.family);
  const pressable = send !== null && send.enabled && send.cause !== "sending" && !starting;
  // It closes, sending nothing, when the job changes or Send can no longer start (ux-notes 2.3);
  // the stale state is dropped while rendering, so it cannot come back with the same job.
  if (open !== null && (send === null || notice === null || armEnds(true, send.starts, pressable, send.job, open.job))) {
    setOpen(null);
  }
  if (send !== null && notice !== null && open !== null) {
    return (
      <SafetyChecklist
        notice={notice}
        onCancel={(pointer) => {
          setOpen(null);
          if (!pointer) focusSend();
        }}
        onConfirm={(tick, pointer) => {
          if (tick) safety.hide(notice);
          setOpen(null);
          // The built armed path over a fresh status (`0134` P4): a job that became held while
          // the checklist was read is only sent, not started.
          const action = sendPress({ pressable, starts: send.starts, armed: true, fresh: () => willStart(send.profileId) });
          if (action !== "ignore") void api.send.press(action === "sendAndStart");
          if (pointer) onReturnFocus();
          else focusSend();
        }}
      />
    );
  }
  return (
    <>
      <div className="flex gap-1">
        {exportButton}
        {send === null ? null : (
          <SendToMachine
            enabled={send.enabled}
            cause={sendCauseText(send)}
            sending={send.cause === "sending"}
            starting={starting}
            starts={send.starts}
            job={send.job}
            checklist={notice !== null}
            onChecklist={() => setOpen({ job: send.job })}
            onSend={(start) => api.send.press(start)}
            willStart={() => willStart(send.profileId)}
            onReturnFocus={onReturnFocus}
            machine={machine}
          />
        )}
      </div>
      {exportReason}
    </>
  );
}
