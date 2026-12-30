import assert from "node:assert/strict";
import { test } from "node:test";

import { addressToFill } from "../src/lib/connectorLaunch.ts";

test("crx6: a row without an address gets Curvyo's own running connector, nothing else", () => {
  assert.equal(addressToFill({ kind: "running", port: 7500 }, " ", 7447), "127.0.0.1:7500");
  assert.equal(addressToFill({ kind: "running" }, "", 7447), "127.0.0.1:7447");
  assert.equal(addressToFill({ kind: "ownerNeeded", port: 7447 }, "", 7447), null);
  assert.equal(addressToFill({ kind: "notRunning" }, "", 7447), null);
  assert.equal(addressToFill({ kind: "running", port: 7447 }, "nuc.local", 7447), null);
  assert.equal(addressToFill(null, "", 7447), null);
});
