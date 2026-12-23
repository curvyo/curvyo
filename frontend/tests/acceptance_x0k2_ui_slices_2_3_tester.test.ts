// Acceptance tests of `specs/x0k2-continue-job/specification.md` criteria 11 to 19 and `ux-notes.md`
// sections 2, 3, 6, 7, 8 and 11 (slices 2 and 3, app side). The expectations were written from the
// spec text first; the call shapes below were adapted to the exported signatures after a first run
// that failed only on those shapes (see the tester report).
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { type ListEntry, CONFIRM_GUARD_MS } from "../src/lib/jobList.ts";
import { continueCause, machineStep } from "../src/lib/machineControls.ts";
import {
  NO_CONFIRM,
  NO_WORKPIECE,
  clearedBy,
  confirmCause,
  referenceConfirm,
  setUpConfirm,
  shiftText,
  workpieceCause,
  workpieceFields,
  workpieceStep,
  type WorkpieceConfirm,
  type WorkpieceState,
} from "../src/lib/continueWorkpiece.ts";
import {
  NO_TOOL,
  type ToolRun,
  begin,
  entryWaits,
  interrupted,
  isMeasured,
  toolRows,
  toolStartCause,
  toolStep,
  zNotSet,
  refusesTool,
  Z_NOT_SET,
} from "../src/lib/continueTool.ts";

const MINUS = "−";

const row = (over: Partial<ListEntry> = {}): ListEntry =>
  ({
    job_id: "box",
    name: "box.gcode",
    lines: 4000,
    bytes: 4301,
    sent_by: "Phone",
    position: 0,
    interrupted_at: 1249,
    restart_line: 1234,
    ...over,
  }) as ListEntry;

// A Status message as the connector sends it (the wire fields the app reads).
const status = (over: Record<string, unknown> = {}) =>
  ({
    type: "Status",
    state: { name: "Idle" },
    job: null,
    position: null,
    alarm: null,
    machine_position: [10, 20, -5],
    work_offset: [10, 20, -2],
    ...over,
  }) as never;
const link = (s: unknown, extra: object = {}) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    ...extra,
  }) as never;
const homed = (s: unknown = status()) =>
  link(s, { controller: { settings: { laser_mode: null, s_max: null, travel: null, homing: true } } });

const state = (over: Partial<WorkpieceState> = {}): WorkpieceState => ({ ...NO_WORKPIECE, ...over });

// ---- Criterion 11: a changed work offset on a mill is a step, not a refusal --------------------

test("criterion 11: a mill whose work offset changed is no refusal and the step shows old and new axes", () => {
  const changed = row({
    offset_change: [
      { axis: "X", old: 10.0, new: 12.5 },
      { axis: "Z", old: -2.0, new: -1.5 },
    ],
  });
  assert.equal(continueCause(homed(), changed, true), null, "no 'Work offset changed' refusal on a mill");
  const step = workpieceStep(changed, true, NO_WORKPIECE);
  assert.ok(step, "the Workpiece step is shown");
  assert.equal(step.kind, "mill");
  assert.equal(step.state, "open");
  assert.equal(step.word, "Work offset changed");
  assert.ok(step.axes.some((a) => a.includes("X 10.000 → 12.500")), `X old and new: ${step.axes.join(" | ")}`);
  assert.ok(step.axes.some((a) => a.includes(`Z ${MINUS}2.000 → ${MINUS}1.500`)), `negatives use U+2212: ${step.axes.join(" | ")}`);
});

test("criterion 11: a changed machine position alone is a Machine matter, the Workpiece step stays hidden", () => {
  const moved = row({ restart_cause: "Not homed", offset_change: [] });
  assert.equal(machineStep(link(status()), moved, true), "Not homed");
  assert.equal(workpieceStep(moved, true, NO_WORKPIECE), null);
});

// ---- Criterion 12: one press, Start greyed until then -----------------------------------------

test("criterion 12: Start is greyed with the step's word until Workpiece is set up is pressed, then clears", () => {
  assert.equal(CONFIRM_GUARD_MS, 400, "the one-press guard is 400 ms");
  const changed = row({ offset_change: [{ axis: "X", old: 10, new: 12.5 }] });
  const open = workpieceStep(changed, true, NO_WORKPIECE);
  assert.equal(workpieceCause(open), "Work offset changed", "Start greyed with the open word");
  const confirm = setUpConfirm(status());
  assert.deepEqual(confirm?.offset, [10, 20, -2], "the press records the controller's offset");
  const after = workpieceStep(changed, true, state({ confirm: confirm ?? NO_CONFIRM }));
  assert.equal(after?.state, "confirmed");
  assert.equal(workpieceCause(after), null, "Start is no longer greyed by the step");
});

