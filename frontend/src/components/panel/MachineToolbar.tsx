import { House, FileUp, Move, Pause, Play, Square } from "lucide-react";
import { type KeyboardEvent, type ReactNode, type RefObject, useRef, useState, useSyncExternalStore } from "react";

import { GLYPH } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { focusMode } from "@/hooks/useFocusPoint";
import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { confirmKind, jobButtons } from "@/lib/connectorText";
import { firstWaiting, listFull, startName } from "@/lib/jobList";
import { homeButton, notForController, pauseButton, pausePending, startResumeCause } from "@/lib/machineControls";
import { connector_cloud_word } from "@/wasm-bindings/curvyo_editor_wasm.js";
import {
  MACHINE_PANE_ID,
  closeMachinePane,
  machinePaneState,
  openMachinePane,
  showsTab,
  subscribeMachinePane,
} from "@/lib/machinePaneStore";

// The toolbar of the Machine controls footer (`specs/0118-machine-control` UX notes sections 3 to 8):
// Home | Jog | Send job..., Start / Resume, Pause, Stop, one roving Tab stop. Jog opens the Machine
// pane on its Jog tab (`specs/3q0n` slice 4): the pad lives there only.

interface Item {
  key: string;
  name: string;
  enabled: boolean;
  busy: boolean;
  cause?: string | null;
  describedBy?: string;
  /** The button that opens the Machine pane on a tab. */
  pane?: { pressed: boolean; controls: string };
  icon: ReactNode;
  press: () => void;
}

/** The Jog button: it opens the Machine pane of `profileId` on its Jog tab. */
export interface JogToggle {
  profileId: string;
}

/** Puts the keyboard back on the toolbar's current button once the checklist is gone. */
export function focusToolbar(toolbar: RefObject<HTMLDivElement | null>): void {
  requestAnimationFrame(() => toolbar.current?.querySelector<HTMLButtonElement>('[tabindex="0"]')?.focus());
}

export function Toolbar({
  model,
  toolbarRef,
  jog,
  jobOnly,
  asking,
  onCloseAsk,
  onStart,
  pathWord = null,
  machine = null,
  removed = false,
}: {
  /** The connector's name of the machine when it has several (`specs/0177` ux-notes 7). */
  machine?: string | null;
  /** The profile's machine is gone: every button is greyed with that cause (criterion 21). */
  removed?: boolean;
  model: MachineControlsModel;
  /** The Start's checklist shows: it closes, starting nothing, when Start can no longer start. */
  asking: boolean;
  onCloseAsk: () => void;
  /** The Start press with the name the button shows; the owner decides whether to ask first. */
  onStart: (name: string, run: () => void) => void;
  toolbarRef: RefObject<HTMLDivElement | null>;
  jog: JogToggle | null;
  /** A CNC page: Start / Resume, Pause and Stop only (`specs/0161` `ux-notes.md` 21.5). */
  jobOnly: boolean;
  /** The footer's path word, the toolbar's `aria-description` (ux-notes 22.6). */
  pathWord?: string | null;
}) {
  const { entry } = model;
  const paneNow = useSyncExternalStore(subscribeMachinePane, machinePaneState, machinePaneState);
  const jogShown = jog !== null && showsTab(jog.profileId, "jog", paneNow);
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
  const startLabel = next !== null ? startName(next) : buttons.startName;
  // While the connection is lost nothing new starts or is sent; Pause and Stop keep the last
  // known state (`specs/yccg-cloud` ux-notes 22.2 S1, 22.6; UX review S5).
  const lostCause = entry.lost ? connector_cloud_word("connection-lost") : null;
  const startCause = startResumeCause(entry);
  const startEnabled = (buttons.start || next !== null) && idle && !entry.startStep && !entry.lost && startCause === null;
  // The checklist belongs to the Start it opened for (`specs/bjx3-safety-notices` 21).
  const [askedFor, setAskedFor] = useState(startLabel);
  if (asking && (!startEnabled || startLabel !== askedFor)) onCloseAsk();
  const startCommand = () => onStart(startLabel, () => model.command(resume ? "resume" : "start"));
  const all: Item[] = [
    { key: "home", name: home.name ?? "Home", enabled: home.enabled, busy: home.busy, cause: home.cause, describedBy: home.name === "Confirm home" ? "machine-controls-state" : undefined, icon: <House {...GLYPH} />, press: () => model.command("home") },
    // Opening moves nothing, so the button is never greyed while paired (`specs/0118` 15, 20);
    // pressed again it closes the pane (UX 6.1).
    ...(jog === null
      ? []
      : [
          {
            key: "jog",
            name: "Jog",
            // Opening moves nothing, but the pad has nothing to do on a controller Curvyo does not move (`specs/bkdk` UX 1.4, Proposal).
            enabled: notForController(entry) === null,
            cause: notForController(entry),
            busy: false,
            pane: { pressed: jogShown, controls: MACHINE_PANE_ID },
            icon: <Move {...GLYPH} />,
            press: () => {
              if (jogShown) closeMachinePane();
              else openMachinePane(jog.profileId, false, "jog");
            },
          } satisfies Item,
        ]),
    { key: "send", name: "Send job...", enabled: buttons.send && idle && !full && !entry.lost, busy: entry.busy === "send", cause: lostCause ?? (full ? "List full" : null), icon: <FileUp {...GLYPH} />, press: model.send },
    {
      key: "start",
      name: startLabel,
      // Greyed while the page's own Start is in flight (`0134` P6).
      enabled: startEnabled,
      busy: entry.busy === (resume ? "resume" : "start"),
      // The job block's state line names the requester and the job (`0128` UX notes 8.2).
      describedBy: confirm !== null ? "machine-controls-state" : undefined,
      cause: lostCause ?? startCause,
      icon: <Play {...GLYPH} />,
      press: () => {
        setAskedFor(startLabel);
        startCommand();
      },
    },
    { key: "pause", name: "Pause", enabled: pause.enabled, busy: pause.busy, cause: pause.cause, icon: <Pause {...GLYPH} />, press: () => model.command("pause") },
    { key: "stop", name: "Stop", enabled: buttons.stop && idle, busy: entry.busy === "stop", icon: <Square {...GLYPH} />, press: () => {
        // Stop ends the Focus point mode: the canvas is not left armed (W56).
        focusMode.end();
        onCloseAsk();
        model.command("stop");
      } },
  ];
  const shown = jobOnly ? all.filter((item) => ["start", "pause", "stop"].includes(item.key)) : all;
  const items: Item[] = removed
    ? shown.map((item) => ({ ...item, enabled: false, busy: false, cause: "Machine removed", describedBy: undefined }))
    : shown;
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
    <div ref={toolbarRef} role="toolbar" aria-label="Machine" {...(machine === null ? {} : { "aria-label": `Machine ${machine}` })} aria-description={pathWord ?? undefined} className="flex gap-1">
      {items.map((item, at) => (
        <div key={item.key} className={item.key === (jog === null ? "home" : "jog") ? "mr-1 flex" : "flex"}>
          <SymbolButton
            name={item.name}
            label={item.key === "stop" && machine !== null ? `Stop ${machine}` : undefined}
            enabled={item.enabled}
            busy={item.busy}
            cause={item.cause}
            describedBy={item.describedBy}
            pane={item.pane}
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

