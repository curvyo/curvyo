// The jog devices of the Machine pane's Jog tab (`specs/3q0n-machine-setup-and-jog` slice 5, ADR
// w7dv, UX notes section 9): the wire to the session's arm machine, what a device is called, the
// words of its state line and of every disarm cause, the mapping kept on this computer, and the
// facts a status change tells the machine. Pure, so the tests load it without a bundler.
import type { PadKey } from "./jog.ts";

/** A device as the arm machine names it. */
export type DeviceId = "keyboard" | { gamepad: number };

/** The pad key of the arm machine (`PadKey` of `curvyo-connector-core`). */
export type WirePadKey = "up" | "down" | "left" | "right" | "z_plus" | "z_minus";

export type DisarmCause =
  | "user"
  | "window_blur"
  | "pane_blur"
  | "stop"
  | "job_started"
  | "hold"
  | "alarm"
  | "lost"
  | "machine_changed"
  | "idle"
  | "device_gone";

export type MachineFact = "stop" | "job_started" | "hold" | "alarm" | "lost" | "machine_changed";

/** What one gamepad's inputs mean; the core's `Mapping`. */
export interface Mapping {
  xy: "left_stick" | "d_pad";
  z: "triggers" | "right_stick";
  /** 0.05 to 0.5. */
  deadzone: number;
  step: "a" | "b" | "x" | "y";
}

export const DEFAULT_MAPPING: Mapping = { xy: "left_stick", z: "triggers", deadzone: 0.12, step: "a" };

export type Input =
  | { kind: "snapshot"; id: DeviceId; axes: number[]; buttons: number[] }
  | { kind: "key"; key: WirePadKey; down: boolean }
  | { kind: "seen"; id: DeviceId }
  | { kind: "gone"; id: DeviceId }
  | { kind: "arm"; id: DeviceId }
  | { kind: "disarm"; id: DeviceId }
  | { kind: "pad_focus"; focused: boolean }
  | { kind: "window_blur" }
  | { kind: "pane_blur" }
  | { kind: "machine"; fact: MachineFact }
  | { kind: "blocked"; blocked: boolean }
  | { kind: "set_mapping"; id: DeviceId; mapping: Mapping }
  | { kind: "tick" };

export type JogOut =
  | { kind: "press"; key: WirePadKey }
  | { kind: "release" }
  | { kind: "step_next" }
  | { kind: "disarmed"; id: DeviceId; cause: DisarmCause };

/** One device as the session reports it. */
export interface DeviceView {
  id: DeviceId;
  present: boolean;
  armed: boolean;
  waiting: boolean;
  disarms_in: number | null;
  cause: DisarmCause | null;
}

export interface Answer {
  outs: JogOut[];
  view: DeviceView[];
}

/** The session's answer; nothing readable is no outs and no devices. */
export function decodeAnswer(text: string): Answer {
  try {
    const value = JSON.parse(text) as Partial<Answer> | null;
    if (value !== null && Array.isArray(value.outs) && Array.isArray(value.view)) return value as Answer;
  } catch {
    // Not JSON: nothing happened.
  }
  return { outs: [], view: [] };
}

/** A stable text key of a device, for React keys and maps. */
export const deviceKey = (id: DeviceId): string => (id === "keyboard" ? "keyboard" : `gamepad:${id.gamepad}`);
export const gamepadId = (index: number): DeviceId => ({ gamepad: index });
export const sameDevice = (a: DeviceId, b: DeviceId): boolean => deviceKey(a) === deviceKey(b);

/**
 * The pad key a keyboard key-down drives (UX 9.7): the arrows and Page Up and Down. With Ctrl and no other
 * modifier the press is rapid (S5-C17), as with Ctrl+click; Alt, Meta and Shift, alone or with Ctrl, do nothing.
 */
export function wireKeyOf(event: { key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean; shiftKey: boolean }): { key: WirePadKey; rapid: boolean } | null {
  if (event.altKey || event.metaKey || event.shiftKey) return null;
  const keys: Record<string, WirePadKey> = {
    ArrowUp: "up",
    ArrowDown: "down",
    ArrowLeft: "left",
    ArrowRight: "right",
    PageUp: "z_plus",
    PageDown: "z_minus",
  };
  const key = keys[event.key];
  return key === undefined ? null : { key, rapid: event.ctrlKey };
}

/**
 * The wire key of a key-up: the key alone, whatever modifier is held, so a release always reaches the
 * machine (a key-up dropped for a modifier would leave the jog running, S5-C6).
 */
export function wireKeyUpOf(key: string): WirePadKey | null {
  return wireKeyOf({ key, ctrlKey: false, altKey: false, metaKey: false, shiftKey: false })?.key ?? null;
}

/** The pad's own key of a wire key. */
export function padKeyOf(key: WirePadKey): PadKey {
  const keys: Record<WirePadKey, PadKey> = { up: "up", down: "down", left: "left", right: "right", z_plus: "zplus", z_minus: "zminus" };
  return keys[key];
}