test("criterion 12: the confirmed offset is what ContinueJob.workpiece carries", () => {
  const confirm: WorkpieceConfirm = { offset: [12.5, 5.0, -1.5], at: null, seen: null };
  assert.deepEqual(workpieceFields(confirm), { workpiece: [12.5, 5.0, -1.5] }, "matches command_continue_job_workpiece.json");
  assert.deepEqual(workpieceFields(NO_CONFIRM), {});
});

// ---- Criterion 13: unchanged and proven: nothing is asked ---------------------------------------

test("criterion 13: an unchanged offset on a homed mill shows no Workpiece step and no cause", () => {
  const same = row({ offset_change: [] });
  assert.equal(workpieceStep(same, true, NO_WORKPIECE), null);
  assert.equal(continueCause(homed(), same, true), null);
});

// ---- Criterion 14: laser reference step -----------------------------------------------------------

test("criterion 14: a laser row carrying a reference shows Workpiece in place as done, and asks nothing", () => {
  const laser = row({ reference: [40.0, 12.25], offset_change: [] });
  const step = workpieceStep(laser, false, NO_WORKPIECE);
  assert.ok(step, "the laser step is offered when the row carries a reference");
  assert.equal(step.kind, "reference");
  assert.equal(step.state, "in_place", "done at the opening");
  assert.equal(step.word, null, "word is 'Workpiece in place' (no open word)");
  assert.equal(workpieceCause(step), null, "Start is not greyed");
  assert.equal(continueCause(homed(), laser, false), null);
});

test("criterion 14: Workpiece moved opens the step with the reference point; Start is greyed 'Workpiece moved'", () => {
  const laser = row({ reference: [40.0, 12.25], offset_change: [] });
  const opened = workpieceStep(laser, false, state({ moved: true }));
  assert.equal(opened?.state, "open");
  assert.equal(opened?.word, "Workpiece moved");
  assert.deepEqual(opened?.reference, [40.0, 12.25], "the marker sits on the connector's work XY");
  assert.equal(workpieceCause(opened), "Workpiece moved");
});

test("criterion 14: the reference confirm takes the head's machine XY from an Idle status and shows the shift", () => {
  const laser = row({ reference: [40.0, 12.25], offset_change: [] });
  const confirm = referenceConfirm(status({ machine_position: [141.5, 62.25, -5] }));
  assert.deepEqual(confirm?.at, [141.5, 62.25]);
  assert.deepEqual(workpieceFields(confirm ?? NO_CONFIRM), { references: [[141.5, 62.25]] }, "matches command_continue_job_reference.json");
  const done = workpieceStep(laser, false, state({ moved: true, confirm: confirm ?? NO_CONFIRM }));
  assert.equal(done?.state, "confirmed");
  assert.equal(workpieceCause(done), null);
  assert.equal(shiftText([1.24, -0.38]), `Shift X 1.240, Y ${MINUS}0.380 mm`);
});

test("criterion 14 (A4): an older connector that sends no reference shows no laser Workpiece step", () => {
  assert.equal(workpieceStep(row({ offset_change: [] }), false, NO_WORKPIECE), null);
});

test("criterion 14: while the confirm is moving the Head is on the point reads 'Machine is moving'", () => {
  assert.equal(referenceConfirm(status({ state: { name: "Jogging" } })), null);
  assert.equal(confirmCause(status({ state: { name: "Jogging" } })), "Machine is moving");
});

// ---- Criterion 15: a moved head or a changed offset clears the confirm -----------------------------

test("criterion 15: the head leaving the confirmed point by more than 0.01 mm clears it; 0.005 mm does not", () => {
  const confirm: WorkpieceConfirm = { offset: null, at: [141.5, 62.25], seen: [10, 20, -2] };
  assert.equal(clearedBy(confirm, status({ machine_position: [141.52, 62.25, -5] })), "Head moved from the reference point");
  assert.equal(clearedBy(confirm, status({ machine_position: [141.505, 62.25, -5] })), null);
});

