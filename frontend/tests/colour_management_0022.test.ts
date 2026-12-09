// `specs/0022-color-management`: the decoder of the colour block's view and the key and pointer
// rules of its tab strip, palette strip and swatch grids (UX notes U3, U4, U9).

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  addToMineCause,
  decodeColourBlocks,
  entryLabel,
  entryTooltipLines,
  isConflictCopy,
  paletteTooltipLines,
  pairOf,
  threadText,
  unreadableLabel,
  unreadableSentence,
} from "../src/lib/colourBlocksView.ts";
import { decodeModelView, dragValue, profileLine, profileTip, shownValue, stepSize, unitWords, valueWords } from "../src/lib/colourModels.ts";
import {
  altMoveTarget,
  clampPosition,
  dropTarget,
  gridTarget,
  listTarget,
  insertionAt,
  stripTarget,
} from "../src/lib/swatchGridNav.ts";

const SIDE = { old: "#000000FF", oldMixed: false, differs: false, current: "#000000FF", currentMixed: false, addCause: "", thread: null, threadsDiffer: false, oldThread: null };
const VIEW = {
  stroke: SIDE,
  fill: { ...SIDE, old: null, oldMixed: true, current: null, currentMixed: true },
  history: ["#2F6FEEFF"],
  projectHistory: ["#112233FF"],
  palettes: [
    { id: "p1", name: "Workshop", origin: "library", entries: [{ hex: "#000000FF", name: "Black", maker: null, code: null }] },
    { id: "x/chart", name: "Chart", origin: "provided", cause: "Provided by Charts", entries: [] },
    { id: "p2", name: "Used", origin: "project", cause: "Only in this project", entries: [] },
  ],
  active: null,
  unreadable: 1,
  atCap: false,
  pickTarget: "",
  pickCause: "",
};

test("the view decodes and a wrong shape is no view", () => {
  const view = decodeColourBlocks(JSON.stringify(VIEW));
  assert.equal(view?.history[0], "#2F6FEEFF");
  assert.equal(view?.projectHistory[0], "#112233FF");
  assert.equal(view?.fill.oldMixed, true);
  assert.equal(view?.palettes[0].entries[0].name, "Black");
  assert.deepEqual(
    view?.palettes.map((palette) => [palette.origin, palette.cause]),
    [
      ["library", ""],
      ["provided", "Provided by Charts"],
      ["project", "Only in this project"],
    ],
  );
  assert.equal(
    decodeColourBlocks(JSON.stringify({ ...VIEW, palettes: [{ id: "p", name: "n", origin: "elsewhere", entries: [] }] })),
    null,
  );
  assert.equal(decodeColourBlocks("nope"), null);
  assert.equal(decodeColourBlocks(JSON.stringify({ ...VIEW, history: [3] })), null);
  assert.equal(decodeColourBlocks(JSON.stringify({ ...VIEW, projectHistory: "x" })), null);
  assert.equal(decodeColourBlocks(JSON.stringify({ ...VIEW, stroke: { ...SIDE, old: "red" } })), null);
});

test("the unreadable label and sentence name the count (criterion 21)", () => {
  assert.equal(unreadableLabel(2), "2 unreadable");
  assert.equal(unreadableSentence(1), "1 palette could not be read.");
  assert.equal(unreadableSentence(2), "2 palettes could not be read.");
});

test("strips move without wrapping and Home and End jump (criterion 1)", () => {
  assert.equal(stripTarget("ArrowLeft", 0, 3), 0);
  assert.equal(stripTarget("ArrowRight", 2, 3), 2);
  assert.equal(stripTarget("ArrowRight", 0, 3), 1);
  assert.equal(stripTarget("Home", 2, 3), 0);
  assert.equal(stripTarget("End", 0, 3), 2);
  assert.equal(stripTarget("a", 0, 3), null);
});

test("Page Up and Page Down move five rows, the same column, clamped (criterion 51)", () => {
  assert.equal(gridTarget("PageDown", 3, 200), 53);
  assert.equal(gridTarget("PageDown", 160, 200), 199, "no row five below: the last entry");
  assert.equal(gridTarget("PageUp", 53, 200), 3);
  assert.equal(gridTarget("PageUp", 23, 200), 3, "clamped on the first row, as Up");
  assert.equal(gridTarget("PageUp", 3, 200), 3);
});

