// The pure rules of the Adjustments group (`specs/0135-image-optimisation` criteria 2, 3, 26).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  bandBreak,
  dropSlots,
  fieldStep,
  insertedAt,
  landingIndex,
  openAfterInsert,
  openAfterMove,
  openAfterRemove,
  parseStrength,
} from "../src/lib/adjustText.ts";
import { STRENGTH_TRACK, adjustBar, adjustStepped, adjustValueAt } from "../src/lib/adjustTrack.ts";
import type { StepRow } from "../src/lib/adjustmentsView.ts";

function row(kind: StepRow["kind"]): StepRow {
  return {
    index: 0,
    kind,
    name: kind,
    enabled: true,
    presetInUse: false,
    unknown: kind === "unknown",
    line: "",
    fields: [],
    up: true,
    down: true,
    accessibleName: kind,
  };
}

test("criterion 26 (`cb8k` 29: Strength's Value field): a step 1, the large step 10, held to 0 and 100", () => {
  assert.equal(adjustStepped(STRENGTH_TRACK, 50, 1, "normal"), 51);
  assert.equal(adjustStepped(STRENGTH_TRACK, 50, -1, "normal"), 49);
  assert.equal(adjustStepped(STRENGTH_TRACK, 50, 1, "coarse"), 60);
  assert.equal(adjustStepped(STRENGTH_TRACK, 95, 1, "coarse"), 100, "held to 100");
  assert.equal(adjustStepped(STRENGTH_TRACK, 3, -1, "coarse"), 0, "held to 0");
});

test("Strength's bar maps a position to a whole percent and back", () => {
  assert.equal(adjustValueAt(STRENGTH_TRACK, 0, "normal"), 0);
  assert.equal(adjustValueAt(STRENGTH_TRACK, 0.5, "normal"), 50);
  assert.equal(adjustValueAt(STRENGTH_TRACK, 500 / 130, "normal"), 100);
  assert.equal(adjustValueAt(STRENGTH_TRACK, Number.NaN, "normal"), 0);
  assert.equal(adjustBar(STRENGTH_TRACK, 50), 0.5);
  assert.equal(adjustValueAt(STRENGTH_TRACK, 0.496, "normal"), 50);
});

test("a typed Strength is a whole number from 0 to 100", () => {
  assert.equal(parseStrength("80"), 80);
  assert.equal(parseStrength(" 80 % "), 80);
  assert.equal(parseStrength("100"), 100);
  assert.equal(parseStrength("120"), null);
  assert.equal(parseStrength("-1"), null);
  assert.equal(parseStrength("5.5"), null);
  assert.equal(parseStrength(""), null);
});

test("criterion 3: a drag lands inside the source row's band only", () => {
  const rows = [row("denoise"), row("levels"), row("sharpen")];
  assert.deepEqual(dropSlots(rows, 1), { first: 0, last: 3 });
  assert.equal(landingIndex(0, 3), 2, "below the last row: the end");
  assert.equal(landingIndex(2, 0), 0);
  assert.equal(landingIndex(1, 1), 1, "its own place");
  assert.equal(landingIndex(1, 2), 1, "its own place from below");
  assert.equal(dropSlots([row("unknown")], 0), null, "an unknown row does not drag");
  const mixed = [row("levels"), row("unknown"), row("sharpen")];
  assert.deepEqual(dropSlots(mixed, 0), { first: 0, last: 1 });
  assert.equal(bandBreak(mixed, 1), true);
  assert.equal(bandBreak(mixed, 0), false);
  assert.equal(bandBreak(rows, 1), false);
});

test("criterion 3: Crop and Resize are band A, split from the tone rows by a hairline", () => {
  const rows = [row("crop"), row("crop"), row("resize"), row("channel_mix"), row("curves")];
  assert.equal(bandBreak(rows, 1), false, "two Crop rows share band A");
  assert.equal(bandBreak(rows, 2), false, "Crop and Resize share band A");
  assert.equal(bandBreak(rows, 3), true, "a hairline above the first tone row");
  assert.deepEqual(dropSlots(rows, 0), { first: 0, last: 2 }, "a Crop passes only Crops");
  assert.deepEqual(dropSlots(rows, 2), { first: 2, last: 3 }, "Resize stays in its place");
  assert.deepEqual(dropSlots(rows, 4), { first: 3, last: 5 }, "a tone row never lands in band A");
});

test("the open rows follow a move, a remove and an add", () => {
  assert.deepEqual([...openAfterMove(new Set([1]), 1, 2)], [2]);
  assert.deepEqual([...openAfterMove(new Set([2]), 1, 2)].sort(), [1]);
  assert.deepEqual([...openAfterMove(new Set([0, 3]), 3, 1)].sort(), [0, 1]);
  assert.deepEqual([...openAfterRemove(new Set([0, 1, 2]), 1)].sort(), [0, 1]);
  assert.deepEqual([...openAfterInsert(new Set([0, 1]), 1)].sort(), [0, 1, 2]);
});

test("the inserted step is found by its place in the new list", () => {
  assert.equal(insertedAt(["levels", "sharpen"], ["levels", "contours", "sharpen"]), 1);
  assert.equal(insertedAt(["levels"], ["levels", "levels"]), 1);
  assert.equal(insertedAt([], ["levels"]), 0);
  assert.equal(insertedAt(["levels"], ["levels"]), null);
});

test("the field steps follow the decimals", () => {
  assert.equal(fieldStep(0)("37", "ArrowUp", false), "38");
  assert.equal(fieldStep(2)("0.88", "ArrowDown", false), "0.87");
  assert.equal(fieldStep(2)("0.88", "ArrowUp", true), "0.98");
  assert.equal(fieldStep(0)("x", "ArrowUp", false), null);
  assert.equal(fieldStep(0)("5", "a", false), null);
});
