// `specs/yccg-cloud` c1 fix round 11: R9 / N40 (an open of a folder whose runner is past its join
// but has not written its marker takes the runner's link) and N42 (a Discard whose action did not
// leave the open cloud document opens it again).
import assert from "node:assert/strict";
import { test } from "node:test";

import { discardKeptBack } from "../src/lib/unsentEdits.ts";
import { type Runner, WorkspaceHolders } from "../src/lib/workspaceHolder.ts";

test("R9: a runner past its join, its writes and marker still queued, holds the workspace", async () => {
  const holders = new WorkspaceHolders<Runner>();
  // The runner's join is collected (`joining` false), its chain still writes the documents and
  // the marker: it stays in `runners` until it stops or hands off.
  const running: Runner = { joinSettled: async () => undefined, handOff: async () => "link" };
  await holders.start("a1", async () => running);
  assert.equal(holders.held("a1"), true, "the open takes the runner's link");
  assert.equal(holders.held("b2"), false, "no runner, no announcement");
  let made: (runner: Runner) => void = () => undefined;
  const start = holders.start("b2", () => new Promise((resolve) => (made = resolve)));
  assert.equal(holders.held("b2"), true, "a runner on its way");
  made(running);
  await start;
});

test("R9: app start announces a workspace whose folder is known until its runner started", () => {
  const holders = new WorkspaceHolders<Runner>();
  // `start` (useSyncedWorkspaces) announces before it reads the marker and registers the folder.
  const end = holders.announce("c3");
  assert.equal(holders.held("c3"), true, "a recent entry pressed meanwhile waits");
  end();
  assert.equal(holders.held("c3"), false);
});

test("N42: a Discard still pending after its action opens the document again; none otherwise", () => {
  assert.equal(discardKeptBack({ workspace_discard_pending: () => true }), true);
  assert.equal(discardKeptBack({ workspace_discard_pending: () => false }), false);
  assert.equal(discardKeptBack(null), false, "the action left the document");
});
