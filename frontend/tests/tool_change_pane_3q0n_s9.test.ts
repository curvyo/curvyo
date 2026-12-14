// `specs/3q0n-machine-setup-and-jog` slice 9 (S9-C7, S9-C14, S9-C16, S9-C18, S9-C19, S9-C20): the
// Tool change pane's model from the session's view and the connector's guide, and the rules of
// its components read off their source. The plan is an SVG with no control; no hint text.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import type { GuideView } from "../src/lib/connectorText.ts";
import { type RowText, guideRows, retryable } from "../src/lib/toolChange.ts";
import {
  type ToolChangeView,
  changeGuide,
  currentStep,
  footerText,
  legOfStep,
  playHead,
  playStates,
  readToolChangeView,
  stepStates,
  stoppedLine,
  stoppedText,
} from "../src/lib/toolChangePane.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

const written: ToolChangeView = {
  path: "written",
  subject: "T1 → T2 · written moves · 5 legs",
  area: { min: [-300, -300], max: [0, 0] },
  stock: null,
  fixtures: [],
  pockets: [
    { number: 1, tool: 1, at: [-100, -20], ringed: true },
    { number: 2, tool: 2, at: [-120, -20], ringed: true },
  ],
  sensor: [-30, -40],
  legs: [
    { number: 1, label: "T1 to pocket 1", from: null, to: [-100, -20], controller: false, row: true, flags: [] },
    { number: 2, label: "Pick T2 from pocket 2", from: [-100, -20], to: [-120, -20], controller: false, row: true, flags: [] },
    { number: 3, label: "To waypoint 1", from: [-120, -20], to: [-60, -10], controller: false, row: true, flags: [] },
    { number: 4, label: "To the sensor", from: [-60, -10], to: [-30, -40], controller: false, row: true, flags: [] },
    { number: 5, label: "Back, leg 1", from: [-30, -40], to: [-60, -10], controller: false, row: false, flags: [] },
  ],
  steps: [
    { label: "Stopped", actor: "automatic", row: "stopped", leg: null },
    { label: "T1 to pocket 1", actor: "automatic", row: "at_pocket_out", leg: 1 },
    { label: "Tool is out of the holder", actor: "you", row: "tool_out_of_holder", leg: null },
    { label: "Pick T2 from pocket 2", actor: "automatic", row: "at_pocket_in", leg: 2 },
    { label: "Tool is in the holder", actor: "you", row: "tool_in_holder", leg: null },
    { label: "To waypoint 1", actor: "automatic", row: null, leg: 3 },
    { label: "To the sensor", actor: "automatic", row: null, leg: 4 },
    { label: "Probe touched", actor: "automatic", row: "probe_touched", leg: null },
    { label: "Length stored", actor: "automatic", row: "length_stored", leg: null },
    { label: "Release", actor: "you", row: "release", leg: null },
  ],
  checks: [],
  raise_to: null,
};

function guide(states: Record<string, GuideView["rows"][number]["state"]>, extra: Partial<GuideView> = {}): GuideView {
  return {
    change: 1,
    tool: 2,
    hold: 0,
    rows: Object.entries(states).map(([row, state]) => ({ row, state })),
    offered: true,
    ready: false,
    ...extra,
  };
}

test("S9-C15: a step is done only on its guide row; a leg without a row waits for the probe", () => {
  const live = guide({
    stopped: "done",
    at_pocket_out: "done",
    tool_out_of_holder: "confirmed",
    at_pocket_in: "waiting",
    tool_in_holder: "waiting",
    probe_touched: "waiting",
  });
  const states = stepStates(written, live);
  assert.deepEqual(states.slice(0, 5), ["done", "done", "done", "waiting", "waiting"]);
  assert.equal(states[5], "waiting", "the waypoint leg is not done by the send");
  assert.equal(currentStep(states, true), 3, "the first step that is not done");
  assert.equal(currentStep(states, false), -1, "nothing runs: no current step");
  const touched = stepStates(written, guide({ probe_touched: "done" }));
  assert.equal(touched[5], "done");
  assert.equal(touched[6], "done");
});

