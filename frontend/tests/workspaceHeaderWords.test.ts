// `specs/yccg-cloud` c1 UX pass 2 and 3, N1 and N2: the header line says the true state or
// nothing while a workspace is being opened and linked; "Synced" only when the session's one
// state is settled (`specs/yccg-cloud/adrs.md` note 2026-12-17, S7).
import assert from "node:assert/strict";
import { test } from "node:test";

import { cloudHeaderWords, viewIsOpens } from "../src/lib/workspaceHeaderWords.ts";

const base = {
  openName: "M3",
  viewName: "M3",
  synced: undefined,
  shared: undefined,
  membersMatched: true,
  ownRoom: false,
  syncing: "Syncing 1 of 3 documents",
  offline: "",
};

test("the link view of the workspace that was open before is not shown", () => {
  assert.equal(cloudHeaderWords({ ...base, viewName: "M2", synced: "Synced, 3 devices" }), "");
  assert.equal(viewIsOpens({ openName: "M3", viewName: "M2" }), false);
});

test("no link view yet: nothing", () => {
  assert.equal(cloudHeaderWords({ ...base, viewName: undefined }), "");
});

test("members not yet matched against my devices: no 'Shared, n people' (N1)", () => {
  assert.equal(cloudHeaderWords({ ...base, shared: "Shared, 3 people", membersMatched: false }), "");
  assert.equal(cloudHeaderWords({ ...base, shared: "Shared, 3 people", membersMatched: true }), "Shared, 3 people");
});

test("a room of my devices never says 'Shared, n people': syncing until settled", () => {
  const mine = { ...base, ownRoom: true, shared: "Shared, 3 people" };
  assert.equal(cloudHeaderWords(mine), "Syncing 1 of 3 documents");
  assert.equal(cloudHeaderWords({ ...mine, synced: "Synced, 3 devices" }), "Synced, 3 devices");
});

test("full, waiting or offline are the link's own words, never 'Synced' (N2)", () => {
  assert.equal(cloudHeaderWords({ ...base, ownRoom: true, shared: "Server full" }), "Server full");
  assert.equal(
    cloudHeaderWords({ ...base, ownRoom: true, membersMatched: false, shared: "Offline, 1 change waiting" }),
    "Offline, 1 change waiting",
  );
  assert.equal(cloudHeaderWords({ ...base, ownRoom: true, shared: "Server cannot store, 2 changes waiting" }), "Server cannot store, 2 changes waiting");
});

test("offline before a save: 'Offline', never 'Syncing 2 of 2' or 'Synced' (c1 UX pass 5)", () => {
  const mine = { ...base, ownRoom: true, shared: "Shared, 3 people", offline: "Offline" };
  assert.equal(cloudHeaderWords(mine), "Offline");
  assert.equal(cloudHeaderWords({ ...mine, synced: "Synced, 3 devices" }), "Offline");
  assert.equal(cloudHeaderWords({ ...mine, membersMatched: false }), "Offline");
  // The link's own offline words say more and stay.
  assert.equal(cloudHeaderWords({ ...mine, shared: "Offline, 2 changes waiting" }), "Offline, 2 changes waiting");
  assert.equal(cloudHeaderWords({ ...mine, shared: "Server full" }), "Server full");
});
