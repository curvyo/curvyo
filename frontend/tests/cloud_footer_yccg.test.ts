// `specs/yccg-cloud` ux-notes 22.6 (criteria 69, 92; Frage 1tx9 default A): the Machine controls
// footer's path word shows only for an enrolled connector's machine while it is reachable, and the
// first Start or Resume through the cloud per app session and connector arms instead of acting.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createStartWarnings, footerPathKey, linkUsable } from "../src/lib/cloudFooter.ts";

const reachable = { link: "paired", status: { state: { name: "Idle" } }, lost: false };

test("d3 92 the path word names the path of a reachable enrolled connector and nothing else", () => {
  assert.equal(footerPathKey("cloud", reachable), "path-cloud");
  assert.equal(footerPathKey("lan", reachable), "path-lan");
  assert.equal(footerPathKey(null, reachable), null, "a machine only on the LAN in a device with no cloud shows nothing (90)");
  assert.equal(footerPathKey("cloud", { ...reachable, lost: true }), null, "not while the connection is lost");
  assert.equal(footerPathKey("cloud", { ...reachable, status: null }), null, "not before a status was read");
  assert.equal(footerPathKey("cloud", { ...reachable, link: "not_paired" }), null);
});

test("d3 1tx9 A the first start through the cloud per session and connector arms; later starts act", () => {
  const warnings = createStartWarnings();
  assert.equal(warnings.due("cloud", "room-a"), true, "the first start to room a arms");
  assert.equal(warnings.due("cloud", "room-a"), true, "still due until a start went through");
  warnings.started("room-a");
  assert.equal(warnings.due("cloud", "room-a"), false, "later starts to that connector act at once");
  assert.equal(warnings.due("cloud", "room-b"), true, "another connector warns on its own");
  assert.equal(warnings.due("lan", "room-b"), false, "on the local network nothing changes");
  assert.equal(warnings.due(null, ""), false);
  assert.equal(createStartWarnings().due("cloud", "room-a"), true, "a new app session warns again");
});

test("d3 a machine bound to a cloud connector is reached through its transport in either build", () => {
  assert.equal(linkUsable(false, "room-a"), true, "the browser reaches a cloud-bound machine");
  assert.equal(linkUsable(true, ""), true, "the desktop reaches every machine");
  assert.equal(linkUsable(false, ""), false, "the browser reaches no machine by address");
});
