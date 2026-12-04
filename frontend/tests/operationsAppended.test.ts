// `specs/0160-embroidery` UX notes 25: an import's rows are appended and the list scrolls to the
// first of them.
import { test } from "node:test";
import assert from "node:assert/strict";
import { firstAppended } from "../src/lib/operationRows.ts";

test("names the first row appended behind the kept ones", () => {
  assert.equal(firstAppended(["a", "b"], ["a", "b", "c", "d"]), 2);
});

test("is null for a new page's list, a removal, a reorder and an insertion in between", () => {
  assert.equal(firstAppended([], ["a"]), null);
  assert.equal(firstAppended(["a", "b"], ["a"]), null);
  assert.equal(firstAppended(["a", "b"], ["b", "a", "c"]), null);
  assert.equal(firstAppended(["a", "b"], ["a", "c", "b"]), null);
  assert.equal(firstAppended(["a"], ["x", "y"]), null);
});
