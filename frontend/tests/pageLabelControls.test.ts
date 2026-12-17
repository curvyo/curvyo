// The page label's controls (`specs/7v46-add-page-plus` criteria 41, 46): the hide order on narrow
// frames of UX notes §7.2, with the worked example of its table.
import { test } from "node:test";
import assert from "node:assert/strict";
import { labelControls } from "../src/lib/pages.ts";

// A laser page: two toggles, the chip "Laser" 49 px wide, a machine name 100 px wide.
const laser = (width: number, over: Partial<Parameters<typeof labelControls>[0]> = {}) =>
  labelControls({ width, chip: 49, toggles: 2, machineText: 100, canDelete: true, coarse: false, ...over });

test("at 361 px every control shows with the full machine text", () => {
  assert.deepEqual(laser(361), { machine: { text: 100 }, rename: true, remove: true });
  assert.deepEqual(laser(900), { machine: { text: 100 }, rename: true, remove: true });
});

test("309 to 360 px: the machine text shrinks toward 48 px", () => {
  assert.deepEqual(laser(360), { machine: { text: 99 }, rename: true, remove: true });
  assert.deepEqual(laser(309), { machine: { text: 48 }, rename: true, remove: true });
});

test("279 to 308 px: Delete goes, the machine text takes the room it gains", () => {
  assert.deepEqual(laser(308), { machine: { text: 77 }, rename: true, remove: false });
  assert.deepEqual(laser(279), { machine: { text: 48 }, rename: true, remove: false });
});

test("249 to 278 px: Rename goes as well", () => {
  assert.deepEqual(laser(278), { machine: { text: 77 }, rename: false, remove: false });
  assert.deepEqual(laser(249), { machine: { text: 48 }, rename: false, remove: false });
});

test("181 to 248 px: the machine button keeps only its glyph", () => {
  assert.deepEqual(laser(248), { machine: { text: 0 }, rename: false, remove: false });
  assert.deepEqual(laser(181), { machine: { text: 0 }, rename: false, remove: false });
});

test("96 to 180 px: no control; under 96 px none either", () => {
  assert.deepEqual(laser(180), { machine: null, rename: false, remove: false });
  assert.deepEqual(laser(96), { machine: null, rename: false, remove: false });
  assert.deepEqual(laser(95, { machineText: null }), { machine: null, rename: false, remove: false });
});

test("a long machine name is capped at 160 px", () => {
  assert.equal(laser(2000, { machineText: 400 }).machine?.text, 160);
});

test("a page without a machine skips the machine steps", () => {
  const drawing = (width: number) => labelControls({ width, chip: 49, toggles: 0, machineText: null, canDelete: true, coarse: false });
  // 36 + 6 + 49 = 91 of existing parts; Rename and Delete need 30 each.
  assert.deepEqual(drawing(151), { machine: null, rename: true, remove: true });
  assert.deepEqual(drawing(150), { machine: null, rename: true, remove: false });
  assert.deepEqual(drawing(120), { machine: null, rename: false, remove: false });
});

test("one page: Delete is never offered", () => {
  assert.deepEqual(laser(900, { canDelete: false }), { machine: { text: 100 }, rename: true, remove: false });
  assert.deepEqual(labelControls({ width: 200, chip: 49, toggles: 0, machineText: null, canDelete: false, coarse: false }), {
    machine: null,
    rename: true,
    remove: false,
  });
});

test("a coarse pointer needs 32 px per control", () => {
  assert.deepEqual(laser(377, { coarse: true }), { machine: { text: 100 }, rename: true, remove: true });
  assert.deepEqual(laser(325, { coarse: true }), { machine: { text: 48 }, rename: true, remove: true });
  assert.deepEqual(laser(324, { coarse: true }), { machine: { text: 85 }, rename: true, remove: false });
  assert.deepEqual(laser(248, { coarse: true }).machine, { text: 0 });
  assert.equal(laser(189, { coarse: true }).machine?.text, 0);
  assert.equal(laser(188, { coarse: true }).machine, null);
});
