// `specs/x0k2-continue-job` slice 1 (ux-notes 1, 2, 5, 7, 9; criteria 1 to 10) and what is left of
// `specs/0118` slice 2e: the interrupted row's lines, Continue job's rights, causes and Machine step,
// the Entry group's names and bounds, the Start question, and the state lines of a continue.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { jobStateLine } from "../src/lib/connectorText.ts";
import {
  CONTINUE_LABEL,
  chosenPoint,
  confirmActionName,
  continueAction,
  continueActionName,
  continueCall,
  continueName,
  continueQuestion,
  earlierCause,
  entryLine,
  entryName,
  flowHolds,
  hasMap,
  laterCause,
} from "../src/lib/continueJob.ts";
import { continueFlow } from "../src/lib/continueFlow.ts";
import { type ListEntry, countsLine, interruptedLine, restartAt, rights, rowText, tabStop } from "../src/lib/jobList.ts";
import { continueCause, controlsLine, machineStep } from "../src/lib/machineControls.ts";

const row = (over: Partial<ListEntry> = {}): ListEntry => ({
  job_id: "sign",
  name: "sign.gcode",
  lines: 4000,
  bytes: 4301,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 1249,
  restart_line: 1234,
  ...over,
});

const status = (name: string, job: object | null = null, extra: object = {}) =>
  ({ type: "Status", state: { name }, job, position: null, alarm: null, ...extra }) as never;
const link = (s: unknown, extra: object = {}) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    ...extra,
  }) as never;

test("W65, W66: the row's lines name the line the job stopped at, near after a crash; the bar the restart line", () => {
  assert.equal(restartAt(row()), 1234);
  assert.equal(interruptedLine(row()), "Interrupted at line 1,249");
  assert.equal(interruptedLine(row({ line_approximate: true })), "Interrupted near line 1,249");
  assert.equal(countsLine(row(), "Laptop"), "4,000 lines, 4.2 KiB, Phone");
  assert.equal(rowText(row(), 2), "sign.gcode, 4,000 lines, 4.2 KiB, from Phone, interrupted at line 1,249 of 4,000");
  assert.equal(
    rowText(row({ line_approximate: true }), 2),
    "sign.gcode, 4,000 lines, 4.2 KiB, from Phone, interrupted near line 1,249 of 4,000",
  );
  // A row that offers no line shows the stored one and has no Restart.
  assert.equal(restartAt(row({ restart_line: null })), 1249);
});

test("S6: a job stopped at line 13 whose restart begins at line 1 reads 'Interrupted at line 13'", () => {
  const stopped = row({ interrupted_at: 13, restart_line: 1 });
  assert.equal(interruptedLine(stopped), "Interrupted at line 13");
  assert.equal(rowText(stopped, 2), "sign.gcode, 4,000 lines, 4.2 KiB, from Phone, interrupted at line 13 of 4,000");
  assert.equal(restartAt(stopped), 1, "the restart still begins where the connector proposes");
});

// A mill job with a map: the proposed entry first, then each earlier pass start.
const mapped = row({
  entry_points: [
    { line: 1234, at: [10, 5], operation: "Pocket 2", pass: 3, passes: 5 },
    { line: 1180, at: [10, 5], operation: "Pocket 2", pass: 2, passes: 5 },
    { line: 400, at: [0, 0], operation: "Pocket 1", pass: 1, passes: 1 },
  ],
});

test("criterion 1: Continue job is an owner's on an interrupted row that offers a line; a member has none", () => {
  assert.equal(rights(true, "Laptop", row()).continueJob, true);
  assert.equal(rights(false, "Phone", row()).continueJob, false);
  assert.equal(rights(true, "Laptop", row({ restart_line: null })).continueJob, false);
  assert.equal(rights(true, "Laptop", row({ interrupted_at: null, position: 1 })).continueJob, false);
  assert.equal(CONTINUE_LABEL, "Continue job");
  assert.equal(continueName(row()), "Continue sign.gcode");
});

