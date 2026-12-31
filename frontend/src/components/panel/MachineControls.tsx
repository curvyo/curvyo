import { CircleAlert, LockOpen, Play, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useId, useRef, useState, useSyncExternalStore } from "react";

import { GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { JobList } from "@/components/panel/JobList";
import { ToolChangeAnnouncer } from "@/components/panel/ToolChangeAnnouncer";
import { ToolChangeGuide } from "@/components/panel/ToolChangeGuide";
import { ToolMeasurement } from "@/components/panel/ToolMeasurement";
import { FrameRow } from "@/components/panel/FrameRow";
import { Toolbar, focusToolbar } from "@/components/panel/MachineToolbar";
import { boundRoom, connectorsStore, inCloudGroup, pathOf } from "@/lib/cloudConnectors";
import { footerPathKey, linkUsable } from "@/lib/cloudFooter";
import { SafetyChecklist } from "@/components/panel/SafetyChecklist";
import type { SafetyNotice } from "@/lib/safetyNotices";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { useSafetyNotices } from "@/hooks/useSafetyNotices";
import { type FramePage } from "@/hooks/useFramePage";
import { useFrameLoop } from "@/hooks/useFrameLoop";
import { LOOP_OUTSIDE_TEXT, loopStateText } from "@/lib/frameControls";
import { type MachineControlsModel, useMachineControls } from "@/hooks/useMachineControls";
import { notStartedLine } from "@/lib/connectorLink";
import { connectorMachine } from "@/lib/connectorMachine";
import { machineNamed } from "@/lib/connectorViews";
import { toolPressCause } from "@/lib/continueTool";
import { senderText } from "@/lib/jobList";
import { TOOL_WAIT_TEXT, countUnit, formatCount, formatElapsed } from "@/lib/connectorText";
import {
  type ControlsLine,
  afterHoming,
  controlsLine,
  countsName,
  notForController,
  footerNotice,
  ownFailureBelow,
  workOffsetNotice,
  sendFailureBelow,
  toolChangeLine,
} from "@/lib/machineControls";
import { startAsks } from "@/lib/safetyStart";
import { isTauri } from "@/platform/host";
import { stoppedText } from "@/lib/endText";
import { connector_cloud_word, controller_warnings } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { SECTION_HEADING } from "@/components/ui/looks";
import { Button } from "@/components/ui/button";
import { addonsAnswer, failedOutput, isRestoreFailure, pauseText, pinsAnswer, restorePauseText, resumeWithoutLabel } from "@/lib/addonsView";
import { type OutputsView, outputName } from "@/lib/outputsView";
import { publishToolChangeLive } from "@/lib/toolChangePane";
import { Tooltip } from "@/components/ui/tooltip";

interface Props {
  profileId: string;
  /** The page's machine family key: whose safety checklist a start shows (`specs/bjx3-safety-notices`). */
  family: string;
  address: string;
  /** The page profile's Laser mode and Max power, for the settings warning lines (W9). */
  profile: ProfileValues | null;
  /** The active page's Frame API (`specs/0118` 2b). */
  frame: FramePage;
  /**
   * On a family page (`specs/0161` criterion 79): the Paused line of a tool change read from the
   * job this app sent; `null` on a laser page.
   */
  cnc?: {
    pausedLine: (answered: number) => string | null;
    /** The line of the `M6` a LinuxCNC wait stands at, for the line the controller reported. */
    waitLine?: (shown: number) => number | null;
    youRows?: string[];
  } | null;
  /** The control set (`specs/0161` criterion 95): `full` (a laser page), `cnc` (Frame and the tool
   * change's lines) or `job` (Start / Resume, Pause and Stop on a plotter or embroidery page). The
   * jog pad is in the Machine pane's Jog tab. */
  controls?: "full" | "cnc" | "job";
  /** Whether the page's job holds a power ramp (`specs/3q0n` S12-C7). */
  holdsRamp?: () => boolean;
  /** The machine's Outputs view (rows with their config names), for the restore failure's line. */
  outputsView?: (addons: string, jobState: string, pins: string) => OutputsView | null;
}

/** `notice` with the You rows `rows` in front of its hazards. */
function withYouRows(notice: SafetyNotice | null, rows: string[]): SafetyNotice | null {
  if (notice === null || rows.length === 0) return notice;
  const first = rows.map((text) => ({ word: "Check", text }));
  return { ...notice, hazards: [...first, ...notice.hazards] };
}

interface ProfileValues {
  laserMode: boolean;
  maxPower: number;
}

/**
 * The Machine controls footer of a laser page's Operations tab (`specs/0118-machine-control`
 * UX notes sections 2 to 11): the settings warning, the job block and, as its bottom row, the
 * toolbar Home | Send job..., Start / Resume, Pause, Stop. Everything that comes and goes sits
 * above the toolbar, so the toolbar never moves.
 */
export function MachineControls(props: Props) {
  // A new profile or address starts from empty state.
  return <MachineControlsFor key={`${props.profileId}|${props.address}`} {...props} />;
}

function MachineControlsFor({ profileId, address, family, profile, frame, cnc = null, controls = "full", holdsRamp, outputsView }: Props) {
  const heading = useId();
  // A machine bound to an enrolled connector is reached through its transport in either build
  // (`specs/yccg-cloud` ux-notes 22.5, 22.6); its link store key is `cloud:<room>` without an
  // address, as the Connection group's.
  useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const room = inCloudGroup() ? boundRoom(profileId) : "";
  const usable = linkUsable(isTauri, room);
  const linkAddress = address !== "" || room === "" ? address : `cloud:${room}`;
  const model = useMachineControls(profileId, linkAddress, usable, holdsRamp);
  const notice = footerNotice(model.entry, usable);
  const paired = usable && model.entry.link === "paired";
  const path = room === "" ? null : pathOf(profileId);
  const pathKey = footerPathKey(path, model.entry);
  const pathWord = pathKey === null ? null : connector_cloud_word(pathKey);
  // With several machines on the connector the footer says which one it drives (`specs/0177`
  // ux-notes 7).
  const machine = machineNamed(model.entry.machines, connectorMachine(profileId));
  const removed = paired && model.entry.machineError?.kind === "machineRemoved";
  return (
    <section aria-labelledby={heading} data-machine-controls className="flex shrink-0 flex-col gap-2 px-3 pb-3">
      <div
        aria-hidden
        className="my-0.5 h-px w-full shrink-0"
        style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }}
      />
      <div className="flex items-baseline justify-between gap-2">
        <h3 id={heading} className={`${SECTION_HEADING} leading-4`}>
          Machine controls
        </h3>
        {pathWord !== null && machine === null ? <span className="text-xs text-[var(--panel-muted-fg)]">{pathWord}</span> : null}
      </div>
      {machine !== null ? (
        <p data-machine-line className="-mt-1 truncate text-xs text-[var(--toolbar-icon)]">
          {pathWord === null ? machine : `${machine} · ${pathWord}`}
        </p>
      ) : null}
      {removed ? (
        <RemovedMachine model={model} controls={controls} profileId={profileId} />
      ) : notice !== null ? (
        <p className={`text-xs ${notice.failure ? "text-[var(--destructive)]" : "text-[var(--panel-muted-fg)]"}`}>
          {notice.text}
        </p>
      ) : paired ? (
        <>
          <Warnings model={model} profile={profile} offsetTold={controls === "full"} />
          <ControlsBody
            model={model}
            profileId={profileId}
            address={linkAddress}
            family={family}
            frame={frame}
            cnc={cnc}
            controls={controls}
            pathWord={pathWord}
            machine={machine}
            outputsView={outputsView}
          />
        </>
      ) : null}
    </section>
  );
}