test("S9-C16: every step of the controller's macro is Controller and never done by Curvyo", () => {
  const macro: ToolChangeView = {
    ...written,
    path: "controller",
    steps: written.steps.map((s) => ({ ...s, actor: "controller", row: null })),
  };
  const states = stepStates(macro, guide({ probe_touched: "done", stopped: "done" }));
  assert.ok(states.every((s) => s === "controller"));
});

test("S9-C14: the footer names the leg and counts the legs of the list", () => {
  assert.equal(footerText(written, -1), "4 legs");
  assert.equal(footerText(written, 6), "Leg 4 of 4 · To the sensor");
  assert.equal(footerText(written, 2), "Tool is out of the holder");
});

test("S9-C7: the changer's tool rows are You rows that confirm and continue in one press", () => {
  const strings: RowText[] = [
    { row: "tool_out_of_holder", label: "Tool is out of the holder", chip: "You" },
    { row: "tool_in_holder", label: "Tool is in the holder", chip: "You" },
  ];
  const rows = guideRows(guide({ tool_out_of_holder: "waiting", tool_in_holder: "waiting" }), strings, true);
  assert.equal(rows[0].button, "continue");
  const member = guideRows(guide({ tool_out_of_holder: "waiting" }), strings, false);
  assert.equal(member[0].button, null, "a member presses nothing (S9-C18)");
});

test("S9-C6, S9-C10, S9-C11: Retry for the probe, the sensor and an empty pocket, never for a tool still in the spindle", () => {
  const with_ = (code: string) => guide({ stopped: "done" }, { failure: { code } });
  assert.equal(retryable(with_("sensor_not_triggered")), true);
  assert.equal(retryable(with_("pocket_empty")), true);
  assert.equal(retryable(with_("probe_no_contact")), true);
  assert.equal(retryable(with_("tool_not_released")), false);
  assert.equal(retryable(with_("changer_stopped")), false, "Stop only");
});

test("the view reads, and text that is not a view reads as nothing", () => {
  assert.equal(readToolChangeView("null"), null);
  assert.equal(readToolChangeView("not json"), null);
  assert.equal(readToolChangeView("{}"), null);
  assert.deepEqual(readToolChangeView(JSON.stringify(written))?.pockets.length, 2);
});

test("S9-C14: the plan is an image with no control; the pane has no hint text, no Play of its own and nothing opens by itself", () => {
  const plan = source("components/toolChange/ToolChangePlan.tsx");
  assert.match(plan, /role="img"/);
  assert.doesNotMatch(plan, /<button|onClick|tabIndex/);
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /aria-label="Tool change view"/);
  assert.match(pane, /aria-label="Tool change steps"/);
  assert.match(pane, /Controller does this/);
  assert.doesNotMatch(pane, /Play bar|togglePlay|toast|title=/);
  const toggle = source("components/toolChange/ToolChangeToggle.tsx");
  assert.match(toggle, /aria-pressed/);
  assert.match(toggle, /aria-controls/);
  const store = source("lib/toolChangePane.ts");
  assert.match(store, /if \(!available\) return;/, "it opens only by its toggle, and only while offered");
});

