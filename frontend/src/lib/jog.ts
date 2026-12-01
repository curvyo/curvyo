// The jog pad of the Machine controls footer (`specs/0118-machine-control` slice 2a, criteria 15 to
// 20; UX notes W16 to W24): which arrow drives which machine axis for each origin corner, the
// steps, and the press that is a step when released within 300 ms and a hold past it. Pure, so
// the tests load it without a bundler.

/** The profile's origin corner (`specs/0029` criterion 26). */
export type Corner = "top_left" | "top_right" | "bottom_left" | "bottom_right";

/** A direction on screen. */
export type Arrow = "up" | "down" | "left" | "right";

/** A jog request as the host takes it: the machine axis, the way and the step. */
export interface JogRequest {
  axis: "X" | "Y" | "Z";
  direction: "Plus" | "Minus";
  step: JogStep;
}

/** The distance of one press in millimetres: a closed set, never a typed number (Frage 315 A). */
export const STEPS = ["0.1", "1", "10", "50"] as const;
/** A CNC page's steps (`specs/0161` criterion 96): finer, without 50 mm. */
export const CNC_STEPS = ["0.01", "0.1", "1", "10"] as const;
export type JogStep = (typeof STEPS)[number] | (typeof CNC_STEPS)[number];
export const DEFAULT_STEP: JogStep = "1";

/** Which pad: a laser page's, or a CNC page's with its Z column (`specs/0161` 96). */
export type JogFamily = "full" | "cnc";

/** The steps of `family`'s pad. */
export function stepsOf(family: JogFamily): readonly JogStep[] {
  return family === "cnc" ? CNC_STEPS : STEPS;
}

/** The request of a press on Z+ or Z- (`specs/0161` criterion 96): the Z axis has no corner. */
export function zRequest(direction: "Plus" | "Minus", step: JogStep): JogRequest {
  return { axis: "Z", direction, step };
}

/** How long a press may last and still be one step (criterion 16). */
export const HOLD_AFTER_MS = 300;
/** The keep-alive of a held press: at least every 100 ms (criterion 18). */
export const KEEP_EVERY_MS = 100;

/** The machine axis and way an arrow drives, with the name the button carries ("X+"). */
export interface ArrowAxis {
  axis: "X" | "Y";
  direction: "Plus" | "Minus";
  name: string;
}

const plus = (axis: "X" | "Y"): ArrowAxis => ({ axis, direction: "Plus", name: `${axis}+` });
const minus = (axis: "X" | "Y"): ArrowAxis => ({ axis, direction: "Minus", name: `${axis}-` });

/** The arrows per origin corner (UX notes W20): a glyph is the direction on screen, so the head
 * moves the way the canvas shows the bed; the name is the machine axis it drives. */
export const ARROWS: Record<Corner, Record<Arrow, ArrowAxis>> = {
  bottom_left: { up: plus("Y"), down: minus("Y"), left: minus("X"), right: plus("X") },
  top_left: { up: minus("Y"), down: plus("Y"), left: minus("X"), right: plus("X") },
  bottom_right: { up: plus("Y"), down: minus("Y"), left: plus("X"), right: minus("X") },
  top_right: { up: minus("Y"), down: plus("Y"), left: plus("X"), right: minus("X") },
};

/** The request of a press on `arrow`. */
export function requestOf(corner: Corner, arrow: Arrow, step: JogStep): JogRequest {
  const { axis, direction } = ARROWS[corner][arrow];
  return { axis, direction, step };
}

/** The arrow whose button takes the focus after `key`, inside the pad (UX notes W24); the arrow
 * keys move the focus and never the head. */
export function focusAfter(from: Arrow, key: string): Arrow | null {
  const to: Record<string, Arrow> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
  const target = to[key];
  return target === undefined || target === from ? null : target;
}

/** A button of the pad that jogs: an arrow of the cross or Z+ / Z- of a CNC page's column. */
export type PadKey = Arrow | "zplus" | "zminus";

