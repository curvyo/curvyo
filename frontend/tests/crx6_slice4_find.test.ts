// `specs/crx6-connector-three-ways` slice 4, criteria 23 to 25: the row of a connector that is
// not set up yet, and what its pick does.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type Discovered, type Found, detailOf, rowsOf, runsTestOnPick } from "../src/lib/connectorDiscover.ts";
import { type PickState, type PickView, START, answerOf, nextPickStep } from "../src/lib/connectorPick.ts";
import { NOT_CONNECTED, WINDOW_CLOSED, applyCause, failureShown, windowClosedOf } from "../src/lib/connectorSetup.ts";

const entry = (address: string, over: Partial<Discovered> = {}): Discovered => ({
  name: "workshop-pi",
  address,
  proto: 1,
  local: false,
  setupOpen: true,
  ...over,
});
const found = (entries: Discovered[]): Found => ({ available: true, reason: null, searching: false, entries });

test("criterion 23: a marked row reads '<address> · not set up yet' under the host name", () => {
  const rows = rowsOf(found([entry("192.168.1.40:7447")]));
  assert.equal(rows[0].name, "workshop-pi");
  assert.equal(rows[0].detail, "192.168.1.40:7447 · not set up yet");
  assert.equal(detailOf(entry("10.0.0.1:7447", { setupOpen: false })), "10.0.0.1:7447");
});

test("criterion 23 (X17): the version detail wins over the mark, never two suffixes", () => {
  assert.equal(detailOf(entry("10.0.0.1:7447", { proto: 2 })), "10.0.0.1:7447 · newer version");
  assert.equal(detailOf(entry("10.0.0.1:7447", { proto: 0 })), "10.0.0.1:7447 · older version");
});

test("criterion 24: only a row that reads 'not set up yet' runs Test on its pick", () => {
  const f = found([
    entry("10.0.0.1:7447"),
    entry("10.0.0.2:7447", { setupOpen: false }),
    entry("10.0.0.3:7447", { proto: 2 }),
  ]);
  const ids = rowsOf(f).map((r) => r.id);
  assert.deepEqual(
    ids.map((id) => runsTestOnPick(f, id)),
    [true, false, false],
  );
  assert.equal(runsTestOnPick(f, "nope"), false);
  assert.equal(runsTestOnPick(null, ids[0]), false);
});

test("criterion 23: an entry on this computer never reads or runs the mark, even if it carried one", () => {
  const f = found([entry("127.0.0.1:7447", { local: true, setupOpen: true })]);
  assert.equal(detailOf(f.entries[0]), "127.0.0.1:7447");
  assert.equal(runsTestOnPick(f, rowsOf(f)[0].id), false);
  assert.equal(runsTestOnPick({ ...f, available: false }, rowsOf(f)[0].id), false);
});

const view = (over: Partial<PickView> = {}): PickView => ({
  testReady: true,
  running: false,
  answer: "other",
  focusOnTest: true,
  ...over,
});

function run(views: PickView[]): string[] {
  let state: PickState = START;
  const steps: string[] = [];
  for (const v of views) {
    const [step, next] = nextPickStep(state, v);
    steps.push(step);
    state = next;
  }
  return steps;
}

test("criterion 24: Test is pressed once the group is ready, the focus goes to Name on the answer", () => {
  assert.deepEqual(
    run([
      view({ testReady: false }),
      view(),
      view({ running: true }),
      view({ running: true }),
      view({ answer: "name" }),
    ]),
    ["wait", "press", "wait", "wait", "focusName"],
  );
});

test("criterion 24: the focus moves only while it is still on Test connection", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "name", focusOnTest: false })]), [
    "press",
    "wait",
    "stop",
  ]);
});

test("criterion 24: a Test that answers a code wait goes to Code; any other answer stops", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "code" })]), ["press", "wait", "focusCode"]);
  assert.deepEqual(run([view(), view({ running: true }), view()]), ["press", "wait", "stop"]);
});

test("criterion 24: an answer left in the store by an earlier Test does not take the focus before this one ran", () => {
  assert.deepEqual(run([view({ answer: "name" }), view({ answer: "name" }), view({ answer: "name", running: true })]), [
    "press",
    "wait",
    "wait",
  ]);
});

test("criterion 24: Test is not pressed while something else is busy; a Test already running is the pick's own", () => {
  assert.deepEqual(run([view({ testReady: false }), view({ testReady: false }), view()]), ["wait", "wait", "press"]);
  assert.deepEqual(run([view({ running: true, testReady: false }), view({ answer: "name" })]), ["wait", "focusName"]);
});

test("13.3: the store's answer is read, not a look: maintenance with seconds left is Name, none left is closed", () => {
  const base = { maintenance: true, closesInS: 1700, paired: false, noStore: false, readErrorKind: null };
  assert.equal(answerOf(base), "name");
  assert.equal(answerOf({ ...base, closesInS: 0 }), "closed");
  assert.equal(answerOf({ ...base, closesInS: null }), "closed");
  const unpaired = { maintenance: false, closesInS: null, paired: false, noStore: false, readErrorKind: "notPaired" };
  assert.equal(answerOf(unpaired), "code");
  assert.equal(answerOf({ ...unpaired, noStore: true }), "other");
  assert.equal(answerOf({ ...unpaired, readErrorKind: "unreachable" }), "other");
  assert.equal(answerOf({ ...unpaired, paired: true, readErrorKind: null }), "other");
});

test("13.3: a closed window leaves the focus on Test connection", () => {
  assert.deepEqual(run([view(), view({ running: true }), view({ answer: "closed" })]), ["press", "wait", "stop"]);
});

test("13.3 X19: a maintenance answer with no seconds left closes the form, greys Apply and says why at once", () => {
  const open = { fingerprint: "ab", closesInS: 1700, ports: [] };
  assert.equal(windowClosedOf(open), false);
  assert.equal(windowClosedOf({ ...open, closesInS: 0 }), true);
  assert.equal(windowClosedOf(null), false);
  assert.equal(applyCause({ issue: null, stateName: "Idle", linkLost: false, windowClosed: true }), WINDOW_CLOSED);
  assert.equal(applyCause({ issue: null, stateName: "Idle", linkLost: false, windowClosed: false }), null);
  // A lost link is the first cause, as everywhere.
  assert.equal(applyCause({ issue: null, stateName: "Idle", linkLost: true, windowClosed: true }), NOT_CONNECTED);
  assert.equal(failureShown(null, true), WINDOW_CLOSED);
  assert.equal(failureShown(null, false), null);
  assert.equal(failureShown("Name: invalid", true), "Name: invalid");
});
