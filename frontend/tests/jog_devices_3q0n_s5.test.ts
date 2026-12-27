// `specs/3q0n-machine-setup-and-jog` slice 5: keyboard and gamepad at the Jog tab (S5-C1 to S5-C14).
// The arm rules are Rust's (`curvyo-connector-core` `jog_devices`, tested there); here the real
// session's machine (needs `npm run build:wasm`) is driven through the page's reader with injected
// gamepad snapshots, key events and clock, so what the maker sees follows the rules. The Gamepad API
// itself is not verified on a real device or in the desktop web view (technical debt).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { type DriverEnv, type PadLike, DeviceDriver } from "../src/lib/jogDeviceDriver.ts";
import {
  type JogOut,
  causeWords,
  countdown,
  deadzoneOf,
  disarmAnnouncement,
  factOf,
  lostLine,
  mappingSummary,
  padKeyOf,
  padName,
  readMapping,
  stateLine,
  wireKeyOf,
  wireKeyUpOf,
  writeMapping,
} from "../src/lib/jogDevices.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");
const WASM = path.join(SRC, "wasm-bindings", "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };

interface Wasm {
  machine_devices_json: (input: string, nowMs: number) => string;
}

async function session(): Promise<Wasm> {
  const bindings = (await import(path.join(SRC, "wasm-bindings", "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    WasmSession: new (peer: bigint) => Wasm;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  return new bindings.WasmSession(5n);
}

const ID = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)";

function pad(index: number, state: { axes?: number[]; down?: number[]; connected?: boolean } = {}, id = ID): PadLike {
  const buttons = Array.from({ length: 17 }, (_, i) => ({ value: state.down?.includes(i) ? 1 : 0 }));
  return { index, id, connected: state.connected ?? true, axes: state.axes ?? [0, 0, 0, 0], buttons };
}

interface Rig {
  driver: DeviceDriver;
  outs: JogOut[];
  pads: (PadLike | null)[];
  storage: Map<string, string>;
  now: number;
  frame: (advance?: number) => void;
  /** Frames after which the pad `index` is shown with `state`. */
  show: (index: number, state?: Parameters<typeof pad>[1]) => void;
}

async function rig(options: { gamepads?: boolean } = {}): Promise<Rig> {
  const wasm = await session();
  const outs: JogOut[] = [];
  const storage = new Map<string, string>();
  const r: Rig = {
    outs,
    pads: [],
    storage,
    now: 1000,
    driver: undefined as unknown as DeviceDriver,
    frame(advance = 16) {
      r.now += advance;
      r.driver.poll(r.now);
    },
    show(index, state) {
      r.pads[index] = pad(index, state);
    },
  };
  const env: DriverEnv = {
    send: (input, now) => wasm.machine_devices_json(input, now),
    pads: options.gamepads === false ? null : () => r.pads,
    storage: { getItem: (k) => storage.get(k) ?? null, setItem: (k, v) => void storage.set(k, v) },
    clock: () => new Date(2026, 11, 14, 14, 21, 30),
    onOuts: (o) => outs.push(...o),
    onChange: () => undefined,
  };
  r.driver = new DeviceDriver(env);
  return r;
}

const GP = { gamepad: 0 };
const kinds = (outs: JogOut[]) => outs.map((o) => o.kind);

// ---- the words, with no session ----------------------------------------------------------------

test("S5-C1: the state line words of each device state (UX 9.2)", () => {
  const view = (extra: object) => ({ id: "keyboard" as const, present: true, armed: false, waiting: false, disarms_in: null, cause: null, ...extra });
  const pads = (extra: object) => view({ id: { gamepad: 0 }, ...extra });
  assert.equal(stateLine(view({}), false), "");
  assert.equal(stateLine(pads({}), false), "connected");
  assert.equal(stateLine(pads({ present: false }), false), "not found");
  assert.equal(stateLine(view({ armed: true, waiting: true }), true), "Armed · release the keys first");
  assert.equal(stateLine(pads({ armed: true, waiting: true }), false), "Armed · release the stick first");
  assert.equal(stateLine(view({ armed: true }), true), "Armed · pad focused");
  assert.equal(stateLine(view({ armed: true }), false), "Armed · pad not focused");
  assert.equal(stateLine(pads({ armed: true }), false), "Armed");
  assert.equal(stateLine(pads({ armed: true, disarms_in: 48 }), false), "Armed · disarms in 0:48");
  assert.equal(stateLine(pads({ cause: "stop" }), false), "Disarmed: Stop");
  assert.equal(countdown(60), "1:00");
  assert.equal(padName(ID), "Xbox Wireless Controller");
  assert.equal(padName(""), "Gamepad");
});

test("S5-C7 to S5-C10: every disarm cause has its words, and the announcement names the devices", () => {
  assert.equal(causeWords("window_blur"), "Disarmed: the window lost focus");
  assert.equal(causeWords("pane_blur"), "Disarmed: the pane lost focus");
  assert.equal(causeWords("job_started"), "Disarmed: a job started");
  assert.equal(causeWords("hold"), "Disarmed: Hold");
  assert.equal(causeWords("alarm"), "Disarmed: Alarm");
  assert.equal(causeWords("lost"), "Disarmed: connection lost");
  assert.equal(causeWords("machine_changed"), "Disarmed: other machine");
  assert.equal(causeWords("idle"), "Disarmed after 10 minutes without jog");
  assert.equal(disarmAnnouncement(["Keyboard", "Xbox Wireless Controller"], "stop"), "Keyboard and Xbox Wireless Controller disarmed: Stop");
});

test("S5-C8: the failure line of a lost device names it and the minute", () => {
  assert.equal(lostLine("Xbox Wireless Controller", new Date(2026, 11, 14, 14, 21, 5)), "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed.");
});

test("S5-C9: a status change tells the machine a job started, Hold, Alarm or a lost link", () => {
  assert.equal(factOf("Idle", "Running", false), "job_started");
  assert.equal(factOf("Idle", "Receiving", false), "job_started");
  assert.equal(factOf("Running", "Paused", false), "hold");
  assert.equal(factOf("Idle", "Alarm", false), "alarm");
  assert.equal(factOf("Idle", "Idle", false), null);
  assert.equal(factOf("Idle", "Jogging", false), null, "a jog is no cause");
  assert.equal(factOf("Idle", "Idle", true), "lost");
});

test("S5-C5: the keyboard keys are the arrows and Page Up and Down, and a modifier does nothing", () => {
  const plain = { ctrlKey: false, altKey: false, metaKey: false, shiftKey: false };
  assert.deepEqual(wireKeyOf({ key: "ArrowUp", ...plain }), { key: "up", rapid: false });
  assert.deepEqual(wireKeyOf({ key: "PageUp", ...plain }), { key: "z_plus", rapid: false });
  assert.deepEqual(wireKeyOf({ key: "PageDown", ...plain }), { key: "z_minus", rapid: false });
  assert.equal(wireKeyOf({ key: "a", ...plain }), null, "typing never jogs");
  assert.equal(wireKeyOf({ key: " ", ...plain }), null);
  for (const m of ["altKey", "metaKey", "shiftKey"]) assert.equal(wireKeyOf({ key: "ArrowLeft", ...plain, [m]: true }), null, m);
  for (const m of ["altKey", "metaKey", "shiftKey"]) assert.equal(wireKeyOf({ key: "ArrowLeft", ...plain, ctrlKey: true, [m]: true }), null, `Ctrl+${m}`);
  assert.equal(padKeyOf("z_minus"), "zminus");
  const pad = source("components/machinePane/JogPad.tsx");
  assert.match(pad, /devices\.keyboardArmed && isDeviceKey\(event\.key\)\) return;/, "an armed keyboard moves no focus");
  assert.match(pad, /!event\.repeat/, "key repeat is ignored");
  assert.match(pad, /onFocus=\{\(\) => devices\.padFocus\(true\)\}/);
  // The keys are taken on the pad's group only: a field, the strip and the points list are outside it.
  for (const file of ["StepBlock", "PointsSection", "DevicesSection"]) assert.doesNotMatch(source(`components/machinePane/${file}.tsx`), /wireKeyOf|devices\.key\(/, file);
});

test("S5-C13: the mapping is kept per device name on this computer, never in the project", () => {
  const store = new Map<string, string>();
  const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) };
  assert.deepEqual(readMapping(storage, "Pad"), { xy: "left_stick", z: "triggers", deadzone: 0.12, step: "a" });
  writeMapping(storage, "Pad", { xy: "d_pad", z: "right_stick", deadzone: 0.2, step: "y" });
  writeMapping(storage, "Other", { xy: "left_stick", z: "triggers", deadzone: 0.3, step: "b" });
  assert.deepEqual([...store.keys()], ["curvyo.jog-devices"]);
  assert.deepEqual(readMapping(storage, "Pad"), { xy: "d_pad", z: "right_stick", deadzone: 0.2, step: "y" });
  assert.equal(readMapping(storage, "Other").deadzone, 0.3);
  store.set("curvyo.jog-devices", '{"Pad":{"deadzone":9}}');
  assert.equal(readMapping(storage, "Pad").deadzone, 0.5, "held to its range");
  store.set("curvyo.jog-devices", "not json");
  assert.equal(readMapping(storage, "Pad").deadzone, 0.12);
  assert.equal(readMapping(null, "Pad").xy, "left_stick");
  assert.equal(mappingSummary(readMapping(null, "Pad"), true), "deadzone 12 % · left stick X Y · triggers Z");
  assert.equal(mappingSummary(readMapping(null, "Pad"), false), "deadzone 12 % · left stick X Y");
  assert.equal(deadzoneOf("12"), 0.12);
  assert.equal(deadzoneOf("4"), null, "below 5 %");
  assert.equal(deadzoneOf("51"), null, "above 50 %");
  assert.equal(deadzoneOf(""), null);
  // Armed state is never stored.
  assert.doesNotMatch(source("hooks/useJogDevices.ts") + source("lib/jogDeviceDriver.ts"), /setItem\([^)]*arm/i);
  assert.doesNotMatch(source("lib/jogDevices.ts"), /format_version/);
});

test("S5-C1, S5-C12: the Devices group lives in the Jog tab only, so a member has none", () => {
  assert.match(source("components/machinePane/JogTab.tsx"), /<DevicesSection/);
  assert.equal(source("components/machinePane/MachinePane.tsx").includes("<DevicesSection"), false);
  assert.match(source("components/machinePane/MachinePane.tsx"), /stripTabs\(setup !== null, jog !== null/, "a member has no Jog tab");
  const section = source("components/machinePane/DevicesSection.tsx");
  assert.match(section, /No gamepad support in this window/);
  assert.match(section, /"Not found"/, "a device not found has its Arm greyed with the cause");
  assert.match(section, /aria-labelledby=\{`\$\{id\}-word \$\{id\}-name`\}/, "named by word + device name (D18)");
  assert.match(section, /aria-pressed=\{armed\}/);
  assert.doesNotMatch(section, /\bhints?\b/i, "no hint labels");
});

test("S5-C14: the armed look is the Move section's outline and the footer's Armed segment while any device is armed", () => {
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /devices\.anyArmed \? "border-\[var\(--armed-accent\)\]" : "border-transparent"/);
  assert.match(tab, /rounded-\[6px\] border-2 p-1\.5/, "the border and padding are always there, so nothing moves");
  assert.match(tab, /data-armed-footer/);
  assert.match(tab, /devices\.fact\("stop"\)/, "Stop disarms every device");
  assert.match(tab, /devices\.paneBlur\(\)/);
});

// ---- the reader with the real machine -------------------------------------------------------------

test("S5-C1: the keyboard row is first, a gamepad seen gets its own row, and one that left reads not found", skipWasm, async () => {
  const r = await rig();
  r.frame();
  assert.deepEqual(r.driver.rows().map((x) => x.name), ["Keyboard"]);
  r.show(0);
  r.show(1, {});
  r.pads[1] = pad(1, {}, "Xbox Wireless Controller (other)");
  r.frame();
  assert.deepEqual(r.driver.rows().map((x) => x.name), ["Keyboard", "Xbox Wireless Controller", "Xbox Wireless Controller 2"]);
  assert.equal(r.driver.rows()[1]?.line, "connected");
  r.pads[0] = null;
  r.frame();
  const gone = r.driver.rows()[1];
  assert.equal(gone?.line, "not found");
  assert.equal(gone?.view.present, false);
  r.driver.input({ kind: "arm", id: GP }, r.now);
  assert.equal(r.driver.rows()[1]?.view.armed, false, "a device not found cannot be armed");
});

test("S5-C1: without navigator.getGamepads the Devices row says so and only the keyboard is listed", skipWasm, async () => {
  const r = await rig({ gamepads: false });
  r.frame();
  assert.equal(r.driver.supportsGamepads, false);
  assert.deepEqual(r.driver.rows().map((x) => x.name), ["Keyboard"]);
  assert.match(source("hooks/useJogDevices.ts"), /typeof navigator\.getGamepads !== "function"\) return null/);
});

