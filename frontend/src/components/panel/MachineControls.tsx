import { CircleAlert, FileUp, House, LockOpen, Move, Pause, Play, Square, TriangleAlert } from "lucide-react";
import { type KeyboardEvent, type ReactNode, type RefObject, useEffect, useId, useRef, useState } from "react";

import { GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { JobList } from "@/components/panel/JobList";
import { FrameRow } from "@/components/panel/FrameRow";
import { JogPad } from "@/components/panel/JogPad";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { focusMode } from "@/hooks/useFocusPoint";
import { type FramePage } from "@/hooks/useFramePage";
import { type MachineControlsModel, useMachineControls } from "@/hooks/useMachineControls";
import { useJogView } from "@/hooks/useJogView";
import { notStartedLine } from "@/lib/connectorLink";
import { type Corner } from "@/lib/jog";
import { firstWaiting, listFull, senderText, startName } from "@/lib/jobList";
import { confirmKind, countUnit, formatCount, formatElapsed, jobButtons } from "@/lib/connectorText";
import {
  type ControlsLine,
  afterHoming,
  controlsLine,
  countsName,
  footerNotice,
  homeButton,
  ownFailureBelow,
  workOffsetNotice,
  sendFailureBelow,
  pauseButton,
  pausePending,
  toolChangeLine,
} from "@/lib/machineControls";
import { isTauri } from "@/platform/host";
import { controller_warnings } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";

interface Props {
  profileId: string;
  address: string;
  /** The page profile's Laser mode and Max power, for the settings warning lines (W9). */
  profile: ProfileValues | null;
  /** The active page's Frame API (`specs/0118` 2b). */
  frame: FramePage;
  /**
   * On a family page (`specs/0161` criterion 79): the Paused line of a tool change read from the
   * job this app sent; `null` on a laser page.
   */
  cnc?: { pausedLine: (answered: number) => string | null } | null;
  /** The control set (`specs/0161` criterion 95): `full` (all of `0118`, a laser page), `cnc` (the jog pad
   * with Z and Zero, Frame; no Focus point or Set origin here) or `job` (Start / Resume, Pause and
   * Stop on a plotter or embroidery page). */
  controls?: "full" | "cnc" | "job";
}

interface ProfileValues {
  laserMode: boolean;
  maxPower: number;
  /** The profile's origin corner: which arrow drives which machine axis (`specs/0118` W20). */
  origin: Corner;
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

function MachineControlsFor({ profileId, address, profile, frame, cnc = null, controls = "full" }: Props) {
  const heading = useId();
  const model = useMachineControls(profileId, address, isTauri);
  const notice = footerNotice(model.entry, isTauri);
  const paired = isTauri && model.entry.link === "paired";
  return (
    <section aria-labelledby={heading} data-machine-controls className="flex shrink-0 flex-col gap-2 px-3 pb-3">
      <div
        aria-hidden
        className="my-0.5 h-px w-full shrink-0"
        style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }}
      />
      <h3 id={heading} className={`${SECTION_HEADING} leading-4`}>
        Machine controls
      </h3>
      {notice !== null ? (
        <p className={`text-xs ${notice.failure ? "text-[var(--destructive)]" : "text-[var(--panel-muted-fg)]"}`}>
          {notice.text}
        </p>
      ) : paired ? (
        <>
          <Warnings model={model} profile={profile} offsetTold={controls === "full"} />
          <ControlsBody model={model} corner={profile?.origin ?? "bottom_left"} frame={frame} cnc={cnc} controls={controls} />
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

function ControlsBody({
  model,
  corner,
  frame,
  cnc,
  controls,
}: {
  model: MachineControlsModel;
  corner: Corner;
  frame: FramePage;
  cnc: NonNullable<Props["cnc"]> | null;
  controls: NonNullable<Props["controls"]>;
}) {
  // Unlock leaves the tree when the alarm clears; a keyboard user who pressed it lands on the
  // toolbar's current button instead of the page body.
  const toolbar = useRef<HTMLDivElement>(null);
  const unlockHadFocus = useRef(false);
  const padId = useId();
  const family = controls === "cnc" ? "cnc" : "full";
  const [view, setView] = useJogView(family);
  // A member's app has no pad: rights are drawn, not greyed (`specs/0118` 12, W25).
  const jogs = model.entry.session?.role !== "Member" && controls !== "job";
  const padOpen = jogs && view.open;
  const status = model.entry.status;
  const inAlarm = status?.state.name === "Alarm";
  useEffect(() => {
    if (inAlarm || !unlockHadFocus.current) return;
    unlockHadFocus.current = false;
    if (document.activeElement === null || document.activeElement === document.body) {
      toolbar.current?.querySelector<HTMLButtonElement>('[tabindex="0"]')?.focus();
    }
  }, [inAlarm]);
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
  const shown = controlsLine(model.entry, model.own);
  // A CNC job held at a tool change's `M0` names the line and its comment (`specs/0161` 79).
  // A hold of a job another app sent reads the connector's comment (`specs/0161` 99).
  const own =
    cnc !== null && status?.state.name === "Paused" && status.job !== null ? cnc.pausedLine(status.job.line) : null;
  const paused = own ?? (controls === "cnc" ? toolChangeLine(status) : null);
  const line = shown !== null && paused !== null ? { ...shown, text: paused } : shown;
  // Send and start (`specs/0134` UX P8): the in-between Ready is not said while the start step
  // runs; a start that did not happen is said once with its Ready line, as an alert.
  const notStarted = notStartedLine(model.entry);
  // Quiet from the confirm until the started job leaves Ready (the start's answer can come first).
  const startedJob = model.entry.startedJob;
  // "Jogging" is not said either: each step would be read (`specs/0118` W23); nor are a go to
  // point's "Focus point" and "Pulse", one press of many (W58).
  const quiet =
    ["Jogging", "Focusing", "Pulsing"].includes(status?.state.name ?? "") ||
    (status?.state.name === "Ready" && (model.entry.startStep || (startedJob !== null && startedJob === status.job?.job_id)));
  // A refused page send while a job is held reads under that job's line, said once (P17).
  const refused = notStarted === null ? (sendFailureBelow(model.entry) ?? ownFailureBelow(model.entry, model.own)) : null;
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
      />
      <JobList model={model} />
      {padOpen ? (
        <JogPad
          id={padId}
          model={model}
          corner={corner}
          step={view.step}
          onStep={(step) => setView({ ...view, step })}
          onSetOrigin={frame.setOrigin}
          frame={frame}
          family={family}
        />
      ) : null}
      <p role="status" className="sr-only">
        {polite}
      </p>
      <p role="alert" className="sr-only">
        {alert}
      </p>
      {controls !== "job" ? <FrameRow model={model} frame={frame} /> : null}
      <Toolbar
        model={model}
        toolbarRef={toolbar}
        jog={jogs ? { open: padOpen, controls: padId, toggle: () => setView({ ...view, open: !view.open }) } : null}
        jobOnly={controls === "job"}
      />
    </>
  );
}

interface Item {
  key: string;
  name: string;
  enabled: boolean;
  busy: boolean;
  cause?: string | null;
  describedBy?: string;
  /** A toggle that opens the jog pad. */
  toggle?: { expanded: boolean; controls: string };
  icon: ReactNode;
  press: () => void;
}

interface JogToggle {
  open: boolean;
  controls: string;
  toggle: () => void;
}

function Toolbar({
  model,
  toolbarRef,
  jog,
  jobOnly,
}: {
  model: MachineControlsModel;
  toolbarRef: RefObject<HTMLDivElement | null>;
  jog: JogToggle | null;
  /** A CNC page: Start / Resume, Pause and Stop only (`specs/0161` `ux-notes.md` 21.5). */
  jobOnly: boolean;
}) {
  const { entry } = model;
  const confirm = confirmKind(entry.status, entry.session);
  const buttons = jobButtons(entry.status?.state ?? null, pausePending(entry.status), confirm);
  const idle = entry.busy === null;
  const home = homeButton(entry);
  const pause = pauseButton(entry);
  const resume = buttons.startName === "Resume";
  // With no job to start but one waiting, Start takes the first waiting job and names it
  // (`specs/0132` criterion 4, Frage 301 A).
  const stateName = entry.status?.state.name;
  const next = stateName === "Idle" || stateName === "Done" ? firstWaiting(entry.jobList) : null;
  const full = listFull(entry.jobList);
  const all: Item[] = [
    { key: "home", name: home.name ?? "Home", enabled: home.enabled, busy: home.busy, cause: home.cause, describedBy: home.name === "Confirm home" ? "machine-controls-state" : undefined, icon: <House {...GLYPH} />, press: () => model.command("home") },
    // Opening moves nothing, so the toggle is never greyed while paired (`specs/0118` 15, 20).
    ...(jog === null
      ? []
      : [
          {
            key: "jog",
            name: "Jog",
            enabled: true,
            busy: false,
            toggle: { expanded: jog.open, controls: jog.controls },
            icon: <Move {...GLYPH} />,
            press: jog.toggle,
          } satisfies Item,
        ]),
    { key: "send", name: "Send job...", enabled: buttons.send && idle && !full, busy: entry.busy === "send", cause: full ? "List full" : null, icon: <FileUp {...GLYPH} />, press: model.send },
    {
      key: "start",
      name: next !== null ? startName(next) : buttons.startName,
      // Greyed while the page's own Start is in flight (`0134` P6).
      enabled: (buttons.start || next !== null) && idle && !entry.startStep,
      busy: entry.busy === (resume ? "resume" : "start"),
      // The job block's state line names the requester and the job (`0128` UX notes 8.2).
      describedBy: confirm !== null ? "machine-controls-state" : undefined,
      icon: <Play {...GLYPH} />,
      press: () => model.command(resume ? "resume" : "start"),
    },
    { key: "pause", name: "Pause", enabled: pause.enabled, busy: pause.busy, cause: pause.cause, icon: <Pause {...GLYPH} />, press: () => model.command("pause") },
    { key: "stop", name: "Stop", enabled: buttons.stop && idle, busy: entry.busy === "stop", icon: <Square {...GLYPH} />, press: () => {
        // Stop ends the Focus point mode: the canvas is not left armed (W56).
        focusMode.end();
        model.command("stop");
      } },
  ];
  const items = jobOnly ? all.filter((item) => ["start", "pause", "stop"].includes(item.key)) : all;
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const [rover, setRover] = useState(0);
  const move = (event: KeyboardEvent, at: number) => {
    const target =
      event.key === "ArrowLeft" ? Math.max(0, at - 1)
      : event.key === "ArrowRight" ? Math.min(items.length - 1, at + 1)
      : event.key === "Home" ? 0
      : event.key === "End" ? items.length - 1
      : null;
    if (target === null) return;
    event.preventDefault();
    setRover(target);
    refs.current[target]?.focus();
  };
  return (
    <div ref={toolbarRef} role="toolbar" aria-label="Machine" className="flex gap-1">
      {items.map((item, at) => (
        <div key={item.key} className={item.key === (jog === null ? "home" : "jog") ? "mr-1 flex" : "flex"}>
          <SymbolButton
            name={item.name}
            enabled={item.enabled}
            busy={item.busy}
            cause={item.cause}
            describedBy={item.describedBy}
            toggle={item.toggle}
            side="top"
            tabIndex={rover === at ? 0 : -1}
            buttonRef={(node) => {
              refs.current[at] = node;
            }}
            onFocus={() => setRover(at)}
            onKeyDown={(event) => move(event, at)}
            onPress={item.press}
          >
            {item.icon}
          </SymbolButton>
        </div>
      ))}
    </div>
  );
}

function JobBlock({
  model,
  line,
  failure,
  onUnlockFocus,
}: {
  model: MachineControlsModel;
  line: ControlsLine | null;
  /** "Not started: <reason>" or a refused page send, under the line in the failure look. */
  failure: string | null;
  onUnlockFocus: () => void;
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
          {line.alarm ? <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" /> : line.failure ? <CircleAlert {...SMALL} className="mt-0.5 shrink-0" /> : null}
          <span>{line.text}</span>
        </p>
        {line.alarm ? (
          <SymbolButton
            name="Unlock"
            enabled={entry.busy === null}
            busy={entry.busy === "unlock"}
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
