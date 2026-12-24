import { type MouseEvent, useEffect, useRef, useState } from "react";

import { WorkpieceGroup, ToolGroup, focusIn } from "@/components/ContinueSteps";
import { EntryGroup } from "@/components/ContinueEntry";
import { MachineGroup } from "@/components/ContinueMachine";
import { StartGroup } from "@/components/ContinueStart";
import { useContinueDrag } from "@/hooks/useContinueDrag";
import { useContinueEscape } from "@/hooks/useContinueEscape";
import { useContinueFocus } from "@/hooks/useContinueFocus";
import { useContinueSpeech } from "@/hooks/useContinueSpeech";
import { useStartGuard } from "@/hooks/useStartGuard";
import { useContinueSend } from "@/hooks/useContinueSend";
import { useMachineControls } from "@/hooks/useMachineControls";
import { useToolMeasure } from "@/hooks/useToolMeasure";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import type { FramePage } from "@/hooks/useFramePage";
import { continueFlow, useContinueFlow } from "@/lib/continueFlow";
import { type Flow, chosenPoint, continueName, guardOpen, entryLine, entryName, flowHolds } from "@/lib/continueJob";
import { formatCount } from "@/lib/connectorText";
import { startCause, workpieceState } from "@/lib/continueStart";
import { entryWaits, isMeasured, pointsPending, toolPressCause, toolStep } from "@/lib/continueTool";
import { pressHeadOn } from "@/lib/continueHeadOn";
import { markerPoints } from "@/lib/continueMarkers";
import { afterClear, clearedBy, confirmCause, confirmGiven, pageMirrored, referenceOpen, setUpConfirm, workpieceStep } from "@/lib/continueWorkpiece";
import { CONFIRM_GUARD_MS } from "@/lib/jobList";
import { decodeJogView, unlockCause } from "@/lib/machineJogView";
import { linkJson } from "@/lib/machineSettingsView";
import { NOT_FOR_LINUXCNC, type MachineStep, cannotHome, drivesLinuxcnc, homeButton, machineStep, positionIsYourWord } from "@/lib/machineControls";
import { isTauri } from "@/platform/host";

const DIVIDER = (
  <span
    aria-hidden
    className="mx-1 h-5 w-px shrink-0"
    style={{
      background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)",
    }}
  />
);

/**
 * The Continue bar (`specs/x0k2-continue-job` ux-notes 1, 2, 5, 7): the Operation bar of the Continue
 * job mode. It replaces the tool's bar while the interrupted row's Continue job is pressed. Slice 1
 * has the Machine step (a mill that is not homed or in alarm), the Entry of a mill and Start; a
 * laser has Start alone. The entry marker and the head ring show on the page of the machine.
 */
export function ContinueBar({
  frame,
  pageProfile,
  changeView,
  measureLegs,
  jogView,
  onReturnFocus,
}: {
  frame: FramePage;
  /** The active page's machine profile: the markers show only there (ux-notes 6). */
  pageProfile: string | null;
  /** The Jog tab's facts of a profile: its origin corner turns the angle word round on a mirrored frame (X56). */
  jogView: (id: string, link: string) => string;
  /** The machine's stored tool-change description, for the scenario of a measurement. */
  changeView: (id: string) => string;
  /** The session's legs of a Measure press from that description. */
  measureLegs: (id: string, request: string, head: string) => string;
  onReturnFocus: () => void;
}) {
  const flow = useContinueFlow();
  if (flow === null) return null;
  return (
    <Bar
      key={`${flow.profileId}|${flow.jobId}`}
      flow={flow}
      frame={frame}
      onMachinePage={pageProfile === flow.profileId}
      changeView={changeView}
      measureLegs={measureLegs}
      jogView={jogView}
      onReturnFocus={onReturnFocus}
    />
  );
}

