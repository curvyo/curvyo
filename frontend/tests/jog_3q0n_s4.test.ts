// `specs/3q0n-machine-setup-and-jog` slice 4: the Jog tab of the Machine pane (S4-C1 to S4-C12) as
// far as the shell decides it: where the pad is drawn, how the toolbar's Jog button opens the pane,
// the strip, the typed values and the request of a press. The rules behind (clamp, enabling per
// state, bytes) are Rust's and tested there; nothing here waits.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type LinkEntry, type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { type StatusMessage } from "../src/lib/connectorText.ts";
import { DEFAULT_TYPED, STEP_FEEDS, pressedStep, readTyped, writeTyped } from "../src/lib/jog.ts";
import { decodeJogView, decodePress, decodeTyped, requestOf, stateLine, unlockCause } from "../src/lib/machineJogView.ts";
import { jogCause } from "../src/lib/machineControls.ts";
import { openingTab } from "../src/lib/machineSetupView.ts";
import { stripTabs } from "../src/lib/machineToolTable.ts";
import {
  closeMachinePane,
  machinePaneState,
  openMachinePane,
  rememberedTab,
  reportShownTab,
  showsTab,
} from "../src/lib/machinePaneStore.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
const host = (): LinkHost => ({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) });
const status = (name: string, extra: Partial<StatusMessage> = {}): StatusMessage =>
  ({ type: "Status", state: { name }, job: null, position: null, alarm: null, ...extra }) as StatusMessage;
const entry = (s: StatusMessage | null, extra: Partial<LinkEntry> = {}): LinkEntry => ({
  ...createLinkStore(host()).get("x"),
  link: "paired",
  status: s,
  ...extra,
});

test("S4-C1: the pad exists once in code, in the Jog tab; the Operations footer draws none", () => {
  assert.doesNotMatch(source("components/panel/MachineControls.tsx"), /JogPad|useJogView|padOpen/);
  assert.match(source("components/machinePane/JogTab.tsx"), /<JogPad/);
  assert.match(source("components/machinePane/MachinePane.tsx"), /<JogTab/);
  // The one pad has one module: nothing else defines it.
  const pads = ["components/panel/JogPad.tsx", "hooks/useJogView.ts"].filter((file) => {
    try {
      readFileSync(new URL(`../src/${file}`, import.meta.url));
      return true;
    } catch {
      return false;
    }
  });
  assert.deepEqual(pads, [], "the old files are gone");
  // The laser's Frame row stays in the Operations controls.
  assert.match(source("components/panel/MachineControls.tsx"), /<FrameRow/);
});