/** The Controller block's two settings warnings, where Start is pressed (W9). */
function Warnings({
  model,
  profile,
  offsetTold,
}: {
  model: MachineControlsModel;
  profile: ProfileValues | null;
  /** A laser page tells a work offset; a CNC page sets one with Zero (`specs/0161` 97). */
  offsetTold: boolean;
}) {
  const info = model.entry.controller;
  const shown = info !== null && model.entry.status !== null && model.entry.status.state.name !== "NoController";
  const warnings = shown && profile !== null
    ? controller_warnings(profile.laserMode, profile.maxPower, info.settings?.laser_mode ?? undefined, info.settings?.s_max ?? undefined)
    : [];
  // A work offset on the controller is told, never written or changed (`specs/0118` 14).
  const offset = offsetTold ? workOffsetNotice(model.entry.status) : null;
  const shownWarnings = offset === null ? warnings : [...warnings, offset];
  return (
    <div role="status" className="flex flex-col gap-1 text-xs text-[var(--toolbar-icon)] empty:-mb-2">
      {shownWarnings.map((text) => (
        <p key={text} className="flex items-start gap-1">
          <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
          <span>{text}</span>
        </p>
      ))}
    </div>
  );
}

/** What the open footer checklist will do on Confirm: the Start it opened for. */
interface Ask {
  run: () => void;
}

