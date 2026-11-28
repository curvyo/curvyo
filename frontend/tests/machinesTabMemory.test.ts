// The Machines tab's session memory (UX unify 4.2, 4.4; browser check 2026-11-28): the unfolded
// row survives leaving the tab, a new or duplicated row opens its Name field once, and the
// section of the kept row unfolds.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  nameRequested,
  openOnEntry,
  rememberOpen,
  rememberedOpen,
  requestName,
  sectionFolded,
  takeNameRequest,
} from "../src/lib/machinesTabMemory.ts";

test("the unfolded row is kept for the next visit and dropped once it is gone", () => {
  rememberOpen("m1");
  assert.equal(rememberedOpen(), "m1");
  assert.equal(openOnEntry(null, rememberedOpen(), ["m0", "m1"]), "m1");
  assert.equal(openOnEntry(null, rememberedOpen(), ["m0"]), null, "deleted meanwhile");
  assert.equal(openOnEntry("m0", rememberedOpen(), ["m0", "m1"]), "m0", "the … request wins");
  rememberOpen(null);
  assert.equal(openOnEntry(null, rememberedOpen(), ["m0", "m1"]), null);
});

test("+ Machine and Duplicate open the new row's Name field once", () => {
  requestName("new");
  assert.equal(nameRequested("new"), true);
  assert.equal(nameRequested("new"), true, "a repeated render still sees it");
  assert.equal(takeNameRequest("other"), false);
  assert.equal(takeNameRequest("new"), true);
  assert.equal(takeNameRequest("new"), false, "used up");
});

test("the section holding the kept row unfolds unless the maker folded it", () => {
  assert.equal(sectionFolded(undefined, false, ["c1"], "c1"), false);
  assert.equal(sectionFolded(undefined, false, ["c1"], "l1"), true);
  assert.equal(sectionFolded(undefined, true, ["l1"], null), false);
  assert.equal(sectionFolded(true, false, ["c1"], "c1"), true);
});
