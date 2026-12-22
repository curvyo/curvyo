// `specs/crx6-connector-three-ways` slice 2, the page's side of criterion 12: a draft of a fixed
// machine takes the four frozen rows (name, kind, connection, baud) from the connector and keeps
// every other row.
import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_FORM, type Form } from "../src/lib/connectorLaunch.ts";
import { fieldLabel, frozenFrom } from "../src/lib/connectorSetup.ts";

test("frozenFrom keeps the editable rows of the draft and the frozen rows of the connector", () => {
  const base: Form = {
    ...DEFAULT_FORM,
    name: "Mill 1",
    machineKind: "mill",
    port: "/dev/ttyUSB0",
    baud: 250000,
  };
  const draft: Form = {
    ...DEFAULT_FORM,
    name: "typed",
    machineKind: "laser",
    port: "/dev/ttyACM1",
    baud: 9600,
    requireHome: !base.requireHome,
    homingTimeoutS: 777,
  };
  const out = frozenFrom(draft, base);
  assert.equal(out.name, "Mill 1");
  assert.equal(out.machineKind, "mill");
  assert.equal(out.port, "/dev/ttyUSB0");
  assert.equal(out.baud, 250000);
  assert.equal(out.requireHome, draft.requireHome);
  assert.equal(out.homingTimeoutS, 777);
  assert.equal(draft.name, "typed", "the draft is not mutated");
});

test("a refused frozen field names its row", () => {
  assert.equal(fieldLabel("controller.baud"), "Baud rate");
  assert.equal(fieldLabel("name"), "Name");
  assert.equal(fieldLabel("controller.spindle"), "Machine kind");
});
