// `specs/yccg-cloud` c2 (ux-notes 20.2, 20.3, 20.13 A2): a workspace's list is fetched at the first
// press on its row, the row reads "Receiving..." only after the delay, a fetch that does not end
// leaves its cause until the next press, and a row whose list is not here greys while unreachable.
import assert from "node:assert/strict";
import { test } from "node:test";

import { LIST_DELAY_MS, LIST_NO_ANSWER_MS, ListFetch, listUnavailable } from "../src/lib/listFetch.ts";

const quiet = { here: false, refused: false, offline: false };

test("the list arrives: the workspace opens", () => {
  const fetch = new ListFetch();
  assert.equal(fetch.press("w1", "Box job", 0), "");
  assert.equal(fetch.receiving("w1", LIST_DELAY_MS - 1), false);
  assert.equal(fetch.receiving("w1", LIST_DELAY_MS), true);
  assert.equal(fetch.look(10, quiet), "wait");
  assert.equal(fetch.look(20, { ...quiet, here: true }), "opened");
  assert.equal(fetch.id, "");
});

test("another press gives the running fetch up", () => {
  const fetch = new ListFetch();
  fetch.press("w1", "Box job", 0);
  assert.equal(fetch.press("w1", "Box job", 5), "", "the same row again");
  assert.equal(fetch.press("w2", "Poster", 10), "w1");
  assert.equal(fetch.id, "w2");
});

test("each failure leaves its cause until the next press", () => {
  for (const [facts, at, why] of [
    [{ ...quiet, refused: true }, 1, "refused"],
    [{ ...quiet, offline: true }, 1, "connection-lost"],
    [quiet, LIST_NO_ANSWER_MS, "no-answer"],
  ] as const) {
    const fetch = new ListFetch();
    fetch.press("w1", "Box job", 0);
    assert.equal(fetch.look(at, facts), "failed");
    assert.deepEqual(fetch.failure, { id: "w1", name: "Box job", why });
    fetch.press("w1", "Box job", at + 1);
    assert.equal(fetch.failure, null);
  }
});

test("a row whose list is not here greys while its room cannot be reached", () => {
  assert.equal(listUnavailable({ listHere: false, reachable: false }), true);
  assert.equal(listUnavailable({ listHere: true, reachable: false }), false);
  assert.equal(listUnavailable({ listHere: false, reachable: true }), false);
});
