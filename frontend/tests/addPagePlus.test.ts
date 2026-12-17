// The Add page plus and its list (`specs/7v46-add-page-plus` criteria 1, 2, 4, 29, 30, 32, 36, 37,
// 38, 39, 51): size, hide and room rules, the rows, the remembered row and the keys of the list.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  boxHeight,
  buildRows,
  decodeRow,
  edgeBefore,
  encodeRow,
  listRoom,
  listTarget,
  ownMachines,
  plusBox,
  plusGlyph,
  plusLayout,
  readSlot,
  rememberedRow,
  type AddPageSlot,
} from "../src/lib/addPagePlus.ts";

const view = { width: 1000, height: 800 };
const slot = (over: Partial<AddPageSlot> = {}): AddPageSlot => ({
  x: 0, y: 0, width: 210, height: 297,
  screenX: 100, screenY: 100, screenWidth: 300, screenHeight: 400,
  ...over,
});

test("the plus alone is 64 px (72 coarse) and centred in the slot", () => {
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
  { id: "curvyo.cutter", label: "Plotter", icon: "slice", workbench: "manufacturing" },
  { id: "curvyo.embroidery", label: "Embroidery", icon: "spool", workbench: "manufacturing" },
];
const machine = (id: string, name = id) => ({ id, name });
const lists: Record<string, ReturnType<typeof machine>[]> = {
  "curvyo.laser": [machine("l1", "Ortur LM3"), machine("l2", "Glowforge Pro")],
  "curvyo.embroidery": [machine("e1", "Bernina 570")],
};
const profilesOf = (kind: string) => lists[kind] ?? [];

test("only the maker's own machines of the kind's section become machines (29, Proposal)", () => {
  const row = (id: string, builtin: boolean) => ({ id, name: `N ${id}`, builtin }) as never;
  const sections = [
    { process: "curvyo.laser", rows: [row("generic-laser", true), row("my-ortur", false)] },
    { process: "curvyo.cutter", rows: [row("cricut", true), row("silhouette", true)] },
    { process: "curvyo.embroidery", rows: [row("own-1", false), row("own-2", false)] },
  ] as never;
  assert.deepEqual(ownMachines(sections, "curvyo.laser"), [{ id: "my-ortur", name: "N my-ortur" }]);
  assert.deepEqual(ownMachines(sections, "curvyo.cutter"), []);
  assert.deepEqual(ownMachines(sections, "curvyo.embroidery").map((m) => m.id), ["own-1", "own-2"]);
  assert.deepEqual(ownMachines(sections, "curvyo.cnc"), []);
  assert.deepEqual(ownMachines(undefined, "curvyo.laser"), []);
  // With no own machine at all the list is Drawing and Sketch.
  const none = buildRows(kinds, (kind) => ownMachines(sections, kind).filter(() => false));
  assert.deepEqual(none.map((r) => r.text), ["Drawing", "Sketch"]);
  // The row's machine id is the profile id the add takes.
  assert.equal(buildRows(kinds, (kind) => ownMachines(sections, kind))[2].machine?.id, "my-ortur");
});

test("the rows: Drawing, Sketch, then a row per machine in kind order; no row for a kind without machines (29, 39)", () => {
  const rows = buildRows(kinds, profilesOf);
  assert.deepEqual(rows.map((r) => r.text), ["Drawing", "Sketch", "Ortur LM3", "Glowforge Pro", "Bernina 570"]);
  assert.deepEqual(rows.map((r) => r.kind.id), ["drawing", "sketch", "curvyo.laser", "curvyo.laser", "curvyo.embroidery"]);
  assert.deepEqual(rows.map((r) => r.machine?.id ?? null), [null, null, "l1", "l2", "e1"]);
  assert.equal(new Set(rows.map((r) => r.key)).size, rows.length);
  assert.deepEqual(buildRows(kinds, () => []).map((r) => r.text), ["Drawing", "Sketch"]);
  assert.deepEqual(buildRows(kinds.slice(0, 1), profilesOf).map((r) => r.text), ["Drawing"]);
});

test("the marked row: the remembered one, else its kind's first row, else Drawing (32, 51)", () => {
  const rows = buildRows(kinds, profilesOf);
  assert.equal(rememberedRow(rows, { kind: "curvyo.laser", profile: "l2" })?.text, "Glowforge Pro");
  assert.equal(rememberedRow(rows, { kind: "sketch", profile: "" })?.text, "Sketch");
  // The machine is gone: the kind's first row.
  assert.equal(rememberedRow(rows, { kind: "curvyo.laser", profile: "gone" })?.text, "Ortur LM3");
  // The kind has no row any more, or nothing is stored: Drawing.
  assert.equal(rememberedRow(rows, { kind: "curvyo.cutter", profile: "p1" })?.text, "Drawing");
  assert.equal(rememberedRow(rows, null)?.text, "Drawing");
  assert.equal(rememberedRow([], null), null);
});

test("the remembered row is stored as kind and machine and read back (32)", () => {
  assert.deepEqual(decodeRow(encodeRow({ kind: "curvyo.laser", profile: "l1" })), { kind: "curvyo.laser", profile: "l1" });
  assert.deepEqual(decodeRow(encodeRow({ kind: "drawing", profile: "" })), { kind: "drawing", profile: "" });
  assert.equal(decodeRow(null), null);
  assert.equal(decodeRow("drawing"), null);
});

test("the box height: padding, plus, gap, at most 10 rows (UX notes §3.1)", () => {
  assert.equal(boxHeight(7, false), 8 + 64 + 6 + 224 + 8);
  assert.equal(boxHeight(12, false), 406);
  assert.equal(boxHeight(10, false), 406);
  assert.equal(boxHeight(2, false), 8 + 64 + 6 + 64 + 8);
  assert.equal(boxHeight(12, true), 534);
  assert.equal(boxHeight(1, true), 8 + 72 + 6 + 44 + 8);
  assert.deepEqual(listRoom(7, false), { width: 248, height: 310 + 16 });
});

const SLOT_BIG = slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 700 });

