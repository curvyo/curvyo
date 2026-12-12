// `specs/zxzg-machine-maintenance` slice 1, the page's pure logic: the counter line, the pill, the
// badge and the tab name (criteria 3, 7, 8), the states of the Maintenance section (1, 11, 14),
// the count over machines (7), the last-known cache on this device (14) and the link store's
// handling of the connector's events (10).
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { SERVICE_SEEN_KEY, type SeenStorage, rememberSeen, seenOf } from "../src/lib/serviceSeen.ts";
import {
  NO_SERVICE,
  type UnitTask,
  badgeText,
  counterLine,
  counterText,
  dueSentence,
  dueTotal,
  lastSeenText,
  pillText,
  serviceViewOf,
  tabName,
} from "../src/lib/serviceState.ts";

const EN = "en-US";
const task = (name: string, intervalTenths: number, countedS: number, due = false): UnitTask => ({
  task_id: name,
  name,
  unit: "job-hours",
  interval: intervalTenths,
  counted: countedS,
  since: "2026-12-09T09:00:00Z",
  history: [],
  due,
});

test("3 a saved task reads 0.0 of its interval and nothing is red", () => {
  const fresh = task("Clean lens", 100, 0);
  assert.equal(counterText(fresh, EN), "0.0 of 10 h");
  assert.match(counterLine(fresh, EN), /^0\.0 of 10 h · since /);
  assert.equal(fresh.due, false);
});

test("4 6 minutes read 0.1 h and 3 minutes too; an interval keeps its thousands", () => {
  assert.equal(counterText(task("a", 100, 360), EN), "0.1 of 10 h");
  assert.equal(counterText(task("a", 100, 180), EN), "0.1 of 10 h");
  assert.equal(counterText(task("a", 1_000_000, 0), EN), "0.0 of 100,000 h");
  assert.equal(counterText(task("a", 5, 0), EN), "0.0 of 0.5 h");
});

test("7 a due task shows the overshoot, the pill says Due and 2 due", () => {
  const overdue = task("Clean lens", 100, 44_640, true);
  assert.equal(counterText(overdue, EN), "12.4 of 10 h");
  assert.equal(pillText(1), "Due");
  assert.equal(pillText(2), "2 due");
});

test("8 the badge and pill are shapes with words, the tab name states the count", () => {
  assert.equal(badgeText(1), "1");
  assert.equal(badgeText(9), "9");
  assert.equal(badgeText(10), "9+");
  assert.equal(tabName("Machines", 0), "Machines");
  assert.equal(tabName("Machines", 1), "Machines, 1 maintenance task due");
  assert.equal(tabName("Machines", 2), "Machines, 2 maintenance tasks due");
  assert.equal(dueSentence(2), "2 maintenance tasks due");
});

test("7 two machines with one due task each show 2; profiles of one connector count once", () => {
  const due = [task("Clean lens", 100, 40_000, true)];
  const ok = [task("Clean lens", 100, 0)];
  assert.equal(dueTotal([{ id: "a", fingerprint: "F1", tasks: due }, { id: "b", fingerprint: "F2", tasks: due }]), 2);
  assert.equal(dueTotal([{ id: "a", fingerprint: "F1", tasks: due }, { id: "b", fingerprint: "F1", tasks: due }]), 1);
  assert.equal(dueTotal([{ id: "a", fingerprint: "F1", tasks: ok }, { id: "b", fingerprint: null, tasks: null }]), 0);
  assert.equal(dueTotal([{ id: "a", fingerprint: null, tasks: due }, { id: "b", fingerprint: null, tasks: due }]), 2);
});

const slot = (tasks: UnitTask[] | null, live = true, unsupported = false) => ({ tasks, live, unsupported });
const seen = { at: "2026-12-09T14:05:00Z", tasks: [task("Clean lens", 100, 40_000, true)] };

test("1 11 14 the states of the section", () => {
  const base = { desktop: true, seen: null, role: "Owner" as const };
  assert.deepEqual(serviceViewOf({ ...base, desktop: false, slot: slot([]) }), { kind: "browser" });
  assert.deepEqual(serviceViewOf({ ...base, slot: slot(null, true, true) }), { kind: "unsupported" });
  assert.deepEqual(serviceViewOf({ ...base, slot: slot([]) }), { kind: "live", owner: true, tasks: [], units: false });
  assert.deepEqual(serviceViewOf({ ...base, role: "Member", slot: slot([]) }), { kind: "live", owner: false, tasks: [], units: false });
  assert.deepEqual(serviceViewOf({ ...base, slot: NO_SERVICE }), { kind: "unreachable" });
  const offline = serviceViewOf({ ...base, seen, slot: slot(seen.tasks, false) });
  assert.equal(offline.kind, "offline");
  assert.match(lastSeenText(seen.at, EN), /^Last seen Dec 9, \d\d:\d\d$|^Last seen 9 Dec, \d\d:\d\d$/);
});

test("14 the last known state is kept on this device under one key, keyed by the connector", () => {
  const data = new Map<string, string>();
  const storage: SeenStorage = { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
  assert.equal(seenOf("p", storage), null);
  rememberSeen("p", "3F2A", seen.tasks, seen.at, storage);
  rememberSeen("q", "3F2A", seen.tasks, seen.at, storage);
  assert.deepEqual([...data.keys()], [SERVICE_SEEN_KEY]);
  assert.equal(seenOf("q", storage)?.fingerprint, "3F2A");
  assert.equal(seenOf("p", storage)?.seen.tasks[0]?.name, "Clean lens");
});

test("14 a blocked storage neither throws nor shows a state", () => {
  const blocked: SeenStorage = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  rememberSeen("p", "F", seen.tasks, seen.at, blocked);
  assert.equal(seenOf("p", blocked), null);
});

test("10 the link store keeps the tasks of the connector's events and marks a lost link", async () => {
  let handler: ((event: { payload: unknown }) => void) | undefined;
  const host: LinkHost = {
    invoke: (async () => ({ kind: "none" })) as LinkHost["invoke"],
    listen: (async (_event: string, h: (event: { payload: never }) => void) => {
      handler = h as (event: { payload: unknown }) => void;
      return () => undefined;
    }) as LinkHost["listen"],
  };
  const store = createLinkStore(host);
  store.acquire("p", "addr", false);
  await Promise.resolve();
  const fire = (payload: Record<string, unknown>) => handler?.({ payload: { profileId: "p", ...payload } });
  assert.deepEqual(store.get("p").service, NO_SERVICE);
  // A connector of slice 1 answers in its form: the store holds it in the units form.
  const legacy = { task_id: "a", name: "Clean lens", interval_tenths: 100, counted_s: 0, since: "2026-12-09T09:00:00Z", due: false };
  fire({ kind: "service", tasks: { type: "ServiceTasks", tasks: [legacy] } });
  assert.equal(store.get("p").service.live, true);
  assert.equal(store.get("p").service.tasks?.length, 1);
  fire({ kind: "lost" });
  assert.equal(store.get("p").service.live, false);
  assert.equal(store.get("p").service.tasks?.length, 1, "the last values stay");
  fire({ kind: "serviceUnsupported" });
  assert.equal(store.get("p").service.unsupported, true);
});
