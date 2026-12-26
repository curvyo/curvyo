// `specs/yccg-cloud` ux-notes 22.6 (criteria 69, 92): the Machine controls
// footer's path word shows only for an enrolled connector's machine while it is reachable. A Start
// through the cloud acts at the first press (Frage 1tx9 C, answered 2026-12-26).
import assert from "node:assert/strict";
import { test } from "node:test";

import { footerPathKey, linkUsable } from "../src/lib/cloudFooter.ts";

const reachable = { link: "paired", status: { state: { name: "Idle" } }, lost: false };

test("d3 92 the path word names the path of a reachable enrolled connector and nothing else", () => {
  assert.equal(footerPathKey("cloud", reachable), "path-cloud");
  assert.equal(footerPathKey("lan", reachable), "path-lan");
  assert.equal(footerPathKey(null, reachable), null, "a machine only on the LAN in a device with no cloud shows nothing (90)");
  assert.equal(footerPathKey("cloud", { ...reachable, lost: true }), null, "not while the connection is lost");
  assert.equal(footerPathKey("cloud", { ...reachable, status: null }), null, "not before a status was read");
  assert.equal(footerPathKey("cloud", { ...reachable, link: "not_paired" }), null);
});

test("d3 a machine bound to a cloud connector is reached through its transport in either build", () => {
  assert.equal(linkUsable(false, "room-a"), true, "the browser reaches a cloud-bound machine");
  assert.equal(linkUsable(true, ""), true, "the desktop reaches every machine");
  assert.equal(linkUsable(false, ""), false, "the browser reaches no machine by address");
});
