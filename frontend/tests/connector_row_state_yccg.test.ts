// `specs/yccg-cloud` ux-notes 22.4's row table (criteria 83, 84, 117): an old connector reads
// "Update the connector", an offline one whose last status held a job reads "Connection lost"
// (the app cannot tell a switched-off computer from a lost link), the rest by the link's state.
import assert from "node:assert/strict";
import { test } from "node:test";

import { rowStateKey } from "../src/lib/connectorRowState.ts";

const ok = () => true;
const old = () => false;

test("d3 84 offline reads Connection lost while the last status held, ran or paused a job", () => {
  assert.equal(rowStateKey("offline", "0.5.1", ok, null), "offline-word");
  assert.equal(rowStateKey("offline", "0.5.1", ok, "Idle"), "offline-word");
  for (const held of ["Ready", "Running", "Paused", "AwaitingLocalStart", "Receiving"]) {
    assert.equal(rowStateKey("offline", "0.5.1", ok, held), "connection-lost", held);
  }
});

test("d3 83 a connector older than the minimum reads Update the connector while reachable", () => {
  assert.equal(rowStateKey("ready", "0.4.2", old, "Idle"), "update-word");
  assert.equal(rowStateKey("ready", "0.5.1", ok, "Idle"), null, "reachable: the path line");
  assert.equal(rowStateKey("ready", "", old, "Idle"), null, "no version read yet");
  assert.equal(rowStateKey("notVerified", "0.4.2", old, "Idle"), "not-verified-word", "Not verified comes first");
  assert.equal(rowStateKey("lost", "0.5.1", ok, "Running"), "connection-lost");
});
