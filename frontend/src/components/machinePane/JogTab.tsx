// The Machine pane's Jog tab (`specs/3q0n-machine-setup-and-jog` slice 4, UX notes section 6): the
// pad of `0118` / `0161` moved here from the Operations footer, with a typed step and speed, Home
// and Unlock beside it, the state line and Stop in the footer. Owner only: a member has no tab.
import { CircleAlert, House, LockOpen, Square } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { DevicesSection } from "@/components/machinePane/DevicesSection";
import { GoToRow } from "@/components/machinePane/GoToRow";
import { JogPad } from "@/components/machinePane/JogPad";
import { PointsSection } from "@/components/machinePane/PointsSection";
import { ProbeSection } from "@/components/machinePane/ProbeSection";
import { StepBlock } from "@/components/machinePane/StepBlock";
import { SafetyChecklist } from "@/components/panel/SafetyChecklist";
import { Button } from "@/components/ui/button";
import { SECTION_HEADING } from "@/components/ui/looks";
import { SMALL } from "@/components/workbench/machineStyles";
import { type PulseGate, focusMode, useFocusMode } from "@/hooks/useFocusPoint";
import { type FramePage } from "@/hooks/useFramePage";
import { useGoToPosition } from "@/hooks/useGoToPosition";
import { useJogDevices } from "@/hooks/useJogDevices";
import { useJogTyped } from "@/hooks/useJogTyped";
import { POSITION, useMachinePoints } from "@/hooks/useMachinePoints";
import { useMachineControls } from "@/hooks/useMachineControls";
import { useProbe } from "@/hooks/useProbe";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { stoppedText } from "@/lib/endText";
import { confirmKind, jobButtons } from "@/lib/connectorText";
import { type JogRequest, DEFAULT_STEP, STEP_FEEDS, pressedStep, stepsOf } from "@/lib/jog";
import { HOOK_FOOTER, hookArmed } from "@/lib/jogHook";
import {
  type JogView,
  decodePress,
  decodeTyped,
  requestOf,
  stateLine,
  unlockCause,
} from "@/lib/machineJogView";
import { useContinueFlow } from "@/lib/continueFlow";
import { isPositionFailure } from "@/lib/machinePointsView";
import { afterHoming, controlsLine, footerNotice, homeButton, jogCause, pausePending } from "@/lib/machineControls";
import { pulseAsks } from "@/lib/safetyStart";
import { activeMap, throughInverse } from "@/lib/headRing";
import { isTauri } from "@/platform/host";

/** A greyed button's tooltip: its name, then the cause. */
function withCause(name: string, cause: string | null) {
  return cause === null ? (
    name
  ) : (
    <>
      <div>{name}</div>
      <div className="text-muted-foreground">{cause}</div>
    </>
  );
}

interface Props {
  profileId: string;
  address: string;
  view: JogView;
  workbenches: WorkbenchesApi;
  /** The active page's frame API: Set origin here, Focus point and the head ring work on it. */
  frame: FramePage;
  /** The machine profile of the active page when it is a laser page, else `null`. */
  pageProfileId: string | null;
  narrow: boolean;
  onReturnFocus: () => void;
}

export function JogTab(props: Props) {
  // A new profile or address starts from empty state.
  return <JogTabFor key={`${props.profileId}|${props.address}`} {...props} />;
}

