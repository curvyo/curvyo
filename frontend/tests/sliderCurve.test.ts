// Run with `npm test` (needs `npm run build:wasm`). The log curves of `src/lib/sliderCurve.ts`
// (Rust, `libm`) against the formulas they replaced, computed by this engine's `Math`: equal, or
// a few last digits apart (ADR vtqk decision 7, task 6.4b). The pinned bits are the Rust test's.

import "./support/wasm.ts";

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  hundredCurvePosition,
  hundredCurveValue,
  levelsGamma,
  levelsMid,
  logTrackPosition,
  logTrackValue,
} from "../src/lib/sliderCurve.ts";

const buffer = new DataView(new ArrayBuffer(8));
function ulps(a: number, b: number): number {
  buffer.setFloat64(0, a);
  const x = buffer.getBigInt64(0);
  buffer.setFloat64(0, b);
  const y = buffer.getBigInt64(0);
  return Number(x > y ? x - y : y - x);
}
function near(got: number, old: number, within: number, what: string) {
  assert.ok(ulps(got, old) <= within, `${what}: ${got} against the old ${old}`);
}

const POSITIONS = [0, 0.001, 0.1, 0.25, 1 / 3, 0.5, 0.7, 0.75, 0.9, 0.999, 1];
const TRACKS: [number, number][] = [
  [0.1, 100],
  [1, 1000],
  [0.01, 4],
  [5, 500],
];

test("a log track's value and position are the old formulas to the last digits", () => {
  for (const [min, max] of TRACKS) {
    for (const p of POSITIONS) {
      near(logTrackValue(min, max, p), min * (max / min) ** p, 2, `value ${min} ${max} ${p}`);
    }
    for (const v of [min, min * 2, min * 3.7, (min + max) / 2, max * 0.9, max]) {
      near(logTrackPosition(min, max, v), Math.log(v / min) / Math.log(max / min), 1, `position ${min} ${max} ${v}`);
    }
  }
});

test("the hundred curve and its inverse are the old formulas to the last digit", () => {
  for (const p of POSITIONS) near(hundredCurveValue(p), (100 ** p - 1) / 99, 1, `value ${p}`);
  for (const t of [-0.05, 0, 0.001, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 1]) {
    const inner = 1 + 99 * t;
    near(hundredCurvePosition(t), inner > 0 ? Math.log(inner) / Math.log(100) : -1, 1, `position ${t}`);
  }
});

test("Levels' gamma and its mid grey are the old formulas to the last digit", () => {
  for (const t of [0.001, 0.01, 0.1, 0.25, 0.3, 0.5, 0.6, 0.75, 0.9, 0.999]) {
    near(levelsGamma(t), Math.log(t) / Math.log(0.5), 1, `gamma ${t}`);
  }
  for (const g of [0.1, 0.25, 0.5, 0.75, 1, 1.3, 2, 2.5, 4]) near(levelsMid(g), Math.pow(0.5, g), 1, `mid ${g}`);
});

test("the wasm result is the Rust result: the same bits as the pinned table", () => {
  assert.equal(ulps(logTrackValue(0.1, 100, 0), 0.1), 0);
  assert.equal(logTrackPosition(1, 1000, 1), 0);
  assert.equal(hundredCurveValue(0), 0);
  assert.equal(hundredCurvePosition(-0.05), -1);
});
