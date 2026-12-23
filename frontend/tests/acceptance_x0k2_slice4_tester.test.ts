// Acceptance tests of `specs/x0k2-continue-job/specification.md` criteria 20 to 22 and of
// `ux-notes.md` sections 2, 4 and 9 (slice 4, app side), written from those texts before reading the
// slice's implementation. A machine that cannot home reports `$22=0` as `controller.settings.homing`
// false; a machine whose setting is unknown keeps the flow of one that homes (criterion 22).
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { continueCause, machineStep, positionIsYourWord, POSITION_UNKNOWN } from "../src/lib/machineControls.ts";
import { NO_WORKPIECE, setUpConfirm, workpieceCause, workpieceStep } from "../src/lib/continueWorkpiece.ts";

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

const link = (s: unknown, homing: boolean | undefined) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    controller: { settings: { laser_mode: null, s_max: null, travel: null, homing } },
  }) as never;

const noHoming = (s: unknown = status()) => link(s, false);
const homing = (s: unknown = status()) => link(s, true);

// ---- Criterion 20: no Home on a machine that cannot home; the lost position is a step ----------

test("criterion 20: a mill without homing never shows 'Not homed' as its Machine step", () => {
  const entry = noHoming();
  assert.notEqual(machineStep(entry, row({ restart_cause: "Not homed" }), true), "Not homed", "no Home offered");
  assert.equal(machineStep(entry, row({ restart_cause: "Not homed" }), true), null, "no Machine step at all");
});

test("criterion 20: after a reset the lost position is the Position unknown step, with no control", () => {
  const entry = noHoming();
  const lost = row({ restart_cause: POSITION_UNKNOWN });
  assert.equal(POSITION_UNKNOWN, "Position unknown", "the word of ux-notes section 2");
  assert.equal(machineStep(entry, lost, true), POSITION_UNKNOWN, "the Machine group reads Position unknown");
  assert.equal(continueCause(entry, lost, true), null, "it is a step, not the cause of Continue job");
});

test("criterion 20: in Alarm on a machine without homing the Machine group reads Alarm (Unlock)", () => {
  const entry = link(status({ state: { name: "Alarm" } }), false);
  assert.equal(machineStep(entry, row(), true), "Alarm");
});

test("criterion 20: no Position unknown step after a plain Stop with the head in place", () => {
  const entry = noHoming();
  assert.equal(machineStep(entry, row(), true), null);
  assert.equal(workpieceStep(row(), true, NO_WORKPIECE), null, "no Workpiece step opens");
  assert.equal(continueCause(entry, row(), true), null, "Continue job is enabled");
});

test("criterion 20: a mill's Workpiece step opens by itself on Position unknown and Start waits for the confirm", () => {
  const lost = row({ restart_cause: POSITION_UNKNOWN });
  const open = workpieceStep(lost, true, NO_WORKPIECE);
  assert.ok(open, "the Workpiece step is shown");
  assert.equal(open.state, "open");
  assert.equal(open.word, POSITION_UNKNOWN);
  assert.equal(workpieceCause(open), POSITION_UNKNOWN, "Start is greyed until the confirm");
  const confirm = setUpConfirm(status());
  assert.deepEqual(confirm?.offset, [10, 20, -2], "the press records the controller's offset");
  const after = workpieceStep(lost, true, { ...NO_WORKPIECE, confirm: confirm ?? NO_WORKPIECE.confirm });
  assert.equal(after?.state, "confirmed");
  assert.equal(workpieceCause(after), null, "Start is no longer greyed by the step");
});

test("criterion 20: a laser without homing opens its reference step by itself on Position unknown", () => {
  const entry = noHoming();
  const laser = row({ restart_cause: POSITION_UNKNOWN, reference: [5, -5] } as Partial<ListEntry>);
  assert.equal(machineStep(entry, laser, false), POSITION_UNKNOWN);
  const step = workpieceStep(laser, false, NO_WORKPIECE);
  assert.ok(step, "the reference step is shown");
  assert.equal(step.kind, "reference");
  assert.equal(step.state, "open");
  assert.equal(step.word, POSITION_UNKNOWN);
});

// ---- Criterion 21: after the confirm: "Position is your word"; the change plan and the retract -----

test("criterion 21: after the Workpiece confirm the Machine group reads 'Position is your word'", () => {
  const entry = noHoming();
  const lost = row({ restart_cause: POSITION_UNKNOWN });
  assert.equal(positionIsYourWord(entry, lost, false), false, "not before the confirm");
  assert.equal(positionIsYourWord(entry, lost, true), true, "the owner's word after the confirm");
  assert.equal(machineStep(entry, lost, true, true), null, "the step is done");
});

test("criterion 21: a mill without homing and with no retract height shows 'Retract height unknown' as the cause", () => {
  const entry = noHoming();
  const cause = row({ restart_cause: "Retract height unknown" });
  assert.equal(continueCause(entry, cause, true), "Retract height unknown");
  assert.equal(machineStep(entry, cause, true), null, "it is a cause, not a Machine step");
});

test("criterion 21: a stored change plan on a machine without homing shows S7-C23's words, not Not homed", () => {
  const entry = noHoming();
  const plan = row({ restart_cause: "Tool change needs a homed machine" });
  assert.equal(continueCause(entry, plan, true), "Tool change needs a homed machine");
  assert.notEqual(continueCause(entry, plan, true), "Not homed");
});

test("criterion 21: the Workpiece confirm does not clear the tool change words", () => {
  const entry = noHoming();
  const plan = row({ restart_cause: "Tool change needs a homed machine" });
  assert.equal(positionIsYourWord(entry, plan, true), false, "no unknown position: not your word");
  assert.equal(continueCause(entry, plan, true), "Tool change needs a homed machine");
});

// ---- Criterion 22: a machine that homes, or one whose $22 is unknown, keeps its flow -------------

test("criterion 22: a machine that homes still shows 'Not homed' as its Machine step with Home", () => {
  const entry = homing();
  assert.equal(machineStep(entry, row({ restart_cause: "Not homed" }), true), "Not homed");
  assert.equal(continueCause(entry, row({ restart_cause: "Not homed" }), true), null, "the step clears it");
});

test("criterion 22: an unknown $22 keeps the mill's Not homed step as today", () => {
  const entry = link(status(), undefined);
  assert.equal(machineStep(entry, row({ restart_cause: "Not homed" }), true), "Not homed");
});

test("criterion 22: a machine that homes is not proven by the Workpiece confirm", () => {
  const entry = homing();
  assert.equal(positionIsYourWord(entry, row({ restart_cause: POSITION_UNKNOWN }), true), false);
});
