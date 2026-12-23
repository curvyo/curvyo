// `specs/yccg-cloud` c2 (criteria 52 c and d, 53 a; ux-notes 20.2 to 20.4): a browser's workspace
// row while its list arrives, greyed while its list is not here and its room unreachable, and the
// tooltip and name of a kept workspace or one held whole.
import assert from "node:assert/strict";
import { test } from "node:test";

import { copyMarks } from "../src/lib/cloudRowHere.ts";

const words = {
  receiving: "Receiving...",
  notAvailableOffline: "Not available offline",
  notHereReason: "Box job is not on this device. Connect to open it.",
};
const base = { listHere: true, documentsHere: 1, documents: 3, kept: false, receiving: false, reachable: true };

test("a row in the usual case says nothing about this device", () => {
  assert.deepEqual(copyMarks(base, words), { line: "", greyed: "", busy: false, here: "" });
});

test("receiving, then greyed while not here and unreachable", () => {
  assert.equal(copyMarks({ ...base, listHere: false, receiving: true }, words).busy, true);
  const grey = copyMarks({ ...base, listHere: false, reachable: false }, words);
  assert.equal(grey.line, "Not available offline");
  assert.equal(grey.greyed, words.notHereReason);
  assert.equal(copyMarks({ ...base, reachable: false }, words).greyed, "", "a list that is here opens offline");
});

test("kept wins over on this device; all documents here says so", () => {
  // The words are `curvyo-ui-core`'s (`cloud_list_row` with `here`, ux-notes 20.12).
  assert.equal(copyMarks({ ...base, kept: true, documentsHere: 3 }, words).here, "kept");
  assert.equal(copyMarks({ ...base, documentsHere: 3 }, words).here, "on-device");
  assert.equal(copyMarks({ ...base, documents: null, documentsHere: 3 }, words).here, "");
});
