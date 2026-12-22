// `specs/yccg-cloud` c1 fix round 9: N39 (a cloud row pressed while its workspace still arrives on
// the desktop opens only once the folder holds its marker, never as a local workspace before) and
// the last press winning over an open that waits.
import assert from "node:assert/strict";
import { test } from "node:test";

import { waitForArrival } from "../src/lib/workspaceHolder.ts";
import { initialSwitch, pressWaiting, switchStep } from "../src/lib/workspaceSwitch.ts";

function clock() {
  let at = 0;
  return {
    now: () => at,
    sleep: async (ms: number) => {
      at += ms;
    },
  };
}

test("N39: the press waits while the folder has no marker and opens once it is written", async () => {
  const time = clock();
  let looks = 0;
  const outcome = await waitForArrival({
    ...time,
    ready: async () => {
      looks += 1;
      // The arrival writes the documents, then the marker, 4 s after the press.
      return time.now() >= 4000;
    },
    superseded: () => false,
  });
  assert.equal(outcome, "ready");
  assert.ok(looks > 1, "the folder was not taken as it stood at the press");
});

test("N39: a folder whose marker never comes opens nothing, never as a local workspace", async () => {
  const time = clock();
  const outcome = await waitForArrival({ ...time, ready: async () => false, superseded: () => false }, 10_000, 250);
  assert.equal(outcome, "timeout");
  assert.ok(time.now() >= 10_000);
});

test("N39: a later press ends the wait at once, also one that comes with the marker", async () => {
  const time = clock();
  let later = false;
  const waiting = await waitForArrival({
    ...time,
    ready: async () => {
      if (time.now() >= 1000) {
        later = true;
      }
      return false;
    },
    superseded: () => later,
  });
  assert.equal(waiting, "superseded");
  assert.ok(time.now() < 2000);
  const racing = await waitForArrival({ ...time, ready: async () => true, superseded: (() => {
    let calls = 0;
    return () => (calls += 1) > 1;
  })() });
  assert.equal(racing, "superseded");
});

test("N39: a press made while another open runs is what the waiting open gives way to", () => {
  let state = initialSwitch();
  state = switchStep(state, { kind: "press", place: { id: "Dm1", path: null }, ticket: 1, dirty: false }).state;
  assert.equal(pressWaiting(state), false, "nothing waits behind the first press");
  state = switchStep(state, { kind: "press", place: { id: "P1", path: null }, ticket: 2, dirty: false }).state;
  assert.equal(pressWaiting(state), true);
  const failed = switchStep(state, { kind: "open-failed", released: false });
  const open = failed.effects.find((effect) => effect.kind === "open");
  assert.deepEqual(open && open.kind === "open" ? open.place.id : "", "P1", "the later press opens");
});
