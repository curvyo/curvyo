// The page's copy of the per-user preferences (`specs/0175-editing-basics` criterion 19): read
// once, the defaults on any failure, a failed write keeps the choice for this run.

import assert from "node:assert/strict";
import { test } from "node:test";

import { createPreferencesStore, type HostInvoke } from "../src/lib/preferencesStore.ts";

function host(stored: string | null | "throws") {
  const calls: string[] = [];
  const written: string[] = [];
  const invoke = (<T>(command: string, args?: { text: string }): Promise<T> => {
    calls.push(command);
    if (command === "read_preferences_file") {
      return stored === "throws" ? Promise.reject(new Error("blocked")) : Promise.resolve(stored as T);
    }
    if (stored === "throws") {
      return Promise.reject(new Error("blocked"));
    }
    written.push(args?.text ?? "");
    return Promise.resolve(undefined as T);
  }) as HostInvoke;
  return { invoke, calls, written };
}

test("a missing file and a failing read both mean the defaults", async () => {
  for (const stored of [null, "throws"] as const) {
    const store = createPreferencesStore(host(stored).invoke);
    await store.ready();
    assert.equal(store.text(), null, String(stored));
  }
});

test("the file is read once and its text kept", async () => {
  const h = host("format = 1\nshow_drag_ghost = true\n");
  const store = createPreferencesStore(h.invoke);
  await store.ready();
  await store.ready();
  assert.equal(h.calls.filter((c) => c === "read_preferences_file").length, 1);
  assert.equal(store.text(), "format = 1\nshow_drag_ghost = true\n");
});

test("a choice is kept and written; a failing write keeps it for this run", async () => {
  const h = host(null);
  const store = createPreferencesStore(h.invoke);
  await store.ready();
  store.store("format = 1\nshow_drag_ghost = true\n");
  assert.deepEqual(h.written, ["format = 1\nshow_drag_ghost = true\n"]);
  const broken = createPreferencesStore(host("throws").invoke);
  await broken.ready();
  broken.store("format = 1\nshow_drag_ghost = true\n");
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(broken.text(), "format = 1\nshow_drag_ghost = true\n");
});
