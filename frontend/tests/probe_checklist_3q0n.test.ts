// `specs/3q0n` S16-C10: without a known work offset the Probe checklist carries the
// "Fixtures not checked" row, and the press stays greyed until the maker ticks it.
import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_OPTIONS, checklist, checklistConfirmed } from "../src/lib/probeView.ts";

test("the fixtures row joins the checklist only when the fixtures are not checked", () => {
  assert.equal(checklist(DEFAULT_OPTIONS, false).length, 2);
  const lines = checklist(DEFAULT_OPTIONS, true);
  assert.deepEqual(lines.slice(2), ["Fixtures not checked"]);
});

test("the cycle is confirmed only once every row, the fixtures row too, is ticked", () => {
  const lines = checklist(DEFAULT_OPTIONS, true);
  assert.equal(checklistConfirmed(lines, [true, true, false]), false);
  assert.equal(checklistConfirmed(lines, [true, true, true]), true);
  // Without the row two ticks suffice, whatever the third box says.
  assert.equal(checklistConfirmed(checklist(DEFAULT_OPTIONS, false), [true, true, false]), true);
});
