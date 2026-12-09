// Independent acceptance tests of specs/0022-color-management (tester, written from the spec
// before reading the implementation): tab memory (criterion 3), grid and strip keys (criteria 1,
// 9, 14), the cell geometry numbers of the spec (criteria 9, 14), and the no-network rule of the
// colour block (criterion 22). Pixel layout is not testable here (criterion 2 and 4 need a browser).

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { rememberedTab, rememberTab } from "../src/lib/colourTabs.ts";
import {
  altMoveTarget,
  CELL,
  GRID_COLUMNS,
  GRID_LEFT,
  gridTarget,
  stripTarget,
} from "../src/lib/swatchGridNav.ts";

const src = (relative: string) => fileURLToPath(new URL(`../src/${relative}`, import.meta.url));

// A key that cannot move returns null or the index it was given (no move); both mean "stays".
const stays = (target: number | null, index: number) => target === null || target === index;

// Criterion 3: each block keeps the tab it was on, for the session only; both start on Picker.
test("c3 both blocks start on Picker and keep their own tab", () => {
  assert.equal(rememberedTab("stroke"), "picker");
  assert.equal(rememberedTab("fill"), "picker");
  rememberTab("fill", "history");
  assert.equal(rememberedTab("fill"), "history");
  assert.equal(rememberedTab("stroke"), "picker", "the other block is not changed");
  rememberTab("fill", "palette");
  assert.equal(rememberedTab("fill"), "palette");
});

// Criterion 3: the choice is not saved (no browser storage in the tab memory).
test("c3 the tab memory does not use browser storage", () => {
  const text = readFileSync(src("lib/colourTabs.ts"), "utf8");
  assert.doesNotMatch(text, /localStorage|sessionStorage|indexedDB/);
});

// Criterion 1: the tab strip (and the palette strip) moves without wrapping; Home and End jump.
test("c1 strip keys move without wrapping and Home and End jump", () => {
  assert.equal(stripTarget("ArrowRight", 0, 3), 1);
  assert.equal(stripTarget("ArrowRight", 1, 3), 2);
  assert.ok(stays(stripTarget("ArrowRight", 2, 3), 2), "no wrap past the last tab");
  assert.ok(stays(stripTarget("ArrowLeft", 0, 3), 0), "no wrap before the first tab");
  assert.equal(stripTarget("ArrowLeft", 2, 3), 1);
  assert.equal(stripTarget("Home", 2, 3), 0);
  assert.equal(stripTarget("End", 0, 3), 2);
});

// Criterion 9: the History grid is 10 per row; Left and Right run across the rows and stop at the
// ends; Up and Down move one row; Down with no cell below goes to the last entry.
test("c9 grid keys on 24 entries in rows of ten", () => {
  const count = 24;
  assert.equal(GRID_COLUMNS, 10);
  assert.equal(gridTarget("ArrowRight", 9, count), 10, "Right runs into the next row");
  assert.equal(gridTarget("ArrowLeft", 10, count), 9, "Left runs back into the row above");
  assert.ok(stays(gridTarget("ArrowRight", 23, count), 23), "stops at the last entry");
  assert.ok(stays(gridTarget("ArrowLeft", 0, count), 0), "stops at the first entry");
  assert.equal(gridTarget("ArrowDown", 3, count), 13, "same column, one row down");
  assert.equal(gridTarget("ArrowUp", 13, count), 3, "same column, one row up");
  assert.equal(gridTarget("ArrowDown", 15, count), 23, "row 2 column 5 down into row 3 col 5");
  assert.equal(gridTarget("ArrowDown", 17, 20), 19, "palette of 20: down from row 1 to row 2");
  const up = gridTarget("ArrowUp", 3, count);
  assert.ok(up === null || up === 3, "Up on the first row stays");
  assert.equal(gridTarget("Home", 17, count), 0);
  assert.equal(gridTarget("End", 3, count), 23);
});

// Criterion 9 and 14: Down with no cell below goes to the last entry (short last row).
test("c9 Down from a column with no cell below goes to the last entry", () => {
  assert.equal(gridTarget("ArrowDown", 15, 20), 19, "col 5 of row 2 has no cell below: last entry");
  assert.equal(gridTarget("ArrowDown", 12, 13), 12, "one cell below the last row: last entry or stay");
});

// Criterion 18: Alt+arrows move one place, Alt+Up and Alt+Down ten places, clamped at the ends.
test("c18 Alt+arrows move one place or one row and clamp at the ends", () => {
  assert.equal(altMoveTarget("ArrowRight", 0, 5), 1);
  assert.ok(stays(altMoveTarget("ArrowLeft", 0, 5), 0), "clamped at the first entry");
  assert.ok(stays(altMoveTarget("ArrowRight", 4, 5), 4), "clamped at the last entry");
  assert.equal(altMoveTarget("ArrowDown", 3, 23), 13, "ten places down");
  assert.equal(altMoveTarget("ArrowUp", 13, 23), 3, "ten places up");
  assert.equal(altMoveTarget("ArrowDown", 15, 23), 22, "a move past the end clamps to the last entry");
});

// Criterion 9 and 14: the cell geometry of the spec: 24 px cells, 10 per row, the grid at x 2,
// 240 px wide; 24 History entries need 3 rows and 20 palette entries 2 rows inside the 116 px area.
test("c9 c14 cell geometry numbers of the spec", () => {
  assert.equal(CELL, 24);
  assert.equal(GRID_LEFT, 2);
  assert.equal(GRID_COLUMNS * CELL, 240);
  assert.equal(GRID_LEFT + GRID_COLUMNS * CELL, 242, "grid spans x 2 to 242");
  assert.equal(Math.ceil(24 / GRID_COLUMNS) * CELL, 72, "History: 3 rows of 24");
  assert.equal(Math.ceil(20 / GRID_COLUMNS) * CELL, 48, "palette: 2 rows of 24");
  // U6 vertical budget: chooser 28, gap 6, grid 48, gap 6, control row 28 = 116.
  assert.equal(28 + 6 + 2 * CELL + 6 + 28, 116);
});

// Criterion 22: the colour block makes no network request; its files use no network API.
test("c22 the colour block source has no network calls", () => {
  const files = [
    "lib/colourBlocksView.ts",
    "lib/colourTabs.ts",
    "lib/swatchGridNav.ts",
    "lib/palettesFile.ts",
    "hooks/useColourBlocks.ts",
    "components/panel/ColourBlock.tsx",
    "components/panel/ColourTabs.tsx",
    "components/panel/ColourTabsBlock.tsx",
    "components/panel/ColourPicker.tsx",
    "components/panel/PalettePane.tsx",
    "components/panel/PaletteChooser.tsx",
    "components/panel/HistoryPane.tsx",
    "components/panel/HistoryTab.tsx",
    "components/panel/HistoryRow.tsx",
  ].filter((f) => existsSync(src(f)));
  assert.ok(files.length >= 8, `found ${files.length} colour files, expected at least 8`);
  const network = /\bfetch\s*\(|XMLHttpRequest|WebSocket|sendBeacon|EventSource|navigator\.onLine/;
  for (const f of files) {
    assert.doesNotMatch(readFileSync(src(f), "utf8"), network, `${f} makes a network call`);
  }
});
