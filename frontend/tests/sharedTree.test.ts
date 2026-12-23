import assert from "node:assert/strict";
import { test } from "node:test";

import { parseDeleted, parseDiskPlan, parsePlace, parseStuck, sharedStates, trashChoice } from "../src/lib/sharedTree.ts";

test("a deleted document's file is trashed, the open one closed first or held while unsaved", () => {
  assert.equal(trashChoice(["Lid.curvyo"], null, true), "trash");
  assert.equal(trashChoice(["Lid.curvyo"], ["Lid.curvyo"], false), "close-then-trash");
  assert.equal(trashChoice(["Lid.curvyo"], ["Lid.curvyo"], true), "hold");
});

test("plans, places and the Deleted list read what the session answers", () => {
  assert.equal(parseDiskPlan(""), null);
  const plan = parseDiskPlan('{"steps":[{"kind":"trash","path":["Sides"]}],"missing":[["Lid.curvyo"]]}');
  assert.deepEqual(plan?.steps, [{ kind: "trash", path: ["Sides"] }]);
  assert.deepEqual(plan?.outside, []);
  assert.deepEqual(parsePlace('{"document":"11","path":["Lid.curvyo"]}'), { kind: "file", path: ["Lid.curvyo"] });
  assert.deepEqual(parsePlace('{"document":"11","deleted":true}'), { kind: "deleted" });
  assert.deepEqual(parsePlace(""), { kind: "unknown" });
  assert.deepEqual(parseDeleted("not json"), []);
  assert.equal(sharedStates(null, []), '{"shared":false}');
  assert.deepEqual(JSON.parse(sharedStates(plan, [["New.curvyo"]])), {
    shared: true,
    outside: [],
    missing: [["Lid.curvyo"]],
    receiving: [["New.curvyo"]],
  });
});

test("c2: a subset plan's away documents and the row facts go to the tree", () => {
  const plan = parseDiskPlan(
    '{"steps":[],"away":[{"document":"aa","path":["Far.curvyo"],"modified":7,"bytes":9},{"bad":1}]}',
  );
  assert.deepEqual(plan?.away, [{ document: "aa", path: ["Far.curvyo"], modified: 7, bytes: 9 }]);
  assert.deepEqual(JSON.parse(sharedStates(plan, [], { offline: true, onDevice: true, stuck: [["Lid.curvyo"]] })), {
    shared: true,
    outside: [],
    missing: [],
    receiving: [],
    away: [{ path: ["Far.curvyo"], modified: 7 }],
    offline: true,
    on_device: true,
    stuck: [["Lid.curvyo"]],
  });
});

test("c2 fault 1 a: a browser's rows take the list's time of the documents here, a desktop's not", () => {
  const plan = parseDiskPlan('{"steps":[],"times":[{"path":["Lid.curvyo"],"modified":7},{"path":"bad"}]}');
  assert.deepEqual(plan?.times, [{ path: ["Lid.curvyo"], modified: 7 }]);
  const browser = JSON.parse(sharedStates(plan, [], { offline: false, onDevice: true, stuck: [] }));
  assert.deepEqual(browser.times, [{ path: ["Lid.curvyo"], modified: 7 }]);
  const desktop = JSON.parse(sharedStates(plan, []));
  assert.equal(desktop.times, undefined);
});

test("c2 20.8: the stuck documents' paths read from the session, anything else is none", () => {
  assert.deepEqual(parseStuck('[["Lid.curvyo"],["Sides","Left.curvyo"],[1]]'), [["Lid.curvyo"], ["Sides", "Left.curvyo"]]);
  assert.deepEqual(parseStuck(""), []);
  assert.deepEqual(parseStuck("{}"), []);
});
