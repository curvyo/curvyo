import { type LucideIcon, Check, House, LoaderCircle, RotateCcw, StepBack, StepForward, TriangleAlert, X } from "lucide-react";
import { type MouseEvent, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { useMachineControls } from "@/hooks/useMachineControls";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import type { FramePage } from "@/hooks/useFramePage";
import { continueFlow, useContinueFlow } from "@/lib/continueFlow";
import {
  type Flow,
  chosenPoint,
  continueAction,
  continueActionName,
  continueCall,
  continueName,
  continueQuestion,
  earlierCause,
  entryLine,
  entryName,
  entryPoints,
  flowHolds,
  hasMap,
  laterCause,
} from "@/lib/continueJob";
import { formatCount } from "@/lib/connectorText";
import { CONFIRM_GUARD_MS } from "@/lib/jobList";
import { type MachineStep, continueCause, homeButton, machineStep } from "@/lib/machineControls";
import { MACHINE_PANE_ID } from "@/lib/machinePaneStore";
import { ignoredKey } from "@/lib/sendArm";
import { isTauri } from "@/platform/host";

const ACTION =
  "flex h-7 min-w-[160px] shrink-0 items-center justify-center gap-1 rounded-[5px] border border-[var(--armed-accent)] bg-white px-3 text-xs text-[var(--armed-accent)] outline-none hover:bg-[var(--armed-accent)] hover:text-white focus-visible:bg-[var(--armed-accent)] focus-visible:text-white focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 active:bg-[var(--armed-accent)] active:text-white aria-disabled:cursor-default aria-disabled:opacity-40 aria-disabled:hover:bg-white aria-disabled:hover:text-[var(--armed-accent)] pointer-coarse:h-9";

const DIVIDER = <span aria-hidden className="mx-1 h-5 w-px shrink-0" style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }} />;

/**
 * The Continue bar (`specs/x0k2-continue-job` ux-notes 1, 2, 5, 7): the Operation bar of the Continue
 * job mode. It replaces the tool's bar while the interrupted row's Continue job is pressed. Slice 1
 * has the Machine step (a mill that is not homed or in alarm), the Entry of a mill and Start; a
 * laser has Start alone. The entry marker and the head ring show on the page of the machine.
 */
export function ContinueBar({
  frame,
  pageProfile,
  onReturnFocus,
}: {
  frame: FramePage;
  /** The active page's machine profile: the markers show only there (ux-notes 6). */
  pageProfile: string | null;
  onReturnFocus: () => void;
}) {
  const flow = useContinueFlow();
  if (flow === null) return null;
  return <Bar key={`${flow.profileId}|${flow.jobId}`} flow={flow} frame={frame} onMachinePage={pageProfile === flow.profileId} onReturnFocus={onReturnFocus} />;
}

