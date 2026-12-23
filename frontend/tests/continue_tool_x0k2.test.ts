// `specs/x0k2-continue-job` slice 3 (ux-notes 2, 3, 5, 8, 11; criteria 16 to 19): the Tool step's opening
// state from `tool_need`, the rows of a measurement by scenario, what Start waits for, the discard on a
// break, the refusal that brings "Z is set" back, and what the continue carries.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { continueCall } from "../src/lib/continueJob.ts";
import { confirmsOf, startCause, workpieceState } from "../src/lib/continueStart.ts";
import {
  NO_TOOL,
  Z_NOT_SET,
  begin,
  confirmed,
  entryWaits,
  failed,
  interrupted,
  isMeasured,
  isSensor,
  measureOf,
  measuring,
  pointsPending,
  refused,
  refusesTool,
  rowButtonText,
  scenarioFor,
  scenarioOf,
  toolPressCause,
  toolRows,
  toolStartCause,
  toolStep,
  touched,
  zNotSet,
} from "../src/lib/continueTool.ts";
import { NO_WORKPIECE } from "../src/lib/continueWorkpiece.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { continueCause } from "../src/lib/machineControls.ts";

const row = (over: Partial<ListEntry> = {}): ListEntry => ({
  job_id: "box",
  name: "box.gcode",
  lines: 4000,
  bytes: 4301,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 1249,
  restart_line: 1234,
  entry_points: [{ line: 1234, at: [1, 2], operation: "Pocket", pass: 1, passes: 2 }],
  ...over,
});
const status = (name: string, extra: object = {}) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null, ...extra }) as never;
const link = (s: unknown) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
  }) as never;
const flow = (tool = NO_TOOL, mill = true) => ({ mill, workpiece: NO_WORKPIECE, tool });

test("criterion 16: the Tool step opens as \"Same tool\" with New tool and Start does not wait for it", () => {
  const step = toolStep(row(), true, NO_TOOL);
  assert.equal(step?.form, "same");
  assert.equal(step?.word, "Same tool");
  assert.equal(step?.button, "New tool");
  assert.equal(toolStartCause(row(), true, NO_TOOL), null);
  assert.equal(startCause(link(status("Idle", { homed: true })), row(), flow()), null);
  // The continue says nothing of the tool: the same tool is the default (Frage d3et B).
  assert.deepEqual(continueCall(row(), 1234, confirmsOf(row(), flow())), { kind: "continue", jobId: "box", line: 1234 });
});

test("criterion 16: a stop at a tool change and a sensor job without a length open the step by themselves", () => {
  const stopped = row({ tool_need: "stopped_at_change" });
  const open = toolStep(stopped, true, NO_TOOL);
  assert.equal(open?.form, "need");
  assert.equal(open?.word, "Stopped at a tool change");
  assert.equal(open?.button, "New tool");
  const missing = toolStep(row({ tool_need: "length_missing" }), true, NO_TOOL);
  assert.equal(missing?.word, "Tool not measured");
  assert.equal(missing?.button, "Measure");
  assert.equal(scenarioFor(row({ tool_need: "length_missing" }), "manual"), "sensor_new", "scenario C with a Z write first, whatever the description says");
  // The words are the step's, never the cause of Continue job; an older connector's row keeps them as causes.
  assert.equal(continueCause(link(status("Idle")), row({ tool_need: "stopped_at_change", restart_cause: "Stopped at a tool change" }), true), null);
  assert.equal(continueCause(link(status("Idle")), row({ tool_need: "length_missing", restart_cause: "Tool not measured" }), true), null);
  assert.equal(continueCause(link(status("Idle")), row({ restart_cause: "Stopped at a tool change" }), true), "Stopped at a tool change");
  // The Entry group waits for the measurement.
  assert.equal(entryWaits(stopped, false), true);
  assert.equal(entryWaits(stopped, true), false);
  assert.equal(entryWaits(row(), false), false);
});

test("criterion 16: New tool starts the rows of the machine's scenario; no description is scenario A", () => {
  assert.deepEqual(toolRows(scenarioOf(undefined)).map((r) => r.row), ["z_is_set"]);
  assert.deepEqual(toolRows(scenarioOf("manual")).map((r) => r.label), ["Z is set"]);
  assert.deepEqual(toolRows(scenarioOf("sensor")).map((r) => r.row), ["measure", "probe_touched"]);
  assert.deepEqual(toolRows(scenarioOf("plate_on_stock")).map((r) => r.label), [
    "Probe clip is on the tool",
    "Plate is in place",
    "Measure the tool",
    "Probe touched",
    "Work Z set",
    "Probe clip is off",
  ]);
  assert.equal(scenarioOf("changer"), "manual");
});