/** The request of a press on `key`: an arrow by the corner, Z+ and Z- on the Z axis. */
export function padRequest(corner: Corner, key: PadKey, step: JogStep): JogRequest {
  if (key === "zplus") return zRequest("Plus", step);
  if (key === "zminus") return zRequest("Minus", step);
  return requestOf(corner, key, step);
}

/** The button that takes the focus after `key` in a CNC page's pad (`specs/0161` UX 23.2): the
 * cross as `focusAfter`, Up and Down within the Z column, Right from the cross's right arrow into
 * the column and Left back. */
export function padFocusAfter(from: PadKey, key: string): PadKey | null {
  if (from === "zplus" || from === "zminus") {
    if (key === "ArrowUp") return from === "zminus" ? "zplus" : null;
    if (key === "ArrowDown") return from === "zplus" ? "zminus" : null;
    if (key === "ArrowLeft") return "right";
    return null;
  }
  if (from === "right" && key === "ArrowRight") return "zplus";
  return focusAfter(from, key);
}

/** One arrow press from pointer or key down to its end. */
export type PressState = { phase: "idle" } | { phase: "down"; since: number } | { phase: "held" };

export type PressEvent =
  | { kind: "down"; at: number }
  /** The 300 ms timer or a 100 ms interval fired. */
  | { kind: "tick"; at: number }
  /** Up, the pointer left the button, a cancel, a blur, Escape, the pad closing: any end (W21). */
  | { kind: "end" };

/** What a press asks the host for. */
export type PressEffect = "step" | "hold" | "keep" | "release" | null;

export const IDLE: PressState = { phase: "idle" };

/** The press reducer (criteria 16, 18): released before 300 ms it is one step; still down at 300 ms
 * it starts a hold, kept alive on every tick, and its end is the release. */
export function press(state: PressState, event: PressEvent): [PressState, PressEffect] {
  switch (state.phase) {
    case "idle":
      return event.kind === "down" ? [{ phase: "down", since: event.at }, null] : [state, null];
    case "down":
      if (event.kind === "end") return [IDLE, "step"];
      if (event.kind === "tick" && event.at - state.since >= HOLD_AFTER_MS) return [{ phase: "held" }, "hold"];
      return [state, null];
    case "held":
      if (event.kind === "end") return [IDLE, "release"];
      if (event.kind === "tick") return [state, "keep"];
      return [state, null];
  }
}

/** The pad's Space and Enter keys (UX notes W24): Space can hold, Enter is one step on key down
 * and never holds, key repeat is ignored. */
export function keyPress(key: string, repeat: boolean): "space" | "enter" | null {
  if (repeat) return null;
  if (key === " " || key === "Spacebar") return "space";
  return key === "Enter" ? "enter" : null;
}

/** What the pad remembers on this computer: open or closed and the step (UX notes W16); not in the
 * project, not synced. */
export interface JogView {
  open: boolean;
  step: JogStep;
}

const VIEW_KEY = "curvyo.jogPad";

/** Where `family`'s view is kept: the step is kept per family (`specs/0161` UX N44). */
function viewKey(family: JogFamily): string {
  return family === "cnc" ? `${VIEW_KEY}.cnc` : VIEW_KEY;
}

/** The remembered view; closed at 1 mm when nothing (readable) is stored. */
export function readJogView(storage: Pick<Storage, "getItem"> | null, family: JogFamily = "full"): JogView {
  try {
    const raw = storage?.getItem(viewKey(family));
    if (raw) {
      const value = JSON.parse(raw) as { open?: unknown; step?: unknown };
      const step = stepsOf(family).find((candidate) => candidate === value.step) ?? DEFAULT_STEP;
      return { open: value.open === true, step };
    }
  } catch {
    // Private windows and cleared site data: the pad starts closed.
  }
  return { open: false, step: DEFAULT_STEP };
}

/** Remembers the view; a storage that refuses is no failure. */
export function writeJogView(storage: Pick<Storage, "setItem"> | null, view: JogView, family: JogFamily = "full"): void {
  try {
    storage?.setItem(viewKey(family), JSON.stringify(view));
  } catch {
    // Not remembered.
  }
}
