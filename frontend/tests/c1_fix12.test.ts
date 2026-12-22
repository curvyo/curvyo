// `specs/yccg-cloud` c1 fix round 12: N47 (a workspace left within a second of its press never
// opens as a local one later) with N39 and N40, its earlier entrances: one place says who holds a
// workspace; the marker read for an open is the one of the workspace that opened; and a save
// replaces a document's file only when it holds what the file holds.
import assert from "node:assert/strict";
import { test } from "node:test";

import { joinedPack } from "../src/lib/joinedPack.ts";
import { OpenTarget } from "../src/lib/openTarget.ts";
import { openRowOpens } from "../src/lib/workspaceSwitch.ts";
import { type OpenedFolder, type Runner, WorkspaceHolders, openStep } from "../src/lib/workspaceHolder.ts";

const tick = () => new Promise<void>((resolve) => setImmediate(resolve));

/** A runner of `id` that hands out the link `link:<id>`; `join` holds its join back. */
function runner(holders: WorkspaceHolders<Runner>, id: string, join: Promise<void> = Promise.resolve()): Runner {
  return {
    joinSettled: async (goOn) => {
      let joined = false;
      void join.then(() => {
        joined = true;
      });
      await tick();
      while (!joined && goOn()) {
        await tick();
      }
    },
    handOff: async () => {
      holders.runners.delete(id);
      await tick();
      return `link:${id}`;
    },
  };
}

const always = () => true;
const synced: OpenedFolder = { id: "a", room: "a", complete: true, store: true, held: false, synced: true };

test("N47, N39, N40: a synced or held folder never opens as local, whatever its marker says", () => {
  assert.equal(openStep(synced), "resume");
  assert.equal(openStep({ ...synced, held: true }), "claim");
  for (const held of [true, false]) {
    for (const store of [true, false]) {
      for (const room of [null, "a", "b"]) {
        for (const complete of [true, false]) {
          for (const on of [true, false]) {
            const step = openStep({ id: "a", room, complete, store, held, synced: on });
            const local = room === null && !held && !on;
            assert.equal(step === "local", local, JSON.stringify({ held, store, room, complete, on, step }));
          }
        }
      }
    }
  }
});

test("N47: no marker (dropped, or an arrival cut off) arrives anew; a foreign one only in the store", () => {
  assert.equal(openStep({ ...synced, room: null }), "arrive");
  assert.equal(openStep({ ...synced, room: "b" }), "arrive");
  assert.equal(openStep({ ...synced, complete: false }), "arrive");
  assert.equal(openStep({ ...synced, store: false, room: "b" }), "resume");
  assert.equal(openStep({ ...synced, room: null, synced: false }), "local");
});

test("the editor's workspace gets no runner; one that was announced before it opened is handed over", async () => {
  const holders = new WorkspaceHolders<Runner>();
  holders.editorOpens("a");
  assert.equal(await holders.start("a", async () => runner(holders, "a")), null);
  assert.equal(holders.held("a"), false);
  // An arrival announced before the folder was made: the folder opens first, the runner follows.
  holders.editorOpens("");
  const end = holders.announce("b");
  holders.editorOpens("b");
  assert.equal(holders.held("b"), true, "announced");
  const taken: unknown[] = [];
  const claim = holders.claim("b", always, async (link) => void taken.push(link));
  await holders.start("b", async () => runner(holders, "b"));
  end();
  assert.equal(await claim, true);
  assert.deepEqual(taken, ["link:b"]);
  assert.equal(holders.held("b"), false, "the editor holds it alone");
});

test("nothing starts for a workspace while its link is handed over", async () => {
  const holders = new WorkspaceHolders<Runner>();
  await holders.start("a", async () => runner(holders, "a"));
  holders.editorOpens("a");
  let second: Runner | null | undefined;
  await holders.claim("a", always, async () => {
    // The maker left it already and My devices looks again: the link is still on its way.
    holders.editorOpens("");
    second = await holders.start("a", async () => runner(holders, "a"));
    assert.equal(holders.held("a"), true);
  });
  assert.equal(second, null);
  assert.equal(holders.held("a"), false);
});

