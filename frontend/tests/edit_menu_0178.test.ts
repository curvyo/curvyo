// The Edit group of the canvas context menu (`specs/0178-canvas-context-menu` criteria 1 to 6, 8).

import assert from "node:assert/strict";
import { test } from "node:test";

import { type EditMenuInput, editMenuItems } from "../src/lib/editMenu.ts";

const base: EditMenuInput = {
  mac: false,
  tool: "select",
  objectsSelected: false,
  nodesSelected: false,
  held: "none",
  barOpen: false,
};
const items = (over: Partial<EditMenuInput>) => editMenuItems({ ...base, ...over });
const enabled = (over: Partial<EditMenuInput>) => Object.fromEntries(items(over).map((i) => [i.act, i.enabled]));

test("the group is Copy, Paste, Duplicate, and Paste as new object between them only while nodes are held", () => {
  assert.deepEqual(items({}).map((i) => i.label), ["Copy", "Paste", "Duplicate"]);
  assert.deepEqual(items({ held: "objects" }).map((i) => i.label), ["Copy", "Paste", "Duplicate"]);
  assert.deepEqual(items({ held: "nodes", tool: "node" }).map((i) => i.label), [
    "Copy",
    "Paste",
    "Paste as new object",
    "Duplicate",
  ]);
  // Select tool with nodes held: both paste items still show (criterion 5, UX notes section 8).
  assert.equal(items({ held: "nodes" }).length, 4);
});

test("the key texts are Ctrl on other systems and Cmd on macOS", () => {
  const all = (mac: boolean) => items({ mac, held: "nodes" }).map((i) => i.keyText);
  assert.deepEqual(all(false), ["Ctrl+C", "Ctrl+V", "Ctrl+Shift+V", "Ctrl+D"]);
  assert.deepEqual(all(true), ["Cmd+C", "Cmd+V", "Cmd+Shift+V", "Cmd+D"]);
  assert.deepEqual(items({ mac: false, held: "nodes" }).map((i) => i.ariaKeyShortcuts), [
    "Control+C",
    "Control+V",
    "Control+Shift+V",
    "Control+D",
  ]);
  assert.equal(items({ mac: true })[0].ariaKeyShortcuts, "Meta+C");
});

test("Copy follows the selection: an object in the Select tool, a node or an object in the Node tool", () => {
  assert.equal(enabled({}).copy, false);
  assert.equal(enabled({ objectsSelected: true }).copy, true);
  assert.equal(enabled({ tool: "select", nodesSelected: true }).copy, false);
  assert.equal(enabled({ tool: "node", nodesSelected: true }).copy, true);
  assert.equal(enabled({ tool: "node", objectsSelected: true }).copy, true);
  assert.equal(enabled({ tool: "node" }).copy, false);
});

test("Paste is enabled while objects or nodes are held, Duplicate while an object is selected", () => {
  assert.equal(enabled({}).paste, false);
  assert.equal(enabled({ held: "objects" }).paste, true);
  assert.equal(enabled({ held: "nodes" }).paste, true);
  assert.equal(enabled({ held: "nodes" })["paste-as-new"], true);
  assert.equal(enabled({}).duplicate, false);
  assert.equal(enabled({ objectsSelected: true }).duplicate, true);
  // Nodes alone are never duplicated.
  assert.equal(enabled({ tool: "node", nodesSelected: true }).duplicate, false);
});

test("an open operation bar dims Paste, Paste as new object and Duplicate and leaves Copy", () => {
  const dim = enabled({ barOpen: true, tool: "node", held: "nodes", objectsSelected: true, nodesSelected: true });
  assert.deepEqual(dim, { copy: true, paste: false, "paste-as-new": false, duplicate: false });
});
