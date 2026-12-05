// The Machines tab's memory (UX unify 4.2, 4.4; `specs/0171` criteria 6 and 7): the Name request of a
// new or duplicated row, the "…" request of the Document tab and the open rows.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  nameRequested,
  requestName,
  requestRow,
  requestedRow,
  collapseAll,
  readOpenRows,
  withRow,
  writeOpenRows,
  takeNameRequest,
  takeRowRequest,
} from "../src/lib/machinesTabMemory.ts";

test("+ Machine and Duplicate open the new row's Name field once", () => {
  requestName("new");
  assert.equal(nameRequested("new"), true);
  assert.equal(nameRequested("new"), true, "a repeated render still sees it");
  assert.equal(takeNameRequest("other"), false);
  assert.equal(takeNameRequest("new"), true);
  assert.equal(takeNameRequest("new"), false, "used up");
});

test("the … request is kept across the tab switch and used up by its row", () => {
  requestRow("m1");
  assert.equal(requestedRow(), "m1");
  assert.equal(takeRowRequest("m0"), false);
  assert.equal(takeRowRequest("m1"), true);
  assert.equal(takeRowRequest("m1"), false, "used up");
});

function memory(initial?: string) {
  const kept = new Map<string, string>(initial === undefined ? [] : [["curvyo.machine-rows-open", initial]]);
  return {
    kept,
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  };
}

test("a machine never seen is closed; the open rows are kept and the ones gone are dropped", () => {
  const storage = memory();
  assert.deepEqual([...readOpenRows(storage)], []);
  writeOpenRows(new Set(["a", "b", "gone"]), ["a", "b", "c"], storage);
  assert.deepEqual([...readOpenRows(storage)], ["a", "b"]);
});

test("unreadable storage or a broken entry reads as every row closed and a failing write is ignored", () => {
  assert.deepEqual([...readOpenRows(memory("{"))], []);
  assert.deepEqual([...readOpenRows(memory('{"a":1}'))], []);
  assert.deepEqual([...readOpenRows(memory('["a",3]'))], ["a"]);
  const throwing = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.deepEqual([...readOpenRows(throwing)], []);
  assert.doesNotThrow(() => writeOpenRows(new Set(["a"]), ["a"], throwing));
});

test("a row opens and closes without touching the others", () => {
  const open = new Set(["a"]);
  assert.deepEqual([...withRow(open, "b", true)].sort(), ["a", "b"]);
  assert.deepEqual([...withRow(open, "a", false)], []);
  assert.deepEqual([...open], ["a"], "the set it was given is left as it was");
});

test("Collapse all closes every row, the active page's machine too, and Expand all opens them all", () => {
  const ids = ["a", "b", "c"];
  assert.deepEqual(collapseAll(ids, new Set(["a"])), { label: "Collapse all", next: new Set() });
  const all = collapseAll(ids, new Set());
  assert.equal(all.label, "Expand all");
  assert.deepEqual([...all.next], ids);
});