test("an open that was left before its runner joined takes nothing; the runner goes on", async () => {
  const holders = new WorkspaceHolders<Runner>();
  let joined: () => void = () => undefined;
  const join = new Promise<void>((resolve) => {
    joined = resolve;
  });
  await holders.start("a", async () => runner(holders, "a", join));
  holders.editorOpens("a");
  const claim = holders.claim("a", () => holders.editor === "a", async () => assert.fail("nobody wants it"));
  await tick();
  holders.editorOpens("b");
  assert.equal(await claim, false);
  assert.equal(holders.held("a"), true);
  joined();
});

test("one runner per workspace: a second start waits for the first, a failed one leaves nothing", async () => {
  const holders = new WorkspaceHolders<Runner>();
  const first = holders.start("a", async () => {
    await tick();
    return runner(holders, "a");
  });
  const second = holders.start("a", async () => assert.fail("already starting"));
  assert.equal(await first, await second);
  assert.equal(await holders.start("a", async () => assert.fail("already running")), null);
  await assert.rejects(holders.start("b", async () => Promise.reject(new Error("no keys"))));
  assert.equal(holders.held("b"), false);
});

test("N47: a resume waits for the open that runs, and its ticket ends with the next one", async () => {
  // Before: the marker of the workspace opening next was compared with the id of the one left, which
  // then lost its marker as "foreign" and opened as a local one later.
  const target = new OpenTarget();
  const left = target.leave();
  let ticket: number | null = null;
  void target.settled().then((held) => {
    ticket = held;
  });
  await tick();
  assert.equal(ticket, null, "the open still runs");
  left();
  await tick();
  assert.equal(target.holds(ticket), true);
  target.leave()();
  assert.equal(target.holds(ticket), false, "another open came: nothing is decided for the old one");
  assert.equal(await target.settled(), target.ticket(), "at once when none runs");
});

test("a save joins the file it replaces, again when the file changed while it was packed", async () => {
  const bytes = (text: string) => new TextEncoder().encode(text);
  const files = ["1", "2", "2"];
  const joined: string[] = [];
  let reads = 0;
  const packed = await joinedPack({
    read: async () => bytes(files[Math.min(reads++, 2)] ?? ""),
    join: (file) => joined.push(new TextDecoder().decode(file)) > 0,
    pack: async () => bytes(`all of ${joined.join()}`),
  });
  assert.deepEqual(joined, ["1", "2"]);
  assert.equal(new TextDecoder().decode(packed ?? undefined), "all of 1,2");
});

test("a save whose file cannot be joined, or never rests, writes nothing; a new file needs no join", async () => {
  const pack = async () => new Uint8Array([9]);
  assert.equal(await joinedPack({ read: async () => new Uint8Array([1]), join: () => false, pack }), null);
  let n = 0;
  assert.equal(await joinedPack({ read: async () => new Uint8Array([(n += 1)]), join: () => true, pack }), null);
  assert.deepEqual(await joinedPack({ read: async () => null, join: () => assert.fail("no file"), pack }), new Uint8Array([9]));
});

test("N48: the open workspace's row opens its newest document when none is open, else nothing", () => {
  const entries = [
    { path: ["Sides"], kind: "folder", modified: 9 },
    { path: ["Lid.curvyo"], kind: "document", modified: 3 },
    { path: ["Sides", "Left.curvyo"], kind: "document", modified: 7 },
  ];
  assert.deepEqual(openRowOpens(null, entries), ["Sides", "Left.curvyo"]);
  assert.equal(openRowOpens(["Lid.curvyo"], entries), null);
  assert.equal(openRowOpens(null, []), null);
});
