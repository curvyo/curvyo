// `specs/zxzg-machine-maintenance` slice 2, the page's pure logic: both answer forms read as one
// (criterion 27), Days counter lines (19, 20), the history lines (22, 23), a slice-1 cache read
// after the update (24), a unit the app does not know (37 as far as slice 2 goes) and the fold
// keys kept with the open rows (UX notes 14).
import assert from "node:assert/strict";
import { test } from "node:test";

import { historyKeysOf, historyRowKey } from "../src/lib/machinesTabMemory.ts";
import { type SeenStorage, rememberSeen, seenOf } from "../src/lib/serviceSeen.ts";
import {
  type UnitTask,
  counterLine,
  counterText,
  dueTotal,
  historyLine,
  intervalText,
  knownUnit,
  tasksOf,
} from "../src/lib/serviceState.ts";

const EN = "en-US";
const days = (counted: number, interval: number, due = false): UnitTask => ({
  task_id: "d",
  name: "Check the exhaust",
  unit: "days",
  interval,
  counted,
  since: "2026-12-09T09:00:00Z",
  history: [],
  due,
});

test("19 20 a Days task reads whole days and its overshoot", () => {
  assert.equal(counterText(days(3, 30), EN), "3 of 30 d");
  assert.equal(counterText(days(31, 30, true), EN), "31 of 30 d");
  assert.equal(counterText(days(0, 3_650), EN), "0 of 3,650 d");
  assert.match(counterLine(days(3, 30), EN), /^3 of 30 d · since /);
  assert.equal(intervalText(days(0, 3_650), EN), "3,650");
  assert.equal(dueTotal([{ id: "a", fingerprint: "F", tasks: [days(31, 30, true)] }]), 1);
});

test("27 the units form is read as it is; the form of slice 1 as Job hours and no units", () => {
  const units = tasksOf({ units: true, tasks: [], unit_tasks: [days(3, 30)] });
  assert.equal(units.units, true);
  assert.equal(units.tasks[0]?.unit, "days");
  const legacy = tasksOf({
    tasks: [
      {
        task_id: "a",
        name: "Clean lens",
        interval_tenths: 100,
        counted_s: 360,
        since: "2026-12-09T09:00:00Z",
        last_done: { at: "2026-12-01T09:00:00Z", counted: 37_800 },
        due: false,
      },
    ],
  });
  assert.equal(legacy.units, false);
  assert.equal(counterText(legacy.tasks[0] as UnitTask, EN), "0.1 of 10 h");
  assert.deepEqual(legacy.tasks[0]?.history, [{ at: "2026-12-01T09:00:00Z", counted: 37_800, interval: 100 }]);
});

test("22 23 a history line names the day, the counter and the interval of that time", () => {
  const hours = { at: "2026-12-09T09:00:00Z", counted: 44_640, interval: 100 };
  assert.match(historyLine(hours, "job-hours", 2026, EN), /^(Dec 9|9 Dec) · 12\.4 of 10 h$/);
  assert.match(historyLine({ at: "2026-12-09T09:00:00Z", counted: 31, interval: 30 }, "days", 2026, EN), / · 31 of 30 d$/);
  assert.match(historyLine({ ...hours, at: "2025-12-09T09:00:00Z" }, "job-hours", 2026, EN), /2025/);
});

test("24 a last-known cache of slice 1 reads in the units form after the update", () => {
  const data = new Map<string, string>();
  const storage: SeenStorage = { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
  const old = { task_id: "a", name: "Clean lens", interval_tenths: 100, counted_s: 40_000, since: "2026-12-09T09:00:00Z", due: true };
  data.set("curvyo.service-seen", JSON.stringify({ profiles: { p: "F" }, seen: { F: { at: "2026-12-09T14:05:00Z", tasks: [old] } } }));
  const seen = seenOf("p", storage)?.seen.tasks[0];
  assert.equal(seen?.unit, "job-hours");
  assert.equal(seen?.counted, 40_000);
  rememberSeen("p", "F", [days(3, 30)], "2026-12-10T09:00:00Z", storage);
  assert.equal(seenOf("p", storage)?.seen.tasks[0]?.unit, "days");
});

test("37 a unit this app does not know is never shown as hours", () => {
  const newer = { ...days(12, 100), unit: "stitches" };
  assert.equal(knownUnit("stitches"), false);
  assert.equal(knownUnit("constructor"), false, "no word of the object's prototype");
  assert.equal(counterText(newer, EN), "Update the app");
  assert.equal(counterLine(newer, EN), "Update the app");
});

test("23 the History folds are kept per machine and task while the machine is listed", () => {
  const open = new Set([historyRowKey("m1", "t1"), historyRowKey("gone", "t2"), "m1"]);
  assert.deepEqual(historyKeysOf(open, ["m1"]), ["history:m1:t1"]);
});
