// `specs/yccg-cloud` c2 (plan C2.4, criteria 52 a and b, 53 b to d): eviction within the cap as a
// table of cases on a small cap; bytes are the named type, never bare numbers.
import assert from "node:assert/strict";
import { test } from "node:test";

import { BROWSER_CAP, type StoredDocument, bytes, effectiveCap, planEviction, storedTotal } from "../src/lib/storeEviction.ts";

const doc = (workspace: string, document: string, size: number, openedAt: number): StoredDocument => ({
  workspace,
  document,
  bytes: bytes(size),
  openedAt,
});

const none = { open: null, kept: new Set<string>(), linked: new Set<string>() };
const nothingUnsent = async () => false;

test("the cap is 500 MB, or the browser's quota where smaller", () => {
  assert.equal(BROWSER_CAP, bytes(500_000_000));
  assert.equal(effectiveCap(BROWSER_CAP, null), BROWSER_CAP);
  assert.equal(effectiveCap(BROWSER_CAP, bytes(300_000_000)), bytes(300_000_000));
  assert.equal(effectiveCap(BROWSER_CAP, bytes(900_000_000)), BROWSER_CAP);
  assert.equal(storedTotal([doc("w", "a", 10, 1), doc("w", "b", 5, 2)]), bytes(15));
});

const cases: {
  name: string;
  docs: StoredDocument[];
  cap: number;
  open?: { workspace: string; document: string };
  kept?: string[];
  linked?: string[];
  unsent?: string[];
  evicted: string[];
}[] = [
  { name: "under the cap nothing goes", docs: [doc("w", "a", 40, 1), doc("w", "b", 50, 2)], cap: 100, evicted: [] },
  { name: "exactly the cap stays", docs: [doc("w", "a", 50, 1), doc("w", "b", 50, 2)], cap: 100, evicted: [] },
  {
    name: "least recently opened first, only as many as needed",
    docs: [doc("w", "new", 40, 30), doc("w", "old", 40, 10), doc("w", "mid", 40, 20)],
    cap: 100,
    evicted: ["old"],
  },
  {
    name: "several go when one is not enough",
    docs: [doc("w", "a", 60, 1), doc("w", "b", 30, 2), doc("w", "c", 30, 3), doc("w", "d", 30, 4)],
    cap: 50,
    evicted: ["a", "b", "c"],
  },
  {
    name: "never the open document",
    docs: [doc("w", "open", 80, 1), doc("w", "b", 40, 2)],
    cap: 100,
    open: { workspace: "w", document: "open" },
    evicted: ["b"],
  },
  {
    name: "the open document's id in another workspace is not protected",
    docs: [doc("x", "open", 80, 1), doc("w", "b", 40, 2)],
    cap: 100,
    open: { workspace: "w", document: "open" },
    evicted: ["open"],
  },
  {
    name: "never a document with unacknowledged changes",
    docs: [doc("w", "unsent", 80, 1), doc("w", "b", 40, 2)],
    cap: 100,
    unsent: ["unsent"],
    evicted: ["b"],
  },
  {
    name: "never a kept workspace's documents, which count in the total (53 c)",
    docs: [doc("k", "a", 400, 1), doc("k", "b", 300, 2), doc("w", "c", 10, 3)],
    cap: 500,
    kept: ["k"],
    evicted: ["c"],
  },
  {
    name: "everything protected: above the cap and nothing goes",
    docs: [doc("k", "a", 400, 1), doc("w", "open", 300, 2)],
    cap: 100,
    kept: ["k"],
    open: { workspace: "w", document: "open" },
    evicted: [],
  },
  {
    name: "a tie in time goes by workspace and id, the same on every run",
    docs: [doc("w", "b", 60, 5), doc("w", "a", 60, 5)],
    cap: 100,
    evicted: ["a"],
  },
  {
    name: "a workspace with a live link on this page is never planned, though not open (review 3 M2)",
    docs: [doc("bg", "old", 60, 1), doc("bg", "older", 60, 0), doc("w", "new", 60, 9)],
    cap: 100,
    linked: ["bg"],
    evicted: ["new"],
  },
];

for (const c of cases) {
  test(`eviction: ${c.name}`, async () => {
    const unsent = new Set(c.unsent ?? []);
    const plan = await planEviction(c.docs, bytes(c.cap), {
      open: c.open ?? none.open,
      kept: new Set(c.kept ?? []),
      linked: new Set(c.linked ?? []),
    }, async (d) => unsent.has(d.document));
    assert.deepEqual(plan.map((d) => d.document), c.evicted);
  });
}

test("the unacknowledged check is asked only of candidates, oldest first, until enough is free", async () => {
  const asked: string[] = [];
  await planEviction([doc("w", "a", 60, 1), doc("w", "b", 60, 2), doc("w", "c", 60, 3)], bytes(130), none, async (d) => {
    asked.push(d.document);
    return false;
  });
  assert.deepEqual(asked, ["a"]);
  assert.deepEqual(await planEviction([], bytes(1), none, nothingUnsent), []);
});