test("grid arrows run across rows, stop at the ends and keep the column (UX notes U4)", () => {
  assert.equal(gridTarget("ArrowRight", 9, 24), 10);
  assert.equal(gridTarget("ArrowLeft", 10, 24), 9);
  assert.equal(gridTarget("ArrowLeft", 0, 24), 0);
  assert.equal(gridTarget("ArrowRight", 23, 24), 23);
  assert.equal(gridTarget("ArrowDown", 3, 24), 13);
  // No cell below: the last entry.
  assert.equal(gridTarget("ArrowDown", 15, 24), 23);
  assert.equal(gridTarget("ArrowDown", 23, 24), 23);
  assert.equal(gridTarget("ArrowUp", 13, 24), 3);
  assert.equal(gridTarget("ArrowUp", 3, 24), 3);
  assert.equal(gridTarget("Home", 7, 24), 0);
  assert.equal(gridTarget("End", 7, 24), 23);
  assert.equal(gridTarget("ArrowRight", 0, 0), null);
});

test("Alt+arrows move one place or one row and clamp (criterion 18)", () => {
  assert.equal(altMoveTarget("ArrowLeft", 0, 12), 0);
  assert.equal(altMoveTarget("ArrowRight", 4, 12), 5);
  assert.equal(altMoveTarget("ArrowDown", 5, 12), 11);
  assert.equal(altMoveTarget("ArrowUp", 15, 20), 5);
  assert.equal(altMoveTarget("ArrowUp", 5, 20), 0);
  assert.equal(altMoveTarget("x", 5, 20), null);
});

test("a drop puts the entry before the boundary under the pointer (UX notes U9)", () => {
  // Boundary k sits at x = 2 + 24k.
  assert.equal(insertionAt(2, 5, 12, 2), 0);
  assert.equal(insertionAt(2 + 24 * 3 + 5, 5, 12, 2), 3);
  assert.equal(insertionAt(2 + 24 * 3 + 15, 5, 12, 2), 4);
  assert.equal(insertionAt(238, 30, 12, 2), 12, "the end of a short row is after the last entry");
  assert.equal(insertionAt(100, 80, 12, 2), null, "more than 12 px outside");
  assert.equal(insertionAt(100, 52, 12, 2), 12, "within the margin: clamped to count");
  // Own boundaries are no move.
  assert.equal(dropTarget(4, 4), null);
  assert.equal(dropTarget(4, 5), null);
  assert.equal(dropTarget(4, 8), 7);
  assert.equal(dropTarget(4, 0), 0);
});

test("the roving position stays inside the entries", () => {
  assert.equal(clampPosition(5, 3), 2);
  assert.equal(clampPosition(1, 3), 1);
  assert.equal(clampPosition(0, 0), 0);
});

test("each block keeps its own tab until the app is closed and both start on Picker (criterion 3)", async () => {
  const { rememberTab, rememberedTab } = await import("../src/lib/colourTabs.ts");
  assert.equal(rememberedTab("stroke"), "picker");
  assert.equal(rememberedTab("fill"), "picker");
  rememberTab("stroke", "history");
  assert.equal(rememberedTab("stroke"), "history");
  assert.equal(rememberedTab("fill"), "picker");
});

