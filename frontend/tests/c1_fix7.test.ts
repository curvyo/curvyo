// `specs/yccg-cloud` c1 fix round 7: W2's F1x68 in the round 6 kit run. A reload cut the marker's
// write between `keyring.log` and `list.loro`; every later start found `share.json` and no list,
// the resume refused it, and the workspace stayed at the snapshot it joined, empty, with no word.
import assert from "node:assert/strict";
import { test } from "node:test";

import { markerIncomplete } from "../src/lib/workspaceResume.ts";

const share = (room: string) =>
  Array.from(new TextEncoder().encode(JSON.stringify({ format_version: 1, server: "wss://x", room, server_seq: 0 })));

test("a marker without its list cannot resume and is dropped, a whole one resumes", () => {
  assert.equal(markerIncomplete({ share_json: share("897c"), list: [] }), true, "W2's F1x68");
  assert.equal(markerIncomplete({ share_json: share("897c") }), true);
  assert.equal(markerIncomplete({ share_json: [1, 2, 3], list: [9] }), true, "a share.json that does not read");
  assert.equal(markerIncomplete({ share_json: share("897c"), list: [108, 111, 114, 111] }), false);
});
