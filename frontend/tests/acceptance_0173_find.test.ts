// `specs/0173-connector-network` slice 3, criteria 23 to 27 and 41 to 48: the pure logic of the
// Find connectors list, the search's lifetime and the focus rule of a list whose rows change.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type Discovered,
  type Found,
  addressOfRow,
  canFind,
  createFindSession,
  detailOf,
  noteOf,
  rowsOf,
} from "../src/lib/connectorDiscover.ts";
import { focusAfterLoss } from "../src/lib/pickFocus.ts";

const entry = (name: string, address: string, proto = 1, local = false): Discovered => ({ name, address, proto, local, setupOpen: false });
const found = (entries: Discovered[], rest: Partial<Found> = {}): Found => ({
  available: true,
  reason: null,
  searching: false,
  entries,
  ...rest,
});

test("criterion 23 and 27: two connectors list by name and address, and a row names only its address", () => {
  const f = found([entry("Shop", "10.0.0.2:7447"), entry("Shop", "10.0.0.9:7447")]);
  const rows = rowsOf(f);
  assert.deepEqual(
    rows.map((r) => [r.name, r.detail]),
    [
      ["Shop", "10.0.0.2:7447"],
      ["Shop", "10.0.0.9:7447"],
    ],
  );
  assert.equal(new Set(rows.map((r) => r.id)).size, 2, "equal names stay two rows");
  assert.equal(addressOfRow(f, rows[1].id), "10.0.0.9:7447");
  assert.equal(addressOfRow(f, "nope"), null);
});

test("criterion 25: no Avahi shows the host's words, and typing an address still works", () => {
  const gone = found([entry("Old", "10.0.0.1:7447")], { available: false, reason: "Avahi is not running" });
  assert.equal(noteOf(gone), "Not available on this computer: Avahi is not running");
  assert.deepEqual(rowsOf(gone), [], "rows already shown leave");
});

test("criterion 44: Searching, then No connectors found, then no line once there are rows", () => {
  assert.equal(noteOf(null), "Searching");
  assert.equal(noteOf(found([], { searching: true })), "Searching");
  assert.equal(noteOf(found([], { searching: false })), "No connectors found");
  assert.equal(noteOf(found([entry("A", "10.0.0.1:7447")], { searching: true })), undefined);
});

test("criterion 46: another protocol version stays listed with its detail", () => {
  assert.equal(detailOf(entry("A", "10.0.0.1:7447", 2)), "10.0.0.1:7447 · newer version");
  assert.equal(detailOf(entry("A", "10.0.0.1:7447", 0)), "10.0.0.1:7447 · older version");
  assert.equal(rowsOf(found([entry("A", "10.0.0.1:7447", 2)])).length, 1);
});

test("criterion 47: an own connector's row shows the loopback the host gave", () => {
  assert.equal(rowsOf(found([entry("Mine", "127.0.0.1:7447", 1, true)]))[0].detail, "127.0.0.1:7447");
});

test("criterion 26: the button exists on the Linux desktop app only", () => {
  assert.equal(canFind(true, "linux"), true);
  for (const [desktop, platform] of [[false, "linux"], [false, "browser"], [true, "macos"], [true, "windows"]] as const) {
    assert.equal(canFind(desktop, platform), false, `${desktop} ${platform}`);
  }
});

function session() {
  const calls: string[] = [];
  const timers = new Set<() => void>();
  const shown: Found[] = [];
  let answer: Found = found([]);
  const s = createFindSession({
    invoke: async (command) => {
      calls.push(command);
      return command === "connector_discover_read" ? answer : undefined;
    },
    every: (run) => {
      timers.add(run);
      calls.push("timer on");
      return () => {
        timers.delete(run);
        calls.push("timer off");
      };
    },
    onFound: (f) => shown.push(f),
  });
  const tick = async () => {
    for (const run of [...timers]) run();
    await new Promise((r) => setTimeout(r, 0));
  };
  return { s, calls, timers, shown, tick, answer: (f: Found) => (answer = f) };
}

test("criterion 42: nothing runs while the list is closed; opening starts, closing stops once", async () => {
  const t = session();
  await t.tick();
  assert.deepEqual(t.calls, [], "closed: no search, no read");
  t.s.close();
  assert.deepEqual(t.calls, [], "closing a closed list stops nothing");
  t.s.open();
  t.s.open();
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(t.calls.filter((c) => c === "connector_discover_start"), ["connector_discover_start"], "one search");
  t.s.close();
  t.s.close();
  assert.deepEqual(t.calls.filter((c) => c === "connector_discover_stop"), ["connector_discover_stop"]);
  assert.equal(t.timers.size, 0, "the 500 ms read ends with the list");
  t.s.open();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(t.calls.filter((c) => c === "connector_discover_start").length, 2, "reopening searches again");
  t.s.close();
});

test("criterion 43 and 42: the list is read while open, and an answer after the close is dropped", async () => {
  const t = session();
  t.answer(found([entry("A", "10.0.0.1:7447")]));
  t.s.open();
  await t.tick();
  assert.ok(t.shown.length >= 1 && t.shown.every((f) => f.entries.length === 1));
  const before = t.shown.length;
  const [run] = [...t.timers];
  t.s.close();
  run();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(t.shown.length, before);
});

test("criterion 48: a focused row that leaves hands the focus to the next, else the previous, else the button", () => {
  assert.equal(focusAfterLoss(["a", "b", "c"], ["a", "c"], "b"), "c");
  assert.equal(focusAfterLoss(["a", "b", "c"], ["a", "b"], "c"), "b");
  assert.equal(focusAfterLoss(["a"], [], "a"), null);
  assert.equal(focusAfterLoss(["a", "b", "c"], ["c"], "a"), "c");
  assert.equal(focusAfterLoss(["a", "b", "c"], ["a"], "b"), "a", "the next ones left too: the previous");
});
