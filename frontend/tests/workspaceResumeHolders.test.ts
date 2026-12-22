// c1 UX pass 4, N16: Save to cloud into the open workspace of a full room stored the picture twice.
// The switch asked the resume twice (the adoption and the opened document); both found the
// session without a link, one took the runner's link with the refused pushes, the other started a
// fresh link from the marker, and both holders sent the picture once the quota was raised. This
// simulates the page's resume with its awaits and counts the holders.

import assert from "node:assert/strict";
import { test } from "node:test";

import { linkAction, serial } from "../src/lib/workspaceResume.ts";

/** The page around one workspace room: the editor's session, the background runner and every
 * link that was made for the room. */
class Page {
  /** The room of the link the editor's session carries, `null` without one. */
  editorLink: string | null = null;
  /** The runner holds the link with the refused pushes. */
  runnerLink = true;
  holders = 0;

  /** One await of a host command or of a session that is being attached. */
  async tick(): Promise<void> {
    await new Promise<void>((resolve) => setImmediate(resolve));
  }

  /** The resume as `useWorkspaceSync` runs it for workspace `room`. */
  async resume(room: string): Promise<void> {
    await this.tick(); // the session settles
    await this.tick(); // the marker is read
    const action = linkAction(this.editorLink, room);
    if (action === "keep") {
      return;
    }
    if (action === "replace") {
      this.editorLink = null;
    }
    await this.tick(); // the runner hands its link over (its marker written)
    if (this.runnerLink) {
      this.runnerLink = false;
      this.editorLink = room;
      this.holders += 1;
      return;
    }
    await this.tick(); // the keys are read
    // No runner held it: a fresh link from the marker.
    this.editorLink = room;
    this.holders += 1;
  }
}

test("two overlapping resumes without the serial make two holders (the N16 picture twice)", async () => {
  const page = new Page();
  await Promise.all([page.resume("voll"), page.resume("voll")]);
  assert.equal(page.holders, 2);
});

test("serial resumes make one holder: the second finds the link and keeps it", async () => {
  const page = new Page();
  const resume = serial(() => page.resume("voll"));
  await Promise.all([resume(), resume(), resume()]);
  assert.equal(page.holders, 1);
  assert.equal(page.editorLink, "voll");
});

test("a link of another workspace is replaced, a plain share's is kept", () => {
  assert.equal(linkAction(null, "a"), "take");
  assert.equal(linkAction("a", "a"), "keep");
  assert.equal(linkAction("b", "a"), "replace");
  assert.equal(linkAction("", "a"), "keep");
});

test("a failed resume does not stop the next one", async () => {
  let runs = 0;
  const resume = serial(async () => {
    runs += 1;
    if (runs === 1) {
      throw new Error("marker unreadable");
    }
  });
  await resume().catch(() => undefined);
  await resume();
  assert.equal(runs, 2);
});
