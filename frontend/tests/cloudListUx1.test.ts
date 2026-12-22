// `specs/yccg-cloud` c1 UX pass 1: the rules behind findings 2, 3, 5, 7, 13, 15 and 17 as pure
// helpers (the rows come from the store's own records, the full lines from the view, the
// unsaved-changes question is asked once).
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  createBlocked,
  focusAfterOpen,
  fullLines,
  heldIds,
  storeIndexOf,
  unlisted,
  unsavedCheckBefore,
} from "../src/lib/cloudList.ts";

const stored = [
  { name: "Box job", path: "aa" },
  { name: "Lid kit", path: "bb" },
];

test("the held ids and the open position come from the store's records, not a recent list (finding 7)", () => {
  assert.deepEqual([...heldIds(stored)].sort(), ["aa", "bb"]);
  assert.equal(storeIndexOf(stored, "bb"), 1);
  assert.equal(storeIndexOf(stored, "zz"), -1);
  assert.deepEqual(
    unlisted(stored, new Set(["aa"])).map((w) => w.name),
    ["Lid kit"],
  );
  assert.deepEqual(heldIds([]).size, 0);
});

test("the unsaved-changes question is asked once, before the making, in the sentence of another workspace (findings 2, 3)", () => {
  assert.equal(unsavedCheckBefore("create"), "open-workspace");
  assert.equal(unsavedCheckBefore("open-made"), null);
  assert.equal(unsavedCheckBefore("open-saved"), null);
});

test("an offline Create is a retry that runs and says so, not a press that does nothing (finding 13)", () => {
  const off = "Not connected. Try again when connected.";
  assert.equal(createBlocked(off, off, false), true, "the first Create offline is greyed");
  assert.equal(createBlocked(off, off, true), false, "the retry runs into the same did-not-answer line");
  assert.equal(createBlocked("This device is open in another tab.", off, true), true);
  assert.equal(createBlocked("", off, false), false);
});

test("a key press goes to the tree row, a mouse press to the canvas (findings 11, 12)", () => {
  assert.equal(focusAfterOpen(true), "tree-row");
  assert.equal(focusAfterOpen(false), "canvas");
});

test("every room's full lines reach the section, not only the open workspace's (finding 15)", () => {
  const rows = [{ id: "aa" }, { id: "bb" }, { id: "cc" }];
  const storage = {
    aa: { line: "Box job is almost full on the server: 939 kB of 1 MB.", alert: "" },
    cc: { line: "", alert: "Lid kit is full on the server (1 MB). New changes stay on this device." },
  };
  assert.deepEqual(fullLines(rows, storage), [
    { text: "Box job is almost full on the server: 939 kB of 1 MB.", alert: false },
    { text: "Lid kit is full on the server (1 MB). New changes stay on this device.", alert: true },
  ]);
  assert.deepEqual(fullLines(rows, undefined), []);
});