test("criterion 1: the causes grey Continue job in the connector's order; the app adds only its own", () => {
  const idle = status("Idle");
  assert.equal(continueCause(link(idle, { lost: true }), row(), true), "Connection lost");
  assert.equal(continueCause(link(status("NoController", null, { detail: "Port /dev/ttyUSB0 not found" })), row(), true), "Port /dev/ttyUSB0 not found");
  assert.equal(continueCause(link(idle), row(), true), null);
  assert.equal(continueCause(link(idle), row({ restart_cause: "Work offset changed" }), true), "Work offset changed");
  assert.equal(continueCause(link(idle), row({ restart_cause: "Stopped at a tool change" }), true), "Stopped at a tool change");
  const waiting = status("AwaitingLocalStart", { job_id: "x", line: 0, lines: 9, elapsed_ms: 0 });
  assert.equal(continueCause(link(waiting), row({ restart_cause: "Waiting for the start at the machine" }), true), "Waiting for the start at the machine");
  assert.equal(
    continueCause(link(waiting), row({ restart_cause: "Starts at the head position" }), true),
    "Starts at the head position",
    "the job text comes before the state",
  );
});

test("criterion 1: Not homed and Alarm of a mill are the Machine step, not a cause; a laser keeps them as causes", () => {
  const idle = link(status("Idle"));
  const notHomed = row({ restart_cause: "Not homed" });
  assert.equal(continueCause(idle, notHomed, true), null);
  assert.equal(machineStep(idle, notHomed, true), "Not homed");
  assert.equal(continueCause(idle, notHomed, false), "Not homed");
  assert.equal(machineStep(idle, notHomed, false), null);
  const alarm = link(status("Alarm"));
  const inAlarm = row({ restart_cause: "Alarm" });
  assert.equal(continueCause(alarm, inAlarm, true), null);
  assert.equal(machineStep(alarm, inAlarm, true), "Alarm");
  assert.equal(continueCause(alarm, inAlarm, false), "Alarm");
  assert.equal(machineStep(link(status("Homing")), row({ restart_cause: "Homing" }), true), "Homing");
  assert.equal(continueCause(link(status("Homing")), row({ restart_cause: "Homing" }), true), "Homing", "Start waits for the homing");
  assert.equal(machineStep(idle, row(), true), null, "a proven machine shows no step");
});

test("criteria 2, 4: the Entry group names the pass, Earlier and Later step through entry_points", () => {
  assert.equal(hasMap(mapped), true);
  assert.equal(entryName(mapped, 0), "Pass 3 of 5, Pocket 2");
  assert.equal(entryLine(mapped, 0), 1234);
  assert.equal(entryName(mapped, 1), "Pass 2 of 5, Pocket 2");
  assert.equal(entryName(mapped, 2), "Pass 1 of 1, Pocket 1");
  assert.equal(entryLine(mapped, 2), 400);
  assert.deepEqual(chosenPoint(mapped, 1)?.at, [10, 5]);
  assert.equal(chosenPoint(row(), 0), null);
});

test("criterion 4: Earlier and Later are greyed at their bounds with their causes", () => {
  assert.equal(laterCause(0), "At the proposed entry");
  assert.equal(laterCause(1), null);
  assert.equal(earlierCause(mapped, 0), null);
  assert.equal(earlierCause(mapped, 1), null);
  assert.equal(earlierCause(mapped, 2), "At the start of the job");
});

test("criterion 10: without a map the entry is the line, and there is no Earlier or Later", () => {
  const foreign = row();
  assert.equal(hasMap(foreign), false);
  assert.equal(entryName(foreign, 0), "Line 1,234 of 4,000");
  const oneLine = row({ entry_points: [{ line: 1234, at: [1, 2] }] });
  assert.equal(hasMap(oneLine), false);
  assert.equal(entryName(oneLine, 0), "Line 1,234 of 4,000");
  assert.equal(entryLine(oneLine, 5), 1234, "a step past the end stays on the one point");
});

test("criteria 6, 7: a laser has no entry choice; the question and the action name the exact line", () => {
  assert.equal(entryLine(row(), 0), 1234, "the row's own line");
  assert.equal(continueQuestion(row(), 1234), "Continue sign.gcode from line 1,234 of 4,000?");
  const long = row({ name: `${"a".repeat(45)}.gcode` });
  assert.equal(continueQuestion(long, 1234), `Continue ${"a".repeat(37)}... from line 1,234 of 4,000?`);
  assert.equal(continueAction(1234), "Continue from line 1,234");
  assert.equal(confirmActionName(1234), "Confirm and start: continue from line 1,234");
});