test("S9-C18: a member's pane shows no Confirm, Retry or Stop", () => {
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /const press =\s*\n?\s*isCurrent && owner/);
  assert.match(pane, /\{owner && retryable\(guide\)/);
  assert.match(pane, /\{live && owner \?/);
  assert.match(pane, /Waiting for an owner/);
});

test("the reference run's rows are never this change's facts", () => {
  const reference = guide({ probe_touched: "done", length_stored: "done" }, { reference: true });
  assert.equal(changeGuide(reference), null);
  const states = stepStates(written, changeGuide(reference));
  assert.ok(states.every((s) => s === "waiting"), "nothing of the T1 to T2 change has happened");
  assert.equal(currentStep(states, changeGuide(reference) !== null), -1, "no current step, shown as Configured");
  const own = guide({ stopped: "done" });
  assert.equal(changeGuide(own), own);
});

test("S9-C19: the footer says where a change stopped, by leg and step, and a stop without a row says only Stopped", () => {
  const at = (row: string | null) => ({ tool: 2, change: 1, row, mpos: [-60, -10, -2] as [number, number, number] });
  assert.equal(stoppedText(written, at("at_pocket_in")), "Stopped at leg 2 · Pick T2 from pocket 2");
  // A row without a leg of its own stands at the leg before it.
  assert.equal(stoppedText(written, at("tool_out_of_holder")), "Stopped at leg 1 · T1 to pocket 1");
  assert.equal(stoppedText(written, at("probe_touched")), "Stopped at leg 4 · To the sensor");
  assert.equal(stoppedText(written, at(null)), "Stopped");
  assert.equal(stoppedLine(written, at("probe_touched")), "Stopped at leg 4 · To the sensor, X −60.000 Y −10.000 Z −2.000.");
  assert.equal(stoppedLine(written, { ...at("probe_touched"), mpos: null }), "Stopped at leg 4 · To the sensor.");
  assert.equal(legOfStep(written, 0), null, "before the first leg");
});

test("S9-C19: the pane reads the stop from the status, also once the guide is gone, and an older status has none", () => {
  const controls = source("components/panel/MachineControls.tsx");
  assert.match(controls, /status\?\.stopped_at \?\? null/);
  assert.match(controls, /if \(!paired\) return undefined;/, "live while paired, so the offset reaches the check before a job");
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /live\?\.stopped \?\? null/);
  assert.match(pane, /stoppedText\(view, stopped\)/);
  const hook = source("hooks/useToolChangePane.ts");
  assert.match(hook, /live\?\.stopped\?\.change/, "a cut-off change keeps its place");
});

test("S9-C17: Toolpath Play marks the steps before the played one done and puts the head at the end of that leg; the controller's steps stay as they are", () => {
  assert.deepEqual(playStates(written, 0).slice(0, 2), ["waiting", "waiting"]);
  assert.deepEqual(playStates(written, 3).slice(0, 4), ["done", "done", "done", "waiting"]);
  assert.equal(footerText(written, 6), "Leg 4 of 4 · To the sensor");
  assert.equal(playHead(written, 0), null, "before the first leg");
  assert.deepEqual(playHead(written, 1), [-100, -20]);
  assert.deepEqual(playHead(written, 3), [-120, -20], "a You row stands at the leg before it");
  assert.deepEqual(playHead(written, 6), [-30, -40]);
  assert.deepEqual(playHead(written, 99), [-30, -40], "past the end it stays at the last leg");
  const macro: ToolChangeView = { ...written, steps: written.steps.map((s) => ({ ...s, actor: "controller" as const })) };
  assert.ok(playStates(macro, 4).every((s) => s === "controller"));
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /"Toolpath Play"/);
  assert.match(pane, /playedChange = guide === null && stopped === null \? playing : null/, "a controller's change wins over Play");
});

test("S9-C4: Raise safe Z is offered to an owner (or the maker without a controller) only while the check names a known top", () => {
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /view\.raise_to !== null && mayRaise/);
  assert.match(pane, /const mayRaise = live === null \|\| live\.owner/);
  assert.match(pane, /Raise safe Z of this change to/);
  const hook = source("hooks/useToolChangePane.ts");
  assert.match(hook, /cnc_raise_safe_z\(change, offsetX, offsetY, offsetZ\)/);
});

test("UX 13.10: Escape closes the pane outside a field, never sends Stop, and the focus goes back as Close does", () => {
  const pane = source("components/toolChange/ToolChangePane.tsx");
  assert.match(pane, /event\.key !== "Escape" \|\| event\.defaultPrevented \|\| inField\(event\.target\)/);
  const handler = pane.slice(pane.indexOf('event.key !== "Escape"'), pane.indexOf("window.removeEventListener"));
  assert.match(handler, /close\(\)/);
  assert.doesNotMatch(handler, /stop/i);
  // `close` is the button's: it returns the focus to the toggle when it was inside.
  assert.match(pane, /TOOL_CHANGE_TOGGLE_ID/);
});
