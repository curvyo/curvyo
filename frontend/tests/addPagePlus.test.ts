// The Add page plus (`specs/7v46-add-page-plus` criteria 1, 4, 6, 7, 9): size and hide rules and
// the keys of the picker.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  chosenMachine,
  firstKind,
  machineOfKind,
  pickerTarget,
  plusBox,
  plusGlyph,
  readSlot,
  type AddPageSlot,
} from "../src/lib/addPagePlus.ts";

const view = { width: 1000, height: 800 };
const slot = (over: Partial<AddPageSlot> = {}): AddPageSlot => ({
  x: 0, y: 0, width: 210, height: 297,
  screenX: 100, screenY: 100, screenWidth: 300, screenHeight: 400,
  ...over,
});

test("the plus is 40 px (48 coarse) and centred in the slot", () => {
  assert.deepEqual(plusBox(slot(), false, view), { left: 230, top: 280, size: 40 });
  assert.equal(plusBox(slot(), true, view)?.size, 48);
});

test("the plus never grows with zoom and shrinks to the slot's shorter side", () => {
  assert.equal(plusBox(slot({ screenWidth: 3000, screenHeight: 4000 }), false, { width: 5000, height: 5000 })?.size, 40);
  assert.equal(plusBox(slot({ screenWidth: 30, screenHeight: 40 }), false, view)?.size, 30);
});

test("under 24 px the plus is not drawn, at 24 px it is", () => {
  assert.equal(plusBox(slot({ screenWidth: 23.9, screenHeight: 30 }), false, view), null);
  assert.equal(plusBox(slot({ screenWidth: 24, screenHeight: 24 }), false, view)?.size, 24);
});

test("a slot outside the view hides the plus; one partly in view keeps it", () => {
  assert.equal(plusBox(slot({ screenX: 1000 }), false, view), null);
  assert.equal(plusBox(slot({ screenX: -300 }), false, view), null);
  assert.equal(plusBox(slot({ screenY: 800 }), false, view), null);
  assert.notEqual(plusBox(slot({ screenX: 900 }), false, view), null);
  assert.equal(plusBox(null, false, view), null);
});

test("no slot reads as no plus (no page, view-only, a drag in flight)", () => {
  assert.equal(readSlot("null"), null);
  assert.equal(readSlot(JSON.stringify(slot()))?.width, 210);
});

test("the glyph steps down with the button", () => {
  assert.deepEqual([48, 40, 31, 27, 24].map(plusGlyph), [24, 24, 20, 16, 16]);
});

const kinds = [
  { id: "drawing", label: "Drawing", icon: "pencil", workbench: "drawing" },
  { id: "sketch", label: "Sketch", icon: "ruler", workbench: "sketch" },
  { id: "curvyo.laser", label: "Laser", icon: "zap", workbench: "manufacturing" },
];
const machine = (id: string, chosen: boolean) => ({ id, name: id, width: 1, height: 1, builtin: true, chosen });

test("the remembered kind is focused first; a missing or unoffered one gives Drawing", () => {
  assert.equal(firstKind(kinds, "curvyo.laser"), "curvyo.laser");
  assert.equal(firstKind(kinds, "curvyo.plotter"), "drawing");
  assert.equal(firstKind(kinds, null), "drawing");
});

test("a kind with a machine takes the chosen one, else the first; others take none", () => {
  const list = [machine("a", false), machine("b", true)];
  assert.equal(chosenMachine(list)?.id, "b");
  assert.equal(chosenMachine([machine("a", false)])?.id, "a");
  assert.equal(chosenMachine([]), null);
  assert.equal(machineOfKind(kinds[2], () => list)?.id, "b");
  assert.equal(machineOfKind(kinds[0], () => list), null);
});

test("Tab and the arrows move between kinds and stop at the ends", () => {
  assert.equal(pickerTarget("Tab", false, 0, 3), 1);
  assert.equal(pickerTarget("Tab", true, 1, 3), 0);
  assert.equal(pickerTarget("Tab", false, 2, 3), 2);
  assert.equal(pickerTarget("Tab", true, 0, 3), 0);
  assert.equal(pickerTarget("ArrowDown", false, 1, 3), 2);
  assert.equal(pickerTarget("ArrowUp", false, 1, 3), 0);
  assert.equal(pickerTarget("Home", false, 2, 3), 0);
  assert.equal(pickerTarget("End", false, 0, 3), 2);
  assert.equal(pickerTarget("a", false, 0, 3), null);
});