test("criterion 7: the line sent on Start is the chosen entry's", () => {
  assert.equal(continueQuestion(mapped, entryLine(mapped, 1)), "Continue sign.gcode from line 1,180 of 4,000?");
  assert.equal(continueAction(entryLine(mapped, 1)), "Continue from line 1,180");
  continueFlow.begin({ profileId: "p", address: "a", family: "f", jobId: "sign", mill: true });
  continueFlow.setBack(1);
  const flow = continueFlow.get();
  assert.equal(flow?.back, 1);
  assert.equal(flow === null ? null : entryLine(mapped, flow.back), 1180);
  continueFlow.end();
  assert.equal(continueFlow.get(), null);
});

test("the flow holds while its row is listed and interrupted", () => {
  assert.equal(flowHolds(row()), true);
  assert.equal(flowHolds(undefined), false, "the row left");
  assert.equal(flowHolds(row({ interrupted_at: null, position: 1 })), false, "another app continued it");
});

test("criterion 7: the Continue press goes out as the connector's continue call with the chosen line", () => {
  const source = readFileSync(new URL("../src/components/panel/JobList.tsx", import.meta.url), "utf8");
  const bar = readFileSync(new URL("../src/components/ContinueBar.tsx", import.meta.url), "utf8");
  // One press for the bar and the checklist: `continueCall(row, line, confirms)`, a continue, or a restart for a
  // connector that sent no entry points (`useContinueSend`).
  const send = readFileSync(new URL("../src/hooks/useContinueSend.ts", import.meta.url), "utf8");
  assert.match(send, /listPress\(\s*continueCall\(row, line, confirmsOf\(row,/);
  assert.match(source, /useContinueSend\(model, mill\)/);
  assert.match(bar, /useContinueSend\(model, flow\.mill\)/);
});

test("criterion 10: a CNC job's map goes to the host with the job", async () => {
  const calls: { command: string; args?: Record<string, unknown> }[] = [];
  const store = createLinkStore({
    invoke: (command, args) => {
      calls.push({ command, args });
      return Promise.resolve((command === "connector_send_page_job" ? { kind: "failed", error: { kind: "timedOut" } } : undefined) as never);
    },
    listen: () => Promise.resolve(() => {}),
  });
  const map = { operations: [{ name: "Pocket 2" }] };
  await store.sendPage("p", "a", { token: 1, name: "page", bytes: new Uint8Array([71]), jobMap: map }, () => {});
  assert.deepEqual(calls.find((c) => c.command === "connector_send_page_job")?.args?.jobMap, map);
  await store.sendPage("p", "a", { token: 2, name: "page", bytes: new Uint8Array([71]) }, () => {});
  assert.equal(calls.filter((c) => c.command === "connector_send_page_job")[1]?.args?.jobMap, null, "a laser job has none");
  const send = readFileSync(new URL("../src/hooks/useSendJob.ts", import.meta.url), "utf8");
  assert.match(send, /jobMap: mapJson \? JSON\.parse\(mapJson\) : null/);
});

test("W73: moving to the line, running from it, completed from it", () => {
  const job = (extra: object) => ({ job_id: "sign", line: 1233, lines: 4000, elapsed_ms: 0, from_line: 1234, ...extra });
  assert.equal(jobStateLine(status("Running", job({ entering: true })), null)?.text, "Moving to line 1,234");
  assert.equal(jobStateLine(status("Running", job({})), null)?.text, "Running from line 1,234");
  assert.equal(jobStateLine(status("Paused", job({})), null)?.text, "Paused");
  assert.equal(
    jobStateLine(status("Done", job({ line: 4000 }), { state: { name: "Done", result: "Completed" } }), null)?.text,
    "Completed, lines 1,234 to 4,000",
  );
  assert.equal(jobStateLine(status("Running", { job_id: "j", line: 3, lines: 9, elapsed_ms: 0 }), null)?.text, "Running");
});

test("W74: another app reads a restart that ended before its line muted, not as a failure", () => {
  const line = controlsLine(link(status("Idle", null, { detail: "Not started: Continue from line 1,234" })));
  assert.equal(line?.text, "Not started: Continue from line 1,234");
  assert.equal(line?.failure, false);
  assert.equal(line?.muted, true);
});

test("W74: the app that pressed Stop does not show the muted line, another app does", () => {
  const store = createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) });
  const ended = status("Idle", null, { detail: "Not started: Continue from line 1,234" }) as never;
  assert.equal(store.claim("a", "stop"), true);
  store.setStatus("a", ended);
  store.release("a");
  assert.equal(controlsLine(store.get("a")), null);
  store.setStatus("b", ended);
  assert.equal(controlsLine(store.get("b"))?.muted, true);
});

