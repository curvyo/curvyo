// The Add page plus and its list (`specs/7v46-add-page-plus` criteria 1, 2, 4, 29, 30, 32, 36, 37,
// 40): size, hide and room rules, the machine a row shows and the keys of the list.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  chosenMachine,
  edgeBefore,
  firstKind,
  blockHeight,
  listHeight,
  listRoom,
  listTarget,
  machineOfKind,
  plusBox,
  plusGlyph,
  plusLayout,
  shownMachine,
  readSlot,
  type AddPageSlot,
} from "../src/lib/addPagePlus.ts";

const view = { width: 1000, height: 800 };
const slot = (over: Partial<AddPageSlot> = {}): AddPageSlot => ({
  x: 0, y: 0, width: 210, height: 297,
  screenX: 100, screenY: 100, screenWidth: 300, screenHeight: 400,
  ...over,
});

test("the plus is 64 px (72 coarse) and centred in the slot", () => {
  assert.deepEqual(plusBox(slot(), false, view), { left: 218, top: 268, size: 64 });
  assert.equal(plusBox(slot(), true, view)?.size, 72);
});

test("the plus never grows with zoom and shrinks to the slot's shorter side", () => {
  assert.equal(plusBox(slot({ screenWidth: 3000, screenHeight: 4000 }), false, { width: 5000, height: 5000 })?.size, 64);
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

test("a slot running past the view's edge puts the plus in its part in view, never before the slot", () => {
  // The slot starts 60 px before the right edge: the plus is centred in those 60 px.
  assert.deepEqual(plusBox(slot({ screenX: 940, screenY: 0, screenWidth: 800, screenHeight: 1200 }), false, view), { left: 940, top: 368, size: 64 });
  // Only 20 px in view and no page before: the plus starts at the slot.
  assert.equal(plusBox(slot({ screenX: 980, screenWidth: 800 }), false, view)?.left, 980);
  // A slot that starts left of the view: centred in the part in view.
  assert.equal(plusBox(slot({ screenX: -500, screenWidth: 700 }), false, view)?.left, 68);
});

test("with the slot past the view, the plus sits in the gap after the last page", () => {
  // Page ends at 900, slot starts at 1100 (out of a 1000 px view): the plus is beside the page.
  const s = slot({ screenX: 1100, screenY: 0, screenWidth: 800, screenHeight: 1200 });
  assert.deepEqual(plusBox(s, false, view, 900), { left: 936, top: 368, size: 64 });
  // A gap too narrow for the plus: it keeps 8 px from the page and runs past the view's edge.
  assert.equal(plusBox(s, false, view, 970)?.left, 978);
  // Page edge past the view too: hidden.
  assert.equal(plusBox(s, false, view, 1000), null);
});

test("the edge before the slot is the nearest page to its left in the same row", () => {
  const s = slot({ screenX: 500, screenY: 100, screenWidth: 300, screenHeight: 400 });
  const page = (x: number, y: number) => ({ screenX: x, screenY: y, screenWidth: 300, screenHeight: 400 });
  assert.equal(edgeBefore(s, [page(0, 100), page(150, 100)]), 450);
  assert.equal(edgeBefore(s, [page(150, 600)]), 500);
  assert.equal(edgeBefore(s, []), 500);
});

test("no slot reads as no plus (no page, view-only, a drag in flight)", () => {
  assert.equal(readSlot("null"), null);
  assert.equal(readSlot(JSON.stringify(slot()))?.width, 210);
});

test("the glyph is 32 px at 2 px from 56 px, then steps down with the button", () => {
  assert.deepEqual(plusGlyph(72), { size: 32, stroke: 2 });
  assert.deepEqual(plusGlyph(64), { size: 32, stroke: 2 });
  assert.deepEqual([48, 31, 27, 24].map((n) => plusGlyph(n).size), [24, 20, 16, 16]);
  assert.equal(plusGlyph(48).stroke, 1.5);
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

test("the machine a row shows: the remembered one, else the chosen, else the first (criterion 40)", () => {
  const list = [machine("a", false), machine("b", true), machine("c", false)];
  assert.equal(shownMachine(list, "c")?.id, "c");
  assert.equal(shownMachine(list, "gone")?.id, "b");
  assert.equal(shownMachine(list, null)?.id, "b");
  assert.equal(shownMachine([machine("a", false)], null)?.id, "a");
  assert.equal(shownMachine([], "a"), null);
  assert.equal(machineOfKind(kinds[2], () => list, (kind) => (kind === "curvyo.laser" ? "a" : null))?.id, "a");
});

test("the list's height: box, a row per kind, a line per output kind; the block adds the plus and the reserve", () => {
  assert.equal(listHeight(3, 1, false), 6 + 108 + 24);
  assert.equal(listHeight(3, 1, true), 6 + 132 + 36);
  // 64 + 4 + 138 + 84 = 290 (UX notes §3.1)
  assert.equal(blockHeight(3, 1, false), 290);
  assert.equal(blockHeight(3, 0, false), 64 + 4 + 114);
  assert.deepEqual(listRoom(3, 1, false), { width: 192, height: 306 });
});

const SLOT_BIG = slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 700 });

test("with room, the plus and the list are one block centred in the slot (criteria 2, 29, 30)", () => {
  const layout = plusLayout(SLOT_BIG, false, view, 90, 3, 1);
  // Inset 8 px: x 108..592 (centre 350), y 28..712 (height 684, block 290: top 225).
  assert.deepEqual(layout?.plus, { left: 318, top: 225, size: 64 });
  assert.deepEqual(layout?.list, { left: 262, top: 293, width: 176, height: 138 });
  // The plus is centred on the slot horizontally.
  assert.equal((layout?.plus.left ?? 0) + 32, SLOT_BIG.screenX + SLOT_BIG.screenWidth / 2);
});

test("the list hides whole when the slot is too narrow or too low (criterion 36)", () => {
  const narrow = plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 191, screenHeight: 700 }), false, view, 90, 3, 1);
  assert.equal(narrow?.list, null);
  assert.equal(narrow?.plus.size, 64);
  assert.equal(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 192, screenHeight: 700 }), false, view, 90, 3, 1)?.list?.width, 176);
  assert.equal(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 305 }), false, view, 90, 3, 1)?.list, null);
  assert.notEqual(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 306 }), false, view, 90, 3, 1)?.list, null);
});