/** The name of a gamepad: its `id` up to the first " (" ("Xbox Wireless Controller"). */
export function padName(id: string): string {
  const cut = id.indexOf(" (");
  const name = (cut > 0 ? id.slice(0, cut) : id).trim();
  return name === "" ? "Gamepad" : name;
}

/** The disarm cause as the state line says it (UX 9.8); the lost device has its own words. */
export function causeWords(cause: DisarmCause | null): string {
  switch (cause) {
    case "window_blur":
      return "Disarmed: the window lost focus";
    case "pane_blur":
      return "Disarmed: the pane lost focus";
    case "stop":
      return "Disarmed: Stop";
    case "job_started":
      return "Disarmed: a job started";
    case "hold":
      return "Disarmed: Hold";
    case "alarm":
      return "Disarmed: Alarm";
    case "lost":
      return "Disarmed: connection lost";
    case "machine_changed":
      return "Disarmed: other machine";
    case "idle":
      return "Disarmed after 10 minutes without jog";
    default:
      return "";
  }
}

/** "0:48" from seconds. */
export const countdown = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

/** The state line of a device (UX 9.2). Empty for a keyboard with nothing to say. */
export function stateLine(view: DeviceView, padFocused: boolean): string {
  const keyboard = view.id === "keyboard";
  if (!view.present) return "not found";
  if (!view.armed) {
    const cause = causeWords(view.cause);
    return cause !== "" ? cause : keyboard ? "" : "connected";
  }
  if (view.disarms_in !== null) return `Armed · disarms in ${countdown(view.disarms_in)}`;
  if (view.waiting) return keyboard ? "Armed · release the keys first" : "Armed · release the stick first";
  if (keyboard) return padFocused ? "Armed · pad focused" : "Armed · pad not focused";
  return "Armed";
}

/** "Keyboard and Xbox Wireless Controller disarmed: Stop" (polite, once per event). */
export function disarmAnnouncement(names: string[], cause: DisarmCause): string {
  const words = causeWords(cause).replace(/^Disarmed(:| after)? ?/, "");
  const list = names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}` : (names[0] ?? "");
  const tail = cause === "idle" ? " after 10 minutes without jog" : `: ${words}`;
  return `${list} disarmed${tail}`;
}

/** "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed." (S5-C8). */
export function lostLine(name: string, at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${name} lost at ${two(at.getHours())}:${two(at.getMinutes())}. Jog stopped and disarmed.`;
}

/** What a status change tells the machine (S5-C9): a job starting, Hold, Alarm, a lost link. */
export function factOf(before: string | null, after: string | null, linkLost: boolean): MachineFact | null {
  if (linkLost) return "lost";
  if (after === before || after === null) return null;
  if (after === "Alarm") return "alarm";
  if (after === "Paused") return "hold";
  if (after === "Running" || after === "Receiving" || after === "AwaitingLocalStart") return "job_started";
  return null;
}

const STORE = "curvyo.jog-devices";

/** The mappings kept on this computer by device name (S5-C13); the defaults where nothing readable. */
export function readMapping(storage: Pick<Storage, "getItem"> | null, name: string): Mapping {
  try {
    const raw = storage?.getItem(STORE);
    if (raw) {
      const all = JSON.parse(raw) as Record<string, Partial<Mapping>>;
      const m = all[name];
      if (m !== undefined && m !== null) {
        const xy = m.xy === "d_pad" ? "d_pad" : "left_stick";
        const z = m.z === "right_stick" ? "right_stick" : "triggers";
        const step = m.step === "b" || m.step === "x" || m.step === "y" ? m.step : "a";
        const deadzone = typeof m.deadzone === "number" && Number.isFinite(m.deadzone) ? Math.min(0.5, Math.max(0.05, m.deadzone)) : 0.12;
        return { xy, z, deadzone, step };
      }
    }
  } catch {
    // Private windows and cleared site data: the defaults.
  }
  return DEFAULT_MAPPING;
}

/** Remembers one device's mapping; a storage that refuses is no failure. */
export function writeMapping(storage: Pick<Storage, "getItem" | "setItem"> | null, name: string, mapping: Mapping): void {
  try {
    const raw = storage?.getItem(STORE);
    const all = raw ? (JSON.parse(raw) as Record<string, Mapping>) : {};
    all[name] = mapping;
    storage?.setItem(STORE, JSON.stringify(all));
  } catch {
    // Not remembered.
  }
}

/** The mapping summary line (UX 9.6): "deadzone 12 % · left stick X Y · triggers Z". */
export function mappingSummary(m: Mapping, zColumn: boolean): string {
  const xy = m.xy === "left_stick" ? "left stick X Y" : "D-pad X Y";
  const z = zColumn ? ` · ${m.z === "triggers" ? "triggers" : "right stick"} Z` : "";
  return `deadzone ${Math.round(m.deadzone * 100)} % · ${xy}${z}`;
}

/** The deadzone typed as a percent: the fraction, or `null` when it is not 5 to 50. */
export function deadzoneOf(text: string): number | null {
  const value = Number(text.trim());
  if (text.trim() === "" || !Number.isFinite(value) || value < 5 || value > 50) return null;
  return value / 100;
}