test("S5-C2, S5-C3: nothing moves while disarmed, and a stick held at arming moves after it returned to centre", skipWasm, async () => {
  const r = await rig();
  r.show(0, { axes: [1, 0, 0, 0], down: [12, 7] });
  for (let i = 0; i < 30; i++) r.frame();
  assert.deepEqual(r.outs, [], "no stick, button or axis of a disarmed device sends anything");
  r.driver.input({ kind: "arm", id: GP }, r.now);
  for (let i = 0; i < 30; i++) r.frame();
  assert.deepEqual(r.outs, [], "arming moves nothing, a deflection held at arming too");
  assert.equal(r.driver.rows()[1]?.line, "Armed · release the stick first");
  r.show(0, { axes: [0, 0, 0, 0] });
  r.frame();
  assert.equal(r.driver.rows()[1]?.line, "Armed");
  r.show(0, { axes: [0.9, 0.1, 0, 0] });
  r.frame();
  assert.deepEqual(r.outs, [{ kind: "press", key: "right" }]);
});

test("S5-C3: arming the gamepad does not arm the keyboard, and disarming one leaves the other", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  assert.deepEqual(r.driver.view.map((v) => v.armed), [false, true]);
  r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
  r.driver.input({ kind: "disarm", id: GP }, r.now);
  assert.deepEqual(r.driver.view.map((v) => v.armed), [true, false]);
  assert.equal(r.driver.anyArmed, true);
});