test("criteria 16, 17: scenario A is one confirm; the continue carries tool: measured only after it", () => {
  const run = begin("manual");
  const step = toolStep(row(), true, run);
  assert.equal(step?.form, "rows");
  assert.equal(step?.word, "Z is set");
  assert.equal(step?.button, "Confirm");
  assert.equal(toolStartCause(row(), true, run), "Tool not measured");
  assert.equal(startCause(link(status("Idle", { homed: true })), row(), flow(run)), "Tool not measured");
  const done = confirmed(run, "z_is_set");
  assert.equal(isMeasured(done), true);
  assert.equal(toolStep(row(), true, done)?.word, "Tool measured");
  assert.equal(startCause(link(status("Idle", { homed: true })), row(), flow(done)), null);
  assert.deepEqual(continueCall(row(), 1234, confirmsOf(row(), flow(done))), { kind: "continue", jobId: "box", line: 1234, tool: "measured" });
  // A row that is not the current one changes nothing.
  assert.equal(confirmed(run, "measure"), run);
});

test("criterion 17: a sensor measurement is Measure then the contact; Start says \"Measuring\" while it works", () => {
  const run = begin("sensor");
  const working = measuring(run);
  assert.equal(toolStep(row(), true, working)?.word, "Measuring");
  assert.equal(startCause(link(status("Jogging")), row(), flow(working)) !== null, true);
  assert.equal(toolStartCause(row(), true, working), "Measuring");
  assert.equal(isMeasured(touched(working, 2)), true);
  // A probe that did not touch is the row's failure; nothing continues and Retry takes the same press.
  const none = failed(working, "Probe did not touch");
  assert.equal(toolStep(row(), true, none)?.word, "Probe did not touch");
  assert.equal(toolStartCause(row(), true, none), "Tool not measured");
  assert.equal(isMeasured(none), false);
  // A plate: three rows follow the contact (probe, Work Z, and the clip comes off last).
  const plate = begin("plate");
  const atMeasure = confirmed(confirmed(plate, "clip_on"), "plate_in_place");
  assert.equal(toolStep(row(), true, atMeasure)?.button, "Measure");
  const afterContact = touched(measuring(atMeasure), 3);
  assert.equal(toolStep(row(), true, afterContact)?.word, "Probe clip is off");
  assert.equal(isMeasured(confirmed(afterContact, "clip_off")), true);
});

test("criterion 17: \"Z not set since the stop\" returns the step to \"Z is set\" in the failed look", () => {
  assert.equal(refusesTool(Z_NOT_SET), true);
  assert.equal(refusesTool("Work offset changed"), false);
  const refused = zNotSet(confirmed(begin("manual"), "z_is_set"));
  const step = toolStep(row(), true, refused);
  assert.equal(step?.form, "rows");
  assert.equal(step?.word, "Z not set since the stop");
  assert.equal(step?.rows[step.current].label, "Z is set");
  assert.equal(toolStartCause(row(), true, refused), "Tool not measured");
});

test("criterion 18: a laser has no Tool step and no tool field", () => {
  assert.equal(toolStep(row(), false, NO_TOOL), null);
  assert.equal(toolStartCause(row(), false, NO_TOOL), null);
  assert.deepEqual(continueCall(row(), 1, confirmsOf(row(), flow(NO_TOOL, false))), { kind: "continue", jobId: "box", line: 1 });
});

test("criterion 19: Stop, an alarm or a loss starts the measurement again; it never falls back to Same tool", () => {
  const mid = confirmed(begin("plate"), "clip_on");
  const reset = interrupted(mid);
  assert.equal(reset.done, 0);
  assert.equal(reset.pressed, true);
  assert.equal(toolStep(row(), true, reset)?.word, "Probe clip is on the tool");
  assert.equal(toolStep(row(), true, interrupted(measuring(mid)))?.form, "rows");
  assert.equal(interrupted(failed(mid, "Probe did not touch")).failure, null);
  // A run nobody pressed is untouched, and a finished one is discarded too.
  assert.equal(interrupted(NO_TOOL), NO_TOOL);
  assert.equal(isMeasured(interrupted(confirmed(begin("manual"), "z_is_set"))), false);
});

test("criterion 16 (X30): after a measured new tool the Entry group stops waiting", () => {
  const stopped = row({ tool_need: "stopped_at_change" });
  const done = confirmed(begin("manual"), "z_is_set");
  assert.equal(startCause(link(status("Idle", { homed: true })), stopped, flow(NO_TOOL)), "Tool not measured");
  assert.equal(startCause(link(status("Idle", { homed: true })), stopped, flow(done)), null);
  assert.equal(entryWaits(stopped, isMeasured(done)), false);
});

test("adrs X7: a sensor job without a length has a Z row first; a refusal returns the step to it", () => {
  assert.deepEqual(toolRows("sensor_new").map((r) => r.row), ["z_is_set", "measure", "probe_touched"]);
  const run = begin("sensor_new");
  assert.equal(isSensor("sensor_new"), true);
  assert.equal(isMeasured(touched(measuring(confirmed(run, "z_is_set")), 2)), true);
  const back = refused(touched(measuring(confirmed(run, "z_is_set")), 2), "Tool not measured");
  assert.equal(toolStep(row(), true, back)?.rows[back.done].label, "Z is set");
  assert.equal(toolStep(row(), true, back)?.word, "Tool not measured");
  assert.equal(workpieceState(row({ tool_need: "length_missing" }), flow(run)).sensor, true);
});