test("only the part of the slot in view counts for the room", () => {
  // The slot runs 100 px past the right edge: 150 px in view, under 192.
  assert.equal(plusLayout(slot({ screenX: 850, screenY: 20, screenWidth: 500, screenHeight: 700 }), false, view, 800, 3, 1)?.list, null);
});

test("a coarse pointer makes every row 44 px, the lines 36 and the plus 72", () => {
  assert.equal(blockHeight(3, 1, true), 72 + 4 + (6 + 132 + 36) + 100);
  const layout = plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 700 }), true, view, 90, 3, 1);
  assert.equal(layout?.plus.size, 72);
  assert.equal(layout?.list?.height, 174);
});

test("with no machine kind the block has no reserve; no kind gives the plus alone; no slot gives nothing", () => {
  assert.equal(blockHeight(2, 0, false), 64 + 4 + 6 + 72);
  assert.equal(plusLayout(SLOT_BIG, false, view, 90, 0, 0)?.list, null);
  assert.equal(plusLayout(null, false, view, 0, 3, 1), null);
  assert.equal(plusLayout(slot({ screenX: 1000 }), false, view, 1000, 3, 1), null);
});

test("Up and Down move between the buttons and stop at the ends; Home and End jump", () => {
  assert.equal(listTarget("ArrowDown", 0, 5), 1);
  assert.equal(listTarget("ArrowDown", 4, 5), 4);
  assert.equal(listTarget("ArrowUp", 0, 5), 0);
  assert.equal(listTarget("ArrowUp", 3, 5), 2);
  assert.equal(listTarget("Home", 3, 5), 0);
  assert.equal(listTarget("End", 0, 5), 4);
  assert.equal(listTarget("Tab", 0, 5), null);
  assert.equal(listTarget("ArrowLeft", 2, 5), null);
});