test("S5-C4, S5-C6: the stick holds its dominant axis, the step button asks for the next step, Start and Back do nothing, and a release is one release", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.frame();
  r.show(0, { axes: [0.3, -0.8, 0, 0] });
  r.frame();
  r.frame();
  assert.deepEqual(r.outs, [{ kind: "press", key: "up" }]);
  r.show(0, { axes: [0, 0.05, 0, 0] });
  r.frame();
  r.frame();
  assert.deepEqual(kinds(r.outs), ["press", "release"], "back inside the deadzone is exactly one release");
  r.outs.length = 0;
  r.show(0, { down: [8, 9] });
  r.frame();
  assert.deepEqual(r.outs, [], "Start and Back never start, pause or stop a job");
  r.show(0, { down: [0] });
  r.frame();
  r.frame();
  assert.deepEqual(r.outs, [{ kind: "step_next" }], "one step per press");
});

test("S5-C4: the mapping chosen for a gamepad is the machine's, kept under its name, and the deadzone holds", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.frame();
  r.driver.setMapping(0, { xy: "d_pad", z: "right_stick", deadzone: 0.3, step: "b" }, r.now);
  assert.match(r.storage.get("curvyo.jog-devices") ?? "", /Xbox Wireless Controller/);
  r.show(0, { axes: [1, 0, 0, 0] });
  r.frame();
  assert.deepEqual(r.outs, [], "the left stick no longer jogs");
  r.show(0, { axes: [0, 0, 0, -0.2] });
  r.frame();
  assert.deepEqual(r.outs, [], "inside the chosen deadzone");
  r.show(0, { axes: [0, 0, 0, -0.5] });
  r.frame();
  assert.deepEqual(r.outs, [{ kind: "press", key: "z_plus" }]);
});