test("architect 2: the refusals of a stop at a change or a missing measurement bring the step back; the Entry waits for the points", () => {
  for (const word of ["Z not set since the stop", "Stopped at a tool change", "Tool not measured"]) assert.equal(refusesTool(word), true);
  assert.equal(refusesTool("Work offset changed"), false);
  const stopped = row({ tool_need: "stopped_at_change", entry_points: [] });
  const measuredRun = confirmed(begin("manual"), "z_is_set");
  // The flow's rows are done, but the connector released no entry yet: the Entry group keeps waiting.
  assert.equal(pointsPending(stopped), true);
  assert.equal(pointsPending(row({ tool_need: "stopped_at_change", entry_points: [{ line: 40, at: [0, 0] }] })), false);
  assert.equal(pointsPending(row()), false);
  // Start stays enabled so that the connector's word can bring the step back.
  assert.equal(startCause(link(status("Idle", { homed: true })), stopped, flow(measuredRun)), null);
  const back = refused(measuredRun, "Stopped at a tool change");
  assert.equal(toolStep(stopped, true, back)?.word, "Stopped at a tool change");
  assert.equal(back.done, 0);
});

test("ux 4: the Tool step's buttons are greyed by the connection and by a moving machine", () => {
  assert.equal(toolPressCause(true, status("Idle")), "Connection lost");
  assert.equal(toolPressCause(false, null), "No position from the machine");
  assert.equal(toolPressCause(false, status("Jogging")), "Machine is moving");
  assert.equal(toolPressCause(false, status("Idle")), null);
});

test("ux 9: a failed Measure reads Retry probe wherever its button is; other rows keep their name", () => {
  const measure = toolRows("sensor")[0];
  assert.deepEqual(rowButtonText(measure, null), { text: "Measure", retry: false });
  assert.deepEqual(rowButtonText(measure, "Home first"), { text: "Retry probe", retry: true });
  assert.deepEqual(rowButtonText(toolRows("manual")[0], "Z not set since the stop"), { text: "Confirm", retry: false });
});

test("the session's legs: parsed as they come, the refusal as its words, an unreadable answer as not available", () => {
  const ok = measureOf(JSON.stringify({ legs: [{ z: -5, feed: 800 }], max_travel: 30, probe_feed: 40, thickness: 12.5, system: "G55" }));
  assert.deepEqual(ok, { legs: [{ z: -5, feed: 800 }], maxTravel: 30, feed: 40, thickness: 12.5, system: "G55" });
  assert.deepEqual(measureOf(JSON.stringify({ error: "Home first" })), { error: "Home first" });
  assert.deepEqual(measureOf("null"), { error: "Not available" });
  assert.deepEqual(measureOf("not json"), { error: "Not available" });
});

test("wiring: the footer rows and the bar share one press, the retry is the measure press", () => {
  const bar = readFileSync(new URL("../src/components/ContinueBar.tsx", import.meta.url), "utf8");
  assert.match(bar, /bindRowPress\(/);
  assert.match(bar, /measure\.start\(row\)/);
  const rows = readFileSync(new URL("../src/components/panel/ToolMeasurement.tsx", import.meta.url), "utf8");
  assert.match(rows, /Tool measurement/);
  assert.match(rows, /continueFlow\.pressRow\(row\.row\)/);
  const controls = readFileSync(new URL("../src/components/panel/MachineControls.tsx", import.meta.url), "utf8");
  assert.match(controls, /<ToolMeasurement profileId=\{profileId\}/);
  const send = readFileSync(new URL("../src/hooks/useContinueSend.ts", import.meta.url), "utf8");
  assert.match(send, /refusesTool\(cause\)/);
});

test("ux review: the head ring stays off in the Jog tab, focus moves on, one live region, greyed by the connection", () => {
  const read = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");
  assert.match(read("components/machinePane/JogTab.tsx"), /const at = referenceOpen \? null/);
  const bar = read("components/ContinueBar.tsx");
  assert.match(read("hooks/useContinueFocus.ts"), /was\.isConnected/, "a step that finished takes its focused button away: the focus moves on");
  assert.equal(bar.match(/role="status"/g)?.length, 1, "one polite region for the whole bar");
  assert.match(bar, /entry\.lost \? "Connection lost" : confirmCause\(entry\.status\)/);
  assert.match(bar, /toolPressCause\(entry\.lost === true, entry\.status\)/);
  const steps = read("components/ContinueSteps.tsx");
  assert.match(steps, /greyed\("Workpiece is set up", setUpCause\)/);
  assert.doesNotMatch(steps, /Head moved from the reference point/, "a cleared confirm returns the step open, never failed");
  const rows = read("components/panel/ToolMeasurement.tsx");
  assert.match(rows, /useGuard\(/, "the footer's Measure has the bar's 400 ms guard");
  assert.match(rows, /rowButtonText\(/);
  const measure = read("hooks/useToolMeasure.ts");
  assert.match(measure, /measureLegs\(/, "the legs come from the session, never built here");
  assert.match(measure, /key: plan\.system/, "the plate's Z goes to the active system");
});
