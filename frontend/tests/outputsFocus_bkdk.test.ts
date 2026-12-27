// `ux-notes.md` 7.10: after a delete the focus goes to the next row's Edit, else the previous one's,
// else Add output.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type OutputRow, focusAfterDelete } from "../src/lib/outputsView.ts";

const row = (output: number): OutputRow => ({
  output,
  name: "",
  title: `Output ${output}`,
  shown: "Unknown",
  kind: "digital",
  target: "hook",
  hook: "relay",
  pin: null,
  safe: 0,
  timing: "Between moves",
  air: false,
  control: "switch",
  value: null,
});

test("the focus after a delete goes to the next row, else the previous, else Add output", () => {
  const rows = [row(1), row(2), row(5)];
  assert.equal(focusAfterDelete(rows, 1), 2);
  assert.equal(focusAfterDelete(rows, 2), 5);
  assert.equal(focusAfterDelete(rows, 5), 2);
  assert.equal(focusAfterDelete([row(3)], 3), null);
  assert.equal(focusAfterDelete(rows, 9), null);
});