function ControlsBody({
  model,
  profileId,
  address,
  family: machine,
  frame,
  cnc,
  controls,
  pathWord,
  machine: machineName,
  outputsView,
}: {
  machine: string | null;
  model: MachineControlsModel;
  outputsView: Props["outputsView"];
  pathWord: string | null;
  family: string;
  profileId: string;
  address: string;
  frame: FramePage;
  cnc: NonNullable<Props["cnc"]> | null;
  controls: NonNullable<Props["controls"]>;
}) {
  // Unlock leaves the tree when the alarm clears; a keyboard user who pressed it lands on the
  // toolbar's current button instead of the page body.
  const toolbar = useRef<HTMLDivElement>(null);
  const unlockHadFocus = useRef(false);
  // The safety checklist above the toolbar for a start (`specs/bjx3-safety-notices` ux-notes 13):
  // while it shows the Frame row is gone. A focus pulse asks in the Jog tab.
  const safety = useSafetyNotices();
  // The fixtures' rows come before the machine's own and show even when its tick hides the rest
  // (`specs/3q0n` S15-C6, S15-C10, `ux-notes.md` 17.4).
  const notice = withYouRows(safety.due(machine) ?? (cnc?.youRows?.length ? (safety.notices.find((n) => n.family === machine) ?? null) : null), cnc?.youRows ?? []);
  const [asking, setAsking] = useState<Ask | null>(null);
  const closeAsk = () => setAsking(null);
  if (asking !== null && notice === null) setAsking(null);
  // A member's app has no Jog button: rights are drawn, not greyed (`specs/0118` 12, W25). The pad
  // lives in the Machine pane's Jog tab only (`specs/3q0n` S4-C1).
  const jogs = model.entry.session?.role !== "Member" && controls !== "job";
  const status = model.entry.status;
  const inAlarm = status?.state.name === "Alarm";
  useEffect(() => {
    if (inAlarm || !unlockHadFocus.current) return;
    unlockHadFocus.current = false;
    if (document.activeElement === null || document.activeElement === document.body) {
      toolbar.current?.querySelector<HTMLButtonElement>('[tabindex="0"]')?.focus();
    }
  }, [inAlarm]);
  // The Tool change pane's live facts while a change runs (`specs/3q0n` S9-C14, S9-C18).
  const change = status?.change ?? null;
  const position = status?.machine_position ?? null;
  const workOffset = status?.work_offset ?? null;
  const stopped = status?.stopped_at ?? null;
  const paired = status !== null;
  const owner = model.entry.session?.role !== "Member";
  const idleNow = model.entry.busy === null;
  const { confirm: confirmRow, retry: retryRow } = model.change;
  const command = model.command;
  const stopPress = useCallback(() => command("stop"), [command]);
  useEffect(() => {
    // The pane reads the machine while it is paired: the work offset places the fixtures for the
    // route check before a job runs, and it says where a change stopped once its guide is gone
    // (S9-C4, S9-C19).
    if (!paired) return undefined;
    publishToolChangeLive({
      view: change,
      position,
      offset: workOffset ? [workOffset[0], workOffset[1], workOffset[2]] : null,
      stopped,
      owner,
      stoppable: idleNow,
      idle: idleNow,
      stop: stopPress,
      confirm: confirmRow,
      retry: retryRow,
    });
  }, [paired, change, stopped, position, workOffset, owner, idleNow, confirmRow, retryRow, stopPress]);
  // The pane loses the facts when the machine is no longer paired or the footer leaves; a change of
  // a fact above replaces them without a `null` in between (UX review M1).
  useEffect(() => {
    if (!paired) return undefined;
    return () => publishToolChangeLive(null);
  }, [paired]);
  // The state word after a homing is said once (W7).
  const before = useRef(status);
  const [spoken, setSpoken] = useState("");
  useEffect(() => {
    const words = afterHoming(before.current, status, model.entry.held);
    before.current = status;
    setSpoken(words ?? "");
  }, [status, model.entry.held]);
  // The live regions stay in the tree while paired, so a line that appears with the job block
  // ("Homing" after Idle) is still read, and a polite line that turns into an alert is read once.
  // The looped frame (`specs/0140` LP4, LP5): its words on the state line, the outline it keeps.
  const loop = useFrameLoop(model, frame);
  const loopText = loopStateText(status, loop.phase, loop.power);
  const plain = controlsLine(model.entry, model.own, stoppedText);
  const shown = plain !== null && loopText !== null && !model.entry.lost ? { ...plain, text: loopText } : plain;
  // A CNC job held at a tool change's `M0` names the line and its comment (`specs/0161` 79).
  // A hold of a job another app sent reads the connector's comment (`specs/0161` 99).
  // A LinuxCNC `M6` wait names the `M6` line, not the last move before it (`specs/bkdk` UX 1.4).
  const waitAt =
    cnc !== null && status?.state.name === "Paused" && status.wait === "tool_change" && status.job !== null
      ? (cnc.waitLine?.(status.job.line + 1) ?? null)
      : null;
  const own =
    waitAt !== null
      ? `Paused at line ${formatCount(waitAt)}: ${TOOL_WAIT_TEXT}`
      : cnc !== null && status?.state.name === "Paused" && status.job !== null
        ? cnc.pausedLine(status.job.line)
        : null;
  // A Resume this app pressed since the pause: a failure that stands after it is the restore's
  // ("Paused: relay not set back", `specs/bkdk` S2b-C12), not a hook that failed in the job.
  const resumePressed = model.entry.busy === "resume";
  const [resumed, setResumed] = useState(false);
  const pausedNow = status?.state.name === "Paused";
  if (resumePressed && !resumed) setResumed(true);
  if (!pausedNow && !resumePressed && resumed) setResumed(false);
  // A pause by a failed hook names the add-on's cause (`specs/qg91-machine-heads` criterion 52).
  const restoreFailed = pausedNow && status.addon_failure ? isRestoreFailure(status.addon_failure, resumed, model.entry.handSwitched) : false;
  // The output's config name for the restore's line: "Paused: Relay not set back" (ux-notes 11.6).
  const failedRow =
    restoreFailed && status?.addon_failure
      ? failedOutput(status.addon_failure, outputsView?.(addonsAnswer(model.entry.addons), "Paused", pinsAnswer(model.entry.addons))?.rows ?? [])
      : null;
  const addonPause =
    pausedNow && status.addon_failure
      ? restoreFailed
        ? restorePauseText(status.addon_failure, model.entry.addons.list, failedRow ? outputName(failedRow) : null)
        : pauseText(status.addon_failure, model.entry.addons.list)
      : null;
  const paused = addonPause ?? own ?? (controls === "cnc" ? toolChangeLine(status) : null);
  const line =
    shown !== null && paused !== null ? { ...shown, text: paused, alerts: shown.alerts || addonPause !== null } : shown;
  // Send and start (`specs/0134` UX P8): the in-between Ready is not said while the start step
  // runs; a start that did not happen is said once with its Ready line, as an alert.
  const notStarted = notStartedLine(model.entry);
  // Quiet from the confirm until the started job leaves Ready (the start's answer can come first).
  const startedJob = model.entry.startedJob;
  // "Jogging" is not said either: each step would be read (`specs/0118` W23); nor are a go to
  // point's "Focus point" and "Pulse", one press of many (W58).
  const quiet =
    Boolean(status?.change) ||
    ["Jogging", "Focusing", "Pulsing"].includes(status?.state.name ?? "") ||
    (status?.state.name === "Ready" && (model.entry.startStep || (startedJob !== null && startedJob === status.job?.job_id)));
  // A refused page send while a job is held reads under that job's line, said once (P17).
  const refused =
    notStarted === null ? (sendFailureBelow(model.entry) ?? ownFailureBelow(model.entry, model.own) ?? (loop.outside ? LOOP_OUTSIDE_TEXT : null)) : null;
  const polite = line !== null && !line.alerts && notStarted === null && refused === null && !quiet ? line.text : spoken;
  const alert =
    notStarted !== null ? `${line?.text ?? "Ready"}. ${notStarted}` : (refused ?? (line?.alerts ? line.text : ""));
  return (
    <>
      <JobBlock
        model={model}
        line={line}
        failure={notStarted ?? refused}
        onUnlockFocus={() => (unlockHadFocus.current = true)}
        addonPaused={addonPause !== null}
        restoreFailed={restoreFailed}
      />
      <ToolChangeAnnouncer view={status?.change ?? null} owner={model.entry.session?.role !== "Member"} />
      {status?.change ? (
        <ToolChangeGuide
          view={status.change}
          of={null}
          owner={model.entry.session?.role !== "Member"}
          onConfirm={model.change.confirm}
          onRetry={model.change.retry}
          idle={model.entry.busy === null}
        />
      ) : null}
      <ToolMeasurement profileId={profileId} cause={toolPressCause(model.entry.lost === true, model.entry.status)} />
      <JobList model={model} family={machine} profileId={profileId} address={address} mill={controls === "cnc"} compact={asking !== null} />
      <p role="status" className="sr-only">
        {polite}
      </p>
      <p role="alert" className="sr-only">
        {alert}
      </p>
      {controls !== "job" && asking === null ? <FrameRow model={model} frame={frame} loop={loop} /> : null}
      {asking !== null && notice !== null ? (
        <SafetyChecklist
          notice={notice}
          footer
          action="Confirm and start"
          onCancel={(pointer) => {
            closeAsk();
            if (!pointer) focusToolbar(toolbar);
          }}
          onConfirm={(tick, pointer) => {
            const { run } = asking;
            if (tick) safety.hide(notice);
            closeAsk();
            run();
            if (!pointer) focusToolbar(toolbar);
          }}
        />
      ) : null}
      <Toolbar
        model={model}
        asking={asking !== null}
        onCloseAsk={closeAsk}
        onStart={(name, run) => {
          if (notice !== null && startAsks(name, model.entry.session?.role)) setAsking({ run });
          else run();
        }}
        toolbarRef={toolbar}
        jog={jogs ? { profileId } : null}
        jobOnly={controls === "job"}
        pathWord={pathWord}
        machine={machineName}
      />
    </>
  );
}