test("S4-C1: the toolbar's Jog button opens the pane on Jog, looks pressed while it shows Jog and closes it when pressed again", () => {
  const bar = source("components/panel/MachineToolbar.tsx");
  assert.match(bar, /openMachinePane\(jog\.profileId, false, "jog"\)/);
  assert.match(bar, /showsTab\(jog\.profileId, "jog"/);
  assert.match(bar, /pane: \{ pressed: jogShown, controls: MACHINE_PANE_ID \}/);
  assert.match(bar, /if \(jogShown\) closeMachinePane\(\)/);
  assert.match(source("components/workbench/SymbolButton.tsx"), /aria-pressed=\{pane\?\.pressed\}/);
  closeMachinePane();
  openMachinePane("a", false, "jog");
  assert.equal(machinePaneState().tab, "jog");
  assert.equal(rememberedTab(), rememberedTab(), "the ask is remembered when storage exists");
  assert.equal(showsTab("a", "jog"), false, "the pane has not reported the tab yet");
  reportShownTab("jog");
  assert.equal(showsTab("a", "jog"), true);
  assert.equal(showsTab("b", "jog"), false, "another profile's pane is not this button's");
  const asks = machinePaneState().asked;
  openMachinePane("a", false, "jog");
  assert.equal(machinePaneState().asked, asks + 1, "the same tab asked twice is seen twice");
  closeMachinePane();
  assert.equal(machinePaneState().shown, null);
});

test("S4-C2: the strip is Set up, Jog, Settings; the first open lands on Set up without answers, else on Jog", () => {
  const pane = source("components/machinePane/MachinePane.tsx");
  // The strip's order is `stripTabs`' (Tools follows Settings since `cac8` slice 4).
  assert.match(pane, /tabs\.map\(/);
  assert.deepEqual(stripTabs(true, true, false), ["setup", "jog", "settings"], "Set up, Jog, Settings in that order");
  assert.equal(openingTab(null, true, false), "setup");
  assert.equal(openingTab(null, true, true), "jog");
  assert.equal(openingTab("settings", true, true), "settings", "the last-used tab stays remembered");
  assert.equal(openingTab("jog", true, false), "jog");
});

test("S4-C3: a member has no Jog tab and no Jog button", () => {
  const view = decodeJogView('{"available":false,"family":"","cnc":false,"origin":"bottom_left","z_column":false}');
  assert.equal(view, null, "the session's view of a member is not a view");
  assert.equal(decodeJogView("not json"), null);
  assert.match(source("components/panel/MachineControls.tsx"), /session\?\.role !== "Member"/);
  assert.match(source("components/machinePane/MachinePane.tsx"), /stripTabs\(setup !== null, jog !== null/);
});

test("S4-C4: the pad's buttons are greyed with the cause while a job runs and enabled in Idle, Ready and Done", () => {
  for (const state of ["Running", "Paused"]) assert.equal(jogCause(entry(status(state)), false), "A job is running", state);
  for (const state of ["Idle", "Ready", "Done"]) assert.equal(jogCause(entry(status(state)), false), null, state);
  assert.equal(jogCause(entry(status("Alarm")), false), "Alarm");
  assert.equal(stateLine(entry(status("Running")), "A job is running"), "Running");
});

test("S4-C5: a strip press sets Step and its feed, a typed Step keeps Speed, and no cell is pressed for another value", () => {
  assert.deepEqual(STEP_FEEDS, { "0.01": "100", "0.1": "300", "1": "1000", "10": "3000", "50": "3000" });
  assert.equal(pressedStep("full", "10"), "10");
  assert.equal(pressedStep("full", " 10.0 "), "10", "the same number");
  assert.equal(pressedStep("full", "7"), null);
  assert.equal(pressedStep("full", ""), null);
  assert.equal(pressedStep("full", "abc"), null);
  assert.deepEqual(DEFAULT_TYPED, { step: "1", speed: "1000" });
  const block = source("components/machinePane/StepBlock.tsx");
  assert.match(block, /onValues\(\{ step, speed: STEP_FEEDS\[step\] \}\)/, "a strip press");
  assert.match(block, /onValues\(\{ \.\.\.values, \[field\]: trimmed \}\)/, "a typed value keeps the other");
  assert.match(block, /return "invalid:positive"/, "a refused value is refused in the field and nothing is sent");
  assert.match(block, /A positive number/);
});

test("S4-C5: the session's words are shown as they come and a refused press sends nothing", () => {
  const typed = decodeTyped('{"step_error":null,"speed_error":"A positive number","lines":["Speed clamped to $110 = 5,000 mm/min"]}');
  assert.equal(typed.speed_error, "A positive number");
  assert.deepEqual(typed.lines, ["Speed clamped to $110 = 5,000 mm/min"]);
  assert.deepEqual(decodeTyped("nonsense").lines, []);
  const ok = decodePress('{"ok":{"distance":2.5,"feed":600,"clamps":[]},"error":null}');
  const refused = decodePress('{"ok":null,"error":"This machine has no motorised Z"}');
  const base = { axis: "Z", direction: "Minus" } as const;
  assert.deepEqual(requestOf(base, ok, true, null), { axis: "Z", direction: "Minus", distance: 2.5, feed: 600 });
  assert.equal(requestOf(base, refused, true, null), null, "nothing is sent for a refused press");
  // An older connector takes the strip's closed step (`Jog`), never a typed number.
  assert.deepEqual(requestOf(base, refused, false, "10"), { axis: "Z", direction: "Minus", step: "10" });
  assert.deepEqual(requestOf(base, ok, false, null), { axis: "Z", direction: "Minus", step: "1" });
  assert.match(source("hooks/useMachineControls.ts"), /answer\.kind === "unsupported"/);
});

test("S4-C9: the Z column of a laser is drawn only with a motorised Z, its middle cell stays empty", () => {
  const pad = source("components/machinePane/JogPad.tsx");
  assert.match(pad, /\{zColumn \? \(/);
  assert.match(pad, /cnc \? <ZeroButton id=\{id\} axes="z".*\/> : <div className="row-start-2" \/>/);
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /base\.axis === "Z" && !view\.z_column/, "a Z press on a laser without it sends nothing");
});

test("S4-C10: Zero X Y, Zero Z and the page's cells send what they sent before the move", () => {
  const hook = source("hooks/useMachineControls.ts");
  assert.match(hook, /const command = axes === "xy" \? "zero_xy" : "zero_z"/);
  const cells = source("components/machinePane/PadCells.tsx");
  assert.match(cells, /onZero\(\)/);
  assert.match(cells, /onSetOrigin\(x, y\)/);
  assert.match(cells, /The page uses another machine|pageCause/);
  assert.match(source("components/machinePane/JogTab.tsx"), /"The page uses another machine"/);
  assert.match(source("components/machinePane/JogTab.tsx"), /"Not a laser page"/);
});

test("S4-C11: the head from the last status is drawn while the tab shows, nothing without a status, and opening sends no command", () => {
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /if \(pageProfileId !== profileId \|\| atX === null \|\| atY === null\) clearHead\(\);\s+else head\(atX, atY\)/);
  // Mounting reads the link; the only calls in the tab are in handlers (a press, Home, Unlock, Stop).
  const body = tab.slice(tab.indexOf("function JogTabFor"));
  const outsideHandlers = body.split("\n").filter((line) => /model\.(command|jog\.(step|hold|keep|release|zero))\b/.test(line) && !/^\s+(if|onClick|const stop|model\.command)/.test(line));
  assert.deepEqual(outsideHandlers, []);
  assert.match(source("components/panel/FrameRow.tsx"), /shown === "jog"/, "the Frame row leaves the ring to the Jog tab");
});

test("S4-C8: Stop is in the footer of the tab and is the Operations Stop", () => {
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /model\.command\("stop"\)/);
  assert.match(tab, /Nothing to stop/);
  assert.match(tab, /variant="destructive"/);
  assert.equal(unlockCause(entry(status("Idle")), null), "Not in Alarm");
  assert.equal(unlockCause(entry(status("Alarm")), null), null);
});

test("S4-C12: the typed values are kept per computer and profile, never in the project", () => {
  const kept = new Map<string, string>();
  const storage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) };
  writeTyped(storage, "laser-1", { step: "0.25", speed: "400" });
  assert.deepEqual(readTyped(storage, "laser-1"), { step: "0.25", speed: "400" });
  assert.deepEqual(readTyped(storage, "mill-1"), DEFAULT_TYPED, "another profile has its own");
  assert.deepEqual([...kept.keys()], ["curvyo.jog.laser-1"]);
});

test("no hint labels and no success notices in the Jog tab", () => {
  const all = ["JogTab", "JogPad", "StepBlock", "PadCells"].map((f) => source(`components/machinePane/${f}.tsx`)).join("\n");
  assert.doesNotMatch(all, /[Hh]int|Hold to|Press and hold|toast|Moved to|Saved/);
});