test("S5-C4: one held jog at a time over all devices; the second device waits until it is at centre once", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.pads[1] = pad(1, {}, "Other Pad (x)");
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.driver.input({ kind: "arm", id: { gamepad: 1 } }, r.now);
  r.frame();
  r.show(0, { axes: [1, 0, 0, 0] });
  r.frame();
  r.pads[1] = pad(1, { axes: [0, 1, 0, 0] }, "Other Pad (x)");
  r.frame();
  assert.deepEqual(r.outs, [{ kind: "press", key: "right" }]);
  r.show(0, { axes: [0, 0, 0, 0] });
  r.frame();
  r.frame();
  assert.deepEqual(kinds(r.outs), ["press", "release"], "the second device does not take over by itself");
});

test("S5-C5, S5-C6: the keyboard jogs only with the pad focused, and the key-up is one release", skipWasm, async () => {
  const r = await rig();
  r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
  r.driver.input({ kind: "key", key: "left", down: true }, r.now);
  r.driver.input({ kind: "key", key: "left", down: false }, r.now);
  assert.deepEqual(r.outs, [], "the pad is not focused");
  r.driver.focus(true, r.now);
  assert.equal(r.driver.rows()[0]?.line, "Armed · pad focused");
  r.driver.input({ kind: "key", key: "z_minus", down: true }, r.now);
  assert.deepEqual(r.outs, [{ kind: "press", key: "z_minus" }]);
  r.driver.input({ kind: "key", key: "z_minus", down: false }, r.now);
  assert.deepEqual(kinds(r.outs), ["press", "release"]);
  r.driver.focus(false, r.now);
  assert.equal(r.driver.rows()[0]?.line, "Armed · pad not focused");
});