test("criterion 15: an offset change after the mill confirm clears it and the step returns open", () => {
  const confirm: WorkpieceConfirm = { offset: [10, 20, -2], at: null, seen: null };
  assert.equal(clearedBy(confirm, status({ work_offset: [10, 21, -2] })), "Work offset changed");
  assert.equal(clearedBy(confirm, status({ work_offset: [10, 20, -2] })), null);
});

// ---- Criteria 16 to 19 (slice 3): the Tool step ------------------------------------------------

test("criterion 16: a mill with a tool shows Same tool as done with New tool, and Start does not wait", () => {
  const mill = row({});
  const step = toolStep(mill, true, NO_TOOL);
  assert.equal(step?.form, "same");
  assert.equal(step?.word, "Same tool");
  assert.equal(step?.button, "New tool");
  assert.equal(toolStartCause(mill, true, NO_TOOL), null, "'Same tool' never greys Start");
});

test("criterion 16: a stop at a tool change opens the Tool step with New tool and the Entry group waits", () => {
  const atChange = row({ tool_need: "stopped_at_change" });
  const step = toolStep(atChange, true, NO_TOOL);
  assert.equal(step?.form, "need");
  assert.equal(step?.word, "Stopped at a tool change");
  assert.equal(step?.button, "New tool");
  assert.equal(entryWaits(atChange, false), true, "Entry reads 'Stopped at a tool change' until measured");
  assert.equal(entryWaits(atChange, true), false);
  assert.equal(toolStartCause(atChange, true, NO_TOOL), "Tool not measured", "Start waits for the Tool step");
});

test("criterion 16: a stop at a change never shows Same tool, and the Tool step reads its opening state from tool_need only", () => {
  const atChange = row({ tool_need: "stopped_at_change", restart_cause: "Stopped at a tool change" });
  assert.notEqual(toolStep(atChange, true, NO_TOOL)?.word, "Same tool");
  assert.equal(continueCause(homed(), atChange, true), null, "continueCause leaves tool_need words to the Tool step");
});

test("criterion 17: a sensor job without a stored length opens with Tool not measured and Measure; Start is greyed", () => {
  const missing = row({ tool_need: "length_missing" });
  const step = toolStep(missing, true, NO_TOOL);
  assert.equal(step?.word, "Tool not measured");
  assert.equal(step?.button, "Measure");
  assert.equal(toolStartCause(missing, true, NO_TOOL), "Tool not measured");
});

test("criterion 17: after New tool with the measurement not finished, Start is greyed 'Tool not measured'", () => {
  const run = begin("manual");
  assert.equal(isMeasured(run), false);
  assert.equal(toolStartCause(row({ tool_need: "stopped_at_change" }), true, run), "Tool not measured");
});

test("criterion 17: a refused Start 'Z not set since the stop' returns the Tool step to Z is set in the failed look", () => {
  assert.equal(refusesTool(Z_NOT_SET), true);
  const run = zNotSet(begin("manual"));
  const step = toolStep(row({ tool_need: "stopped_at_change" }), true, run);
  assert.equal(step?.form, "rows");
  assert.equal(step?.word, "Z not set since the stop");
  assert.equal(toolRows("manual")[0]?.label, "Z is set", "the first row of scenario A is Z is set");
  assert.equal(isMeasured(run), false);
});

test("criterion 18: a laser job shows no Tool step, and so does a laser whose row says stopped at a change", () => {
  assert.equal(toolStep(row({ tool_need: "stopped_at_change" }), false, NO_TOOL), null);
  assert.equal(toolStep(row(), false, NO_TOOL), null);
  assert.equal(toolStartCause(row({ tool_need: "length_missing" }), false, NO_TOOL), null);
});

test("criterion 19: a stop during the measurement discards the result and starts at the first row, never Same tool", () => {
  const halfway = { ...begin("plate"), done: 2, measuring: true } as ToolRun;
  const back = interrupted(halfway);
  assert.equal(back.done, 0, "the measurement starts again at its first row");
  assert.equal(back.measuring, false);
  const step = toolStep(row({ tool_need: "stopped_at_change" }), true, back);
  assert.equal(step?.form, "rows", "the Tool step stays on the rows");
  assert.notEqual(step?.word, "Same tool");
  assert.equal(step?.current, 0);
});

test("criterion 19: an interrupted run that was never pressed stays untouched", () => {
  assert.equal(interrupted(NO_TOOL), NO_TOOL);
});
