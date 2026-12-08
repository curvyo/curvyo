// The words of a recent documents row (`specs/39n4-recent-documents` criteria 9 to 11).

import assert from "node:assert/strict";
import test from "node:test";

import {
  type RecentDocumentData,
  opensRecentDocument,
  recentDocumentLabel,
  recentDocumentLine,
  removeRecentLabel,
} from "../src/lib/recentDocuments.ts";

const found: RecentDocumentData = { name: "lid.curvyo", folder: "/home/maker/Box job", path: "/home/maker/Box job/lid.curvyo", found: true };
const missing: RecentDocumentData = { ...found, name: "sign.curvyo", found: false };

test("a found row shows its folder and opens", () => {
  assert.equal(recentDocumentLine(found), "/home/maker/Box job");
  assert.equal(recentDocumentLabel(found), "lid.curvyo, /home/maker/Box job");
  assert.equal(opensRecentDocument(found), true);
});

test("a missing row says Not found and does not open", () => {
  assert.equal(recentDocumentLine(missing), "Not found");
  assert.equal(recentDocumentLabel(missing), "sign.curvyo, not found");
  assert.equal(opensRecentDocument(missing), false);
});

test("the remove button names its row", () => {
  assert.equal(removeRecentLabel(found), "Remove lid.curvyo from recent");
});
