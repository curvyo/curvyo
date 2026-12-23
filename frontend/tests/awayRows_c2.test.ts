// `specs/yccg-cloud` c2 (ux-notes 20.2): the away documents of the open workspace by path, the
// newest of them, and only for the workspace whose plan named them.
import assert from "node:assert/strict";
import { test } from "node:test";

import { AwayRows, parseAway } from "../src/lib/awayRows.ts";

test("away documents by path and the newest", () => {
  const away = parseAway([
    { document: "a", path: ["Lid.curvyo"], modified: 5, bytes: 10 },
    { document: "b", path: ["Sides", "Left.curvyo"], modified: 9, bytes: null },
    { document: 3, path: [] },
  ]);
  assert.equal(away.length, 2);
  const rows = new AwayRows();
  rows.set("w1", away);
  assert.equal(rows.at("w1", ["Sides", "Left.curvyo"])?.document, "b");
  assert.equal(rows.at("w2", ["Lid.curvyo"]), null, "another workspace's rows are not these");
  assert.equal(rows.newest("w1")?.document, "b");
  assert.equal(rows.knows("w1"), true);
  assert.equal(rows.knows("w2"), false);
  rows.set("w1", []);
  assert.equal(rows.newest("w1"), null);
});
