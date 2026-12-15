// b3 UX review minor 3 and 7: the spinner shows only after 500 ms, and a revoke of the last
// visible row never sends the focus to a row that is folded away.
import assert from "node:assert/strict";
import { test } from "node:test";

import { SHOW_ALL_FOCUS, focusAfterRevoke } from "../src/lib/accountApp.ts";
import { SPINNER_DELAY_MS, delayedFlag } from "../src/lib/delayedFlag.ts";

function fakeTimers() {
  const pending = new Map<number, { at: number; run: () => void }>();
  let now = 0;
  let next = 1;
  return {
    timers: {
      setTimeout: (run: () => void, ms: number) => {
        pending.set(next, { at: now + ms, run });
        return next++;
      },
      clearTimeout: (id: number | undefined) => {
        if (id !== undefined) pending.delete(id);
      },
    },
    advance(ms: number) {
      now += ms;
      for (const [id, t] of [...pending]) {
        if (t.at <= now) {
          pending.delete(id);
          t.run();
        }
      }
    },
  };
}

test("the spinner shows after 500 ms of loading, never before", () => {
  const clock = fakeTimers();
  const seen: boolean[] = [];
  const flag = delayedFlag((on) => seen.push(on), clock.timers);
  flag.update(true);
  clock.advance(SPINNER_DELAY_MS - 1);
  assert.deepEqual(seen, [], "a fast answer shows no spinner");
  clock.advance(1);
  assert.deepEqual(seen, [true]);
  flag.update(false);
  assert.deepEqual(seen, [true, false]);
});

test("an answer inside 500 ms never shows the spinner; dispose stops the timer", () => {
  const clock = fakeTimers();
  const seen: boolean[] = [];
  const flag = delayedFlag((on) => seen.push(on), clock.timers);
  flag.update(true);
  clock.advance(200);
  flag.update(false);
  clock.advance(1000);
  assert.deepEqual(seen, [false]);
  flag.update(true);
  flag.dispose();
  clock.advance(1000);
  assert.deepEqual(seen, [false]);
});

test("revoking the 10th row of 12 while folded sends the focus to Show all, not to a missing row", () => {
  const ids = Array.from({ length: 12 }, (_, i) => `s${i}`);
  assert.equal(focusAfterRevoke(ids, 9, 10), SHOW_ALL_FOCUS);
  assert.equal(focusAfterRevoke(ids, 3, 10), "s4", "a visible next row keeps the old rule");
});

test("revoking the 10th row of 11 leaves 10 rows and no Show all: the previous row", () => {
  const ids = Array.from({ length: 11 }, (_, i) => `s${i}`);
  assert.equal(focusAfterRevoke(ids, 9, 10), "s8");
});

test("with every row shown the next row gets the focus as before", () => {
  const ids = Array.from({ length: 12 }, (_, i) => `s${i}`);
  assert.equal(focusAfterRevoke(ids, 9), "s10");
  assert.equal(focusAfterRevoke(["a"], 0), null);
});