function Bar({
  flow,
  frame,
  onMachinePage,
  changeView,
  measureLegs,
  jogView,
  onReturnFocus,
}: {
  flow: Flow;
  frame: FramePage;
  onMachinePage: boolean;
  changeView: (id: string) => string;
  measureLegs: (id: string, request: string, head: string) => string;
  jogView: (id: string, link: string) => string;
  onReturnFocus: () => void;
}) {
  const model = useMachineControls(flow.profileId, flow.address, isTauri);
  const { entry } = model;
  const safety = useSafetyNotices();
  const checklistDue = safety.due(flow.family) !== null;
  const row = (entry.jobList?.waiting ?? []).find((e) => e.job_id === flow.jobId);
  const box = useRef<HTMLDivElement>(null);
  const [sending, setSending] = useState(false);
  const [machineShown, setMachineShown] = useState(false);

  const point = row === undefined ? null : chosenPoint(row, flow.back);
  const proved = confirmGiven(flow.workpiece.confirm);
  const live = row === undefined ? null : machineStep(entry, row, flow.mill, proved);
  const yourWord = row !== undefined && positionIsYourWord(entry, row, proved);
  // While the connection is lost or no status is read, the step that was last read stays (never "Homed").
  const unreadable = entry.lost || entry.status === null || entry.status === undefined;
  const [kept, setKept] = useState<MachineStep | null>(null);
  if (!unreadable && kept !== live) setKept(live);
  const step = unreadable ? kept : live;
  // A step that was open at some point stays to the end, as its done form (ux-notes 2).
  if (step !== null && !machineShown) setMachineShown(true);

  // The Tool and Workpiece steps (slices 2 and 3): the connector's row and this flow's own presses.
  const sender = useContinueSend(model, flow.mill);
  const measure = useToolMeasure(model, flow.profileId, flow.address, changeView, measureLegs, flow.mill);
  const toolNow = row === undefined ? null : toolStep(row, flow.mill, flow.tool);
  const measured = isMeasured(flow.tool);
  const jog = decodeJogView(jogView(flow.profileId, linkJson(entry, isTauri)));
  const mirrored = pageMirrored(jog?.origin, jog === null || jog.cnc);
  const wp = row === undefined ? null : workpieceStep(row, flow.mill, { ...workpieceState(row, flow), mirrored });
  // A mill's Workpiece step that was shown stays to the end, as its done form (ux-notes 2).
  const [wpShown, setWpShown] = useState(false);
  if (wp !== null && !wpShown) setWpShown(true);
  const refOpen = referenceOpen(wp);
  const pressRow = useRef(measure.press);
  useEffect(() => {
    pressRow.current = measure.press;
  });
  useEffect(() => continueFlow.bindRowPress((id) => pressRow.current(id)), []);
  // A reference step open: the marker shows, no head ring is drawn and Focus point is greyed (X28, X49).
  useEffect(() => {
    continueFlow.setReferenceOpen(refOpen);
  }, [refOpen]);
  // One marker for one point, "Reference 1" and "Reference 2" for two, the next confirm in the accent (X27, X36).
  const refPoints = !refOpen || wp === null ? [] : (wp.references ?? (wp.reference === null ? [] : [wp.reference]));
  const refNext = wp?.next ?? 0;
  const refKey = `${markerPoints(refPoints).join(",")}|${refNext}`;
  const { markers, clearMarkers } = frame;
  useEffect(() => {
    if (!onMachinePage || refPoints.length === 0) return undefined;
    markers(markerPoints(refPoints), refNext);
    return clearMarkers;
  }, [onMachinePage, refKey, markers, clearMarkers]); // eslint-disable-line react-hooks/exhaustive-deps
  // A confirm that the status no longer backs is cleared and its step returns (criterion 15).
  const liveStatus = entry.status;
  useEffect(() => {
    const why = clearedBy(flow.workpiece.confirm, liveStatus, cannotHome(entry));
    if (why !== null) continueFlow.setConfirm(afterClear(flow.workpiece.confirm, why), why);
  }, [liveStatus, flow.workpiece.confirm]);

  // The entry marker where the head goes, on the machine's own page; the head ring is the Frame row's.
  // It is the ring's own, not the Focus point's (adrs X18), and a handle on a mill (X44): hot under the pointer.
  const { entry: showEntry, clearEntry } = frame;
  const at = point?.at ?? null;
  const entryWaiting = row !== undefined && flow.mill && (entryWaits(row, measured) || pointsPending(row));
  const drag = useContinueDrag({
    frame,
    row,
    back: flow.back,
    mill: flow.mill,
    onMachinePage,
    waiting: entryWaiting,
    sending,
  });
  useEffect(() => {
    if (onMachinePage && at !== null) showEntry(at[0], at[1], drag.hot);
    else clearEntry();
  }, [onMachinePage, at?.[0], at?.[1], drag.hot, showEntry, clearEntry]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => clearEntry, [clearEntry]);

  const close = (returnToRow: boolean) => {
    const id = flow.jobId;
    continueFlow.end();
    if (returnToRow) {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-row="${id}"] [data-continue]`)?.focus());
    } else onReturnFocus();
  };
  useContinueEscape(close);

  const entryText = row === undefined ? "" : `${entryName(row, flow.back)}, line ${formatCount(entryLine(row, flow.back))}`;
  const { spoken, say, markSaid } = useContinueSpeech(flow, step, unreadable, entryText, drag.dragging);
  const onFocus = useContinueFocus(box, step, unreadable);

  // The action ignores presses for 400 ms after it is enabled (`sendArm.ts`).
  const cause = row === undefined ? "Continue job" : (startCause(entry, row, flow) ?? step);
  const enabledAt = useStartGuard(row, flow.back, cause);
  if (row === undefined || !flowHolds(row)) return null;
  const line = entryLine(row, flow.back);
  const home = homeButton(entry);
  const homeCause = entry.lost ? "Connection lost" : home.cause;
  const homeEnabled = home.enabled && !unreadable;
  const send = (event: MouseEvent<HTMLButtonElement>) => {
    // The press reads the last status again: a cause that applies by now sends nothing (ux-notes 7).
    if (sending || !guardOpen(enabledAt.current, event.timeStamp, CONFIRM_GUARD_MS)) return;
    setSending(true);
    const sent = sender.send(
      row,
      line,
      flow,
      (kind) => {
        setSending(false);
        if (kind === "done") {
          continueFlow.end();
          document.querySelector<HTMLElement>('[role="toolbar"][aria-label="Machine"] button[aria-label="Stop"]')?.focus();
        }
      },
      (step) => {
        focusIn(box.current, step === "tool" ? '[aria-label="Tool"] [data-step-button]' : "[data-workpiece-confirm]");
      },
    );
    if (!sent) setSending(false);
  };
  const waits = entryWaiting;
  return (
    <div
      ref={box}
      data-context-bar=""
      onFocus={onFocus}
      role="toolbar"
      aria-label={continueName(row)}
      className="pointer-events-auto flex min-h-9 flex-wrap items-center gap-x-2 gap-y-1 rounded-[8px] px-2 py-1 text-sm"
      style={{
        background: "var(--toolbar-bg)",
        boxShadow: "var(--panel-elevation-shadow)",
      }}
    >
      {machineShown ? (
        <>
          <MachineGroup
            step={step}
            noHome={cannotHome(entry)}
            yourWord={yourWord}
            home={{ enabled: homeEnabled, busy: false, cause: homeCause }}
            unlock={{
              enabled: !unreadable && entry.busy === null,
              busy: entry.busy === "unlock",
              cause: unlockCause(entry, null),
            }}
            onHome={() => model.command("home")}
            onUnlock={() => model.command("unlock")}
          />
          {DIVIDER}
        </>
      ) : null}
      {toolNow !== null ? (
        <>
          <ToolGroup
            step={toolNow}
            measuring={flow.tool.measuring}
            failure={flow.tool.failure}
            cause={drivesLinuxcnc(entry) ? NOT_FOR_LINUXCNC : toolPressCause(entry.lost === true, entry.status)}
            onStart={() => {
              measure.start(row);
              focusIn(box.current, "[data-tool-row]");
            }}
            onRow={(id) => {
              measure.press(id);
            }}
          />
          {DIVIDER}
        </>
      ) : null}
      {wp !== null || wpShown ? (
        <>
          <WorkpieceGroup
            step={wp}
            confirmCause={entry.lost ? "Connection lost" : confirmCause(entry.status)}
            setUpCause={entry.lost ? "Connection lost" : setUpConfirm(entry.status) === null ? "No position from the machine" : null}
            movedCause={drivesLinuxcnc(entry) ? NOT_FOR_LINUXCNC : null}
            onMoved={() => {
              continueFlow.setMoved();
              focusIn(box.current, "[data-workpiece-confirm]");
            }}
            onSetUp={() => {
              const confirm = setUpConfirm(entry.status);
              if (confirm !== null) continueFlow.setConfirm(confirm, null);
            }}
            onHeadOn={() => pressHeadOn({ step: wp, flow, row, status: entry.status, say })}
          />
          {DIVIDER}
        </>
      ) : null}
      {flow.mill ? (
        <>
          <EntryGroup
            row={row}
            back={flow.back}
            waits={waits}
            line={line}
            sending={sending}
            onBack={(back) => {
              markSaid();
              continueFlow.setBack(back);
            }}
          />
          {DIVIDER}
        </>
      ) : null}
      <span role="status" className="sr-only">
        <span key={spoken.n}>{spoken.text}</span>
      </span>
      <StartGroup row={row} line={line} checklistDue={checklistDue} cause={cause} sending={sending} onCancel={() => close(true)} onSend={send} />
    </div>
  );
}
