// `specs/yccg-cloud` c2 (plan C2.4, criteria 52 e, 53): the browser's workspace store version 2
// as rules: its keys, the upgrade from version 1 with real version 1 records, the cursors a
// subset link starts from, what is on this device.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  STORE_VERSION,
  heldStreams,
  indexWithout,
  onDevice,
  storeKey,
  streamsFromMarker,
  upgradeFromV1,
} from "../src/lib/workspaceStore.ts";

const W = "0123456789abcdef0123456789abcdef";
const LID = "11111111111111111111111111111111";
const POSTER = "22222222222222222222222222222222";
const LOOSE = "33333333333333333333333333333333";

/** `share.json` of a marker as the editor writes it (`WorkspaceRoomRecord::to_bytes`). */
function shareJson(seq: number): Uint8Array {
  return new TextEncoder().encode(
    JSON.stringify({ format_version: 1, server: "wss://cloud.example", room: W, server_seq: seq, synced_version: "x" }),
  );
}

/** A version 1 store of one synced workspace: two documents in the index, one file the index
 * does not name, a folder, a kept copy of a deleted document, the group record. */
function v1(): [string, unknown][] {
  return [
    ["group", { server: "wss://cloud.example" }],
    [`w|${W}`, { id: W, name: "Box job" }],
    [`${W}|e|Parts`, { kind: "folder", path: ["Parts"], modified: 1_700_000_000 }],
    [`${W}|e|Parts/Lid.curvyo`, { kind: "document", path: ["Parts", "Lid.curvyo"], bytes: new Uint8Array(40), modified: 1_700_000_100 }],
    [`${W}|e|Poster.curvyo`, { kind: "document", path: ["Poster.curvyo"], bytes: new Uint8Array(70), modified: 1_700_000_200 }],
    [`${W}|e|Loose.curvyo`, { kind: "document", path: ["Loose.curvyo"], bytes: new Uint8Array(5), modified: 1_700_000_300 }],
    [`${W}|m|share.json`, shareJson(42)],
    [`${W}|m|keyring.log`, new Uint8Array([1, 2])],
    [`${W}|m|list.loro`, new Uint8Array([3])],
    [`${W}|i`, [
      { document: LID, path: ["Parts", "Lid.curvyo"] },
      { document: POSTER, path: ["Poster.curvyo"] },
      { document: LOOSE, path: ["Gone.curvyo"] },
    ]],
    [`${W}|d|${LOOSE}`, new Uint8Array(9)],
  ];
}

test("store version 2 and its keys", () => {
  assert.equal(STORE_VERSION, 2);
  assert.equal(storeKey.stream(W, LID), `${W}|s|${LID}`);
  assert.equal(storeKey.untagged(W), `${W}|u`);
  assert.equal(storeKey.thumbnail(W, LID), `${W}|t|${LID}`);
  assert.equal(storeKey.opened(W, LID), `${W}|a|${LID}`);
  assert.equal(storeKey.kept(W), `${W}|k`);
  assert.equal(storeKey.tagged(W), `${W}|tagged`);
});

test("the upgrade counts every stored document as opened at its modified time, with the marker's cursor (52 e)", () => {
  const puts = new Map(upgradeFromV1(v1()));
  assert.deepEqual(puts.get(storeKey.opened(W, LID)), 1_700_000_100_000);
  assert.deepEqual(puts.get(storeKey.opened(W, POSTER)), 1_700_000_200_000);
  assert.deepEqual(puts.get(storeKey.stream(W, LID)), { cursor: 42 });
  assert.deepEqual(puts.get(storeKey.stream(W, POSTER)), { cursor: 42 });
  // The list is a stream too (its id is the workspace's); the untagged part has the same cursor.
  assert.deepEqual(puts.get(storeKey.stream(W, W)), { cursor: 42 });
  assert.equal(puts.get(storeKey.untagged(W)), 42);
  // A document the index names without a file is not here; none is kept (52 e).
  assert.equal(puts.has(storeKey.stream(W, LOOSE)), false);
  assert.equal(puts.has(storeKey.kept(W)), false);
  // Nothing of version 1 is rewritten.
  for (const [key] of v1()) {
    assert.equal(puts.has(key), false, key);
  }
});

test("a version 1 workspace without a marker or with a damaged one gets nothing", () => {
  const none = v1().filter(([key]) => !key.includes("|m|"));
  assert.deepEqual(upgradeFromV1(none), []);
  const damaged = v1().map(([key, value]): [string, unknown] =>
    key.endsWith("|m|share.json") ? [key, new TextEncoder().encode("{")] : [key, value],
  );
  assert.deepEqual(upgradeFromV1(damaged), []);
  assert.deepEqual(upgradeFromV1([]), []);
});

test("the cursors a subset link starts from", () => {
  const records: [string, unknown][] = [
    ...v1(),
    ...upgradeFromV1(v1()),
    [`${POSTER}|s|${LID}`, { cursor: 9 }],
  ];
  assert.deepEqual(heldStreams(records, W), {
    untagged: 42,
    streams: [
      [W, 42],
      [LID, 42],
      [POSTER, 42],
    ],
    here: [LID, POSTER],
  });
  assert.deepEqual(heldStreams([], W), { untagged: 0, streams: [] });
  // c2 fault 1 c: the documents whose file is here, by the index (Keep fetches only the others).
  const withFiles: [string, unknown][] = [
    [storeKey.index(W), [{ document: LID, path: ["Lid.curvyo"] }, { document: POSTER, path: ["Gone.curvyo"] }]],
    [storeKey.entry(W, ["Lid.curvyo"]), { kind: "document", path: ["Lid.curvyo"] }],
  ];
  assert.deepEqual(heldStreams(withFiles, W), { untagged: 0, streams: [], here: [LID] });
  // A damaged cursor is not stored.
  assert.deepEqual(heldStreams([[storeKey.stream(W, LID), { cursor: "x" }]], W), { untagged: 0, streams: [] });
});

test("Keep off and a kept workspace's documents: every listed document with a file gets the marker's cursor", () => {
  const puts = new Map(
    streamsFromMarker(W, 77, [
      { document: LID, path: ["Parts", "Lid.curvyo"] },
      { document: LOOSE, path: ["Gone.curvyo"] },
    ], [["Parts", "Lid.curvyo"]]),
  );
  assert.deepEqual([...puts.keys()].sort(), [storeKey.stream(W, LID), storeKey.stream(W, W), storeKey.untagged(W)].sort());
  assert.deepEqual(puts.get(storeKey.stream(W, LID)), { cursor: 77 });
});

test("on this device: a stored cursor and a file, or a kept workspace's file", () => {
  assert.equal(onDevice({ cursor: true, file: true, kept: false }), true);
  assert.equal(onDevice({ cursor: false, file: true, kept: false }), false, "a partial file of a cancelled opening");
  assert.equal(onDevice({ cursor: true, file: false, kept: false }), false);
  assert.equal(onDevice({ cursor: false, file: true, kept: true }), true);
  assert.equal(onDevice({ cursor: false, file: false, kept: true }), false);
});

test("a cancelled opening's index row leaves with its partial file (UX review of c2/c3, M5)", () => {
  const index = [
    { document: "a".repeat(32), path: ["Lid.curvyo"] },
    { document: "b".repeat(32), path: ["Photo.curvyo"] },
  ];
  assert.deepEqual(indexWithout(index, "b".repeat(32)), [index[0]]);
  assert.deepEqual(indexWithout(index, "c".repeat(32)), index);
});
