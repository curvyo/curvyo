// `specs/x0k2-continue-job` slice 4 (ux-notes 2, 3, 4, 9; criteria 20 to 22): the Machine step of a
// machine without limit switches (`$22=0` as the controller reported it), the Workpiece step that
// proves its position, "Position is your word", the causes that stay causes, and the machine that
// homes, whose flow does not change.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { continueCall } from "../src/lib/continueJob.ts";
import { confirmsOf, startCause } from "../src/lib/continueStart.ts";
import { NO_TOOL } from "../src/lib/continueTool.ts";
import {
  NO_WORKPIECE,
  type WorkpieceState,
  clearedBy,
  confirmGiven,
  referenceConfirm,
  setUpConfirm,
  workpieceCause,
  workpieceDescription,
  workpieceStep,
} from "../src/lib/continueWorkpiece.ts";
import type { ListEntry } from "../src/lib/jobList.ts";
import { cannotHome, continueCause, machineStep, positionIsYourWord } from "../src/lib/machineControls.ts";

const row = (over: Partial<ListEntry> = {}): ListEntry => ({
  job_id: "part",
  name: "part.nc",
  lines: 4000,
  bytes: 4301,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 1249,
  restart_line: 1234,
  ...over,
});
const status = (name: string, extra: object = {}) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null, ...extra }) as never;
const link = (s: unknown, homing: boolean | null | undefined, extra: object = {}) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    controller: homing === undefined ? null : { settings: { homing } },
    ...extra,
  }) as never;
const state = (over: Partial<WorkpieceState> = {}): WorkpieceState => ({ ...NO_WORKPIECE, ...over });

const unknownMill = row({ restart_cause: "Position unknown", entry_points: [{ line: 1234, at: [1, 2] }] });
const unknownLaser = row({ restart_cause: "Position unknown", reference: [12, 40], run_offset: [0, 0] });
const idle = status("Idle", { work_offset: [1, 2, -3], machine_position: [-60, -10, 0], homed: false });

test("criterion 20: a machine that cannot home has no Home; the lost position is a step with no control", () => {
  const entry = link(idle, false);
  assert.equal(cannotHome(entry), true);
  assert.equal(machineStep(entry, unknownMill, true), "Position unknown");
  assert.equal(machineStep(entry, unknownLaser, false), "Position unknown", "a laser has it too");
  // Not a cause of Continue job: one press in the flow clears it.
  assert.equal(continueCause(entry, unknownMill, true), null);
  assert.equal(continueCause(entry, unknownLaser, false), null);
  // Nothing asked after a plain Stop or a crash at rest: the connector sends no cause.
  assert.equal(machineStep(entry, row(), true), null);
  assert.equal(machineStep(link(status("Homing"), false), row(), true), null, "no Homing step without homing");
});

test("criterion 20: in Alarm the Machine group offers Unlock and Alarm is no cause", () => {
  const entry = link(status("Alarm"), false);
  assert.equal(machineStep(entry, row({ restart_cause: "Alarm" }), true), "Alarm");
  assert.equal(machineStep(entry, row({ restart_cause: "Alarm" }), false), "Alarm");
  assert.equal(continueCause(entry, row({ restart_cause: "Alarm" }), true), null);
  assert.equal(startCause(entry, row({ restart_cause: "Alarm" }), { mill: true, workpiece: state(), tool: NO_TOOL }), "Alarm");
});

test("criterion 20: the Workpiece step opens by itself on Position unknown, also with an unchanged offset", () => {
  const mill = workpieceStep(unknownMill, true, state());
  assert.equal(mill?.kind, "mill");
  assert.equal(mill?.state, "open");
  assert.equal(mill?.word, "Position unknown");
  assert.equal(workpieceCause(mill), "Position unknown");
  assert.equal(workpieceDescription(mill!), "Position unknown");
  const laser = workpieceStep(unknownLaser, false, state());
  assert.equal(laser?.kind, "reference");
  assert.equal(laser?.word, "Position unknown");
  assert.deepEqual(laser?.reference, [12, 40]);
  // A machine that homes shows nothing for the same row: the connector never sends the cause there.
  assert.equal(workpieceStep(row(), true, state()), null);
});

