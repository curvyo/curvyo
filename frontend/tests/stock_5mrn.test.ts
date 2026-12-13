// The words of a CNC page's stock controls (`specs/5mrn-cnc-stock-on-canvas` criteria 1 and 8).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { readStockState, readStockStyle, STOCK_NAME, stockMenuLabel } from "../src/lib/stockText.ts";

test("c1: the toggle is named Stock and an unknown state hides it", () => {
  assert.equal(STOCK_NAME, "Stock");
  assert.equal(readStockState("off"), "off");
  assert.equal(readStockState("pressed"), "pressed");
  assert.equal(readStockState("hidden"), "hidden");
  assert.equal(readStockState(""), "hidden");
});

test("c1, c8: the context-menu item converts, or releases the stock", () => {
  assert.equal(stockMenuLabel("off"), "Convert to stock");
  assert.equal(stockMenuLabel("pressed"), "Release stock");
});

test("c5: the Style tab's Stock block reads the session's numbers, null without the stock alone", () => {
  assert.deepEqual(readStockStyle('{"thickness":18,"thicknessMin":0.1,"thicknessMax":60,"intoBed":0.3,"intoBedMax":2}'), {
    thickness: 18,
    thicknessMin: 0.1,
    thicknessMax: 60,
    intoBed: 0.3,
    intoBedMax: 2,
  });
  assert.equal(readStockStyle("null"), null);
  assert.equal(readStockStyle(undefined), null);
});

const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

test("review U4: with the stock alone selected the Operation kind group is absent", () => {
  assert.match(source("components/SelectToolbar.tsx"), /enteredBarShown\(operationKinds\.buttons\) && stock\?\.state !== "pressed"/);
});

test("review U7: the 3D preview toggle turns busy while its map builds", () => {
  const toggle = source("components/cnc3d/PreviewToggle.tsx");
  assert.match(toggle, /aria-busy=\{busy\}/);
  assert.match(toggle, /LoaderCircle/);
  assert.match(source("hooks/useCncPanel.ts"), /building: view\?\.building === true/);
});
