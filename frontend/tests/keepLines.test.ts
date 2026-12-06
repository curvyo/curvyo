import assert from "node:assert/strict";
import { test } from "node:test";

import { keepLines } from "../src/lib/keepLines.ts";

test("the same lines keep the array the state holds, so no render follows", () => {
  const held: string[] = [];
  assert.equal(keepLines(held, []), held);
  const lines = ["Radius 3 mm", "Drag: all corners"];
  assert.equal(keepLines(lines, ["Radius 3 mm", "Drag: all corners"]), lines);
});

test("other lines replace the array", () => {
  const lines = ["Radius 3 mm"];
  const next = ["Radius 4 mm"];
  assert.equal(keepLines(lines, next), next);
  const longer = ["Radius 3 mm", "Shift: one corner"];
  assert.equal(keepLines(lines, longer), longer);
  const none: string[] = [];
  assert.equal(keepLines(lines, none), none);
});