test("S5-C7: a window or pane blur disarms every device, ends a held jog and says why", skipWasm, async () => {
  for (const [kind, words] of [
    ["window_blur", "Disarmed: the window lost focus"],
    ["pane_blur", "Disarmed: the pane lost focus"],
  ] as const) {
    const r = await rig();
    r.show(0);
    r.frame();
    r.driver.input({ kind: "arm", id: GP }, r.now);
    r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
    r.frame();
    r.show(0, { axes: [0, 1, 0, 0] });
    r.frame();
    r.driver.input({ kind }, r.now);
    assert.deepEqual(kinds(r.outs), ["press", "release"]);
    assert.deepEqual(r.driver.rows().map((x) => x.line), [words, words]);
    assert.equal(r.driver.anyArmed, false);
    assert.equal(r.driver.announcement, `Keyboard and Xbox Wireless Controller disarmed: ${words.replace("Disarmed: ", "")}`);
    r.frame();
    r.frame();
    assert.deepEqual(kinds(r.outs), ["press", "release"], "nothing re-arms by itself");
  }
});

test("S5-C8: a device that disappears is disarmed alone, its jog ends and the line names it", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
  r.frame();
  r.show(0, { axes: [1, 0, 0, 0] });
  r.frame();
  r.pads[0] = null;
  r.frame();
  assert.deepEqual(kinds(r.outs), ["press", "release"]);
  assert.equal(r.driver.lost, "Xbox Wireless Controller lost at 14:21. Jog stopped and disarmed.");
  assert.deepEqual(r.driver.view.map((v) => v.armed), [true, false], "the keyboard stays as it was");
  assert.equal(r.driver.rows()[1]?.line, "not found");
  // Arming the same device again clears the line.
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  assert.equal(r.driver.lost, null);
});

test("S5-C9: Stop, a job start, Hold, Alarm and a lost connection disarm every device", skipWasm, async () => {
  for (const [fact, words] of [
    ["stop", "Disarmed: Stop"],
    ["job_started", "Disarmed: a job started"],
    ["hold", "Disarmed: Hold"],
    ["alarm", "Disarmed: Alarm"],
    ["lost", "Disarmed: connection lost"],
    ["machine_changed", "Disarmed: other machine"],
  ] as const) {
    const r = await rig();
    r.show(0);
    r.frame();
    r.driver.input({ kind: "arm", id: GP }, r.now);
    r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
    r.frame();
    r.show(0, { axes: [0, -1, 0, 0] });
    r.frame();
    r.driver.input({ kind: "machine", fact }, r.now);
    assert.deepEqual(kinds(r.outs), ["press", "release"], fact);
    assert.deepEqual(r.driver.rows().map((x) => x.line), [words, words], fact);
  }
});

test("S5-C10: ten idle minutes disarm one device, the last minute counts down, input restarts only its own count", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
  r.frame();
  // The pad is used at minute 9 (out and back); the keyboard never.
  r.frame(539_900);
  r.show(0, { axes: [1, 0, 0, 0] });
  r.frame();
  r.show(0);
  r.frame();
  assert.deepEqual(r.driver.view.map((v) => v.armed), [true, true]);
  assert.equal(r.driver.rows()[0]?.line, "Armed · release the keys first".replace(/^.*$/, "Armed · pad not focused"), "no last-minute count yet");
  r.frame(2000);
  assert.match(r.driver.rows()[0]?.line ?? "", /^Armed · disarms in 0:5\d$/, "the keyboard is in its last minute");
  assert.equal(r.driver.rows()[1]?.line, "Armed", "the pad restarted its own count");
  assert.equal(r.driver.announcement, "Keyboard disarms in 1 minute");
  r.frame(60_000);
  assert.deepEqual(r.driver.view.map((v) => v.armed), [false, true]);
  assert.equal(r.driver.rows()[0]?.line, "Disarmed after 10 minutes without jog");
  r.frame(540_000);
  assert.deepEqual(r.driver.view.map((v) => v.armed), [false, false]);
  assert.equal(r.driver.announcement, "Xbox Wireless Controller disarmed after 10 minutes without jog");
});

