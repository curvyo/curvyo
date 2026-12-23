// `specs/x0k2-continue-job` slice 8 (criterion 40, ux-notes X38): a mill whose job cut its two reference
// spots is continued like a laser's pair: Workpiece in place with Workpiece moved, Head is on 1 and 2. A
// write of the offset's Z clears nothing, a write of X or Y clears both confirms; a mill without the pair keeps
// its "Workpiece is set up" step.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  NO_WORKPIECE,
  clearedBy,
  confirmGiven,
  headOnIndex,
  referenceConfirm,
  secondConfirm,
  workpieceFields,
  workpieceStep,
} from "../src/lib/continueWorkpiece.ts";
import { type ListEntry } from "../src/lib/jobList.ts";

const MILL_PAIR: ListEntry = {
  job_id: "parts",
  name: "parts.nc",
  lines: 400,
  bytes: 4000,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 120,
  restart_line: 100,
  run_offset: [0, 0],
  references: [
    [-120, -100],
    [-40, -100],
  ],
};

const status = (position: [number, number, number], offset: [number, number, number]) =>
  ({ type: "Status", state: { name: "Idle" }, job: null, alarm: null, position: null, machine_position: position, work_offset: offset, homed: true }) as never;

test("a mill with its two spots shows Workpiece in place, and Workpiece moved opens the two points", () => {
  const step = workpieceStep(MILL_PAIR, true, NO_WORKPIECE);
  assert.equal(step?.kind, "reference");
  assert.equal(step?.state, "in_place");
  const moved = workpieceStep(MILL_PAIR, true, { ...NO_WORKPIECE, moved: true });
  assert.equal(moved?.state, "open");
  assert.equal(headOnIndex(moved), 1);
  assert.deepEqual(moved?.references, MILL_PAIR.references);
});

test("an X change asks, with Workpiece is set up and Workpiece moved side by side", () => {
  const x = { ...MILL_PAIR, offset_change: [{ axis: "X" as const, old: 1, new: 2.5 }] };
  const step = workpieceStep(x, true, NO_WORKPIECE);
  assert.equal(step?.state, "open");
  assert.equal(step?.word, "Work offset changed");
  assert.equal(step?.setUp, true);
  assert.equal(headOnIndex(step), null, "no Head is on yet");
  const moved = workpieceStep(x, true, { ...NO_WORKPIECE, moved: true });
  assert.equal(moved?.setUp, undefined);
  assert.equal(headOnIndex(moved), 1, "Workpiece moved turns into Head is on 1");
});

test("a Z-only change asks until Workpiece moved was pressed, as the connector refuses it without both confirms", () => {
  const z = { ...MILL_PAIR, offset_change: [{ axis: "Z" as const, old: 1, new: 2.5 }] };
  const asking = workpieceStep(z, true, NO_WORKPIECE);
  assert.equal(asking?.state, "open");
  assert.equal(asking?.setUp, true);
  assert.deepEqual(asking?.axes, ["Z 1.000 → 2.500"]);
  const moved = workpieceStep(z, true, { ...NO_WORKPIECE, moved: true });
  assert.equal(moved?.word, "Workpiece moved", "the Z is set again at the machine");
  assert.deepEqual(moved?.axes, []);
  const sensor = workpieceStep(z, true, { ...NO_WORKPIECE, moved: true, sensor: true });
  assert.equal(sensor?.word, "Work offset changed", "on a sensor job Z stays the owner's");
});

test("Workpiece is set up on a mill pair is a done form and sends the offset", () => {
  const x = { ...MILL_PAIR, offset_change: [{ axis: "X" as const, old: 1, new: 2.5 }] };
  const confirm = { offset: [2.5, 0, 0] as [number, number, number], at: null, seen: null };
  const step = workpieceStep(x, true, { ...NO_WORKPIECE, confirm });
  assert.equal(step?.state, "confirmed");
  assert.equal(step?.word, "Workpiece set up");
  assert.deepEqual(workpieceFields(confirm), { workpiece: [2.5, 0, 0] });
});

test("the done form of both confirms names the Z that was written", () => {
  const z = { ...MILL_PAIR, offset_change: [{ axis: "Z" as const, old: -12, new: -11.85 }] };
  const first = referenceConfirm(status([-120, -100, 0], [0, 0, -12]), true, true)!;
  const both = secondConfirm(first, status([-40, -100, 0], [0, 0, -12]))!;
  const step = workpieceStep(z, true, { ...NO_WORKPIECE, moved: true, confirm: both });
  assert.equal(step?.state, "confirmed");
  assert.equal(step?.word, "Reference set");
  assert.deepEqual(step?.axes, ["Z −12.000 → −11.850"]);
  const sensor = workpieceStep(z, true, { ...NO_WORKPIECE, moved: true, sensor: true, confirm: both });
  assert.equal(sensor?.state, "open", "the connector refuses a sensor job's Z change");
  assert.equal(sensor?.movedDone, true, "Workpiece moved was pressed already: only Workpiece is set up is offered");
});

test("a Z write clears no confirm, an X or Y write clears both", () => {
  const first = referenceConfirm(status([-120, -100, 0], [0, 0, 1]), true, true)!;
  const both = secondConfirm(first, status([-40, -100, 0], [0, 0, 1]))!;
  assert.equal(confirmGiven(both), true);
  assert.equal(clearedBy(both, status([-40, -100, 0], [0, 0, 2.4])), null);
  assert.equal(clearedBy(both, status([-40, -100, 0], [0.5, 0, 1])), "Work offset changed");
  const laser = referenceConfirm(status([-120, -100, 0], [0, 0, 1]), true)!;
  assert.equal(clearedBy(laser, status([-120, -100, 0], [0, 0, 2.4])), "Work offset changed", "a laser's offset is all its own");
});

test("the continue carries the two machine points and no offset", () => {
  const first = referenceConfirm(status([-120, -100, 0], [0, 0, 1]), true, true)!;
  const both = secondConfirm(first, status([-40, -100, 0], [0, 0, 1]))!;
  assert.deepEqual(workpieceFields(both), {
    references: [
      [-120, -100],
      [-40, -100],
    ],
  });
});

test("a mill without the pair keeps its Workpiece is set up step", () => {
  const plain: ListEntry = { ...MILL_PAIR, references: undefined, offset_change: [{ axis: "X" as const, old: 1, new: 2 }] };
  const step = workpieceStep(plain, true, NO_WORKPIECE);
  assert.equal(step?.kind, "mill");
  assert.equal(step?.state, "open");
});
