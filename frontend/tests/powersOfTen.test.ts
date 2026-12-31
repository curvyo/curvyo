// Run with `npm test`. `src/lib/powersOfTen.ts` and the squared merge distance of
// `src/lib/tracePaletteText.ts` (ADR vtqk decision 7, task 6.4a): the same numbers in every engine.

import assert from "node:assert/strict";
import { test } from "node:test";

import { decimalsOfStep, pow10 } from "../src/lib/powersOfTen.ts";
import { MERGE_DISTANCE_BYTES, hexChannels, sameColour } from "../src/lib/tracePaletteText.ts";

test("pow10 is the nearest double to the text of the power", () => {
  for (let k = -15; k <= 15; k += 1) {
    assert.equal(Object.is(pow10(k), Number(`1e${k}`)), true, `10^${k}`);
  }
});

test("pow10 refuses a power outside the table", () => {
  assert.throws(() => pow10(16), RangeError);
  assert.throws(() => pow10(-16), RangeError);
  assert.throws(() => pow10(0.5), RangeError);
});

test("the decimals of a step are one more than its magnitude, never below zero", () => {
  const cases: [number, number][] = [
    [0.001, 4],
    [0.01, 3],
    [0.1, 2],
    [0.25, 2],
    [0.5, 2],
    [1, 1],
    [5, 1],
    [10, 0],
    [100, 0],
  ];
  for (const [step, decimals] of cases) {
    assert.equal(decimalsOfStep(step), decimals, `step ${step}`);
  }
});

test("the decimals of a step equal the old formula wherever that one is not at a power of ten", () => {
  for (const step of [0.002, 0.03, 0.15, 0.3, 0.7, 2, 3, 20, 50, 250]) {
    assert.equal(decimalsOfStep(step), Math.max(0, Math.ceil(-Math.log10(step)) + 1), `step ${step}`);
  }
});

test("the squared distance decides as the crate's root of the sum does, for every integer sum", () => {
  for (let sum = 0; sum <= 200; sum += 1) {
    assert.equal(sum < MERGE_DISTANCE_BYTES * MERGE_DISTANCE_BYTES, Math.sqrt(sum) < MERGE_DISTANCE_BYTES, `sum ${sum}`);
  }
});

test("a colour within the merge distance is the palette's, one beyond is not", () => {
  const [r, g, b] = hexChannels("#808080");
  const hex = (x: number, y: number, z: number) =>
    `#${[x, y, z].map((c) => c.toString(16).padStart(2, "0")).join("")}`;
  const near = hex(r + 5, g + 5, b + 0); // sum 50
  const far = hex(r + 5, g + 5, b + 5); // sum 75
  assert.equal(sameColour([near], "#808080"), near);
  assert.equal(sameColour([far], "#808080"), null);
});
