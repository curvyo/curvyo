// The reader of the jog devices (`specs/3q0n` slice 5, ADR w7dv decision 3): once a frame it reads
// the browser's gamepads, tells the session's arm machine what it sees, and hands the machine's
// pad presses and releases on. It decides nothing: every arm, neutral, idle and one-jog rule is
// the machine's. The browser, the machine and the clock are injected, so the tests drive it with
// fake gamepads and key events. Without `navigator.getGamepads` there are no gamepads and the
// Devices row says so (no fallback).
import {
  type Answer,
  type DisarmCause,
  type DeviceId,
  type DeviceView,
  type Input,
  type JogOut,
  type Mapping,
  DEFAULT_MAPPING,
  decodeAnswer,
  deviceKey,
  disarmAnnouncement,
  gamepadId,
  lostLine,
  padName,
  readMapping,
  stateLine,
  writeMapping,
} from "./jogDevices.ts";

/** The part of a browser `Gamepad` the driver reads. */
export interface PadLike {
  index: number;
  id: string;
  connected: boolean;
  axes: ArrayLike<number>;
  buttons: ArrayLike<{ value: number }>;
}

export interface DriverEnv {
  /** One input to the session's machine at the page's monotonic time; its answer as JSON. */
  send: (input: string, nowMs: number) => string;
  /** `navigator.getGamepads`, or `null` when this window has none. */
  pads: (() => ArrayLike<PadLike | null>) | null;
  storage: Pick<Storage, "getItem" | "setItem"> | null;
  clock: () => Date;
  /** The machine's presses, releases and steps, in order (disarms are the driver's own). */
  onOuts: (outs: JogOut[]) => void;
  /** Something the Devices row shows changed. */
  onChange: () => void;
}

/** One row of the Devices group. */
export interface DeviceRow {
  id: DeviceId;
  key: string;
  name: string;
  view: DeviceView;
  line: string;
  /** A gamepad's mapping; `null` for the keyboard. */
  mapping: Mapping | null;
}

const TICK_MS = 1000;
const LAST_MINUTE = 60;

export class DeviceDriver {
  view: DeviceView[] = [];
  /** The failure line of a lost device. */
  lost: string | null = null;
  /** The polite announcement of the last event. */
  announcement = "";
  private padFocused = false;
  private readonly names = new Map<number, string>();
  /** The name a mapping is kept under: the device's own, without a " 2". */
  private readonly bases = new Map<number, string>();
  private readonly mappings = new Map<number, Mapping>();
  private readonly present = new Set<number>();
  private readonly warned = new Set<string>();
  private lastTick = Number.NEGATIVE_INFINITY;
  private shown = "";

  private readonly env: DriverEnv;

  constructor(env: DriverEnv) {
    this.env = env;
    this.input({ kind: "tick" }, 0);
  }

  /** Whether this window has the Gamepad API. */
  get supportsGamepads(): boolean {
    return this.env.pads !== null;
  }

  /** The Devices rows: the keyboard first, then every gamepad seen in this window in order seen. */
  rows(): DeviceRow[] {
    const rows: DeviceRow[] = [];
    for (const view of this.view) {
      const keyboard = view.id === "keyboard";
      const index = keyboard ? -1 : (view.id as { gamepad: number }).gamepad;
      rows.push({
        id: view.id,
        key: deviceKey(view.id),
        name: keyboard ? "Keyboard" : (this.names.get(index) ?? "Gamepad"),
        view,
        line: stateLine(view, this.padFocused),
        mapping: keyboard ? null : (this.mappings.get(index) ?? DEFAULT_MAPPING),
      });
    }
    return rows;
  }

  /** Whether any device is armed (the armed look of the Move section and the footer, S5-C14). */
  get anyArmed(): boolean {
    return this.view.some((v) => v.armed);
  }

  /** The pad cells have or lost the focus (the keyboard's "pad focused"). */
  focus(focused: boolean, now: number): void {
    this.padFocused = focused;
    this.input({ kind: "pad_focus", focused }, now);
  }

