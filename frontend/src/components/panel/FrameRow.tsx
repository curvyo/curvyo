import { Repeat, Scan } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useSyncExternalStore } from "react";

import { GLYPH } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { useFocusMode } from "@/hooks/useFocusPoint";
import { useContinueFlow } from "@/lib/continueFlow";
import { type MachineControlsModel } from "@/hooks/useMachineControls";
import { type FrameLoop } from "@/hooks/useFrameLoop";
import { type FramePage } from "@/hooks/useFramePage";
import { FRAME_SHAPES, framePowerCause, framePowerText, frameSlot, headPlace, nextShape, pageFrameRunning } from "@/lib/frameControls";
import { activeMap, throughInverse } from "@/lib/headRing";
import { machinePaneState, subscribeMachinePane } from "@/lib/machinePaneStore";

/**
 * The Frame row of the Machine controls footer (`specs/0118` slice 2b, UX notes W28 to W38): the
 * Frame button, which traces the page's outline with the laser off, and its pick Rectangle |
 * Rubber band, directly above the toolbar. While this app's frame runs it also gives the head
 * ring on the canvas the controller's position (W33). Loop between them makes the next Frame press
 * trace lap after lap until it is released (`specs/0140` LP1 to LP7).
 */
export function FrameRow({ model, frame, loop }: { model: MachineControlsModel; frame: FramePage; loop: FrameLoop }) {
  const { entry } = model;
  const status = entry.status;
  const base = frameSlot(entry, frame.view);
  // A page whose frame lights the laser on a connector that takes no frame power is greyed (3b).
  const powerCause = base.enabled ? framePowerCause(entry, frame.power()) : null;
  const slot = powerCause === null ? base : { ...base, enabled: false, cause: powerCause };
  const powerText = framePowerText(loop.power);
  const shape = frame.shape;
  const radios = useRef<(HTMLButtonElement | null)[]>([]);
  // The ring follows the status while the frame this app sent runs; the first position of a
  // Head position frame is where it began (W33).
  const first = useRef<[number, number] | null>(null);
  const framing = status?.state.name === "Framing";
  const sent = model.sentFrame;
  const { head, clearHead, relative } = frame;
  // While the Focus point mode is on, the ring shows the head at its work position (W59).
  const focusing = useFocusMode();
  // So it does while the Continue job flow is open, which puts the head where it is (ux-notes 6).
  // Not while a reference step is open: the ring would sit off the marker by the shift and invite a zero map (X28).
  const continueFlow = useContinueFlow();
  const continuing = continueFlow !== null && !continueFlow.referenceOpen;
  // The Jog tab draws the head while it shows (`specs/3q0n` S4-C11): the ring is not cleared here.
  const jogShown = useSyncExternalStore(subscribeMachinePane, machinePaneState, machinePaneState).shown === "jog";
  useEffect(() => {
    if (!framing) first.current = null;
    else if (first.current === null && status?.position) first.current = [status.position[0], status.position[1]];
    const map = activeMap(entry.jobList, continueFlow);
    const through = map === null ? null : throughInverse(status, map);
    const at = through !== null ? [through.x, through.y] : (status?.position ?? null);
    const place = framing && sent ? headPlace(status, relative, first.current) : (focusing || continuing) && at !== null ? { x: at[0], y: at[1] } : null;
    if (place === null) {
      if (!jogShown) clearHead();
    } else {
      head(place.x, place.y);
    }
  }, [status, framing, sent, relative, head, clearHead, focusing, continuing, jogShown, entry.jobList, continueFlow]);
  useEffect(() => clearHead, [clearHead]);
  // Alt+Arrow nudges only while this app's frame of this page runs (`specs/0140` criteria 5, 6).
  const { setRunning, pageId } = frame;
  const running = pageFrameRunning(status, sent);
  useEffect(() => {
    setRunning(running);
    return () => setRunning(false);
  }, [running, pageId, setRunning]);
  const move = (event: KeyboardEvent, at: number) => {
    const to = FRAME_SHAPES.findIndex((s) => s.value === nextShape(shape, event.key));
    if (to === at) return;
    event.preventDefault();
    frame.setShape(FRAME_SHAPES[to].value);
    radios.current[to]?.focus();
  };
  const press = () => {
    if (slot.name === "Confirm frame") model.confirmFrame();
    else if (loop.on) loop.start();
    else if (loop.power > 0) loop.once();
    else model.frame(frame.bytes);
  };
  // Enter or Space toggles on key down, a held key once (LP7).
  const loopKey = (event: KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    if (!event.repeat) loop.toggle();
  };
  return (
    <div role="group" aria-label="Frame" className="flex flex-wrap items-center gap-x-2 gap-y-1">
      <div className="flex items-center gap-1">
      <SymbolButton
        name={slot.name}
        enabled={slot.enabled}
        busy={slot.busy}
        cause={slot.cause}
        note={slot.name === "Frame" && powerText !== null ? powerText : undefined}
        describedBy={slot.name === "Confirm frame" ? "machine-controls-state" : undefined}
        side="top"
        onPress={press}
      >
        <Scan {...GLYPH} />
      </SymbolButton>
      <SymbolButton
        name="Loop"
        enabled={loop.cause === null}
        cause={loop.cause}
        pressed={loop.cause === null && frame.loop}
        side="top"
        onKeyDown={loopKey}
        onPress={loop.toggle}
      >
        <Repeat {...GLYPH} />
      </SymbolButton>
      </div>
      <div role="radiogroup" aria-label="Frame shape" className="flex overflow-hidden rounded-[5px] border border-[var(--field-border)]">
        {FRAME_SHAPES.map(({ value, label }, at) => (
          <button
            key={value}
            type="button"
            role="radio"
            aria-checked={shape === value}
            tabIndex={shape === value ? 0 : -1}
            ref={(node) => {
              radios.current[at] = node;
            }}
            className={`h-7 px-2 text-xs outline-none pointer-coarse:h-9 pointer-coarse:px-2.5 focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
              shape === value
                ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
                : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
            }`}
            onClick={() => frame.setShape(value)}
            onKeyDown={(event) => move(event, at)}
          >
            {label}
          </button>
        ))}
      </div>
    </div>
  );
}