test("the import report names each cause in the stated order (criterion 31, U16)", async () => {
  const { importNotice, exportNotice, notReadText, notSavedText } = await import("../src/lib/gplNotices.ts");
  const report = { count: 20, unreadable: 0, duplicates: 2, beyond: 14, namesCut: 0 };
  assert.equal(importNotice(report)?.text, "2 duplicates, 14 beyond 512");
  assert.equal(
    importNotice(report)?.spoken,
    "Imported 20 colors. 2 duplicate colors were left out. 14 colors beyond the first 512 were left out.",
  );
  assert.equal(importNotice({ ...report, unreadable: 1, duplicates: 1, beyond: 0 })?.text, "1 unreadable, 1 duplicate");
  assert.equal(importNotice({ count: 1, unreadable: 3, duplicates: 0, beyond: 0, namesCut: 0 })?.spoken,
    "Imported 1 color. 3 lines could not be read.");
  // Cut names are the last part; names that are kept say nothing.
  assert.equal(importNotice({ count: 3, unreadable: 0, duplicates: 1, beyond: 0, namesCut: 2 })?.text, "1 duplicate, 2 names cut");
  assert.equal(importNotice({ count: 3, unreadable: 0, duplicates: 0, beyond: 0, namesCut: 1 })?.spoken, "Imported 3 colors. 1 name was cut to 40 characters.");
  assert.equal(importNotice({ count: 3, unreadable: 0, duplicates: 0, beyond: 0, namesCut: 0 }), null);
  assert.equal(exportNotice(0), null);
  assert.equal(exportNotice(1)?.text, "1 color flattened onto white");
  assert.equal(exportNotice(14)?.spoken, "14 colors flattened onto white.");
  assert.equal(notReadText(new Error("Permission denied")), "Not read: permission denied.");
  assert.equal(notSavedText("the disk is full"), "Not saved: the disk is full.");
});

test("the palette list moves by row and by page and clamps (criterion 50)", () => {
  assert.equal(listTarget("ArrowDown", 0, 100), 1);
  assert.equal(listTarget("ArrowUp", 0, 100), 0);
  assert.equal(listTarget("PageDown", 0, 100), 6);
  assert.equal(listTarget("PageDown", 97, 100), 99);
  assert.equal(listTarget("PageUp", 3, 100), 0);
  assert.equal(listTarget("Home", 50, 100), 0);
  assert.equal(listTarget("End", 50, 100), 99);
  assert.equal(listTarget("x", 50, 100), null);
});

test("a conflict copy is told by its name (R6, UX notes U26)", () => {
  assert.equal(isConflictCopy("Workshop (conflict)"), true);
  assert.equal(isConflictCopy("Workshop (conflict) 2"), true);
  assert.equal(isConflictCopy("Workshop (conflict) copy"), false);
  assert.equal(isConflictCopy("Workshop"), false);
});

test("an entry's accessible name and tooltip carry its name, thread and hex (criterion 47, UX notes U24, U30)", () => {
  const plain = { hex: "#D32F2FFF", name: null, maker: null, code: null };
  assert.equal(entryLabel(plain), "#D32F2FFF");
  assert.deepEqual(entryTooltipLines(plain), { first: "#D32F2FFF", muted: [] });
  const named = { ...plain, name: "Red 700" };
  assert.equal(entryLabel(named), "Red 700, #D32F2FFF");
  assert.deepEqual(entryTooltipLines(named), { first: "Red 700", muted: ["#D32F2FFF"] });
  const thread = { hex: "#D32F2FFF", name: "Cardinal", maker: "Madeira Polyneon", code: "1147" };
  assert.equal(entryLabel(thread), "Cardinal, Madeira Polyneon 1147, #D32F2FFF");
  assert.deepEqual(entryTooltipLines(thread), { first: "Cardinal", muted: ["Madeira Polyneon 1147", "#D32F2FFF"] });
  const unnamedThread = { ...thread, name: null };
  assert.equal(entryLabel(unnamedThread), "Madeira Polyneon 1147, #D32F2FFF");
  assert.deepEqual(entryTooltipLines(unnamedThread), { first: "Madeira Polyneon 1147", muted: ["#D32F2FFF"] });
});

test("Add to my palettes is always there and says why it is inert (UX notes U22)", () => {
  const library = { origin: "library" as const, cause: "" };
  assert.equal(addToMineCause(null, false), "No palette");
  assert.equal(addToMineCause(library, false), "Already in my palettes");
  assert.equal(addToMineCause({ origin: "provided", cause: "Provided by Ink/Stitch threads" }, false), "Provided by Ink/Stitch threads");
  assert.equal(addToMineCause({ origin: "project", cause: "Only in this project" }, false), "");
  assert.equal(addToMineCause({ origin: "project", cause: "Only in this project" }, true), "Delete a palette first");
});

