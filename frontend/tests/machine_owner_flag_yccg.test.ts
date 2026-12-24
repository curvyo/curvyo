// The owner flag of a machine room (Frage 7zr0: B): per server and room, never throws.
import { test } from "node:test";
import assert from "node:assert/strict";

import { ownerFlag } from "../src/lib/machineOwnerFlag.ts";

const memory = () => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k) };
};

test("7zr0 the flag is per server and room and can be cleared", () => {
  const storage = memory();
  const a = ownerFlag(storage, "https://a", "r1");
  assert.equal(a.get(), false);
  a.set(true);
  assert.equal(ownerFlag(storage, "https://a", "r1").get(), true, "survives a new reader (a reload)");
  assert.equal(ownerFlag(storage, "https://b", "r1").get(), false);
  assert.equal(ownerFlag(storage, "https://a", "r2").get(), false);
  a.set(false);
  assert.equal(a.get(), false);
});

test("7zr0 a browser without storage never has the flag and never throws", () => {
  const none = ownerFlag(null, "s", "r");
  none.set(true);
  assert.equal(none.get(), false);
  const broken = ownerFlag({ getItem: () => { throw new Error("x"); }, setItem: () => { throw new Error("x"); }, removeItem: () => { throw new Error("x"); } }, "s", "r");
  broken.set(true);
  assert.equal(broken.get(), false);
});
