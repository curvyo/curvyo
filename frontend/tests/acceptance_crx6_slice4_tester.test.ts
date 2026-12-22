// Tester cases for `specs/crx6-connector-three-ways` slice 4, criteria 23 to 25 and UX notes 13.1
// and 13.2: the row text of a connector that is not set up yet, the pick that runs Test, and the
// focus that follows the answer. Written from the spec and ux-notes before the implementation.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type Discovered, type Found, detailOf, rowsOf, runsTestOnPick } from "../src/lib/connectorDiscover.ts";
import { type PickState, type PickView, START, nextPickStep } from "../src/lib/connectorPick.ts";

const marked = (address: string, over: Partial<Discovered> = {}): Discovered => ({
  name: "workshop-pi",
  address,
  proto: 1,
  local: false,
  setupOpen: true,
  ...over,
});

const found = (entries: Discovered[], over: Partial<Found> = {}): Found => ({
  available: true,
  reason: null,
  searching: false,
  entries,
  ...over,
});

test("13.1 row: the host name, then '<address> · not set up yet' exactly", () => {
  const [row] = rowsOf(found([marked("192.168.1.40:7447")]));
  assert.equal(row.name, "workshop-pi");
  assert.equal(row.detail, "192.168.1.40:7447 · not set up yet");
});

test("13.1 row: an unmarked connector reads as today, the bare address", () => {
  const [row] = rowsOf(found([marked("192.168.1.40:7447", { setupOpen: false })]));
  assert.equal(row.detail, "192.168.1.40:7447");
});

test("13.1 row: an entry on this computer never reads the mark", () => {
  // The browse never sets the mark for a local entry; the row must not invent it either.
  const local = marked("127.0.0.1:7447", { local: true, setupOpen: false });
  assert.equal(detailOf(local), "127.0.0.1:7447");
});

test("13.1 X17: a newer or older protocol shows only the version detail, never both", () => {
  assert.equal(detailOf(marked("10.0.0.1:7447", { proto: 2 })), "10.0.0.1:7447 · newer version");
  assert.equal(detailOf(marked("10.0.0.1:7447", { proto: 0 })), "10.0.0.1:7447 · older version");
  for (const proto of [0, 2, 7]) {
    const text = detailOf(marked("10.0.0.1:7447", { proto }));
    assert.ok(!text.includes("not set up yet"), `proto ${proto}: ${text}`);
  }
});

test("13.1 X17: a version-detail row picks as an unmarked row (no Test)", () => {
  const f = found([marked("10.0.0.1:7447", { proto: 2 }), marked("10.0.0.2:7447", { proto: 0 })]);
  for (const row of rowsOf(f)) {
    assert.equal(runsTestOnPick(f, row.id), false, row.detail);
  }
});

test("criterion 24: a marked row with the current protocol picks through Test", () => {
  const f = found([marked("10.0.0.1:7447")]);
  const [row] = rowsOf(f);
  assert.equal(runsTestOnPick(f, row.id), true);
});

test("criterion 25 edge: an unavailable or absent list never runs Test", () => {
  const f = found([marked("10.0.0.1:7447")], { available: false, reason: "no D-Bus" });
  assert.equal(runsTestOnPick(f, "10.0.0.1:7447|workshop-pi"), false);
  assert.equal(runsTestOnPick(null, "10.0.0.1:7447|workshop-pi"), false);
  assert.deepEqual(rowsOf(f), []);
});

test("criterion 24: marked rows keep the order the host gave (it sorts by name, then address)", () => {
  const f = found([
    marked("10.0.0.2:7447", { name: "alpha-pi" }),
    marked("10.0.0.9:7447", { name: "zeta-pi" }),
  ]);
  assert.deepEqual(
    rowsOf(f).map((r) => r.name),
    ["alpha-pi", "zeta-pi"],
  );
});

const view = (over: Partial<PickView> = {}): PickView => ({
  testReady: true,
  running: false,
  answer: "other",
  focusOnTest: true,
  ...over,
});

function run(views: PickView[], start: PickState = START): string[] {
  let state = start;
  const steps: string[] = [];
  for (const v of views) {
    const [step, next] = nextPickStep(state, v);
    steps.push(step);
    state = next;
  }
  return steps;
}

test("13.2 pick: Test runs once, the focus lands on Name when maintenance mode answers", () => {
  assert.deepEqual(run([view({ testReady: false }), view(), view({ running: true }), view({ answer: "name" })]), [
    "wait",
    "press",
    "wait",
    "focusName",
  ]);
});

test("13.2 pick: a second look while Test is still pending presses nothing again", () => {
  const steps = run([view(), view({ running: true }), view({ running: true }), view({ running: true })]);
  assert.equal(steps.filter((s) => s === "press").length, 1, `${steps}`);
});

test("13.2 pick: a maker who moved the focus keeps it; nothing is moved", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "name", focusOnTest: false })]), [
    "press",
    "wait",
    "stop",
  ]);
});

test("13.2 pick: a connector that waits for a code gets the focus on Code", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "code" })]), ["press", "wait", "focusCode"]);
});

test("13.2 pick: a paired, refused or unreachable answer stops with the focus on Test connection", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ focusOnTest: true })]), ["press", "wait", "stop"]);
});

test("13.2 pick: an answer already in the store does not take the focus before Test answered", () => {
  assert.deepEqual(run([view({ answer: "name" }), view({ answer: "name", running: true })]), ["press", "wait"]);
});

test("13.2 pick: Test is not pressed while it cannot be; the press waits for the group", () => {
  assert.deepEqual(run([view({ testReady: false }), view({ testReady: false }), view()]), ["wait", "wait", "press"]);
});

test("13.3 closed window: the answer leaves the focus on Test connection (no move to Name)", () => {
  // Test answered maintenance mode with the window closed: the form is read-only, the focus stays.
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "closed" })]), ["press", "wait", "stop"]);
});
