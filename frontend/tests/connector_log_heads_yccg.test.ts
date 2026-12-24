// `specs/yccg-cloud` criterion 81 (ux-notes 22.10): an owner's app keeps the connector's log heads,
// reads the lines since them when they moved on, warns when they no longer continue, and stores
// the new heads only at OK; a connector that does not answer leaves the store as it is.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type Head, type HeadStore, type Seen, headStore, logChanged, onWelcomeHeads } from "../src/lib/connectorLogHeads.ts";

const head = (n: number, hash = `h${n}`): Head => ({ n, hash });
const line = (n: number) => `entry ${n} n=${n} prev=${"a".repeat(64)}`;

function memory(): HeadStore & { all: Map<string, Seen> } {
  const all = new Map<string, Seen>();
  return { all, get: (room) => all.get(room) ?? null, set: (room, seen) => void all.set(room, seen) };
}

test("d3 81 the first sight and a continued log are stored; a changed one waits for OK", async () => {
  const store = memory();
  const calls: [string, number][] = [];
  const deps = {
    since: async (log: "Admin" | "Jobs", n: number) => {
      calls.push([log, n]);
      return [line(n), line(n + 1), line(n + 2)];
    },
    continues: (seen: Head, lines: string[], now: Head) => lines.length === 3 && seen.hash !== "forged" && now.n === seen.n + 2,
  };
  assert.equal(await onWelcomeHeads("r1", { admin: head(3), jobs: head(7) }, 100, store, deps), null, "first sight");
  assert.deepEqual(store.get("r1"), { heads: { admin: head(3), jobs: head(7) }, at: 100 });
  assert.equal(await onWelcomeHeads("r1", { admin: head(5), jobs: head(7) }, 200, store, deps), null, "admin moved on and continues");
  assert.deepEqual(calls, [["Admin", 3]], "only the log that moved is read, from the seen line");
  assert.deepEqual(store.get("r1")?.heads.admin, head(5));
  const warning = await onWelcomeHeads("r1", { admin: head(4, "x"), jobs: head(6) }, 300, store, deps);
  assert.deepEqual(warning, { which: "both", seenAt: 200, heads: { admin: head(4, "x"), jobs: head(6) } });
  assert.deepEqual(store.get("r1")?.heads.admin, head(5), "nothing stored before OK");
});

test("d3 81 a shorter, a rewritten and a vanished log are changes; no answer is no verdict", async () => {
  const never = { since: async () => null, continues: () => true };
  assert.equal(await logChanged({ admin: head(5) }, { admin: head(4) }, never), "admin");
  assert.equal(await logChanged({ jobs: head(5) }, { jobs: head(5, "other") }, never), "jobs");
  assert.equal(await logChanged({ jobs: head(5) }, {}, never), "jobs");
  assert.equal(await logChanged({}, { admin: head(1) }, never), null, "nothing seen, nothing to compare");
  assert.equal(await logChanged({ admin: head(1) }, { admin: head(9) }, never), "unknown");
  const store = memory();
  store.set("r", { heads: { admin: head(1) }, at: 1 });
  assert.equal(await onWelcomeHeads("r", { admin: head(9) }, 2, store, never), null);
  assert.deepEqual(store.get("r"), { heads: { admin: head(1) }, at: 1 }, "kept as it was");
});

test("d3 81 a long tail is read page by page and the pages join without the repeated line", async () => {
  const pages: number[] = [];
  let joined: string[] = [];
  const deps = {
    since: async (_log: "Admin" | "Jobs", n: number) => {
      pages.push(n);
      return Array.from({ length: Math.min(4, 11 - n) }, (_, i) => line(n + i));
    },
    continues: (_seen: Head, lines: string[]) => {
      joined = lines;
      return true;
    },
  };
  assert.equal(await logChanged({ admin: head(1) }, { admin: head(10) }, deps), null);
  assert.deepEqual(pages, [1, 4, 7]);
  assert.deepEqual(joined, Array.from({ length: 10 }, (_, i) => line(i + 1)));
});

test("d3 81 the page's store survives a broken or missing storage", () => {
  const broken = headStore({ getItem: () => "{not json", setItem: () => { throw new Error("full"); } });
  assert.equal(broken.get("r"), null);
  broken.set("r", { heads: {}, at: 1 });
  const none = headStore(null);
  assert.equal(none.get("r"), null);
});
