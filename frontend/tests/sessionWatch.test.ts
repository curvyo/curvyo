// The idle editor does (almost) nothing: the overlays' per-frame reads of the session run only
// when the session changed (`docs/guides/editor-performance.md`, idle CPU).

import { strict as assert } from "node:assert";
import { test } from "node:test";

import { createSessionWatch, type StateSource } from "../src/lib/sessionWatch.ts";

/** A scheduler the test steps by hand. */
function manualFrames() {
  let pending: (() => void) | null = null;
  return {
    request: (run: () => void) => {
      pending = run;
      return 1;
    },
    cancel: () => {
      pending = null;
    },
    step: () => {
      const run = pending;
      pending = null;
      run?.();
    },
    scheduled: () => pending !== null,
  };
}

/** A session whose state the test sets: generation, flags, and how often the state was asked. */
function fakeSession(): StateSource & {
  generation: number;
  flags: number;
  asked: number;
  view: [number, number, number];
  submitted: number;
} {
  const session = {
    generation: 0,
    flags: 0,
    asked: 0,
    view: [0, 0, 1] as [number, number, number],
    submitted: 0,
    frame_state() {
      session.asked += 1;
      return [session.generation, 0, ...session.view, session.flags, session.submitted];
    },
  };
  return session;
}

test("a read runs on the first frame, then only when the generation changes", () => {
  const frames = manualFrames();
  const { watch } = createSessionWatch(frames);
  const session = fakeSession();
  let reads = 0;
  watch(() => session, () => (reads += 1));
  frames.step();
  assert.equal(reads, 1, "the first frame reads");
  for (let i = 0; i < 5; i += 1) frames.step();
  assert.equal(reads, 1, "an idle session is not read again");
  session.generation += 1;
  frames.step();
  assert.equal(reads, 2, "a change is read once");
  frames.step();
  assert.equal(reads, 2);
});

test("a pan, a zoom or a resize without a document change reads again, an unchanged view does not", () => {
  const frames = manualFrames();
  const { watch } = createSessionWatch(frames);
  const session = fakeSession();
  let reads = 0;
  watch(() => session, () => (reads += 1));
  frames.step();
  session.view = [-40, 25, 1];
  frames.step();
  assert.equal(reads, 2, "a pan moves the overlays that map document to screen");
  session.view = [-40, 25, 2];
  frames.step();
  assert.equal(reads, 3, "a zoom does too");
  session.submitted += 1;
  frames.step();
  assert.equal(reads, 4, "a canvas resize submits a frame without a document change");
  for (let i = 0; i < 5; i += 1) frames.step();
  assert.equal(reads, 4, "an unchanged view reads nothing");
});

test("every watcher shares one state call per frame", () => {
  const frames = manualFrames();
  const { watch } = createSessionWatch(frames);
  const session = fakeSession();
  for (let i = 0; i < 12; i += 1) watch(() => session, () => undefined);
  frames.step();
  assert.equal(session.asked, 1, "twelve watchers, one frame_state");
});

test("a session with a sync link is read every frame, a swapped session at once", () => {
  const frames = manualFrames();
  const { watch } = createSessionWatch(frames);
  let session: ReturnType<typeof fakeSession> | null = fakeSession();
  let reads = 0;
  watch(() => session, () => (reads += 1));
  frames.step();
  session!.flags = 1;
  frames.step();
  frames.step();
  assert.equal(reads, 3, "presence of a shared document arrives without a document change");
  session = fakeSession();
  frames.step();
  assert.equal(reads, 4, "a New or Open reads the new session");
  session = null;
  frames.step();
  assert.equal(reads, 5, "no session reads once");
  frames.step();
  assert.equal(reads, 5);
});

test("the loop runs while something watches and stops when nothing does; a throwing read does not stop the others", () => {
  const frames = manualFrames();
  const { watch } = createSessionWatch(frames);
  const session = fakeSession();
  let good = 0;
  const stopBad = watch(() => session, () => {
    throw new Error("boom");
  });
  const stopGood = watch(() => session, () => (good += 1));
  assert.ok(frames.scheduled());
  const errors: unknown[] = [];
  const original = globalThis.setTimeout;
  globalThis.setTimeout = ((run: () => void) => {
    try {
      run();
    } catch (error) {
      errors.push(error);
    }
    return 0;
  }) as typeof setTimeout;
  try {
    frames.step();
  } finally {
    globalThis.setTimeout = original;
  }
  assert.equal(good, 1, "the other watcher still ran");
  assert.equal(errors.length, 1, "the error is reported, not swallowed");
  stopBad();
  stopGood();
  frames.step();
  assert.ok(!frames.scheduled(), "no watcher, no frame requested");
});
