// Structure pins of the Test grid block in the Style tab (`specs/0112` revision 2026-12-07,
// criteria 34 to 40, `ux-notes.md` 17): read from the sources like the other component contracts
// (no DOM here; the browser run is the lead's).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

function source(file: string): string {
  return readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
}

test("34, 38: the grid bar is the Test grid tool's alone, so a selected grid keeps the Select bar", () => {
  const app = source("App.tsx");
  assert.match(app, /const gridBar = testGrid\.view !== null && editor\.tool === "test-grid";/);
  assert.doesNotMatch(app, /editor\.tool === "select" && testGrid/);
  assert.match(app, /editor\.tool === "select" && !gridBar && [^?]*selectedLock/);
  assert.match(app, /!cropBar\.view && !gridBar && !cutBar/);
});

test("35, 39: the block is first in the Style tab, for one selected grid only", () => {
  const panel = source("components/panel/PropertiesPanel.tsx");
  const block = panel.indexOf("<TestGridBlock");
  assert.ok(block > 0);
  assert.ok(block < panel.indexOf("<GeneratorBlock"), "above the Generator block");
  assert.ok(block < panel.indexOf("<StyleSection"), "above the Stroke and Fill sections");
  assert.match(panel, /testGrid\.view !== null && testGrid\.view\.group !== null \?\s*\(\s*<TestGridBlock/);
});

test("36: the block holds every setting of the bar, with the bar's field logic", () => {
  const block = source("components/panel/TestGridBlock.tsx");
  assert.match(block, /aria-label=\{barName\(view\)\}/);
  assert.match(block, /content="Test id"/);
  for (const name of ['label="Kind"', 'label="Picture"', 'label="Dither"', 'label="Crosshatch"', "Cell size", "`${caption} parameter`"]) {
    assert.ok(block.includes(name), name);
  }
  for (const param of ['"power"', '"speed"', '"passes"', '"interval"']) {
    assert.ok(block.includes(param), param);
  }
  for (const key of ["axisKeys(side)", "axisFieldName(side, part, axis)"]) {
    assert.ok(block.includes(key), key);
  }
  assert.match(block, /columns=\{2\}/);
  assert.match(block, /onNew=\{/, "the inline pick has New material first");
  assert.match(block, /view\.fit/);
  assert.match(block, /role="alert"/);
  assert.doesNotMatch(block, /type="range"|Slider/);
});

test("37: the block's fields are the bar's fields, committing through the tool's one setter", () => {
  const block = source("components/panel/TestGridBlock.tsx");
  const bar = source("components/TestGridBar.tsx");
  assert.match(block, /import \{ BarField \} from "@\/components\/TestGridBar"/);
  assert.match(bar, /export function BarField/);
  assert.match(bar, /outcomeOf\(tool\.setField\(fieldKey, text\)\)/);
  for (const call of ["tool.setKind", "tool.setAxis", "tool.setCrosshatch", "tool.setPicture", "tool.setDither", "tool.pickMaterial"]) {
    assert.ok(block.includes(call), call);
  }
});

test("40: the Select-tool route into the bar is gone and nothing else calls the session", () => {
  const app = source("App.tsx");
  assert.doesNotMatch(app, /testGrid\.view\.group !== null/);
  assert.doesNotMatch(source("components/panel/TestGridBlock.tsx"), /set_test_grid_|test_grid_press/);
  const pick = source("components/panel/MaterialPick.tsx");
  assert.match(pick, /onNew \? "New material" : "Own numbers"/);
});
