// The jog devices of the Jog tab (`specs/3q0n` slice 5, UX notes section 9): one reader per tab that
// polls the gamepads once a frame, passes keys, focus, blur and the machine's facts to the
// session's arm machine, and hands its pad presses and releases to the pad. Armed state lives in
// the session, never in storage (S5-C13).
import { useCallback, useEffect, useReducer, useRef, useState } from "react";

import { type DeviceRow, DeviceDriver, type PadLike } from "@/lib/jogDeviceDriver";
import { type DeviceId, type JogOut, type MachineFact, type Mapping, type WirePadKey, factOf } from "@/lib/jogDevices";

/** What the pad listens to. */
export type DeviceListener = (outs: JogOut[]) => void;

export interface JogDevices {
  rows: DeviceRow[];
  supportsGamepads: boolean;
  anyArmed: boolean;
  /** Whether the keyboard is armed: the pad's arrow keys then jog instead of moving the focus. */
  keyboardArmed: boolean;
  /** The failure line of a lost device. */
  lost: string | null;
  /** The polite announcement of the last disarm. */
  announcement: string;
  arm: (id: DeviceId) => void;
  disarm: (id: DeviceId) => void;
  setMapping: (index: number, mapping: Mapping) => void;
  /** A key of the pad went down or up. */
  key: (key: WirePadKey, down: boolean) => void;
  /** The focus is on a pad cell or left them. */
  padFocus: (focused: boolean) => void;
  /** Disarms everything for `fact` (Stop). */
  fact: (fact: MachineFact) => void;
  paneBlur: () => void;
  subscribe: (listener: DeviceListener) => () => void;
}

interface Options {
  /** One input to the session's machine; its answer as JSON. */
  send: (input: string, nowMs: number) => string;
  /** `Stop` of the tab: the footer button. */
  stateName: string | null;
  linkLost: boolean;
  /** Arming is refused: no connection, a job, Alarm, not the desktop app. */
  blocked: boolean;
  /** The next step of the strip, asked for by a gamepad's step button. */
  onStepNext: () => void;
}

/** What the driver calls: the latest callbacks of the render, and the pad's listeners. */
class Bridge {
  send: Options["send"];
  onStepNext: () => void;
  readonly listeners = new Set<DeviceListener>();

  constructor(send: Options["send"], onStepNext: () => void) {
    this.send = send;
    this.onStepNext = onStepNext;
  }

  update(send: Options["send"], onStepNext: () => void): void {
    this.send = send;
    this.onStepNext = onStepNext;
  }
}

function browserPads(): (() => ArrayLike<PadLike | null>) | null {
  if (typeof navigator === "undefined" || typeof navigator.getGamepads !== "function") return null;
  return () => navigator.getGamepads() as unknown as ArrayLike<PadLike | null>;
}

function localStore(): Pick<Storage, "getItem" | "setItem"> | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

export function useJogDevices({ send, stateName, linkLost, blocked, onStepNext }: Options): JogDevices {
  const [, repaint] = useReducer((n: number) => n + 1, 0);
  // What the driver calls outlives a render: the latest callbacks are kept on one object.
  const [bridge] = useState(() => new Bridge(send, onStepNext));
  useEffect(() => bridge.update(send, onStepNext));
  const [driver] = useState(
    () =>
      new DeviceDriver({
        send: (input, now) => bridge.send(input, now),
        pads: browserPads(),
        storage: localStore(),
        clock: () => new Date(),
        onOuts: (outs) => {
          for (const out of outs) if (out.kind === "step_next") bridge.onStepNext();
          for (const listener of bridge.listeners) listener(outs);
        },
        onChange: () => repaint(),
      }),
  );
  // One frame at a time while the tab shows; a window that is not shown polls nothing.
  useEffect(() => {
    let frame = 0;
    const loop = (now: number) => {
      driver.poll(now);
      frame = requestAnimationFrame(loop);
    };
    frame = requestAnimationFrame(loop);
    const blur = () => driver.input({ kind: "window_blur" }, performance.now());
    const hidden = () => {
      if (document.hidden) blur();
    };
    window.addEventListener("blur", blur);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("blur", blur);
      document.removeEventListener("visibilitychange", hidden);
      // The tab going away disarms every device; the pad ends its own press.
      driver.input({ kind: "pane_blur" }, performance.now());
    };
  }, [driver]);
  useEffect(() => {
    driver.input({ kind: "blocked", blocked }, performance.now());
  }, [driver, blocked]);
  const before = useRef<string | null>(null);
  useEffect(() => {
    const fact = factOf(before.current, stateName, linkLost);
    before.current = stateName;
    if (fact !== null) driver.input({ kind: "machine", fact }, performance.now());
  }, [driver, stateName, linkLost]);

  const arm = useCallback((id: DeviceId) => void driver.input({ kind: "arm", id }, performance.now()), [driver]);
  const disarm = useCallback((id: DeviceId) => void driver.input({ kind: "disarm", id }, performance.now()), [driver]);
  const setMapping = useCallback((index: number, mapping: Mapping) => driver.setMapping(index, mapping, performance.now()), [driver]);
  const key = useCallback((k: WirePadKey, down: boolean) => void driver.input({ kind: "key", key: k, down }, performance.now()), [driver]);
  const padFocus = useCallback((focused: boolean) => driver.focus(focused, performance.now()), [driver]);
  const fact = useCallback((f: MachineFact) => void driver.input({ kind: "machine", fact: f }, performance.now()), [driver]);
  const paneBlur = useCallback(() => void driver.input({ kind: "pane_blur" }, performance.now()), [driver]);
  const subscribe = useCallback((listener: DeviceListener) => {
    bridge.listeners.add(listener);
    return () => void bridge.listeners.delete(listener);
  }, [bridge]);
  return {
    rows: driver.rows(),
    supportsGamepads: driver.supportsGamepads,
    anyArmed: driver.anyArmed,
    keyboardArmed: driver.view.some((v) => v.id === "keyboard" && v.armed),
    lost: driver.lost,
    announcement: driver.announcement,
    arm,
    disarm,
    setMapping,
    key,
    padFocus,
    fact,
    paneBlur,
    subscribe,
  };
}