test("with room, the box lies at the slot's top-left and holds the plus (2, 29, 30)", () => {
  const layout = plusLayout(SLOT_BIG, false, view, 90, 7);
  assert.deepEqual(layout?.box, { left: 100, top: 20, width: 232, height: 310 });
  // The plus is the box's inner width wide, 64 px high, 8 px inside.
  assert.deepEqual(layout?.plus, { left: 108, top: 28, width: 216, height: 64, size: 64 });
});

test("the box moves right and down into the part of the slot in view (29)", () => {
  // The slot starts 50 px left of and 40 px above the view.
  const layout = plusLayout(slot({ screenX: -50, screenY: -40, screenWidth: 500, screenHeight: 700 }), false, view, -60, 7);
  assert.deepEqual(layout?.box, { left: 8, top: 8, width: 232, height: 310 });
});

test("the box hides whole when the slot in view is too narrow or too low (36)", () => {
  const narrow = plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 231, screenHeight: 700 }), false, view, 90, 7);
  assert.equal(narrow?.box, null);
  assert.equal(narrow?.plus.size, 64);
  assert.equal(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 232, screenHeight: 700 }), false, view, 90, 7)?.box?.width, 232);
  assert.equal(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 309 }), false, view, 90, 7)?.box, null);
  assert.notEqual(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 310 }), false, view, 90, 7)?.box, null);
  // Only the part in view counts: 142 px of the slot lie inside the view's right inset.
  assert.equal(plusLayout(slot({ screenX: 850, screenY: 20, screenWidth: 500, screenHeight: 700 }), false, view, 800, 7)?.box, null);
});

test("a slot past the view's right edge keeps the box beside the last page, inside the view (29, 30)", () => {
  // The last page ends at 700; the slot starts at 1100, past a 1000 px view: the box is as far right as
  // the view allows (8 px from the edge) and 8 px or more from the page.
  const past = slot({ screenX: 1100, screenY: 20, screenWidth: 500, screenHeight: 700 });
  const layout = plusLayout(past, false, view, 700, 7);
  assert.deepEqual(layout?.box, { left: 760, top: 20, width: 232, height: 310 });
  assert.deepEqual(layout?.plus, { left: 768, top: 28, width: 216, height: 64, size: 64 });
  // The gap is 8 px past the page edge at the least: a page ending at 760 leaves just room (768..992 is 224).
  assert.equal(plusLayout(past, false, view, 752, 7)?.box?.left, 760);
  // No room beside the page (it ends at 800): the plus alone, never a box over the page.
  assert.equal(plusLayout(past, false, view, 800, 7)?.box, null);
  // Page out of view too: nothing is drawn.
  assert.equal(plusLayout(past, false, view, 1000, 7), null);
  // Too low for the box: the plus alone.
  assert.equal(plusLayout(slot({ screenX: 1100, screenY: 20, screenWidth: 500, screenHeight: 200 }), false, view, 700, 7)?.box, null);
  // A slot that starts in view and runs past the edge: the box at the slot's corner, as before.
  assert.equal(plusLayout(slot({ screenX: 600, screenY: 20, screenWidth: 900, screenHeight: 700 }), false, view, 590, 7)?.box?.left, 600);
});

test("more than 10 rows do not make the box taller than 10 rows (39)", () => {
  assert.equal(plusLayout(SLOT_BIG, false, view, 90, 40)?.box?.height, 406);
  // 406 high is the room: a slot 405 px high is too low, 406 fits.
  assert.equal(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 405 }), false, view, 90, 40)?.box, null);
  assert.notEqual(plusLayout(slot({ screenX: 100, screenY: 20, screenWidth: 500, screenHeight: 406 }), false, view, 90, 40)?.box, null);
});

test("a coarse pointer makes the plus 72 px and the rows 44 px high", () => {
  const layout = plusLayout(SLOT_BIG, true, view, 90, 7);
  assert.equal(layout?.plus.size, 72);
  assert.equal(layout?.box?.height, 8 + 72 + 6 + 308 + 8);
});

test("no rows give the plus alone; no slot gives nothing", () => {
  assert.equal(plusLayout(SLOT_BIG, false, view, 90, 0)?.box, null);
  assert.equal(plusLayout(null, false, view, 0, 7), null);
  assert.equal(plusLayout(slot({ screenX: 1000 }), false, view, 1000, 7), null);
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
