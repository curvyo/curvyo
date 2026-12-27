// `specs/bkdk-canonical-machine-interface` slice 2b, closing round: a stored output with no config
// held (the connector out of reach) stays the selected last row of the pick (ux-notes 11.2).

import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeOutputRow, pickRows } from "../src/lib/operationOutputView.ts";

test("S2b-C5: offline, a stored output stays the selected last row and reads Not connected", () => {
  const offline = decodeOutputRow({ choices: [], selected: 2, label: "Output: Output 2", missing: false, stored: { name: "Output 2", detail: "Not connected" }, value: { kind: "none" } });
  assert.ok(offline);
  const rows = pickRows(offline);
  assert.deepEqual(rows[rows.length - 1], { id: "2", name: "Output 2", detail: "Not connected", selected: true });
  assert.equal(rows.filter((r) => r.selected).length, 1, "only that row is the chosen one");
});

test("S2b-C5: a stored output that is among the choices adds no extra row", () => {
  const held = decodeOutputRow({
    choices: [{ output: 2, name: "Relay", detail: "Hook relay", analog: false }],
    selected: 2,
    label: "Output: Relay",
    missing: false,
    value: { kind: "on" },
  });
  assert.ok(held);
  assert.equal(pickRows(held).length, 2, "None and Relay");
});
