// Independent acceptance tests for `specs/0178-canvas-context-menu`: the pure model of the Edit
// group (`src/lib/editMenu.ts`) tested from the outside against criteria 1 to 6 and 8.
import assert from "node:assert/strict";
import { test } from "node:test";
import { editMenuItems, type EditMenuInput } from "../src/lib/editMenu.ts";

const base: EditMenuInput = {
  mac: false,
  tool: "select",
  objectsSelected: false,
  nodesSelected: false,
  held: "none",
  barOpen: false,
};
const items = (o: Partial<EditMenuInput>) => editMenuItems({ ...base, ...o });
const en = (o: Partial<EditMenuInput>) => Object.fromEntries(items(o).map((i) => [i.act, i.enabled]));

test("criterion 1: order is Copy, Paste, Duplicate without nodes held; with nodes held Paste as new object sits before Duplicate", () => {
  assert.deepEqual(items({}).map((i) => i.label), ["Copy", "Paste", "Duplicate"]);
  assert.deepEqual(items({ held: "nodes", tool: "node" }).map((i) => i.label), ["Copy", "Paste", "Paste as new object", "Duplicate"]);
});

test("criterion 2: key texts on non-macOS and macOS", () => {
  assert.deepEqual(
    items({ held: "nodes" }).map((i) => i.keyText),
    ["Ctrl+C", "Ctrl+V", "Ctrl+Shift+V", "Ctrl+D"],
  );
  assert.deepEqual(
    items({ held: "nodes", mac: true }).map((i) => i.keyText),
    ["Cmd+C", "Cmd+V", "Cmd+Shift+V", "Cmd+D"],
  );
  assert.deepEqual(
    items({ held: "nodes", mac: true }).map((i) => i.ariaKeyShortcuts),
    ["Meta+C", "Meta+V", "Meta+Shift+V", "Meta+D"],
  );
  assert.deepEqual(
    items({ held: "nodes" }).map((i) => i.ariaKeyShortcuts),
    ["Control+C", "Control+V", "Control+Shift+V", "Control+D"],
  );
});

test("criterion 3: Copy enabled by object (Select), by node or object (Node), not by nodes in Select", () => {
  assert.equal(en({}).copy, false);
  assert.equal(en({ objectsSelected: true }).copy, true);
  assert.equal(en({ nodesSelected: true }).copy, false);
  assert.equal(en({ tool: "node", nodesSelected: true }).copy, true);
  assert.equal(en({ tool: "node", objectsSelected: true }).copy, true);
  assert.equal(en({ tool: "node" }).copy, false);
});

test("criterion 4: Paste enabled when objects or nodes held, independent of selection", () => {
  assert.equal(en({}).paste, false);
  assert.equal(en({ held: "objects" }).paste, true);
  assert.equal(en({ held: "nodes" }).paste, true);
  assert.equal(en({ held: "nodes", tool: "node" }).paste, true);
});

test("criterion 5: Paste as new object shown only with nodes held", () => {
  for (const tool of ["select", "node"] as const) {
    assert.ok(!items({ tool, held: "none" }).some((i) => i.act === "paste-as-new"));
    assert.ok(!items({ tool, held: "objects" }).some((i) => i.act === "paste-as-new"));
    assert.equal(items({ tool, held: "nodes" }).find((i) => i.act === "paste-as-new")?.enabled, true);
  }
});

test("criterion 6: Duplicate enabled by an object only, also in Node tool; nodes never enable it", () => {
  assert.equal(en({}).duplicate, false);
  assert.equal(en({ objectsSelected: true }).duplicate, true);
  assert.equal(en({ tool: "node", objectsSelected: true }).duplicate, true);
  assert.equal(en({ tool: "node", nodesSelected: true }).duplicate, false);
});

test("criterion 8: open bar dims Paste, Paste as new object, Duplicate; Copy stays enabled", () => {
  const e = Object.fromEntries(
    items({ tool: "node", barOpen: true, held: "nodes", objectsSelected: true, nodesSelected: true }).map((i) => [i.act, i.enabled]),
  );
  assert.deepEqual(e, { copy: true, paste: false, "paste-as-new": false, duplicate: false });
});
