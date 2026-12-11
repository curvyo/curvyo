// `specs/zxzg-machine-maintenance` UX 5: a connector that stops answering leaves the live form; the
// last tasks stay for "Last seen".
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";

test("a status read that finds nothing answering clears the live tasks and keeps their values", async () => {
  let answer: unknown = { kind: "failed", error: { kind: "unreachable", address: "addr" } };
  const host: LinkHost = {
    invoke: (async () => answer) as LinkHost["invoke"],
    listen: (async () => () => undefined) as LinkHost["listen"],
  };
  const store = createLinkStore(host);
  const tasks = [{ task_id: "a", name: "Clean lens", interval_tenths: 100, counted_s: 0, since: "2026-12-09T09:00:00Z", due: false }];
  store.patch("p", { service: { tasks, unsupported: false, live: true } });
  await store.read("p", "addr");
  assert.equal(store.get("p").service.live, false);
  assert.equal(store.get("p").service.tasks?.length, 1, "the last values stay");
  answer = { kind: "maintenance" };
  store.patch("p", { service: { tasks, unsupported: false, live: true } });
  await store.read("p", "addr");
  assert.equal(store.get("p").service.live, false, "maintenance mode answers no tasks");
});
