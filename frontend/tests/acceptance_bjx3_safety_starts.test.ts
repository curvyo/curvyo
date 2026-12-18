// `specs/bjx3-safety-notices` slices 2 to 4 in the front end: which presses open the checklist
// (16 to 24), the footer and Continue variants (13.2, 13.3), the focus pulse memory (20, 23), the
// CNC and plotter rows of the Machines tab in their fixed order (26 to 29, 33, 34), and the wasm
// texts (25, 32, 35, 37; needs `npm run build:wasm`).

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { after, before, test } from "node:test";

import { type SafetyNotice, readNotices } from "../src/lib/safetyNotices.ts";
import { pulseAsks, startAsks } from "../src/lib/safetyStart.ts";

type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };
let server: Server;

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});

after(async () => {
  await server.close();
});

const SRC = path.resolve(import.meta.dirname, "..", "src");
const BINDINGS = path.join(SRC, "wasm-bindings");
const WASM = path.join(BINDINGS, "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };
const noop = () => undefined;
const source = (file: string) => readFileSync(path.join(SRC, file), "utf8");

const closing = ["The Stop in the app does not replace the emergency stop on the machine.", "You operate the machine at your own responsibility."];
const make = (family: string, heading: string, word: string): SafetyNotice => ({
  family,
  heading,
  version: 1,
  hazards: [{ word, text: "Mind it." }],
  closing,
});
const laser = make("laser", "Laser safety", "Beam");
const cnc = make("cnc", "CNC safety", "Spindle");
const plotter = make("cutter", "Plotter safety", "Blade");

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

test("16, 17, 19, 22, 26, 33: a Start asks, a Resume and a member's request do not", () => {
  for (const name of ["Start", "Start Box.gcode", "Confirm start"]) assert.equal(startAsks(name, "Owner"), true, name);
  assert.equal(startAsks("Start", undefined), true, "a maker without members");
  assert.equal(startAsks("Resume", "Owner"), false, "17: Resume after a Pause or a tool change");
  assert.equal(startAsks("Confirm resume", "Owner"), false);
  assert.equal(startAsks("Start", "Member"), false, "19: a member's request shows nothing");
});

test("20, 23: the pulse asks until the mode is confirmed; the memory dies with the mode", async () => {
  const { focusMode } = (await server.ssrLoadModule("/src/hooks/useFocusPoint.ts")) as {
    focusMode: { begin(): void; end(): void; confirmPulse(): void; pulseConfirmed(): boolean };
  };
  const pulse = { power: 1, ms: 10 } as never;
  assert.equal(pulseAsks(null, false), false, "profile pulse off: nothing");
  assert.equal(pulseAsks(pulse, false), true);
  assert.equal(pulseAsks(pulse, true), false);
  focusMode.end();
  focusMode.confirmPulse();
  assert.equal(focusMode.pulseConfirmed(), false, "nothing is remembered while the mode is off");
  focusMode.begin();
  assert.equal(focusMode.pulseConfirmed(), false, "a new mode asks");
  focusMode.confirmPulse();
  assert.equal(focusMode.pulseConfirmed(), true, "later pulses of this mode run");
  focusMode.end();
  assert.equal(focusMode.pulseConfirmed(), false, "leaving the mode forgets it");
  focusMode.begin();
  assert.equal(focusMode.pulseConfirmed(), false);
  focusMode.end();
});

test("16, 20, 24: the footer variant keeps the slice 1 order and names its action", async () => {
  const html = await render("/src/components/panel/SafetyChecklist.tsx", "SafetyChecklist", {
    notice: laser,
    action: "Confirm and pulse",
    footer: true,
    onCancel: noop,
    onConfirm: noop,
  });
  const order = ["Don&#x27;t show this again", ">Cancel<", "Confirm and pulse"].map((text) => html.indexOf(text));
  assert.ok(order.every((n) => n >= 0) && order[0] < order[1] && order[1] < order[2], `tick, Cancel, Confirm: ${order}`);
  assert.doesNotMatch(html, /Confirm and start/);
  assert.match(html, /overflow-y-auto/, "the hazard list scrolls inside on a short window (SU19)");
  assert.doesNotMatch(html, /role="status"|role="alert"|aria-live|title=/, "no notice after any press (SU29)");
});

test("22: Continue job is one block: the question above the checklist, a named action", async () => {
  const html = await render("/src/components/panel/SafetyChecklist.tsx", "SafetyChecklist", {
    notice: cnc,
    sentence: "Continue Box.gcode from line 1,234 of 9,876?",
    actionName: "Confirm and start: continue from line 1,234",
    onCancel: noop,
    onConfirm: noop,
  });
  assert.match(html, /aria-labelledby="([^"]+) ([^"]+)"/, "the group is named by the question and the heading");
  assert.ok(html.indexOf("Continue Box.gcode") < html.indexOf("CNC safety"), "the question comes first");
  assert.match(html, /aria-label="Confirm and start: continue from line 1,234"[^>]*>Confirm and start</);
  const jobList = source("components/panel/JobList.tsx");
  assert.match(jobList, /sentence=\{continueQuestion\(checklistRow/);
  assert.match(jobList, /confirmContinue\(checklistRow/, "the block's Confirm is the one Continue press");
});

test("16, 21, 28, 33: the footer wires Start, hides the Frame row, keeps Stop; the pulse's checklist replaces the pad in the Jog tab", () => {
  const controls = source("components/panel/MachineControls.tsx") + source("components/panel/MachineToolbar.tsx");
  assert.match(controls, /startAsks\(name, model\.entry\.session\?\.role\)/);
  assert.match(controls, /controls !== "job" && asking === null \? <FrameRow/, "the Frame row is gone while it shows");
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /asking !== null && notice1 !== null \? \(\s*<SafetyChecklist/, "the pad is replaced, its mode lives on");
  assert.doesNotMatch(controls, /<JogPad/, "S4-C1: the footer draws no pad");
  assert.match(controls, /<JobList model=\{model\} family=\{machine\} profileId=\{profileId\} address=\{address\} mill=\{controls === "cnc"\} compact=\{asking !== null\}/);
  const stop = controls.slice(controls.indexOf('key: "stop"'));
  assert.match(stop.slice(0, 400), /onCloseAsk\(\);\s+model\.command\("stop"\)/, "21: Stop closes the checklist and stops");
  const home = controls.slice(controls.indexOf('key: "home"'), controls.indexOf('key: "home"') + 300);
  assert.doesNotMatch(home, /onStart/, "18, 28: Home, Jog and Frame never ask");
  assert.match(source("hooks/useFocusPoint.ts"), /now\.gate\?\.\(go, pulse\)/, "23: the pulse's Go to point runs only through the gate");
});

test("29, 34: the Machines tab lists the notices in the order it is given, with a plotter switch", async () => {
  const html = await render("/src/components/workbench/SafetyNoticesView.tsx", "SafetyNoticesView", {
    notices: [laser, cnc, plotter],
    shows: () => true,
    open: new Set<string>(),
    wordOf: (family: string) => ({ laser: "Laser", cnc: "CNC", cutter: "Plotter" })[family] ?? family,
    iconOf: () => undefined,
    onToggle: noop,
    onSwitch: noop,
    onReturnFocus: noop,
  });
  const at = ["Laser safety notice", "CNC safety notice", "Plotter safety notice"].map((text) => html.indexOf(`aria-label="${text}"`));
  assert.ok(at.every((n) => n >= 0) && at[0] < at[1] && at[1] < at[2], `Laser, CNC, Plotter: ${at}`);
  assert.match(html, /Show plotter safety notice before starting/);
  assert.match(html, /Show cnc safety notice before starting/i);
  assert.doesNotMatch(html, /Embroidery/, "35: no embroidery row");
});

test("1 to 38: the wasm gives Laser, CNC, Plotter in that order and a rule per family", skipWasm, async () => {
  const bindings = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    safety_notices_json: () => string;
    safety_notice_shows: (family: string, ticked: number) => boolean;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  const list = readNotices(bindings.safety_notices_json());
  assert.deepEqual(list.map((n) => [n.family, n.hazards.length]), [["laser", 8], ["cnc", 8], ["cutter", 6]]);
  assert.deepEqual(list.map((n) => n.heading), ["Laser safety", "CNC safety", "Plotter safety"]);
  assert.ok(list.every((n) => n.closing.length === 2 && n.hazards.every((h) => `${h.word}. ${h.text}`.length <= 70)));
  for (const n of list) {
    assert.equal(bindings.safety_notice_shows(n.family, -1), true, n.family);
    assert.equal(bindings.safety_notice_shows(n.family, n.version), false, n.family);
  }
  assert.equal(bindings.safety_notice_shows("embroidery", -1), false, "35: no embroidery text");
});