  /** The maker changed a gamepad's mapping; it is kept on this computer by the device's name. */
  setMapping(index: number, mapping: Mapping, now: number): void {
    const base = this.bases.get(index);
    if (base === undefined) return;
    this.mappings.set(index, mapping);
    writeMapping(this.env.storage, base, mapping);
    this.input({ kind: "set_mapping", id: gamepadId(index), mapping }, now);
  }

  /** Sends one input; the machine's answer is kept and its outs handed on. */
  input(input: Input, now: number): Answer {
    const answer = decodeAnswer(this.env.send(JSON.stringify(input), now));
    if (input.kind === "arm" && this.lost !== null && this.lostFor === deviceKey(input.id)) this.lost = null;
    this.view = answer.view;
    const rest: JogOut[] = [];
    const disarmed = new Map<DisarmCause, string[]>();
    for (const out of answer.outs) {
      if (out.kind !== "disarmed") {
        rest.push(out);
      } else if (out.cause === "device_gone") {
        this.lost = lostLine(this.nameOf(out.id), this.env.clock());
        this.lostFor = deviceKey(out.id);
        this.warned.delete(deviceKey(out.id));
      } else if (out.cause !== "user") {
        disarmed.set(out.cause, [...(disarmed.get(out.cause) ?? []), this.nameOf(out.id)]);
      }
    }
    for (const [cause, names] of disarmed) this.announcement = disarmAnnouncement(names, cause);
    this.warnLastMinute();
    if (rest.length > 0) this.env.onOuts(rest);
    this.changed();
    return answer;
  }

  /** One frame: new and lost gamepads, the armed gamepads' snapshots, and a tick a second. */
  poll(now: number): void {
    const pads = this.env.pads?.() ?? [];
    const seen = new Set<number>();
    for (let i = 0; i < pads.length; i++) {
      const pad = pads[i];
      if (pad === null || pad === undefined || !pad.connected) continue;
      seen.add(pad.index);
      if (!this.present.has(pad.index)) this.appear(pad, now);
      const view = this.view.find((v) => deviceKey(v.id) === `gamepad:${pad.index}`);
      if (view?.armed) {
        this.input(
          { kind: "snapshot", id: gamepadId(pad.index), axes: Array.from(pad.axes), buttons: Array.from(pad.buttons, (b) => b.value) },
          now,
        );
      }
    }
    for (const index of [...this.present]) {
      if (seen.has(index)) continue;
      this.present.delete(index);
      this.input({ kind: "gone", id: gamepadId(index) }, now);
    }
    if (now - this.lastTick >= TICK_MS) {
      this.lastTick = now;
      this.input({ kind: "tick" }, now);
    }
  }

  private lostFor = "";

  private appear(pad: PadLike, now: number): void {
    this.present.add(pad.index);
    if (!this.names.has(pad.index)) {
      const base = padName(pad.id);
      this.bases.set(pad.index, base);
      const taken = [...this.names.values()].filter((n) => n === base || n.startsWith(`${base} `)).length;
      this.names.set(pad.index, taken === 0 ? base : `${base} ${taken + 1}`);
    }
    const mapping = readMapping(this.env.storage, padName(pad.id));
    this.mappings.set(pad.index, mapping);
    this.input({ kind: "seen", id: gamepadId(pad.index) }, now);
    this.input({ kind: "set_mapping", id: gamepadId(pad.index), mapping }, now);
  }

  private nameOf(id: DeviceId): string {
    return id === "keyboard" ? "Keyboard" : (this.names.get(id.gamepad) ?? "Gamepad");
  }

  /** "Xbox Wireless Controller disarms in 1 minute", once when the last minute begins. */
  private warnLastMinute(): void {
    for (const view of this.view) {
      const key = deviceKey(view.id);
      if (view.armed && view.disarms_in !== null && view.disarms_in <= LAST_MINUTE) {
        if (!this.warned.has(key)) {
          this.warned.add(key);
          this.announcement = `${this.nameOf(view.id)} disarms in 1 minute`;
        }
      } else {
        this.warned.delete(key);
      }
    }
  }

  private changed(): void {
    const now = JSON.stringify([this.view, this.lost, this.announcement, this.padFocused, [...this.names]]);
    if (now === this.shown) return;
    this.shown = now;
    this.env.onChange();
  }
}
