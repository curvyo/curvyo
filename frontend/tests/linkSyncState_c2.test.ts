// `specs/yccg-cloud` c2 (should 7 of architect review 1, plan C2.4): the stored "room is tagged"
// goes into the session at a start, the session's fact and stored cursors go to the host, each
// once, on the caller's write chain.
import assert from "node:assert/strict";
import { test } from "node:test";

import { LinkSyncState } from "../src/lib/linkSyncState.ts";

function fakeSession(tagged: boolean, streams = "") {
  const calls: string[] = [];
  return {
    calls,
    tagged,
    streams,
    workspace_assume_tagged() {
      calls.push("assume");
      return true;
    },
    workspace_room_tagged() {
      return this.tagged;
    },
    workspace_stored_streams() {
      return this.streams;
    },
  };
}

function fakeHost(stored: boolean, browser: boolean) {
  const writes: string[] = [];
  return {
    writes,
    host: {
      tagged: async () => stored,
      markTagged: async (w: string) => void writes.push(`tagged ${w}`),
      streams: browser ? async (w: string, json: string) => void writes.push(`streams ${w} ${json}`) : null,
    },
  };
}

const now = (write: () => Promise<void>) => void write();

test("a stored fact goes into the session; none stored is unknown", async () => {
  const yes = fakeSession(false);
  await new LinkSyncState(fakeHost(true, false).host).start(yes, "w", () => true);
  assert.deepEqual(yes.calls, ["assume"]);
  const unknown = fakeSession(false);
  await new LinkSyncState(fakeHost(false, false).host).start(unknown, "w", () => true);
  assert.deepEqual(unknown.calls, []);
  const gone = fakeSession(false);
  await new LinkSyncState(fakeHost(true, false).host).start(gone, "w", () => false);
  assert.deepEqual(gone.calls, [], "a session that ended meanwhile is not called");
});

test("the session's fact is stored once; a stored one is not written again", async () => {
  const { host, writes } = fakeHost(false, false);
  const state = new LinkSyncState(host);
  const session = fakeSession(false);
  await state.start(session, "w", () => true);
  state.pump(session, "w", now);
  session.tagged = true;
  state.pump(session, "w", now);
  state.pump(session, "w", now);
  await Promise.resolve();
  assert.deepEqual(writes, ["tagged w"]);
  const already = new LinkSyncState(fakeHost(true, false).host);
  const known = fakeSession(true);
  await already.start(known, "w", () => true);
  const before = writes.length;
  already.pump(known, "w", now);
  assert.equal(writes.length, before);
});

test("the browser stores each change of the cursors once, the desktop none", async () => {
  const { host, writes } = fakeHost(false, true);
  const state = new LinkSyncState(host);
  const session = fakeSession(false, "");
  state.pump(session, "w", now);
  session.streams = '{"untagged":4,"streams":[]}';
  state.pump(session, "w", now);
  state.pump(session, "w", now);
  session.streams = '{"untagged":5,"streams":[]}';
  state.pump(session, "w", now);
  await Promise.resolve();
  assert.deepEqual(writes, ['streams w {"untagged":4,"streams":[]}', 'streams w {"untagged":5,"streams":[]}']);
  const desktop = fakeHost(false, false);
  new LinkSyncState(desktop.host).pump(fakeSession(false, '{"untagged":1,"streams":[]}'), "w", now);
  assert.deepEqual(desktop.writes, []);
});