test("S5-C11: arming is refused while the page says blocked, and a device armed after the block lifts jogs", skipWasm, async () => {
  const r = await rig();
  r.show(0);
  r.frame();
  r.driver.input({ kind: "blocked", blocked: true }, r.now);
  r.driver.input({ kind: "arm", id: GP }, r.now);
  r.driver.input({ kind: "arm", id: "keyboard" }, r.now);
  assert.equal(r.driver.anyArmed, false);
  r.driver.input({ kind: "blocked", blocked: false }, r.now);
  r.driver.input({ kind: "arm", id: GP }, r.now);
  assert.equal(r.driver.anyArmed, true);
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /blocked: armCause !== null/);
  assert.match(tab, /"Not available in the browser"/);
});

test("s5_c06: a key-up maps to its key whatever modifier is held", () => {
  assert.equal(wireKeyUpOf("ArrowUp"), "up");
  assert.equal(wireKeyUpOf("PageDown"), "z_minus");
  assert.equal(wireKeyUpOf("a"), null);
});

test("S5-C15, S5-C16: a Ctrl pointer press asks for the rapid request, a key or device press never does", () => {
  const pad = source("components/machinePane/JogPad.tsx");
  const tab = source("components/machinePane/JogTab.tsx");
  // The pointer press takes Ctrl at its start; the step and the hold both ask with that flag.
  assert.match(pad, /begin\(arrow, "pointer", event\.timeStamp, event\.pointerId, event\.ctrlKey\)/);
  assert.match(pad, /padRequest\(latest\.current\.corner, now\.arrow, DEFAULT_STEP\), now\.rapid\)/);
  // The Space, Enter and device paths ask the plain request.
  assert.match(pad, /request\(padRequest\(corner, arrow, DEFAULT_STEP\)\)/);
  assert.doesNotMatch(pad, /begin\(arrow, "space"[^)]*ctrl/i);
  // The tab forwards the flag to the one session call, which keeps every other check.
  assert.match(tab, /machines\.jogRequest\(profileId, base\.axis, values\.step, values\.speed, rapid\)/);
});

test("S5-C17: Ctrl on an arrow or Page key is rapid, decided at key-down; the key-up ends it with or without Ctrl", () => {
  const plain = { ctrlKey: false, altKey: false, metaKey: false, shiftKey: false };
  assert.deepEqual(wireKeyOf({ key: "ArrowUp", ...plain, ctrlKey: true }), { key: "up", rapid: true });
  assert.deepEqual(wireKeyOf({ key: "ArrowRight", ...plain, ctrlKey: true }), { key: "right", rapid: true });
  assert.deepEqual(wireKeyOf({ key: "PageUp", ...plain, ctrlKey: true }), { key: "z_plus", rapid: true });
  assert.deepEqual(wireKeyOf({ key: "PageDown", ...plain, ctrlKey: true }), { key: "z_minus", rapid: true });
  assert.equal(wireKeyOf({ key: "a", ...plain, ctrlKey: true }), null, "Ctrl+A never jogs");
  assert.equal(wireKeyOf({ key: "ArrowUp", ...plain, ctrlKey: true, shiftKey: true }), null);
  // The key-up has no modifier input at all, so Ctrl held or released at release time ends the jog the same.
  assert.equal(wireKeyUpOf("ArrowUp"), "up");
  assert.equal(wireKeyUpOf("PageUp"), "z_plus");
  const pad = source("components/machinePane/JogPad.tsx");
  assert.match(pad, /keyRapid\.current = down\.rapid;\s*devices\.key\(down\.key, true\);\s*keyRapid\.current = false;/);
  assert.match(pad, /begin\(padKeyOf\(out\.key\), "device", performance\.now\(\), null, keyRapid\.current\)/);
  assert.match(pad, /devices\.keyboardArmed && isDeviceKey\(event\.key\)\) event\.preventDefault\(\)/, "Ctrl+arrow is prevented like the plain arrow");
});
