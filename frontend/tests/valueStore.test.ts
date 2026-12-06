import assert from "node:assert/strict";
import { test } from "node:test";

import { createValueStore, sameFields } from "../src/lib/valueStore.ts";

test("a new value reaches the subscribers, the held value reaches nobody", () => {
  const store = createValueStore<{ text: string; x: number } | null>(null, sameFields);
  let calls = 0;
  const stop = store.subscribe(() => {
    calls += 1;
  });
  store.set(null);
  assert.equal(calls, 0);
  const first = { text: "Δ 3 mm", x: 10 };
  store.set(first);
  assert.equal(calls, 1);
  assert.equal(store.get(), first);
  // The same fields in a new object: the held object stays, so a snapshot read is stable.
  store.set({ text: "Δ 3 mm", x: 10 });
  assert.equal(calls, 1);
  assert.equal(store.get(), first);
  store.set({ text: "Δ 3 mm", x: 11 });
  assert.equal(calls, 2);
  stop();
  store.set(null);
  assert.equal(calls, 2);
  assert.equal(store.get(), null);
});

test("without a rule of its own a store compares by identity", () => {
  const store = createValueStore(1);
  let calls = 0;
  store.subscribe(() => {
    calls += 1;
  });
  store.set(1);
  store.set(2);
  assert.equal(calls, 1);
});

test("records are the same when every field is", () => {
  assert.equal(sameFields(null, null), true);
  assert.equal(sameFields({ a: 1 }, null), false);
  assert.equal(sameFields({ a: 1, b: "x" }, { a: 1, b: "x" }), true);
  assert.equal(sameFields<{ a: number; b?: string }>({ a: 1 }, { a: 1, b: undefined }), false);
  assert.equal(sameFields({ a: 1 }, { a: 2 }), false);
});
