// `specs/yccg-cloud` c2 stage 4 (criteria 46 and 48, Frage 1hhm B): which picture a save sends as
// its thumbnail blob, which stored picture a row shows, and the link's thumbnails on the host:
// the held ones go in at the start, the session is asked on every pump, arrivals are stored.
import assert from "node:assert/strict";
import { test } from "node:test";

import { blobThumbnail, shownByPath } from "../src/lib/cloudThumbnails.ts";
import { LinkSyncState, parseTakenThumbnail } from "../src/lib/linkSyncState.ts";

const LIMIT = 16_384;
const fits = (png: Uint8Array) => png[0] === 0x89 && png.length <= LIMIT;
const png = (len: number) => {
  const bytes = new Uint8Array(len);
  bytes[0] = 0x89;
  return bytes;
};

test("a container thumbnail of at most 16 KiB is sent byte for byte", async () => {
  const small = png(LIMIT);
  let shrunk = 0;
  const sent = await blobThumbnail(small, fits, async () => {
    shrunk += 1;
    return null;
  });
  assert.equal(sent, small);
  assert.equal(shrunk, 0, "not redrawn");
});

test("a larger one is redrawn at 80 x 56; when that is still larger, none is sent", async () => {
  const smaller = png(3_000);
  assert.equal(await blobThumbnail(png(LIMIT + 1), fits, async () => smaller), smaller);
  assert.equal(await blobThumbnail(png(LIMIT + 1), fits, async () => png(LIMIT + 1)), null);
  assert.equal(await blobThumbnail(png(LIMIT + 1), fits, async () => null), null, "cannot be drawn");
  assert.equal(
    await blobThumbnail(png(LIMIT + 1), fits, () => Promise.reject(new Error("no canvas"))),
    null,
  );
  assert.equal(await blobThumbnail(null, fits, async () => smaller), null, "a save without a thumbnail sends none");
});

test("a row shows the document's held picture while the session names it, whatever its hash", () => {
  const key = (path: readonly string[]) => path.join("/");
  const pictures = new Map([
    ["d1", { hash: "old", url: "blob:1" }],
    ["d3", { hash: "h3", url: "blob:3" }],
  ]);
  const shown = shownByPath(
    [
      // A newer picture of d1 is on its way: the old one stays (no flash, 46 c).
      { path: ["Sides", "Lid"], document: "d1", hash: "new" },
      { path: ["Base"], document: "d2", hash: "h2" },
    ],
    pictures,
    key,
  );
  assert.deepEqual([...shown], [["Sides/Lid", { kind: "thumbnail", url: "blob:1" }]]);
  assert.equal(shown.get("Base"), undefined, "nothing held: the placeholder");
  assert.equal(shown.get("d3"), undefined, "not named by the session: the placeholder");
});

test("a taken thumbnail is document, hash and PNG", () => {
  const taken = new Uint8Array(40);
  taken.fill(0xab, 0, 16);
  taken.fill(0x01, 16, 32);
  taken.fill(0x89, 32);
  const parsed = parseTakenThumbnail(taken);
  assert.equal(parsed?.document, "ab".repeat(16));
  assert.equal(parsed?.hash, "01".repeat(16));
  assert.equal(parsed?.png.length, 8);
  assert.equal(parseTakenThumbnail(new Uint8Array(32)), null);
});

function session(taken: Uint8Array[]) {
  const calls: string[] = [];
  return {
    calls,
    workspace_assume_tagged: () => true,
    workspace_room_tagged: () => false,
    workspace_stored_streams: () => "",
    workspace_hold_thumbnails: (json: string) => void calls.push(`hold ${json}`),
    workspace_ask_thumbnails: () => {
      calls.push("ask");
      return 0;
    },
    workspace_take_thumbnail: () => taken.shift(),
  };
}

test("the browser's link holds its pictures at the start, asks on every pump and stores arrivals", async () => {
  const stored: string[] = [];
  const state = new LinkSyncState({
    tagged: async () => false,
    markTagged: async () => undefined,
    streams: async () => undefined,
    thumbnails: {
      held: async () => [["d1", "h1"]],
      store: async (w, document, hash, picture) => void stored.push(`${w} ${document} ${hash} ${picture.length}`),
    },
  });
  const arrived = new Uint8Array(36);
  const s = session([arrived]);
  await state.start(s, "w", () => true);
  assert.deepEqual(s.calls, ['hold [["d1","h1"]]']);
  state.pump(s, "w", (write) => void write());
  await Promise.resolve();
  assert.deepEqual(s.calls.slice(1), ["ask"]);
  assert.deepEqual(stored, [`w ${"00".repeat(16)} ${"00".repeat(16)} 4`]);
});

test("the desktop's link neither holds nor asks", async () => {
  const state = new LinkSyncState({ tagged: async () => false, markTagged: async () => undefined, streams: null, thumbnails: null });
  const s = session([]);
  await state.start(s, "w", () => true);
  state.pump(s, "w", (write) => void write());
  assert.deepEqual(s.calls, []);
});
