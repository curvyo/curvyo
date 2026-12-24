import { useState } from "react";

import { SafetyChecklist } from "@/components/panel/SafetyChecklist";
import { SendToMachine } from "@/components/panel/SendToMachine";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import type { OutputApi } from "@/hooks/useOutput";
import type { OutputGroup } from "@/lib/outputView";
import { armEnds, sendPress } from "@/lib/sendArm";
import { sendCauseText } from "@/lib/sendText";
import { boundRoom, inCloudGroup, pathOf } from "@/lib/cloudConnectors";
import { startWarnings } from "@/lib/cloudFooter";
import { connector_cloud_word } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** Puts the keyboard back on the Send button once the row is drawn again. */
function focusSend(): void {
  requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-send-job]")?.focus());
}

/** The start warning's sentence while a send and start to `profileId` goes through the cloud for
 * the first time this session (`specs/yccg-cloud` ux-notes 22.6, Frage 1tx9 A), else `null`. */
function cloudStartWarning(profileId: string): { sentence: string; onStarted: () => void } | null {
  const room = inCloudGroup() ? boundRoom(profileId) : "";
  if (!startWarnings.due(room === "" ? null : pathOf(profileId), room)) return null;
  return { sentence: connector_cloud_word("start-warning"), onStarted: () => startWarnings.started(room) };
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
    // The first start through the cloud says the start warning in the checklist, whose Confirm
    // counts as its second press (`specs/yccg-cloud` ux-notes 22.6, Frage 1tx9 A; UX review M5).
    const warning = send.starts ? cloudStartWarning(send.profileId) : null;
    return (
      <SafetyChecklist
        notice={notice}
        sentence={warning?.sentence}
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
          if (action === "sendAndStart") warning?.onStarted();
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
            warning={cloudStartWarning(send.profileId)}
          />
        )}
      </div>
      {exportReason}
    </>
  );
}