test("the job grid has one Tab stop: the focused row, else the selected one", () => {
  const rows = [row({ job_id: "sign", interrupted_at: 1249 }), row({ job_id: "a", interrupted_at: null }), row({ job_id: "b", interrupted_at: null })];
  assert.equal(tabStop(rows, "b", "a", "sign"), "sign");
  assert.equal(tabStop(rows, "b", "a", null), "b");
  assert.equal(tabStop(rows, null, "a", "gone"), "a");
  assert.equal(tabStop([], null, null, null), null);
});

test("criterion 1, ux U2: in Alarm only the causes the step clears are dropped; others stay", () => {
  const alarm = link(status("Alarm"));
  for (const cause of ["Work offset changed", "Stopped at a tool change"]) {
    assert.equal(continueCause(alarm, row({ restart_cause: cause }), true), cause);
  }
  assert.equal(continueCause(alarm, row({ restart_cause: null }), true), null);
  assert.equal(continueCause(alarm, row({ restart_cause: "Not homed" }), true), null);
});

test("criterion 1, ux U7: the Machine step shows on a machine that homes, laser and mill alike", () => {
  const homes = (homing: boolean | undefined) =>
    link(status("Idle"), { controller: { settings: { laser_mode: null, s_max: null, travel: null, homing } } });
  const notHomed = row({ restart_cause: "Not homed" });
  assert.equal(machineStep(homes(true), notHomed, false), "Not homed", "a laser that homes");
  assert.equal(continueCause(homes(true), notHomed, false), null);
  assert.equal(machineStep(homes(false), notHomed, true), null, "a mill that cannot home");
  assert.equal(continueCause(homes(false), notHomed, true), "Not homed", "stays a cause");
  assert.equal(machineStep(homes(undefined), notHomed, true), "Not homed", "unknown: a mill as before");
});

test("criterion 4: after a tool change Earlier ends at the first cut of this tool", () => {
  const points = [
    { line: 90, at: [0, 0] as [number, number], operation: "Drill", pass: 2, passes: 2 },
    { line: 60, at: [0, 0] as [number, number], operation: "Drill", pass: 1, passes: 2, after_change: true },
  ];
  assert.equal(earlierCause(row({ entry_points: points }), 0), null);
  assert.equal(earlierCause(row({ entry_points: points }), 1), "At the first cut of this tool");
  assert.equal(earlierCause(mapped, 2), "At the start of the job");
});

test("ux U1, U3, U6, U8, U11: the wiring of the bar, the checklist and the Frame row", () => {
  const read = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");
  const bar = read("components/ContinueBar.tsx");
  assert.match(read("components/panel/SafetyChecklist.tsx"), /data-context-bar/, "Home, Earlier and Later do not cancel the checklist");
  assert.match(read("components/panel/JobList.tsx"), /startCause\(entry, checklistRow, \{ \.\.\.open, mill \}\)/, "Confirm greys with the step");
  assert.match(read("components/panel/FrameRow.tsx"), /useContinueFlow/, "the Frame row places the head");
  assert.doesNotMatch(bar, /clearHead/, "the bar does not place the head");
  assert.match(bar, /event\.timeStamp/);
  assert.doesNotMatch(bar, /performance\.now\(\) - enabledAt/);
  assert.match(read("hooks/useContinueEscape.ts"), /defaultPrevented/);
  assert.equal(continueActionName(row(), 1234), "Continue from line 1,234, sign.gcode");
});

test("A5: a row without entry_points is an old connector's and takes restart; one with points takes continue", () => {
  assert.deepEqual(continueCall(row(), 1234), { kind: "restart", jobId: "sign", line: 1234 });
  assert.deepEqual(continueCall(mapped, 400), { kind: "continue", jobId: "sign", line: 400 });
});
