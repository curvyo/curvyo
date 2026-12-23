// `specs/yccg-cloud` c2, architect review 2: an eviction drops the untagged part's stored cursor
// (must 2), a snapshot is built from every listed file or not at all (must 3), Keep pressed in
// subset mode sends no `here` (must 4).
import assert from "node:assert/strict";
import { test } from "node:test";

import { snapshotFiles } from "../src/lib/snapshotFiles.ts";
import { heldForKeep } from "../src/lib/subsetStart.ts";
import { evictionKeys, storeKey } from "../src/lib/workspaceStore.ts";

const W = "0123456789abcdef0123456789abcdef";
const D = "22222222222222222222222222222222";

test("an eviction deletes the file, the stream's and the untagged part's cursors and the opening", () => {
  const keys = evictionKeys(W, ["Sides", "Lid.curvyo"], D);
  assert.deepEqual(new Set(keys), new Set([storeKey.entry(W, ["Sides", "Lid.curvyo"]), storeKey.stream(W, D), storeKey.opened(W, D), storeKey.untagged(W)]));
  assert.ok(!keys.includes(storeKey.thumbnail(W, D)), "the thumbnail stays");
  assert.ok(!keys.includes(storeKey.index(W)), "the index stays");
  assert.ok(!keys.includes(storeKey.stream(W, W)), "the list's cursor stays");
});

test("a snapshot is built from every listed file, or not at all", async () => {
  const files = new Map<string, Uint8Array>([
    ["a", new Uint8Array([1])],
    ["b", new Uint8Array([2])],
  ]);
  const read = async (e: { document: string }) => files.get(e.document) ?? null;
  assert.deepEqual(await snapshotFiles([{ document: "a", path: ["A.curvyo"] }, { document: "b" }], read), [
    ["a", new Uint8Array([1])],
    ["b", new Uint8Array([2])],
  ]);
  assert.equal(await snapshotFiles([{ document: "a", path: ["A.curvyo"] }, { document: "gone", path: ["G.curvyo"] }], read), null);
  assert.deepEqual(await snapshotFiles([], read), []);
});

test("Keep pressed sends no files here; a start of a kept workspace does", () => {
  const held = { untagged: 4, streams: [[W, 4]] as [string, number][], here: [D] };
  assert.deepEqual(heldForKeep(held, { alreadyKept: false }), { untagged: 4, streams: [[W, 4]] });
  assert.deepEqual(heldForKeep(held, { alreadyKept: true }), held);
});
