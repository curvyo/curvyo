// The unit's room in a number field and the pane's positive-number rule (3q0n UI defects).
import assert from "node:assert/strict";
import { test } from "node:test";

import { isPositiveNumber, unitRoom } from "../src/lib/fieldUnitRoom.ts";

test("unitRoom: a long unit gets its measured width, edge distance and air", () => {
  assert.equal(unitRoom("mm/min", undefined, 6, 52), 62);
  assert.equal(unitRoom("mm/min", 56, 6, 52), 62, "a caller's gutter that is too small is raised");
  assert.equal(unitRoom("steps/mm", undefined, 6, 60), 70);
});

test("unitRoom: short units and unmeasurable text keep the defaults", () => {
  assert.equal(unitRoom("mm", undefined, 6, 22), 32);
  assert.equal(unitRoom("%", undefined, 6, 12), 24);
  assert.equal(unitRoom("°", 16, 6, 8), 16);
  assert.equal(unitRoom("mm/min", undefined, 6, 0), 32);
  assert.equal(unitRoom("mm/min", 56, 6, 0), 56);
});

test("isPositiveNumber: 10 and 1,500 pass; empty, 0, text and negatives do not", () => {
  assert.equal(isPositiveNumber("10"), true);
  assert.equal(isPositiveNumber(" 1,500 "), true);
  assert.equal(isPositiveNumber("0.5"), true);
  for (const bad of ["", "0", "abc", "-3", "1e3"]) assert.equal(isPositiveNumber(bad), false, bad);
});
