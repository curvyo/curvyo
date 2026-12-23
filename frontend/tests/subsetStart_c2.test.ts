// `specs/yccg-cloud` c2 (criteria 47 a, 53, ux-notes 20.13 A2): a browser's link starts in subset
// mode unless kept, the desktop stays in all mode, and only the open and the kept workspaces keep
// a connection; a background link that is not wanted stops once nothing of it waits.
import assert from "node:assert/strict";
import { test } from "node:test";

import { KeptWorkspaces, NOTHING_HELD, backgroundDone, backgroundWanted, heldJson, startInMode } from "../src/lib/subsetStart.ts";

function fake() {
  const calls: string[] = [];
  return {
    calls,
    session: {
      workspace_use_subset: (json: string) => {
        calls.push(`subset ${json}`);
        return true;
      },
      workspace_keep: (keep: boolean, json: string) => {
        calls.push(`keep ${keep} ${json}`);
        return true;
      },
    },
  };
}

test("a browser link that is not kept starts in subset mode from its stored cursors", () => {
  const { calls, session } = fake();
  const held = { untagged: 7, streams: [["aa".repeat(16), 5]] as [string, number][] };
  assert.equal(startInMode(session, { browser: true, kept: false }, held), true);
  assert.deepEqual(calls, [`subset ${heldJson(held)}`]);
  assert.equal(heldJson(NOTHING_HELD), '{"untagged":0,"streams":[]}');
});

test("the desktop stays in all mode; a kept workspace is kept again with what is here", () => {
  const { calls, session } = fake();
  startInMode(session, { browser: false, kept: false }, NOTHING_HELD);
  assert.deepEqual(calls, []);
  const held = { untagged: 3, streams: [] as [string, number][], here: ["bb".repeat(16)] };
  startInMode(session, { browser: true, kept: true }, held);
  assert.deepEqual(calls, [`keep true {"untagged":3,"streams":[],"here":["${"bb".repeat(16)}"]}`]);
});

test("only kept workspaces have a background link in a browser", () => {
  assert.equal(backgroundWanted({ browser: false, kept: false }), true);
  assert.equal(backgroundWanted({ browser: true, kept: true }), true);
  assert.equal(backgroundWanted({ browser: true, kept: false }), false);
});

test("an unwanted background link stops only once its edits went out", () => {
  const idle = { browser: true, kept: false, fetchingList: false, waiting: 0, online: true };
  assert.equal(backgroundDone(idle), true);
  assert.equal(backgroundDone({ ...idle, waiting: 1 }), false);
  assert.equal(backgroundDone({ ...idle, online: false }), false);
  assert.equal(backgroundDone({ ...idle, fetchingList: true }), false);
  assert.equal(backgroundDone({ ...idle, kept: true }), false);
  assert.equal(backgroundDone({ ...idle, browser: false }), false);
});

test("the kept set", () => {
  const kept = new KeptWorkspaces();
  kept.load(["a", "b"]);
  assert.equal(kept.has("a"), true);
  kept.set("a", false);
  kept.set("c", true);
  assert.equal(kept.has("a"), false);
  assert.equal(kept.has("c"), true);
  kept.load([]);
  assert.equal(kept.has("c"), false);
});
