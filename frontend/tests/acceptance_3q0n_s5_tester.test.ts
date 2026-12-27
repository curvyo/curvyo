// Tester's acceptance tests of slice 5 (`specs/3q0n-machine-setup-and-jog` S5-C2 to S5-C14): injected
// keyboard and gamepad events against the real wasm session, with an injected clock. Written from the
// spec and ADR w7dv; the harness mirrors the page's reader (`DeviceDriver`).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { type DriverEnv, type PadLike, DeviceDriver } from "../src/lib/jogDeviceDriver.ts";
import { type DeviceId, type Input, type JogOut, type MachineFact } from "../src/lib/jogDevices.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const WASM = path.join(SRC, "wasm-bindings", "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

interface Wasm {
  machine_devices_json: (input: string, nowMs: number) => string;
}

async function session(): Promise<Wasm> {
  const bindings = (await import(path.join(SRC, "wasm-bindings", "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    WasmSession: new (peer: bigint) => Wasm;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  return new bindings.WasmSession(7n);
}

const NAME = "Test Pad (STANDARD GAMEPAD)";
const GP: DeviceId = { gamepad: 0 };

function mk(index: number, axes: number[] = [0, 0, 0, 0], down: number[] = []): PadLike {
  return { index, id: NAME, connected: true, axes, buttons: Array.from({ length: 17 }, (_, i) => ({ value: down.includes(i) ? 1 : 0 })) };
}

interface Rig {
  d: DeviceDriver;
  outs: JogOut[];
  pads: (PadLike | null)[];
  now: number;
  frame: (advance?: number) => void;
  send: (i: Input) => void;
  releases: () => number;
  presses: () => number;
  clear: () => void;
}

async function rig(): Promise<Rig> {
  const wasm = await session();
  const outs: JogOut[] = [];
  const r: Rig = {
    outs,
    pads: [],
    now: 1000,
    d: undefined as unknown as DeviceDriver,
    frame(advance = 16) {
      r.now += advance;
      r.d.poll(r.now);
    },
    send: (i) => void r.d.input(i, r.now),
    releases: () => outs.filter((o) => o.kind === "release").length,
    presses: () => outs.filter((o) => o.kind === "press").length,
    clear: () => void (outs.length = 0),
  };
  const env: DriverEnv = {
    send: (input, now) => wasm.machine_devices_json(input, now),
    pads: () => r.pads,
    storage: null,
    clock: () => new Date(2026, 11, 14, 14, 21, 30),
    onOuts: (o) => outs.push(...o),
    onChange: () => undefined,
  };
  r.d = new DeviceDriver(env);
  return r;
}

/** Keyboard armed with the pad focused, gamepad 0 seen and armed at neutral. */
async function both(): Promise<Rig> {
  const r = await rig();
  r.pads[0] = mk(0);
  r.frame();
  r.d.focus(true, r.now);
  r.send({ kind: "arm", id: "keyboard" });
  r.send({ kind: "arm", id: GP });
  r.frame();
  r.frame();
  return r;
}

const FACTS: MachineFact[] = ["stop", "job_started", "hold", "alarm", "lost", "machine_changed"];
const CAUSES: Input[] = [
  { kind: "window_blur" },
  { kind: "pane_blur" },
  ...FACTS.map((fact) => ({ kind: "machine", fact }) as Input),
];

test("S5-C2/C9: after every disarm cause a pressed key or deflected stick sends nothing, and nothing re-arms", skipWasm, async () => {
  for (const cause of CAUSES) {
    const r = await both();
    r.send({ kind: "key", key: "up", down: true });
    assert.equal(r.presses(), 1, "armed jog starts");
    r.send(cause);
    assert.equal(r.releases(), 1, `one release for ${JSON.stringify(cause)}`);
    assert.equal(r.d.anyArmed, false);
    r.clear();
    r.send({ kind: "key", key: "up", down: false });
    r.send({ kind: "key", key: "left", down: true });
    r.send({ kind: "key", key: "left", down: false });
    r.pads[0] = mk(0, [1, 0, 0, 0], [7, 12]);
    for (let i = 0; i < 20; i++) r.frame();
    r.pads[0] = mk(0);
    for (let i = 0; i < 20; i++) r.frame();
    r.pads[0] = mk(0, [0, 1, 0, 1]);
    for (let i = 0; i < 20; i++) r.frame();
    assert.deepEqual(r.outs, [], JSON.stringify(cause));
    assert.equal(r.d.anyArmed, false);
  }
});

test("S5-C2: a disarmed pad that reconnects does not arm itself", skipWasm, async () => {
  const r = await both();
  r.pads[0] = null;
  r.frame();
  r.pads[0] = mk(0, [1, 0, 0, 0]);
  for (let i = 0; i < 10; i++) r.frame();
  assert.equal(r.d.view.find((v) => v.id !== "keyboard")?.armed, false);
  assert.deepEqual(r.outs, []);
});

test("S5-C3: a key already down when the keyboard is armed moves nothing until released", skipWasm, async () => {
  const r = await rig();
  r.d.focus(true, r.now);
  r.send({ kind: "key", key: "right", down: true });
  r.send({ kind: "arm", id: "keyboard" });
  assert.deepEqual(r.outs, []);
  assert.equal(r.d.rows()[0]?.line, "Armed · release the keys first");
  r.send({ kind: "key", key: "right", down: true });
  assert.deepEqual(r.outs, []);
  r.send({ kind: "key", key: "right", down: false });
  assert.deepEqual(r.outs, []);
  r.send({ kind: "key", key: "right", down: true });
  assert.equal(r.presses(), 1);
});

test("S5-C3: a stick already deflected and a trigger already down at arming move nothing, even when the stick swings through the other side", skipWasm, async () => {
  const r = await rig();
  r.pads[0] = mk(0, [0, -1, 0, 0], [7]);
  r.frame();
  r.send({ kind: "arm", id: GP });
  for (let i = 0; i < 10; i++) r.frame();
  r.pads[0] = mk(0, [-1, 0, 0, 0], [7]);
  for (let i = 0; i < 10; i++) r.frame();
  assert.deepEqual(r.outs, []);
});

test("S5-C10: 9:59 armed, 10:00 disarmed with one release; activity restarts the count; a held stick is activity", skipWasm, async () => {
  const r = await both();
  // Both devices armed at ~1032; pad stays quiet. 9:59 later still armed.
  r.frame(598_000);
  assert.deepEqual(r.d.view.map((v) => v.armed), [true, true], "9:58 armed");
  r.frame(1000);
  assert.deepEqual(r.d.view.map((v) => v.armed), [true, true], "9:59 armed");
  r.frame(1000);
  assert.deepEqual(r.d.view.map((v) => v.armed), [false, false], "10:00 disarmed");
  assert.deepEqual(r.outs, []);
  // Activity at 9 minutes restarts only that device's count.
  const q = await both();
  q.frame(540_000);
  q.pads[0] = mk(0, [1, 0, 0, 0]);
  q.frame();
  q.pads[0] = mk(0);
  q.frame();
  q.frame(59_000);
  assert.deepEqual(q.d.view.map((v) => v.armed), [true, true]);
  q.frame(2000);
  assert.deepEqual(q.d.view.map((v) => v.armed), [false, true], "keyboard idled out, pad restarted");
  // A stick held for 15 minutes never idles out, and the jog is released once at the end.
  const h = await both();
  h.pads[0] = mk(0, [1, 0, 0, 0]);
  for (let s = 0; s < 900; s++) h.frame(1000);
  assert.equal(h.d.view[1]?.armed, true, "held stick is activity");
  assert.equal(h.presses(), 1);
  assert.equal(h.releases(), 0);
});

test("S5-C10: a key held without repeats for ten minutes ends with one release when the keyboard idles out", skipWasm, async () => {
  const r = await both();
  r.send({ kind: "key", key: "up", down: true });
  r.frame(601_000);
  assert.equal(r.d.view[0]?.armed, false);
  assert.equal(r.releases(), 1);
  assert.equal(r.presses(), 1);
});

test("S5-C8: a held jog of a vanished pad ends with exactly one release, the keyboard stays armed and the pad is not armed on return", skipWasm, async () => {
  const r = await both();
  r.pads[0] = mk(0, [1, 0, 0, 0]);
  r.frame();
  r.pads[0] = null;
  r.frame();
  r.frame();
  assert.equal(r.releases(), 1);
  assert.equal(r.d.view[0]?.armed, true);
  assert.equal(r.d.view[1]?.armed, false);
  r.clear();
  r.send({ kind: "key", key: "down", down: true });
  assert.equal(r.presses(), 1, "keyboard still jogs");
  r.send({ kind: "key", key: "down", down: false });
  assert.equal(r.releases(), 1);
});

test("S5-C4: a second device pressing while one holds changes nothing, and does not take over on release", skipWasm, async () => {
  const r = await both();
  r.send({ kind: "key", key: "up", down: true });
  r.pads[0] = mk(0, [1, 0, 0, 0]);
  for (let i = 0; i < 10; i++) r.frame();
  assert.deepEqual(r.outs, [{ kind: "press", key: "up" }]);
  r.send({ kind: "key", key: "up", down: false });
  for (let i = 0; i < 10; i++) r.frame();
  assert.deepEqual(r.outs.map((o) => o.kind), ["press", "release"], "pad deflection that began during the hold does not start by itself");
  r.pads[0] = mk(0);
  r.frame();
  r.pads[0] = mk(0, [1, 0, 0, 0]);
  r.frame();
  assert.equal(r.presses(), 2);
});

test("S5-C4: a diagonal stick wobbling around 45 degrees picks one axis and does not flip-flop", skipWasm, async () => {
  const r = await both();
  const wobble = [0.7, 0.72, 0.69, 0.71, 0.7, 0.73, 0.68, 0.72, 0.7, 0.71];
  r.pads[0] = mk(0, [0.7, 0.7, 0, 0]);
  r.frame();
  for (let i = 0; i < 100; i++) {
    r.pads[0] = mk(0, [wobble[i % 10]!, wobble[(i * 3 + 1) % 10]!, 0, 0]);
    r.frame();
  }
  assert.equal(r.presses(), 1, "one axis for the whole wobble");
  assert.equal(r.releases(), 0);
  r.pads[0] = mk(0);
  r.frame();
  assert.equal(r.releases(), 1);
});

test("S5-C4: noise and deadzone edges never start a jog", skipWasm, async () => {
  const r = await both();
  for (const v of [0.01, 0.05, 0.1, 0.119, -0.119, 0.0001]) {
    r.pads[0] = mk(0, [v, -v, v, -v], []);
    r.frame();
  }
  r.pads[0] = mk(0, [Number.NaN, Number.POSITIVE_INFINITY, 0, 0]);
  r.frame();
  r.pads[0] = mk(0, [0, 0, 0, 0], [8, 9, 16]);
  r.frame();
  assert.deepEqual(r.outs, []);
});

test("S5-C6/S5-C7: a lost key-up (window blur with a key down) ends the jog once; the late key-up and a stale key do nothing", skipWasm, async () => {
  const r = await both();
  r.send({ kind: "key", key: "left", down: true });
  r.send({ kind: "window_blur" });
  assert.deepEqual(r.outs.map((o) => o.kind), ["press", "release"]);
  r.send({ kind: "key", key: "left", down: false });
  assert.equal(r.releases(), 1);
  // come back, arm again: the old key is gone, a new press jogs
  r.d.focus(true, r.now);
  r.send({ kind: "arm", id: "keyboard" });
  r.send({ kind: "key", key: "left", down: true });
  assert.equal(r.presses(), 2, "one press before the blur, one after re-arming and a fresh key down");
});

test("S5-C5/S5-C6: key auto-repeat is not sent, and with two keys down releasing the other keeps one jog at a time", skipWasm, async () => {
  const pad = source("components/machinePane/JogPad.tsx");
  assert.match(pad, /!event\.repeat/);
  const r = await both();
  r.send({ kind: "key", key: "up", down: true });
  r.send({ kind: "key", key: "right", down: true });
  r.send({ kind: "key", key: "right", down: false });
  r.send({ kind: "key", key: "up", down: false });
  assert.equal(r.presses() - r.releases(), 0, "balanced");
  assert.equal(r.d.view[0]?.armed, true);
  const kinds = r.outs.map((o) => o.kind);
  for (let i = 1; i < kinds.length; i++) assert.notEqual(kinds[i], kinds[i - 1], `strictly alternating: ${kinds.join(",")}`);
});

test("S5-C5 (d): the keys are taken on the pad group only, with no window-level key listener, and the group has no text field", () => {
  const files = ["hooks/useJogDevices.ts", "lib/jogDeviceDriver.ts", "lib/jogDevices.ts"].map(source).join("\n");
  assert.doesNotMatch(files, /addEventListener\(\s*["']key(down|up)["']/, "no global key listener");
  const pad = source("components/machinePane/JogPad.tsx");
  const group = pad.slice(pad.indexOf('aria-label="Jog pad"'));
  assert.doesNotMatch(group.slice(0, group.indexOf("function isDeviceKey")), /<input|<textarea|<select|contentEditable/i);
  assert.match(source("hooks/useJogDevices.ts"), /addEventListener\("blur"/);
  assert.match(source("hooks/useJogDevices.ts"), /document\.hidden[\s\S]*visibilitychange/);
});

test("S5-C6 (g) modifier held at key-up: releasing an arrow with Shift/Ctrl/Alt/Meta still held must end the jog", () => {
  // The pad group's onKeyUp turns the event into a wire key with `wireKeyOf`, which returns null when a
  // modifier is down; a key-up with a modifier would then never reach the machine and the jog (and its
  // keep-alives) would run on. The key-up handler may not filter by modifier.
  const pad = source("components/machinePane/JogPad.tsx");
  const at = pad.indexOf("onKeyUp={(event) => {");
  assert.ok(at > 0, "group key-up handler found");
  const handler = pad.slice(at, pad.indexOf("}}", at));
  assert.doesNotMatch(handler, /wireKeyOf\(event\.nativeEvent\)/, "key-up uses the modifier-filtering wireKeyOf");
});

test("S5-C12: a blocked window (no connection, a job, Alarm, member) refuses Arm for every device", skipWasm, async () => {
  const r = await rig();
  r.pads[0] = mk(0);
  r.frame();
  r.send({ kind: "blocked", blocked: true });
  r.send({ kind: "arm", id: "keyboard" });
  r.send({ kind: "arm", id: GP });
  assert.equal(r.d.anyArmed, false);
  r.d.focus(true, r.now);
  r.send({ kind: "key", key: "up", down: true });
  r.pads[0] = mk(0, [1, 0, 0, 0]);
  r.frame();
  assert.deepEqual(r.outs, []);
  const tab = source("components/machinePane/MachinePane.tsx");
  assert.match(tab, /stripTabs\(setup !== null, jog !== null/);
});
