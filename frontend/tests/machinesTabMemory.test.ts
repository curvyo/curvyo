// The Machines tab's requests (UX unify 4.2, 4.4; customer 2026-11-29): every row is unfolded,
// so only the Name request of a new or duplicated row and the "…" request of the Document tab
// are kept, and the section of the requested row unfolds.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  nameRequested,
  requestName,
  requestRow,
  requestedRow,
  sectionFolded,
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

test("the section holding the requested row unfolds unless the maker folded it", () => {
  assert.equal(sectionFolded(undefined, false, ["c1"], "c1"), false);
  assert.equal(sectionFolded(undefined, false, ["c1"], "l1"), true);
  assert.equal(sectionFolded(undefined, true, ["l1"], null), false);
  assert.equal(sectionFolded(true, false, ["c1"], "c1"), true);
});
