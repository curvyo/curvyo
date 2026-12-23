// `specs/x0k2-continue-job` slice 2 (ux-notes 2, 3, 6, 7, 11; criteria 11 to 15): the Workpiece step's
// form for a mill and a laser, its words, the changed axes, the shift of a reference confirm, when a
// confirm is cleared, the 400 ms guard on an injected clock, what the continue carries, and the
// Focus point cause while a reference step is open.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { continueCall, guardOpen } from "../src/lib/continueJob.ts";
import { readJobReferenceLabels, markerPoints } from "../src/lib/continueMarkers.ts";
import { startCause, confirmsOf } from "../src/lib/continueStart.ts";
import {
  NO_CONFIRM,
  NO_WORKPIECE,
  type WorkpieceState,
  axisText,
  clearedBy,
  confirmCause,
  confirmShift,
  referenceConfirm,
  referenceOpen,
  setUpConfirm,
  shiftText,
  workpieceCause,
  workpieceDescription,
  workpieceFields,
  workpieceStep,
} from "../src/lib/continueWorkpiece.ts";
import { NO_TOOL } from "../src/lib/continueTool.ts";
import { focusCause } from "../src/lib/focusPoint.ts";
import { CONFIRM_GUARD_MS, type ListEntry } from "../src/lib/jobList.ts";
import { continueCause } from "../src/lib/machineControls.ts";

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
const status = (name: string, extra: object = {}) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null, ...extra }) as never;
const link = (s: unknown, extra: object = {}) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    ...extra,
  }) as never;
const state = (over: Partial<WorkpieceState> = {}): WorkpieceState => ({ ...NO_WORKPIECE, ...over });

const moved = [
  { axis: "X" as const, old: 10, new: 12.5 },
  { axis: "Z" as const, old: -12, new: -27.35 },
];
const mill = row({ offset_change: moved, entry_points: [{ line: 1234, at: [1, 2], operation: "Pocket", pass: 1, passes: 2 }] });
const laser = row({ reference: [12, 40], run_offset: [0, 0] });

test("criterion 11: a changed offset on a mill is the Workpiece step with the changed axes, old and new, never a cause", () => {
  const step = workpieceStep(mill, true, state());
  assert.equal(step?.kind, "mill");
  assert.equal(step?.state, "open");
  assert.equal(step?.word, "Work offset changed");
  assert.deepEqual(step?.axes, ["X 10.000 → 12.500", "Z −12.000 → −27.350"]);
  assert.equal(workpieceDescription(step!), "Work offset changed. X 10.000 → 12.500, Z −12.000 → −27.350");
  // The connector sends no cause for it any more: the button opens the flow.
  assert.equal(continueCause(link(status("Idle")), mill, true), null);
  assert.equal(axisText({ axis: "Y", old: 0, new: -0.0004 }), "Y 0.000 → 0.000");
});

test("criterion 12: Start waits with \"Work offset changed\" until Workpiece is set up, one confirm of the live offset", () => {
  const idle = link(status("Idle", { work_offset: [12.5, 0, -27.35], homed: true }));
  const flow = { mill: true, workpiece: state(), tool: NO_TOOL };
  assert.equal(startCause(idle, mill, flow), "Work offset changed");
  const confirm = setUpConfirm((idle as { status: never }).status)!;
  assert.deepEqual(confirm.offset, [12.5, 0, -27.35]);
  const done = { ...flow, workpiece: state({ confirm }) };
  assert.equal(startCause(idle, mill, done), null);
  assert.equal(workpieceStep(mill, true, done.workpiece)?.word, "Workpiece set up");
  // It goes with the continue, and with nothing else.
  const call = continueCall(mill, 1234, confirmsOf(mill, done));
  assert.deepEqual(call, { kind: "continue", jobId: "sign", line: 1234, workpiece: [12.5, 0, -27.35] });
  assert.deepEqual(continueCall(mill, 1234, confirmsOf(mill, flow)), { kind: "continue", jobId: "sign", line: 1234 });
  assert.deepEqual(workpieceFields(NO_CONFIRM), {});
});

test("criterion 12: the confirm ignores presses for 400 ms after it appeared (injected clock)", () => {
  assert.equal(CONFIRM_GUARD_MS, 400);
  assert.equal(guardOpen(null, 10_000, CONFIRM_GUARD_MS), false, "not appeared yet");
  assert.equal(guardOpen(1_000, 1_399, CONFIRM_GUARD_MS), false);
  assert.equal(guardOpen(1_000, 1_400, CONFIRM_GUARD_MS), true);
  // The press of Workpiece moved and the first confirm cannot be one gesture: the confirm's guard
  // starts when it appears, in the place of the pressed button.
  assert.equal(guardOpen(2_000, 2_050, CONFIRM_GUARD_MS), false);
});

