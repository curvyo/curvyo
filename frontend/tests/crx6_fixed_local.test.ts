// `specs/crx6-connector-three-ways` slice 2: the Start group of this computer takes the frozen
// values from a fixed file, so a port or baud typed before the mark cannot sit behind the text rows.
import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_FORM, type Form, type HostSettings, hostOf } from "../src/lib/connectorLaunch.ts";
import { FROZEN_ISSUES, type SetupView, withFileFrozen } from "../src/lib/connectorSetup.ts";

test("a fixed file replaces the typed frozen values and keeps the editable rows", () => {
  const settings = hostOf({ ...DEFAULT_FORM, name: "Mill 1", machineKind: "mill", controller: "serial", port: "/dev/ttyUSB0", baud: 250000 }, true) as HostSettings;
  const other: SetupView = { kind: "fixed", settings, from: {}, rows: [], line: "" };
  const typed: Form = { ...DEFAULT_FORM, name: "x", port: "/dev/ttyACM1", baud: 9600, requireHome: true };
  const out = withFileFrozen(typed, other);
  assert.equal(out.port, "/dev/ttyUSB0");
  assert.equal(out.baud, 250000);
  assert.equal(out.machineKind, "mill");
  assert.equal(out.requireHome, true);
  assert.equal(withFileFrozen(typed, null), typed);
  assert.deepEqual([...FROZEN_ISSUES].sort(), ["baud", "networkHost", "networkPort", "serialPort"]);
});