test("criterion 21: the confirm makes the position the owner's word and Start can go", () => {
  const entry = link(idle, false);
  const open = { mill: true, workpiece: state(), tool: NO_TOOL };
  assert.equal(startCause(entry, unknownMill, open), "Position unknown");
  const confirm = setUpConfirm((entry as { status: never }).status)!;
  assert.deepEqual(confirm.offset, [1, 2, -3]);
  const done = { ...open, workpiece: state({ confirm }) };
  assert.equal(confirmGiven(confirm), true);
  assert.equal(machineStep(entry, unknownMill, true, true), null);
  assert.equal(positionIsYourWord(entry, unknownMill, true), true);
  assert.equal(positionIsYourWord(entry, unknownMill, false), false);
  assert.equal(startCause(entry, unknownMill, done), null);
  // It goes with the continue, the offset the owner saw even though it did not change.
  assert.deepEqual(continueCall(unknownMill, 1234, confirmsOf(unknownMill, done)), {
    kind: "continue",
    jobId: "part",
    line: 1234,
    workpiece: [1, 2, -3],
  });
});

test("criterion 21: a laser without homing continues by its reference point; the homed flag is not claimed", () => {
  const entry = link(idle, false);
  const open = { mill: false, workpiece: state(), tool: NO_TOOL };
  assert.equal(startCause(entry, unknownLaser, open), "Position unknown");
  const confirm = referenceConfirm((entry as { status: never }).status)!;
  assert.deepEqual(confirm.at, [-60, -10]);
  const done = { ...open, workpiece: state({ confirm }) };
  assert.equal(startCause(entry, unknownLaser, done), null);
  assert.equal(positionIsYourWord(entry, unknownLaser, true), true);
  assert.deepEqual(continueCall(unknownLaser, 1234, confirmsOf(unknownLaser, done)), {
    kind: "continue",
    jobId: "part",
    line: 1234,
    references: [[-60, -10]],
  });
});

test("criterion 21: the causes the connector keeps stay causes of Continue job", () => {
  const entry = link(idle, false);
  for (const cause of ["Retract height unknown", "Tool change needs a homed machine"]) {
    assert.equal(continueCause(entry, row({ restart_cause: cause }), true), cause);
  }
});

test("criterion 22: a machine that homes keeps Not homed, Home and the old causes", () => {
  for (const homing of [true, undefined, null]) {
    const entry = link(idle, homing);
    assert.equal(cannotHome(entry), false, String(homing));
    const notHomed = row({ restart_cause: "Not homed" });
    assert.equal(machineStep(entry, notHomed, true), "Not homed", String(homing));
    assert.equal(positionIsYourWord(entry, row({ restart_cause: "Position unknown" }), true), false);
    // The word "Position unknown" is no step there: the connector never sends it, and the app does not guess.
    assert.equal(machineStep(entry, unknownMill, true), null, String(homing));
  }
  assert.equal(machineStep(link(status("Homing"), true), row(), true), "Homing");
  assert.equal(machineStep(link(status("Alarm"), true), row(), false), "Alarm");
  // An unknown capability on a laser keeps the old causes as they were.
  assert.equal(continueCause(link(idle, undefined), row({ restart_cause: "Not homed" }), false), "Not homed");
});

test("criterion 20 (review 2026-12-23): on a machine without homing an alarm after the confirm clears it", () => {
  const confirm = setUpConfirm(idle)!;
  // GRBL keeps G54 through a reset, so the offset alone never clears the confirm of a mill.
  assert.equal(clearedBy(confirm, status("Alarm", { work_offset: [1, 2, -3] }), true), "Position unknown");
  assert.equal(clearedBy(confirm, idle, true), null, "an idle machine keeps the confirm");
  assert.equal(clearedBy(confirm, status("Alarm", { work_offset: [1, 2, -3] }), false), null, "a machine that homes is as before");
  const laser = referenceConfirm(idle)!;
  assert.equal(clearedBy(laser, status("Alarm", { work_offset: [1, 2, -3], machine_position: [-60, -10, 0] }), true), "Position unknown");
});

test("ux-notes 9 (review 2026-12-23): the retract and change words are causes, not the waiting text", () => {
  const waiting = link(status("AwaitingLocalStart", { detail: "x" }), false);
  for (const cause of ["Retract height unknown", "Tool change needs a homed machine"]) {
    assert.equal(continueCause(waiting, row({ restart_cause: cause }), true), cause);
  }
});
