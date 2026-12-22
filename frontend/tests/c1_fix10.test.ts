// c1 fix round 10 (`specs/yccg-cloud`, Frage dfq7 B and Frage ft2d C): the keys step's
// description and the unsent rule of a cloud document (`ux-notes.md` 18.5, 18.14).

import assert from "node:assert/strict";
import { test } from "node:test";

import { keysDescription } from "../src/lib/keysStep.ts";

const REASON = "Only this browser holds the keys to your documents.";

test("18.5 Make's description is the reason alone, or the reason then 17.3's cause while greyed", () => {
  assert.equal(keysDescription(REASON, ""), REASON);
  assert.equal(keysDescription(REASON, "Not connected."), `${REASON} Not connected.`);
});

import {
  FACT_ACKNOWLEDGED,
  FACT_CLOUD,
  FACT_ONLINE,
  FACT_SETTLED,
  UNSENT_GRACE_MS,
  initialUnsent,
  readUnsent,
  unsentAtRisk,
  waitForUnsent,
} from "../src/lib/unsentEdits.ts";

const ONLINE = FACT_CLOUD | FACT_ONLINE;
const SYNCED = FACT_CLOUD | FACT_ONLINE | FACT_ACKNOWLEDGED | FACT_SETTLED;

test("51 i: a document that is no cloud document keeps 'any edit since the last save'", () => {
  assert.equal(readUnsent(true, 0, initialUnsent, 0).kind, "unsent");
  assert.equal(readUnsent(false, 0, initialUnsent, 0).kind, "none");
  assert.equal(readUnsent(true, 0, initialUnsent, 0).inSync, false);
});

test("51 f: a cloud document whose every edit the room acknowledged has nothing unsent and reads In sync", () => {
  const read = readUnsent(true, SYNCED, initialUnsent, 0);
  assert.equal(read.kind, "none");
  assert.equal(read.inSync, true);
  // Acknowledged but the workspace not settled yet: no question, but not "In sync".
  const unsettled = readUnsent(true, FACT_CLOUD | FACT_ONLINE | FACT_ACKNOWLEDGED, initialUnsent, 0);
  assert.equal(unsettled.kind, "none");
  assert.equal(unsettled.inSync, false);
});

test("51 g: offline, an edit the room has not acknowledged is unsent at once", () => {
  assert.equal(readUnsent(true, FACT_CLOUD, initialUnsent, 0).kind, "unsent");
});

test("51 g: after an offline Save nothing is unsent, and it never reads In sync offline", () => {
  const read = readUnsent(false, FACT_CLOUD, initialUnsent, 0);
  assert.equal(read.kind, "none");
  assert.equal(read.inSync, false);
});

test("18.14 grace: online, an edit in flight is unsent for the cues only after 1 s, the status line stays", () => {
  const settled = readUnsent(false, SYNCED, initialUnsent, 0);
  assert.equal(settled.inSync, true);
  const first = readUnsent(true, ONLINE, settled.memory, 100);
  assert.equal(first.kind, "in-flight");
  assert.equal(first.memory.since, 100, "the grace counts from the first read in flight");
  assert.equal(first.inSync, true, "the previous status line stays");
  const later = readUnsent(true, ONLINE, first.memory, 100 + UNSENT_GRACE_MS - 1);
  assert.equal(later.kind, "in-flight");
  const due = readUnsent(true, ONLINE, later.memory, 100 + UNSENT_GRACE_MS);
  assert.equal(due.kind, "unsent");
  assert.equal(due.inSync, false);
  // Acknowledged: the grace starts again for the next edit.
  const acked = readUnsent(true, SYNCED, due.memory, 2000);
  assert.equal(acked.kind, "none");
  assert.equal(readUnsent(true, ONLINE, acked.memory, 2500).kind, "in-flight");
});

test("18.14: beforeunload and the recovery copy count an edit in flight too", () => {
  assert.equal(unsentAtRisk(true, ONLINE), true);
  assert.equal(unsentAtRisk(true, SYNCED), false);
  assert.equal(unsentAtRisk(false, FACT_CLOUD), false);
  assert.equal(unsentAtRisk(true, 0), true);
});

test("18.14 trigger: waits while in flight; acknowledged goes on, the grace's end asks", async () => {
  const kinds = ["in-flight", "in-flight", "none"] as const;
  let i = 0;
  assert.equal(await waitForUnsent(() => kinds[Math.min(i++, kinds.length - 1)], () => Promise.resolve()), "go");
  const late = ["in-flight", "unsent"] as const;
  let j = 0;
  assert.equal(await waitForUnsent(() => late[Math.min(j++, late.length - 1)], () => Promise.resolve()), "ask");
  assert.equal(await waitForUnsent(() => "unsent", () => Promise.resolve()), "ask");
  assert.equal(await waitForUnsent(() => "none", () => Promise.resolve()), "go");
});

import { projectStatus } from "../src/lib/projectText.ts";

test("18.14 status line: In sync only for a clean cloud document the room has; the old words otherwise", () => {
  assert.equal(projectStatus("Lid.curvyo", false, false, "", false, "In sync"), "In sync");
  assert.equal(projectStatus("Lid.curvyo", true, false, "", false, "In sync"), "Unsaved changes");
  assert.equal(projectStatus("Lid.curvyo", false, false, "", false, ""), "No changes since the last save");
  assert.equal(projectStatus("Lid.curvyo", false, false, "", true, "In sync"), "View only");
  assert.equal(projectStatus(null, false), "Not saved yet");
});

import { type Runner, WorkspaceHolders } from "../src/lib/workspaceHolder.ts";

test("round 9's window: an arrival counts from before its folder is made until its runner started", async () => {
  const holders = new WorkspaceHolders<Runner>();
  assert.equal(holders.held("aa"), false);
  const end = holders.announce("aa");
  assert.equal(holders.held("aa"), true, "the recent row's open takes the arrival's link");
  let waited = false;
  const claim = holders.claim("aa", () => true, async () => undefined).then(() => {
    waited = true;
  });
  await Promise.resolve();
  assert.equal(waited, false, "the open waits while the runner starts");
  end();
  await claim;
  assert.equal(waited, true);
  assert.equal(holders.held("aa"), false);
  // A later announcement is not ended by an earlier one's end.
  const first = holders.announce("bb");
  const second = holders.announce("bb");
  first();
  assert.equal(holders.held("bb"), true);
  second();
  assert.equal(holders.held("bb"), false);
});
