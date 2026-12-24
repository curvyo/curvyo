// `specs/yccg-cloud` ux-notes 22.5: "Enrol a connector..." in the Connector pick binds the machine
// it started from once the enrolment is done; one from the Connectors section binds nothing.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createEnrolBind } from "../src/lib/enrolBind.ts";

test("d3 an enrolment from a machine's pick binds that machine, one from the section none", () => {
  const bound: [string, string][] = [];
  const bind = createEnrolBind((p, r) => bound.push([p, r]));
  bind.done("aa".repeat(16));
  assert.deepEqual(bound, [], "from the Connectors section");
  bind.startFor("ortur");
  assert.equal(bind.pendingFor(), "ortur");
  bind.done("bb".repeat(16));
  assert.deepEqual(bound, [["ortur", "bb".repeat(16)]]);
  assert.equal(bind.pendingFor(), null);
  bind.startFor("ortur");
  bind.cancel();
  bind.done("cc".repeat(16));
  assert.equal(bound.length, 1, "a cancelled form binds nothing");
});