test("the palette button's tooltip names a cut name and the palette's mark (UX notes U22, U26)", () => {
  const library = { name: "Workshop", origin: "library" as const, cause: "" };
  assert.equal(paletteTooltipLines(library, false), null);
  assert.deepEqual(paletteTooltipLines(library, true), { first: "Workshop", muted: [] });
  assert.deepEqual(paletteTooltipLines({ ...library, name: "Workshop (conflict)" }, false), {
    first: "Workshop (conflict)",
    muted: ["Conflict copy"],
  });
  assert.deepEqual(paletteTooltipLines({ name: "Shop", origin: "project", cause: "Only in this project" }, false), {
    first: "Shop",
    muted: ["Only in this project"],
  });
});

test("the thread of a paint reads as words for the hex field and the old tooltip (UX notes U30)", () => {
  const thread = { maker: "Madeira", code: "1147", name: "Cardinal", rgb: "#D32F2F" };
  const withThread = { ...VIEW, fill: { ...SIDE, thread, oldThread: { ...thread, name: null } } };
  const view = decodeColourBlocks(JSON.stringify(withThread));
  assert.equal(threadText(view!.fill), "Thread: Madeira 1147, Cardinal");
  assert.equal(pairOf(view!.fill).oldThread, "Madeira 1147");
  assert.equal(threadText({ thread: null, threadsDiffer: true }), "Threads differ");
  assert.equal(threadText(view!.stroke), "");
  assert.equal(decodeColourBlocks(JSON.stringify({ ...VIEW, fill: { ...SIDE, thread: { maker: 3 } } })), null);
});

const MODEL = {
  model: "cmyk",
  group: "CMYK (no profile)",
  fields: [{ label: "C", name: "Stroke cyan", text: "40", bar: 0.4, value: 40, max: 100, unit: "%", mixed: false }],
  profile: null,
  profileFile: "",
};

test("the model view decodes and its words are the panel's (UX notes U29)", () => {
  const view = decodeModelView(JSON.stringify(MODEL));
  assert.equal(view?.group, "CMYK (no profile)");
  assert.equal(profileLine(view!), "No profile");
  assert.equal(profileTip(view!), "");
  const loaded = { ...view!, profile: "ISO Coated v2", profileFile: "iso.icc" };
  assert.equal(profileLine(loaded), "ISO Coated v2");
  assert.equal(profileTip(loaded), "ISO Coated v2\niso.icc");
  assert.equal(unitWords("°"), "degrees");
  assert.equal(unitWords("%"), "percent");
  assert.equal(decodeModelView(JSON.stringify({ ...MODEL, model: "lab" })), null);
  assert.equal(decodeModelView(JSON.stringify({ ...MODEL, fields: [{ label: 3 }] })), null);
});

test("a drag sets a whole number, coarse in fives, and arrow keys step 1 or 10", () => {
  assert.equal(dragValue(0.5, 255, "normal"), 128);
  assert.equal(dragValue(1.4, 100, "normal"), 100);
  assert.equal(dragValue(-1, 100, "normal"), 0);
  assert.equal(dragValue(0.43, 100, "coarse"), 45);
  assert.equal(stepSize(1, "normal"), 1);
  assert.equal(stepSize(-1, "coarse"), -10);
});

test("a field's value reads without a trailing space when it has no unit (UX review of R10)", () => {
  const field = MODEL.fields[0];
  assert.equal(valueWords({ ...field, text: "211", unit: "" }), "211");
  assert.equal(valueWords({ ...field, text: "215", unit: "°" }), "215 degrees");
  assert.equal(valueWords(field), "40 percent");
  assert.equal(valueWords({ ...field, text: "", mixed: true }), "Mixed");
});

test("a field's tooltip value is written as the field shows it: 215°, 40 %, 211", () => {
  const field = MODEL.fields[0];
  assert.equal(shownValue({ ...field, text: "215", unit: "°" }), "215°");
  assert.equal(shownValue(field), "40 %");
  assert.equal(shownValue({ ...field, text: "211", unit: "" }), "211");
  assert.equal(shownValue({ ...field, mixed: true }), "Mixed");
});
