// The Frame row of the Machine controls footer (`specs/0118-machine-control` slice 2b, UX notes
// W28 to W38): the button's name, state and cause, the frame pick, and where the head ring stands.
// Pure, so the tests load it without a bundler.
import { type LinkEntry } from "./connectorLink.ts";
import { notForController } from "./machineControls.ts";
import { confirmsFrame, controllerWord, errorLine, waitingText } from "./connectorText.ts";
import { type StatusMessage } from "./connectorText.ts";

/** The two shapes of the frame pick (Frage 311 A). */
export type FrameShape = "rectangle" | "rubber_band";

/** The pick's segments in order, with the words they show. */
export const FRAME_SHAPES: { value: FrameShape; label: string }[] = [
  { value: "rectangle", label: "Rectangle" },
  { value: "rubber_band", label: "Rubber band" },
];

/** What the page says of Frame: whether it has something to frame, and the cause if not. */
export interface PageFrame {
  enabled: boolean;
  cause: string | null;
}

/** What the Frame slot of the row shows. */
export interface FrameSlot {
  enabled: boolean;
  busy: boolean;
  cause: string | null;
  name: "Frame" | "Confirm frame";
}

/** Why Frame is greyed, the first cause that applies (W31): the connector's causes, shared by
 * every button, before the page's. Laser mode and "Not homed" are no causes. */
export function frameCause(entry: LinkEntry, page: PageFrame | null): string | null {
  const status = entry.status;
  const without = notForController(entry);
  if (without !== null) return without;
  if (entry.lost) return "Connection lost";
  if (status === null || status === undefined) {
    if (entry.reading || entry.readError === null) return "Testing";
    return errorLine(entry.readError).text;
  }
  switch (status.state.name) {
    case "Homing":
      return "Homing";
    case "Jogging":
      return "Jogging";
    case "Focusing":
      return "Focus point";
    case "Pulsing":
      return "Pulse";
    case "Running":
    case "Paused":
      return "A job is running";
    case "AwaitingLocalStart":
      return waitingText(status, entry.session);
    case "Receiving":
      return "Sending";
    case "Alarm":
      return "Alarm";
    case "NoController":
      return status.detail ?? "No controller";
    default:
      break;
  }
  const word = controllerWord(status);
  if (word !== null) return `Controller state: ${word}`;
  if (page === null) return "Nothing to frame";
  return page.enabled ? null : (page.cause ?? "Nothing to frame");
}

/** The Frame slot: "Confirm frame" for an owner app while a member's frame waits (not armed,
 * W36); busy from the press until the answer and while the connector reports Framing (W29). */
export function frameSlot(entry: LinkEntry, page: PageFrame | null): FrameSlot {
  const status = entry.status;
  if (confirmsFrame(status, entry.session) && !entry.lost) {
    return { enabled: entry.busy === null, busy: false, cause: null, name: "Confirm frame" };
  }
  if (entry.busy === "frame" || status?.state.name === "Framing") {
    return { enabled: false, busy: true, cause: "Framing", name: "Frame" };
  }
  const cause = frameCause(entry, page);
  return { enabled: cause === null && entry.busy === null, busy: false, cause, name: "Frame" };
}

/** Where the head ring stands for `status`: the controller's work position, or for Head position
 * the offset from `first`, the position when this app's frame began; `null` while not framing. */
export function headPlace(
  status: StatusMessage | null,
  relative: boolean,
  first: [number, number] | null,
): { x: number; y: number } | null {
  const at = status?.position ?? null;
  if (status?.state.name !== "Framing" || at === null) return null;
  if (!relative) return { x: at[0], y: at[1] };
  const from = first ?? [at[0], at[1]];
  return { x: at[0] - from[0], y: at[1] - from[1] };
}

/** Why Loop is greyed (`specs/0140` LP3): a connector that answered without announcing the loop
 * (an older one, `frame` absent in `Machines`), or one whose controller does not loop (only GRBL does,
 * ADR zc4t decision 5); `null` otherwise, Loop moves nothing by itself. */