function JogTabFor({ profileId, address, view, workbenches, frame, pageProfileId, narrow, onReturnFocus }: Props) {
  const padId = useId();
  const model = useMachineControls(profileId, address, isTauri);
  const { entry } = model;
  const status = entry.status;
  const [values, setValues] = useJogTyped(profileId);
  const machines = workbenches.machines;
  const typed = decodeTyped(machines.jogTyped(profileId, values.step, values.speed));
  const points = useMachinePoints(profileId, address, model, workbenches, isTauri && entry.link === "paired");
  const probe = useProbe(profileId, address, model, points, workbenches);
  const notice = footerNotice(entry, isTauri);
  const paired = isTauri && entry.link === "paired";
  const ownJog = status?.state.name === "Jogging";
  const goingPosition = points.going?.name === POSITION;
  const cause = notice?.text ?? (goingPosition ? "Going to position" : jogCause(entry, ownJog));
  // Go to position (`specs/kf5v`): the typed fields, and why its button is greyed.
  const go = useGoToPosition(profileId, workbenches, points, status, values.speed);
  const goingName = points.going?.name ?? null;
  const goCause = goingName !== null ? `Going to ${goingName}` : !isTauri ? "Not available in the browser" : (notice?.text ?? jogCause(entry, false) ?? (paired ? null : "Not connected"));
  // The connector's own jog device, read only (slice 6): its name while it is armed.
  const hook = hookArmed(status, paired) ? (entry.paired?.connectorName ?? "") : null;
  // The safety checklist of a focus pulse takes the pad's place (UX 6.4).
  const safety = useSafetyNotices();
  const notice1 = safety.due(view.family);
  const [asking, setAsking] = useState<(() => void) | null>(null);
  const modeOn = useFocusMode();
  if (asking !== null && (notice1 === null || !modeOn)) setAsking(null);
  const pulseGate: PulseGate = (run, pulse) => {
    if (notice1 === null || !pulseAsks(pulse, focusMode.pulseConfirmed())) return false;
    setAsking(() => run);
    return true;
  };
  const family = view.cnc ? "cnc" : "full";
  // Keyboard and gamepads (slice 5): armed per device in the session; the pad takes their presses.
  const armCause = !isTauri ? "Not available in the browser" : (cause ?? (paired ? null : "Not connected"));
  const devices = useJogDevices({
    send: machines.devices,
    stateName: status?.state.name ?? null,
    linkLost: entry.lost === true,
    blocked: armCause !== null,
    onStepNext: () => {
      const steps = stepsOf(family);
      const at = pressedStep(family, values.step);
      const step = steps[((at === null ? -1 : steps.indexOf(at)) + 1) % steps.length];
      if (step !== undefined) setValues({ step, speed: STEP_FEEDS[step] });
    },
  });
  const request = (base: JogRequest, rapid = false): JogRequest | null => {
    if (base.axis === "Z" && !view.z_column) return null;
    const answer = decodePress(machines.jogRequest(profileId, base.axis, values.step, values.speed, rapid));
    return requestOf(base, answer, !model.jog.unsupported, pressedStep(family, values.step) ?? DEFAULT_STEP);
  };
  const refusal = (field: "step" | "speed", text: string) => {
    const t = decodeTyped(machines.jogTyped(profileId, field === "step" ? text : values.step, field === "speed" ? text : values.speed));
    return field === "step" ? t.step_error : t.speed_error;
  };
  const pageCause = pageProfileId === profileId ? null : pageProfileId === null ? "Not a laser page" : "The page uses another machine";
  // The head's place from the last status is drawn on the canvas while the tab shows (S4-C11);
  // nothing is drawn without a status. Opening the tab sends nothing but status requests.
  const { head, clearHead } = frame;
  // Not while the Continue bar's reference step is open: the ring would sit off the marker by the shift (X28).
  const flow = useContinueFlow();
  const referenceOpen = flow?.referenceOpen === true;
  // On a shifted or turned job the ring goes through the inverse of the map (X37).
  const map = activeMap(entry.jobList, flow);
  const through = map === null ? null : throughInverse(status, map);
  const at = referenceOpen ? null : through !== null ? [through.x, through.y] : (status?.position ?? null);
  const atX = at?.[0] ?? null;
  const atY = at?.[1] ?? null;
  useEffect(() => {
    if (pageProfileId !== profileId || atX === null || atY === null) clearHead();
    else head(atX, atY);
  }, [pageProfileId, profileId, atX, atY, head, clearHead]);
  useEffect(() => clearHead, [clearHead]);
  // The state word after a homing is said once (W7).
  const before = useRef(status);
  const [spoken, setSpoken] = useState("");
  useEffect(() => {
    const words = afterHoming(before.current, status, entry.held);
    before.current = status;
    setSpoken(words ?? "");
  }, [status, entry.held]);
  const line = controlsLine(entry, model.own, stoppedText);
  const failure = line?.failure === true ? line.text : isPositionFailure(points.failure) ? points.failure : null;
  const home = homeButton(entry);
  // Home waits for a Go to position with the words of that move (UX notes section 6).
  const homeCause = goingPosition ? "Going to position" : paired ? home.cause : cause;
  const unlock = unlockCause(entry, cause);
  const idle = entry.busy === null;
  const stops = jobButtons(status?.state ?? null, pausePending(status), confirmKind(status, entry.session)).stop && idle && paired;
  const stop = () => {
    devices.fact("stop");
    focusMode.end();
    setAsking(null);
    model.command("stop");
  };
  return (
    <div
      tabIndex={-1}
      className="flex min-h-0 flex-1 flex-col outline-none"
      onBlur={(event) => {
        // The focus leaving the pane disarms every device (S5-C7); a press on a part of the pane
        // that takes no focus lands on this element, so it stays inside.
        const root = event.currentTarget;
        if (root.contains(event.relatedTarget as Node | null)) return;
        setTimeout(() => {
          if (!root.contains(document.activeElement)) devices.paneBlur();
        }, 0);
      }}
    >
      <div role="region" aria-label="Jog" tabIndex={0} className="min-h-0 flex-1 overflow-y-auto p-3 outline-none">
        <section
          aria-labelledby="jog-move-heading"
          data-armed={devices.anyArmed || undefined}
          className={`flex flex-col gap-2 rounded-[6px] border-2 p-1.5 focus-within:outline-none ${devices.anyArmed ? "border-[var(--armed-accent)]" : "border-transparent"}`}
        >
          <div className="flex h-8 items-center gap-1">
            <h3 id="jog-move-heading" className={SECTION_HEADING}>
              Move
            </h3>
            {paired && status !== null && status.homed !== true ? (
              <span className="ml-2 text-xs text-[var(--panel-muted-fg)]">Not homed</span>
            ) : null}
            <span className="flex-1" />
            <Button
              size="bar"
              icon={House}
              busy={home.busy}
              aria-disabled={home.enabled && paired ? undefined : true}
              aria-description={homeCause ?? undefined}
              tooltip={withCause(home.name ?? "Home", homeCause)}
              onClick={() => {
                if (home.enabled && paired) model.command("home");
              }}
            >
              {home.name ?? "Home"}
            </Button>
            <Button
              size="bar"
              icon={LockOpen}
              busy={entry.busy === "unlock"}
              className="ml-1"
              aria-disabled={unlock === null && paired && idle ? undefined : true}
              aria-description={unlock ?? undefined}
              tooltip={withCause("Unlock", unlock)}
              onClick={() => {
                if (unlock === null && paired && idle) model.command("unlock");
              }}
            >
              Unlock
            </Button>
          </div>
          {asking !== null && notice1 !== null ? (
            <SafetyChecklist
              notice={notice1}
              action="Confirm and pulse"
              onCancel={() => setAsking(null)}
              onConfirm={(tick) => {
                if (tick) safety.hide(notice1);
                focusMode.confirmPulse();
                const run = asking;
                setAsking(null);
                run();
              }}
            />
          ) : (
            <div className={`flex gap-3 ${narrow ? "flex-col" : "flex-wrap items-start"}`}>
              <JogPad
                id={padId}
                model={model}
                corner={view.origin}
                request={request}
                onSetOrigin={frame.setOrigin}
                frame={frame}
                family={family}
                zColumn={view.z_column}
                pageCause={pageCause}
                pulseGate={pulseGate}
                devices={devices}
              />
              <StepBlock
                family={family}
                values={values}
                onValues={setValues}
                refusal={refusal}
                lines={paired && !model.jog.unsupported ? typed.lines : []}
                off={model.jog.unsupported}
                onReturnFocus={onReturnFocus}
              />
            </div>
          )}
          {go.view.available ? <GoToRow go={go} cause={goCause} moving={goingPosition} narrow={narrow} onReturnFocus={onReturnFocus} /> : null}
          {failure !== null ? (
            <p data-line-failure className="flex items-start gap-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
              <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
              <span>{failure}</span>
            </p>
          ) : null}
        </section>
        {probe !== null && view.cnc ? <ProbeSection probe={probe} pin={null} onReturnFocus={onReturnFocus} /> : null}
        <PointsSection points={points} model={model} />
        <DevicesSection devices={devices} hook={hook} cause={armCause} zColumn={view.z_column} onReturnFocus={onReturnFocus} />
      </div>
      <p role="status" className="sr-only">
        {spoken}
      </p>
      <p role="alert" className="sr-only">
        {failure ?? ""}
      </p>
      <footer className="flex h-11 shrink-0 items-center justify-between gap-2 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] px-3 text-xs text-[var(--toolbar-icon)]">
        <span data-jog-state>{go.line ?? notice?.text ?? stateLine(entry, cause)}</span>
        {devices.anyArmed || hook !== null ? (
          <span className="flex flex-1 items-center gap-3 font-semibold">
            {devices.anyArmed ? (
              <span data-armed-footer className="flex items-center gap-2">
                <span aria-hidden className="size-2 rounded-full bg-[var(--armed-accent)]" />
                Armed
              </span>
            ) : null}
            {hook !== null ? (
              <span data-armed-hook-footer className="flex items-center gap-2">
                <span aria-hidden className="size-2 rounded-full bg-[var(--armed-accent)]" />
                {HOOK_FOOTER}
              </span>
            ) : null}
          </span>
        ) : (
          <span className="flex-1" />
        )}
        <Button
          variant="destructive"
          size="bar"
          icon={Square}
          aria-disabled={stops ? undefined : true}
          aria-description={stops ? undefined : "Nothing to stop"}
          tooltip={withCause("Stop", stops ? null : "Nothing to stop")}
          onClick={() => {
            if (stops) stop();
          }}
        >
          Stop
        </Button>
      </footer>
    </div>
  );
}
