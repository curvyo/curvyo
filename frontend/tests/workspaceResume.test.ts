// `specs/yccg-cloud` c1 UX pass 1, finding 12: a workspace opened while the editor's session is
// being attached (it is `null` then) must still be linked.
import assert from "node:assert/strict";
import { test } from "node:test";

import { SETTLE_TRIES, resumeStep, settled } from "../src/lib/workspaceResume.ts";

const noWait = () => Promise.resolve();

test("a session that is attached a moment later is waited for", async () => {
  let asked = 0;
  const session = { linked: false };
  const found = await settled(() => (++asked > 3 ? session : null), noWait);
  assert.equal(found, session);
  assert.equal(asked, 4);
});

test("a session that never comes is given up after a bounded wait", async () => {
  let asked = 0;
  const found = await settled(() => {
    asked += 1;
    return null;
  }, noWait);
  assert.equal(found, null);
  assert.equal(asked, SETTLE_TRIES + 1);
});

test("an unlinked session resumes, a linked one or a join does not", () => {
  assert.equal(resumeStep({ linked: false }, false), "go");
  assert.equal(resumeStep({ linked: true }, false), "skip");
  assert.equal(resumeStep({ linked: false }, true), "skip");
  assert.equal(resumeStep(null, false), "skip");
});