export function loopCause(entry: LinkEntry): string | null {
  if (entry.status === null || entry.frameLoop === true) return null;
  if (entry.frameLoop === null) return "Needs a newer connector";
  // No controller yet: Frame names the cause, Loop waits for the controller's answer.
  if (entry.status.state.name === "NoController") return null;
  return `Not for ${entry.controller?.name ?? "this controller"} yet`;
}

/** Where this app's held frame stands (LP4): none, tracing lap after lap, finishing its last
 * lap, or a frame that lights the laser running once under the lease (`specs/0140` slice 3b). */
export type LoopPhase = "off" | "looping" | "lastLap" | "once";

/** The frame power as the maker reads it (LP10): "laser 1.0 %", `null` at 0 %. */
export function framePowerText(permille: number): string | null {
  return permille > 0 ? `laser ${(permille / 10).toFixed(1)} %` : null;
}

/** Whether the connector takes a powered frame: it announced a frame power cap above 0. */
export function takesFramePower(entry: LinkEntry): boolean {
  return (entry.framePowerCap ?? 0) > 0;
}

/** Why a frame at `permille` cannot go out on this connector (`specs/0140` criterion 2,
 * Proposal): an older connector announces no cap, another controller a cap of 0; `null` at 0 %
 * or with a cap above 0. */
export function framePowerCause(entry: LinkEntry, permille: number): string | null {
  if (permille <= 0 || entry.status === null || takesFramePower(entry)) return null;
  if (entry.framePowerCap === null) return "Frame power needs a newer connector";
  if (entry.status.state.name === "NoController") return null;
  return `No frame power for ${entry.controller?.name ?? "this controller"} yet`;
}

/** How often the webview keeps the loop alive; the connector's lease is 1 s (ADR zc4t). */
export const LOOP_KEEP_MS = 250;

/** The state line while this app's loop runs (LP4); `null` when the plain line stands. */
export function loopStateText(status: StatusMessage | null, phase: LoopPhase, permille = 0): string | null {
  if (status?.state.name !== "Framing") return null;
  const power = framePowerText(permille);
  const line = phase === "looping" ? "Framing · loop" : phase === "lastLap" ? "Framing · last lap" : phase === "once" ? "Framing" : null;
  if (line === null) return null;
  // Each Framing line of this app's held frame names its power (LP10).
  return power === null ? (phase === "once" ? null : line) : `${line} · ${power}`;
}

/** The second line while the loop keeps the last good outline (LP5). */
export const LOOP_OUTSIDE_TEXT = "Outside the work area. Framing the last outline that fits.";

/** Whether the loop traces an older outline because the newest plan does not fit (criterion 4):
 * the page names a cause, or the connector refused the lap for its travel. */
export function loopOutside(status: StatusMessage | null, phase: LoopPhase, page: PageFrame | null): boolean {
  if (phase !== "looping" || status?.state.name !== "Framing") return false;
  const travel = status.detail?.startsWith("Outside the travel") === true;
  return travel || (page !== null && !page.enabled);
}

/** Whether this app's frame of the page runs now, once or looped: the state the session needs for
 * Alt+Arrow nudging (`specs/0140` adrs P6). A frame another app sent never counts. */
export function pageFrameRunning(status: StatusMessage | null, sentFrame: boolean): boolean {
  return sentFrame && status?.state.name === "Framing";
}

/** Whether `next` is a frame text other than the one sent last: only then a replacement goes out
 * (adrs P2); no text (the page cannot be framed) sends nothing. */
export function replacementOf(last: Uint8Array | null, next: Uint8Array | undefined): Uint8Array | null {
  if (next === undefined) return null;
  if (last !== null && last.length === next.length && last.every((byte, at) => byte === next[at])) return null;
  return next;
}

/** The next pick value for an arrow key in the radiogroup: no wrap (W37). */
export function nextShape(current: FrameShape, key: string): FrameShape {
  const at = FRAME_SHAPES.findIndex((shape) => shape.value === current);
  const to = key === "ArrowRight" || key === "ArrowDown" ? at + 1 : key === "ArrowLeft" || key === "ArrowUp" ? at - 1 : at;
  return FRAME_SHAPES[Math.min(FRAME_SHAPES.length - 1, Math.max(0, to))].value;
}