function JobBlock({
  model,
  line,
  failure,
  onUnlockFocus,
  addonPaused,
  restoreFailed,
}: {
  model: MachineControlsModel;
  line: ControlsLine | null;
  /** "Not started: <reason>" or a refused page send, under the line in the failure look. */
  failure: string | null;
  onUnlockFocus: () => void;
  /** The job paused for a failed hook: the warn glyph, and an owner's Resume without the add-on
   * under the line (`specs/qg91-machine-heads` HU28). */
  addonPaused: boolean;
  /** The pause is a restore that failed: no "Resume without" (it would run with the hand value). */
  restoreFailed: boolean;
}) {
  const { entry, own } = model;
  if (line === null) return null;
  const status = entry.status;
  const name = countsName(entry, own);
  // HPGL and GP-GL count commands, G-code lines (`specs/0159` criterion 94, UX 25.4).
  const unit = countUnit(entry.controller);
  const me = entry.session?.clientName ?? null;
  const sender = status?.sent_by ? senderText(status.sent_by, me) : null;
  const stateName = status?.state.name;
  const elapsed = line.bar !== null && (stateName === "Running" || stateName === "Paused" || stateName === "Done");
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-start justify-between gap-1 text-xs">
        <p
          id="machine-controls-state"
          className={`flex items-start gap-1 [overflow-wrap:anywhere] ${line.alarm ? "pt-1.5" : ""} ${line.failure ? "text-[var(--destructive)]" : line.muted ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
        >
          {line.alarm || addonPaused ? (
            <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
          ) : line.failure ? (
            <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
          ) : null}
          <span>{line.text}</span>
        </p>
        {line.alarm ? (
          <SymbolButton
            name="Unlock"
            enabled={entry.busy === null && notForController(entry) === null}
            busy={entry.busy === "unlock"}
            cause={notForController(entry)}
            side="top"
            onFocus={onUnlockFocus}
            onPress={() => model.command("unlock")}
          >
            <LockOpen {...GLYPH} />
          </SymbolButton>
        ) : null}
        {elapsed && status?.job ? (
          <span className="shrink-0 tabular-nums text-[var(--panel-muted-fg)]">
            <span className="sr-only">Elapsed </span>
            {formatElapsed(status.job.elapsed_ms)}
          </span>
        ) : null}
      </div>
      {addonPaused && !restoreFailed && entry.session?.role === "Owner" ? (
        <Button
          variant="secondary"
          size="bar"
          icon={Play}
          className="self-start"
          aria-label={resumeWithoutLabel(status?.addon_failure?.id ?? "", model.entry.addons.list)}
          disabled={entry.busy !== null}
          onClick={() => model.command("resume_without_addons")}
        >
          Resume without the add-on
        </Button>
      ) : null}
      {failure !== null ? (
        <p data-line-failure className="flex items-start gap-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
          <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
          <span>{failure}</span>
        </p>
      ) : null}
      {line.bar !== null ? (
        <div
          role="progressbar"
          aria-label="Job progress"
          aria-valuemin={0}
          aria-valuemax={line.bar.lines}
          aria-valuenow={line.bar.line}
          aria-valuetext={`${formatCount(line.bar.line)} of ${formatCount(line.bar.lines)} ${unit}`}
          className="h-1.5 w-[244px] max-w-full overflow-hidden rounded-full border border-[var(--field-border)] bg-white"
        >
          <div
            className={`h-full ${line.bar.failure ? "bg-[var(--destructive)]" : "bg-[var(--editor-accent)]"}`}
            style={{ width: `${line.bar.lines === 0 ? 0 : Math.min(100, (line.bar.line / line.bar.lines) * 100)}%` }}
          />
        </div>
      ) : null}
      <div aria-live="off" className="flex items-center justify-between gap-1 text-xs">
        <JobName name={name ?? ""} sender={name ? sender : null} />
        {line.bar !== null ? (
          <span className="shrink-0 tabular-nums text-[var(--toolbar-icon)]">
            {formatCount(line.bar.line)} / {formatCount(line.bar.lines)} {unit}
          </span>
        ) : null}
      </div>
    </div>
  );
}

/** The job's name, cut in the middle so the extension stays (`0064` UX notes §8). */
function JobName({ name, sender = null }: { name: string; sender?: string | null }) {
  const dot = name.lastIndexOf(".");
  const [stem, extension] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
  return (
    <Tooltip side="left" content={name || undefined}>
      <span className="flex min-w-0 text-[var(--panel-muted-fg)]">
        <span className="truncate">{stem}</span>
        <span className="shrink-0">{extension}</span>
        {sender !== null ? <span className="shrink-0">, {sender}</span> : null}
      </span>
    </Tooltip>
  );
}

/** The footer of a profile whose machine was removed (`specs/0177` criterion 21): the line and
 * the toolbar with every button greyed. */
function RemovedMachine({ model, controls, profileId }: { model: MachineControlsModel; controls: NonNullable<Props["controls"]>; profileId: string }) {
  const jogs = model.entry.session?.role !== "Member" && controls !== "job";
  const toolbar = useRef<HTMLDivElement>(null);
  return (
    <>
      <p role="status" className="flex items-start gap-1 text-xs text-[var(--destructive)]">
        <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
        <span>Machine removed</span>
      </p>
      <Toolbar model={model} asking={false} onCloseAsk={() => undefined} onStart={() => undefined} toolbarRef={toolbar} jog={jogs ? { profileId } : null} jobOnly={controls === "job"} removed />
    </>
  );
}
