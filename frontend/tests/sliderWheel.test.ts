// Run with `npm test`. The pure rules of the slider's mouse wheel (`src/lib/sliderWheel.ts`,
// `specs/0168-slider-wheel/` criteria 1 to 9).

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  BURST_IDLE_MS,
  NOTCH_PX,
  WheelBurst,
  canMove,
  isInert,
  keyFor,
  wheelDelta,
  type WheelKey,
  type WheelSink,
} from "../src/lib/sliderWheel.ts";

/** A manual clock: `set` stores the callback, `tick` runs it when the time has come. */
function clock() {
  let now = 0;
  const timers = new Map<number, { at: number; fn: () => void }>();
  let next = 1;
  return {
    timers: {
      set: (fn: () => void, ms: number) => {
        timers.set(next, { at: now + ms, fn });
        return next++;
      },
      clear: (id: unknown) => void timers.delete(id as number),
    },
    advance(ms: number) {
      now += ms;
      for (const [id, timer] of [...timers]) {
        if (timer.at <= now) {
          timers.delete(id);
          timer.fn();
        }
      }
    },
  };
}

function rig() {
  const log: string[] = [];
  const sink: WheelSink = {
    press: (key: WheelKey, repeat: boolean) =>
      log.push(`down ${key.key}${key.shiftKey ? "+shift" : ""}${repeat ? " repeat" : ""}`),
    release: (key: WheelKey) => log.push(`up ${key.key}`),
  };
  const time = clock();
  return { log, burst: new WheelBurst(sink, time.timers), time };
}
const free = () => true;

test("a pixel notch is its delta, a line notch counts 10 px per line, a page 300 px", () => {
  assert.equal(wheelDelta({ deltaX: 0, deltaY: 100, deltaMode: 0, shiftKey: false }), 100);
  assert.equal(wheelDelta({ deltaX: 0, deltaY: -3, deltaMode: 1, shiftKey: false }), -30);
  assert.equal(wheelDelta({ deltaX: 0, deltaY: 1, deltaMode: 2, shiftKey: false }), 300);
});

test("Shift turns the wheel into horizontal scrolling: the delta is read from x then", () => {
  assert.equal(wheelDelta({ deltaX: -100, deltaY: 0, deltaMode: 0, shiftKey: true }), -100);
  // A purely horizontal swipe without Shift is not a notch.
  assert.equal(wheelDelta({ deltaX: 80, deltaY: 0, deltaMode: 0, shiftKey: false }), 0);
});

test("wheel up increases: ArrowUp, wheel down ArrowDown", () => {
  assert.deepEqual(keyFor(1, false, "page"), { key: "ArrowUp", shiftKey: false });
  assert.deepEqual(keyFor(-1, false, "shift"), { key: "ArrowDown", shiftKey: false });
});

test("Shift is the large step: PageUp where the slider has one, else Shift+Arrow", () => {
  assert.deepEqual(keyFor(1, true, "page"), { key: "PageUp", shiftKey: false });
  assert.deepEqual(keyFor(-1, true, "page"), { key: "PageDown", shiftKey: false });
  assert.deepEqual(keyFor(1, true, "shift"), { key: "ArrowUp", shiftKey: true });
});

test("each full notch is one press, the first of a burst acts even when small", () => {
  const { log, burst } = rig();
  burst.turn(-100, false, "page", free);
  burst.turn(-100, false, "page", free);
  assert.deepEqual(log, ["down ArrowUp", "down ArrowUp repeat"]);
});

test("small trackpad deltas add up to a notch after the first press", () => {
  const { log, burst } = rig();
  burst.turn(-5, false, "page", free);
  for (let i = 0; i < 5; i += 1) {
    burst.turn(-5, false, "page", free);
  }
  assert.equal(log.length, 1);
  burst.turn(-5, false, "page", free);
  assert.equal(NOTCH_PX, 30);
  assert.equal(log.length, 2);
});

test("a large delta is still one step per event", () => {
  const { log, burst } = rig();
  burst.turn(-900, false, "page", free);
  assert.equal(log.length, 1);
});

test("a burst ends after the idle time with one release of the last key", () => {
  const { log, burst, time } = rig();
  burst.turn(-100, false, "page", free);
  time.advance(BURST_IDLE_MS - 1);
  burst.turn(-100, false, "page", free);
  time.advance(BURST_IDLE_MS - 1);
  assert.deepEqual(log, ["down ArrowUp", "down ArrowUp repeat"]);
  time.advance(1);
  assert.deepEqual(log, ["down ArrowUp", "down ArrowUp repeat", "up ArrowUp"]);
  // The next turn is a new burst: a first press without `repeat`.
  burst.turn(100, false, "page", free);
  assert.equal(log.at(-1), "down ArrowDown");
});

test("a change of direction inside a burst stays one burst, one release", () => {
  const { log, burst, time } = rig();
  burst.turn(-100, false, "page", free);
  burst.turn(100, false, "page", free);
  time.advance(BURST_IDLE_MS);
  assert.deepEqual(log, ["down ArrowUp", "down ArrowDown repeat", "up ArrowDown"]);
});

test("at the end of the range nothing is pressed and no burst starts", () => {
  const { log, burst, time } = rig();
  burst.turn(-100, false, "page", () => false);
  time.advance(BURST_IDLE_MS);
  assert.deepEqual(log, []);
});

test("end() releases at once, for a slider that goes away; with nothing pressed it does nothing", () => {
  const { log, burst } = rig();
  burst.end();
  assert.deepEqual(log, []);
  burst.turn(-100, true, "page", free);
  burst.end();
  assert.deepEqual(log, ["down PageUp", "up PageUp"]);
});

test("canMove: the ends block one direction, a mixed value (no number) moves both", () => {
  assert.equal(canMove({ now: 100, min: 0, max: 100 }, 1), false);
  assert.equal(canMove({ now: 100, min: 0, max: 100 }, -1), true);
  assert.equal(canMove({ now: 0, min: 0, max: 100 }, -1), false);
  assert.equal(canMove({ now: null, min: 0, max: 100 }, 1), true);
  assert.equal(canMove({ now: 5, min: 0, max: null }, 1), true);
});

test("a disabled or read-only slider is inert", () => {
  assert.equal(isInert({ disabled: "true", readonly: null }), true);
  assert.equal(isInert({ disabled: null, readonly: "true" }), true);
  assert.equal(isInert({ disabled: "false", readonly: null }), false);
});