test("criterion 13: an unchanged offset asks nothing: no step on a mill, \"Workpiece in place\" on a laser", () => {
  assert.equal(workpieceStep(row({ offset_change: [] }), true, state()), null);
  assert.equal(workpieceStep(row(), true, state()), null);
  const step = workpieceStep(laser, false, state());
  assert.equal(step?.state, "in_place");
  assert.equal(step?.word, null);
  assert.equal(workpieceCause(step), null, "done with a button never greys Start");
  assert.equal(startCause(link(status("Idle")), laser, { mill: false, workpiece: state(), tool: NO_TOOL }), null);
});

test("criterion 14: a laser's step opens on Workpiece moved or a changed offset and shows the reference point", () => {
  const pressed = workpieceStep(laser, false, state({ moved: true }));
  assert.equal(pressed?.state, "open");
  assert.equal(pressed?.word, "Workpiece moved");
  assert.deepEqual(pressed?.reference, [12, 40]);
  assert.equal(referenceOpen(pressed), true);
  assert.equal(workpieceCause(pressed), "Workpiece moved");
  assert.equal(workpieceDescription(pressed!), "Workpiece moved. Reference point X 12.000, Y 40.000");
  const changed = workpieceStep({ ...laser, offset_change: [{ axis: "X", old: 0, new: 3 }] }, false, state());
  assert.equal(changed?.word, "Work offset changed");
  assert.equal(referenceOpen(changed), true);
  assert.equal(referenceOpen(workpieceStep(laser, false, state())), false, "done: no marker");
  assert.equal(referenceOpen(workpieceStep(mill, true, state())), false, "a mill has no marker");
});

test("criterion 14, 25: the confirm takes the head's machine XY of an Idle status; the shift is m - (p + run_offset)", () => {
  const idle = status("Idle", { machine_position: [100.5, 50, 0], work_offset: [100, 50, 0] });
  const confirm = referenceConfirm(idle)!;
  assert.deepEqual(confirm.at, [100.5, 50]);
  assert.deepEqual(confirm.seen, [100, 50, 0]);
  const withRun = row({ reference: [12, 40], run_offset: [100, 10.2] });
  const shift = confirmShift(withRun, [112.5, 50])!;
  assert.ok(Math.abs(shift[0] - 0.5) < 1e-9 && Math.abs(shift[1] + 0.2) < 1e-9, `${shift}`);
  assert.equal(confirmShift(row({ reference: [12, 40] }), [1, 1]), null, "no run offset: the connector's own");
  const done = workpieceStep(withRun, false, state({ confirm }));
  assert.equal(done?.state, "confirmed");
  assert.equal(done?.word, "Reference set");
  assert.deepEqual(workpieceFields(confirm), { references: [[100.5, 50]] });
  assert.deepEqual(continueCall(withRun, 7, { workpiece: state({ confirm }), measured: false }), { kind: "continue", jobId: "sign", line: 7, references: [[100.5, 50]] });
  // Within 0.01 mm it reads "Reference set" alone; else the shift in the head's terms.
  assert.equal(shiftText([0.004, -0.009]), null);
  assert.equal(shiftText([1.24, -0.38]), "Shift X 1.240, Y −0.380 mm");
});

test("criterion 14: the confirm is greyed \"Machine is moving\" while the head moves and takes no position then", () => {
  assert.equal(confirmCause(status("Idle", { machine_position: [0, 0, 0] })), null);
  assert.equal(confirmCause(status("Jogging", { machine_position: [0, 0, 0] })), "Machine is moving");
  assert.equal(confirmCause(status("Running", { machine_position: [0, 0, 0] })), "Machine is moving");
  assert.equal(confirmCause(status("Idle")), "No position from the machine");
  assert.equal(confirmCause(null), "No position from the machine");
  assert.equal(referenceConfirm(status("Jogging", { machine_position: [0, 0, 0] })), null);
  assert.equal(setUpConfirm(status("Idle")), null, "no offset known: nothing to confirm");
});

