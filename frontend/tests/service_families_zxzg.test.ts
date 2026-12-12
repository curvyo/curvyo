// `specs/zxzg-machine-maintenance` slice 3, the page's pure logic: the counter lines of Spindle
// hours and Cut metres (criteria 29, 35), the Interval field per unit (UX notes 13.3, MU17), the
// strip's rows per family (MU16), a prepared Spindle hours task's accessible name (13.4) and the
// badge over machines of two families (36).
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type UnitTask,
  NOT_MEASURED,
  counterLine,
  counterText,
  dueTotal,
  historyLine,
  intervalFieldOf,
  intervalText,
  knownUnit,
  metres,
  pickName,
  tasksOf,
  unitRowBreaks,
} from "../src/lib/serviceState.ts";

const EN = "en-US";
const task = (unit: string, counted: number, interval: number, due = false): UnitTask => ({
  task_id: unit,
  name: unit,
  unit,
  interval,
  counted,
  since: "2026-12-09T09:00:00Z",
  history: [],
  due,
});

test("29 35 the counter lines use each unit's word", () => {
  assert.equal(counterText(task("spindle-hours", 11_520, 100), EN), "3.2 of 10 h");
  assert.equal(counterText(task("cut-metres", 12_400, 100), EN), "12.4 of 100 m");
  assert.equal(counterText(task("cut-metres", 101_200, 100, true), EN), "101.2 of 100 m");
  assert.equal(counterText(task("cut-metres", 0, 1_000_000), EN), "0.0 of 1,000,000 m");
  assert.match(counterLine(task("cut-metres", 400, 1), EN), /^0\.4 of 1 m · since /);
  // Stored in whole millimetres, shown rounded half up to 0.1 m.
  assert.equal(metres(1_249, EN), "1.2");
  assert.equal(metres(1_250, EN), "1.3");
  assert.equal(intervalText(task("cut-metres", 0, 100_000), EN), "100,000");
  assert.equal(intervalText(task("spindle-hours", 0, 5), EN), "0.5");
});

test("36 a history line of Cut metres and the badge over two families", () => {
  const entry = { at: "2026-12-09T09:00:00Z", counted: 400, interval: 1 };
  assert.match(historyLine(entry, "cut-metres", 2026, EN), / · 0\.4 of 1 m$/);
  const total = dueTotal([
    { id: "cnc", fingerprint: "A", tasks: [task("spindle-hours", 360, 1, true)] },
    { id: "cutter", fingerprint: "B", tasks: [task("cut-metres", 1_200, 1, true)] },
  ]);
  assert.equal(total, 2);
});

test("MU17 the Interval field says Spindle for Spindle hours and m for Cut metres", () => {
  assert.deepEqual(intervalFieldOf("spindle-hours"), { label: "Interval, spindle hours", prefix: "Spindle", suffix: "h" });
  assert.deepEqual(intervalFieldOf("cut-metres"), { label: "Interval, metres", prefix: "Interval", suffix: "m" });
  assert.deepEqual(intervalFieldOf("job-hours"), { label: "Interval, hours", prefix: "Interval", suffix: "h" });
  assert.equal(knownUnit("spindle-hours"), true);
  assert.equal(knownUnit("cut-metres"), true);
});

test("MU16 CNC and plotter break before Days; the laser keeps one row", () => {
  assert.deepEqual(unitRowBreaks(["job-hours", "spindle-hours", "days"]), ["spindle-hours"]);
  assert.deepEqual(unitRowBreaks(["job-hours", "cut-metres", "days"]), ["cut-metres"]);
  assert.deepEqual(unitRowBreaks(["job-hours", "days"]), []);
  assert.deepEqual(unitRowBreaks(["days"]), []);
});

test("13.4 a prepared Spindle hours task names its unit; the others keep the shown words", () => {
  assert.equal(
    pickName({ name: "Check collet and spindle", unit: "spindle-hours", interval: 1_000 }, EN),
    "Check collet and spindle, 100 spindle hours",
  );
  assert.equal(pickName({ name: "Lubricate rails", unit: "job-hours", interval: 500 }, EN), undefined);
});

test("34 the not-measured flag is read from the units form", () => {
  const { tasks } = tasksOf({
    units: true,
    unit_tasks: [{ ...task("cut-metres", 0, 1), unmeasured: true }],
  });
  assert.equal(tasks[0]?.unmeasured, true);
  assert.equal(NOT_MEASURED, "This job type is not measured");
});