function Bar({ flow, frame, onMachinePage, onReturnFocus }: { flow: Flow; frame: FramePage; onMachinePage: boolean; onReturnFocus: () => void }) {
  const model = useMachineControls(flow.profileId, flow.address, isTauri);
  const { entry } = model;
  const safety = useSafetyNotices();
  const checklistDue = safety.due(flow.family) !== null;
  const row = (entry.jobList?.waiting ?? []).find((e) => e.job_id === flow.jobId);
  const box = useRef<HTMLDivElement>(null);
  const [sending, setSending] = useState(false);
  const [machineShown, setMachineShown] = useState(false);

  const point = row === undefined ? null : chosenPoint(row, flow.back);
  const live = row === undefined ? null : machineStep(entry, row, flow.mill);
  // While the connection is lost or no status is read, the step that was last read stays (never "Homed").
  const unreadable = entry.lost || entry.status === null || entry.status === undefined;
  const [kept, setKept] = useState<MachineStep | null>(null);
  if (!unreadable && kept !== live) setKept(live);
  const step = unreadable ? kept : live;
  // A step that was open at some point stays to the end, as its done form (ux-notes 2).
  if (step !== null && !machineShown) setMachineShown(true);

  // The entry marker where the head goes, on the machine's own page; the head ring is the Frame row's.
  const { ring, clearRing } = frame;
  const at = point?.at ?? null;
  useEffect(() => {
    if (!onMachinePage || at === null) return undefined;
    ring(at[0], at[1]);
    return clearRing;
  }, [onMachinePage, at?.[0], at?.[1], ring, clearRing]); // eslint-disable-line react-hooks/exhaustive-deps

  const close = (returnToRow: boolean) => {
    const id = flow.jobId;
    continueFlow.end();
    if (returnToRow) {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-row="${id}"] [data-continue]`)?.focus());
    } else onReturnFocus();
  };
  // Escape ends the mode after a field's own Escape and before the selection clears (ux-notes 10).
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      // A field's, the Machine pane's, a dialog's or a menu's own Escape comes first.
      if (event.key !== "Escape" || event.defaultPrevented || target?.closest?.(`input, textarea, [contenteditable='true'], #${MACHINE_PANE_ID}, [role='dialog'], [role='menu']`)) return;
      event.preventDefault();
      event.stopPropagation();
      close(true);
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }); // eslint-disable-line react-hooks/exhaustive-deps

  // Opening puts the focus on the first open step's button, else Earlier, else Cancel; never on the action.
  useEffect(() => {
    const bar = box.current;
    const first = bar?.querySelector<HTMLElement>("[data-step-button]") ?? bar?.querySelector<HTMLElement>("[data-earlier]") ?? bar?.querySelector<HTMLElement>("[data-cancel]");
    first?.focus();
  }, []);

  // The action ignores presses for 400 ms after it is enabled (`sendArm.ts`).
  const cause = row === undefined ? "Continue job" : (continueCause(entry, row, flow.mill) ?? step);
  const enabledAt = useRef<number | null>(null);
  // The entries the connector offers: when they change under an open bar the chosen line stays (not
  // its index) and the guard starts again.
  const pointsKey = row === undefined ? "" : entryPoints(row).map((p) => p.line).join(",");
  const previousKey = useRef(pointsKey);
  const chosenLine = useRef<number | null>(null);
  useEffect(() => {
    if (previousKey.current === pointsKey) return;
    previousKey.current = pointsKey;
    if (row === undefined || chosenLine.current === null) return;
    const at = entryPoints(row).findIndex((p) => p.line === chosenLine.current);
    continueFlow.setBack(Math.max(0, at));
  }, [pointsKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    chosenLine.current = row === undefined || !flowHolds(row) ? null : entryLine(row, flow.back);
  });
  useEffect(() => {
    enabledAt.current = cause === null ? performance.now() : null;
  }, [cause, pointsKey]);
  // The step is done: the focus leaves the Home button that goes away, to Earlier, else Cancel (ux-notes 2).
  const lastStep = useRef<MachineStep | null>(step);
  useEffect(() => {
    const was = lastStep.current;
    lastStep.current = step;
    if (was === null || step !== null || unreadable) return;
    const bar = box.current;
    const active = document.activeElement;
    if (active !== null && active !== document.body && !bar?.querySelector('[aria-label="Machine"]')?.contains(active)) return;
    (bar?.querySelector<HTMLElement>("[data-earlier]:not([aria-disabled])") ?? bar?.querySelector<HTMLElement>("[data-cancel]"))?.focus();
  }, [step, unreadable]);
  const [said, setSaid] = useState(false);

  if (row === undefined || !flowHolds(row)) return null;
  const line = entryLine(row, flow.back);
  const mapped = hasMap(row);
  const home = homeButton(entry);
  const homeCause = entry.lost ? "Connection lost" : home.cause;
  const homeEnabled = home.enabled && !unreadable;
  const send = (event: MouseEvent<HTMLButtonElement>) => {
    // The press reads the last status again: a cause that applies by now sends nothing (ux-notes 7).
    if (sending || enabledAt.current === null || event.timeStamp - enabledAt.current < CONFIRM_GUARD_MS) return;
    if ((continueCause(entry, row, flow.mill) ?? machineStep(entry, row, flow.mill)) !== null) return;
    setSending(true);
    void model.listPress(continueCall(row, line)).then((kind) => {
      setSending(false);
      if (kind === "done") {
        continueFlow.end();
        document.querySelector<HTMLElement>('[role="toolbar"][aria-label="Machine"] button[aria-label="Stop"]')?.focus();
      }
    });
  };
  const text = "text-xs text-[var(--toolbar-icon)]";
  const muted = "text-xs text-[var(--panel-muted-fg)]";
  return (
    <div
      ref={box}
      data-context-bar=""
      role="toolbar"
      aria-label={continueName(row)}
      className="pointer-events-auto flex min-h-9 flex-wrap items-center gap-x-2 gap-y-1 rounded-[8px] px-2 py-1 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
    >
      {machineShown ? (
        <>
          <div role="group" aria-label="Machine" className="flex items-center gap-1">
            {step === null && unreadable ? (
              <>
                <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />
                <span className={text}>{entry.lost ? "Connection lost" : "Testing"}</span>
              </>
            ) : step === null ? (
              <>
                <Check {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)]" />
                <span className={muted}>Homed</span>
              </>
            ) : step === "Homing" ? (
              <>
                <LoaderCircle {...GLYPH} aria-hidden className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />
                <span className={text}>Homing</span>
                <Button icon={House} size="bar" busy aria-disabled="true" data-step-button>
                  Home
                </Button>
              </>
            ) : (
              <>
                {step === "Alarm" ? (
                  <TriangleAlert {...GLYPH} aria-hidden className="text-[var(--destructive)]" />
                ) : (
                  <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />
                )}
                <span className={step === "Alarm" ? "text-xs text-[var(--destructive)]" : text}>{step}</span>
                <Button
                  icon={House}
                  size="bar"
                  data-step-button
                  aria-disabled={!homeEnabled || undefined}
                  tooltip={homeEnabled ? undefined : (homeCause ?? undefined)}
                  onClick={() => {
                    if (homeEnabled) model.command("home");
                  }}
                >
                  Home
                </Button>
              </>
            )}
          </div>
          {DIVIDER}
        </>
      ) : null}
      {flow.mill ? (
        <>
          <div role="group" aria-label="Entry" className="flex items-center gap-1">
            <span className={text}>{entryName(row, flow.back)}</span>
            {mapped ? <span className={`${muted} tabular-nums`}>line {formatCount(line)}</span> : null}
            {mapped ? (
              <>
                <EntryButton
                  name="Earlier entry"
                  tip="Earlier"
                  cause={earlierCause(row, flow.back)}
                  data="data-earlier"
                  icon={StepBack}
                  onPress={() => {
                    setSaid(true);
                    continueFlow.setBack(flow.back + 1);
                  }}
                />
                <EntryButton
                  name="Later entry"
                  tip="Later"
                  cause={laterCause(flow.back)}
                  data="data-later"
                  icon={StepForward}
                  onPress={() => {
                    setSaid(true);
                    continueFlow.setBack(flow.back - 1);
                  }}
                />
                {/* The entry after a step, said once to a screen reader. */}
                <span role="status" className="sr-only">
                  {said ? `${entryName(row, flow.back)}, line ${formatCount(line)}` : ""}
                </span>
              </>
            ) : null}
          </div>
          {DIVIDER}
        </>
      ) : null}
      <div role="group" aria-label="Start" className="flex flex-wrap items-center gap-2">
        {checklistDue ? null : <span className={text}>{continueQuestion(row, line)}</span>}
        <Button icon={X} size="bar" className="min-w-[76px]" data-cancel onClick={() => close(true)}>
          Cancel
        </Button>
        {checklistDue ? null : (
          <Tooltip side="bottom" content={cause === null ? continueAction(line) : `${continueAction(line)}\n${cause}`}>
            <button
              type="button"
              aria-label={continueActionName(row, line)}
              aria-disabled={cause !== null || sending || undefined}
              aria-busy={sending || undefined}
              aria-description={cause ?? undefined}
              className={ACTION}
              onKeyDown={(event) => {
                if (ignoredKey(event.key, event.repeat)) event.preventDefault();
              }}
              onClick={send}
            >
              {sending ? <LoaderCircle {...GLYPH} aria-hidden className="motion-safe:animate-spin" /> : <RotateCcw {...GLYPH} aria-hidden />}
              {continueAction(line)}
            </button>
          </Tooltip>
        )}
      </div>
    </div>
  );
}

/** Earlier or Later: greyed in place with its cause as the tooltip's second line (the bar's rule). */
function EntryButton({
  name,
  tip,
  cause,
  data,
  icon,
  onPress,
}: {
  name: string;
  tip: string;
  cause: string | null;
  data: string;
  icon: LucideIcon;
  onPress: () => void;
}) {
  return (
    <Button
      icon={icon}
      size="bar"
      aria-label={name}
      aria-disabled={cause !== null || undefined}
      aria-description={cause ?? undefined}
      tooltip={cause === null ? tip : `${tip}\n${cause}`}
      {...{ [data]: "" }}
      onClick={() => {
        if (cause === null) onPress();
      }}
    >
      {tip}
    </Button>
  );
}