test("criterion 15: a head that moved or an offset that changed after the confirm clears it with its word", () => {
  const confirm = { offset: null, at: [100, 50] as [number, number], seen: [100, 50, 0] as [number, number, number] };
  const at = (position: number[], offset = [100, 50, 0]) => status("Idle", { machine_position: position, work_offset: offset });
  assert.equal(clearedBy(confirm, at([100.009, 50])), null);
  assert.equal(clearedBy(confirm, at([100.02, 50])), "Head moved from the reference point");
  assert.equal(clearedBy(confirm, at([100, 50], [101, 50, 0])), "Work offset changed");
  assert.equal(clearedBy(confirm, status("Idle")), null, "no reading: the connector decides at Start");
  const mill = { offset: [12.5, 0, -27.35] as [number, number, number], at: null, seen: null };
  assert.equal(clearedBy(mill, status("Idle", { work_offset: [12.5, 0, -27.35] })), null);
  assert.equal(clearedBy(mill, status("Idle", { work_offset: [12.5, 0.2, -27.35] })), "Work offset changed");
  // The cleared step returns open with the word, the confirm gone.
  const back = workpieceStep(laser, false, state({ cleared: "Head moved from the reference point" }));
  assert.equal(back?.state, "open");
  assert.equal(back?.word, "Head moved from the reference point");
  assert.equal(workpieceStep(mill_row(), true, state({ cleared: "Work offset changed" }))?.state, "open");
});

function mill_row(): ListEntry {
  return row({ offset_change: [{ axis: "X", old: 0, new: 1 }] });
}

test("A4: an older connector sends no reference point: the laser offers no step, the mill is unchanged", () => {
  assert.equal(workpieceStep(row(), false, state({ moved: true })), null);
  assert.equal(workpieceStep(row({ offset_change: [{ axis: "X", old: 0, new: 1 }] }), false, state()), null);
});

test("adrs X6: a job in another work system keeps the connector's cause and shows no step", () => {
  const g55 = row({ restart_cause: "Work offset changed", offset_change: moved });
  assert.equal(workpieceStep(g55, true, state()), null);
  assert.equal(continueCause(link(status("Idle")), g55, true), "Work offset changed");
});

test("ux-notes X25: the Z of this flow's own measurement is no change, except on a sensor job", () => {
  const zOnly = row({ offset_change: [{ axis: "Z", old: -12, new: -27.35 }] });
  assert.equal(workpieceStep(zOnly, true, state())?.state, "open");
  assert.equal(workpieceStep(zOnly, true, state({ measured: true })), null);
  assert.equal(workpieceStep(zOnly, true, state({ measured: true, sensor: true }))?.state, "open");
  const both = workpieceStep(mill, true, state({ measured: true }));
  assert.deepEqual(both?.axes, ["X 10.000 → 12.500"]);
});

test("ux-notes 6 (X28, X49): Focus point is greyed \"Continue job\" while a reference step is open", () => {
  const homed = link(status("Idle", { homed: true }));
  assert.equal(focusCause(homed, null, { jog: false, focus: false }), null);
  assert.equal(focusCause(homed, null, { jog: false, focus: false }, true), "Continue job");
  assert.equal(focusCause(link(status("Idle")), null, { jog: false, focus: false }, true), "Not homed", "a machine cause comes first");
});

test("ux-notes 6: the session's labels are read, a marker's points go flat, malformed text is nothing", () => {
  const labels = readJobReferenceLabels('[{"text":"Reference 1","x":10,"y":20,"next":true},{"text":"Reference 2","x":1,"y":2,"next":false},{"text":3}]');
  assert.deepEqual(labels.map((l) => l.text), ["Reference 1", "Reference 2"]);
  assert.deepEqual(readJobReferenceLabels("nope"), []);
  assert.deepEqual(markerPoints([[1, 2]]), [1, 2]);
});

test("wiring: the bar opens the step in place, the head ring stays off, the canvas draws the labels", () => {
  const bar = readFileSync(new URL("../src/components/ContinueBar.tsx", import.meta.url), "utf8");
  assert.match(bar, /markers\(markerPoints\(refPoints\), refNext\)/);
  assert.match(bar, /setReferenceOpen\(refOpen\)/);
  assert.match(bar, /clearedBy\(flow\.workpiece\.confirm, liveStatus, cannotHome\(entry\)\)/);
  const frameRow = readFileSync(new URL("../src/components/panel/FrameRow.tsx", import.meta.url), "utf8");
  assert.match(frameRow, /continueFlow !== null && !continueFlow\.referenceOpen/);
  const canvas = readFileSync(new URL("../src/components/Canvas.tsx", import.meta.url), "utf8");
  assert.match(canvas, /<JobReferenceLabels getSession=/);
});
