// `specs/yccg-cloud` c1 fix round 13 (architect review 5): R11 (a file write that did not happen
// hands its records out again), S11 (the reopen after a Discard waits for the switch it answered) and
// S12 (Connect on a folder that is open: the editor claims the runner that started beside it).
import assert from "node:assert/strict";
import { test } from "node:test";

import { reopenKeptBack } from "../src/lib/unsentEdits.ts";
import { type Runner, WorkspaceHolders, openStep } from "../src/lib/workspaceHolder.ts";
import { reportWritten } from "../src/lib/writtenReport.ts";

const tick = () => new Promise<void>((resolve) => setImmediate(resolve));

test("R11: a written file is reported, one that was refused hands its records out again", () => {
  const calls: string[] = [];
  const session = {
    background_written: (document: string, through: number) => void calls.push(`written ${document} ${through}`),
    workspace_stored_written: (document: string) => void calls.push(`stored ${document}`),
    background_unwritten: (document: string) => void calls.push(`unwritten ${document}`),
  };
  reportWritten(session, { document: "lid", through: 7 }, true);
  assert.deepEqual(calls.splice(0), ["written lid 7", "stored lid"]);
  reportWritten(session, { document: "lid", through: 7 }, false);
  assert.deepEqual(calls.splice(0), ["unwritten lid"]);
  reportWritten(null, { document: "lid", through: 7 }, false);
});

/** The page after the answer Discard: a session that keeps the edits back, a switch that runs. */
function discarded() {
  let end: () => void = () => undefined;
  const ended = new Promise<void>((resolve) => {
    end = resolve;
  });
  const page = { path: ["Untitled.curvyo"] as string[] | null, pending: true, opened: [] as string[][] };
  const run = reopenKeptBack({
    switchEnds: () => ended,
    session: () => ({ workspace_discard_pending: () => page.pending }),
    open: () => page.path,
    reopen: async (path) => void page.opened.push(path),
  });
  return { page, run, end: () => end() };
}

test("S11: nothing reopens beside the switch; the workspace it opened keeps its own document", async () => {
  const { page, run, end } = discarded();
  await tick();
  assert.deepEqual(page.opened, [], "the switch holds the gate");
  // The row's workspace opened its own "Untitled" in a new session.
  page.pending = false;
  end();
  await run;
  assert.deepEqual(page.opened, []);
});

test("S11, N42: a switch that opened nothing leaves the document, which opens again from its file", async () => {
  const { page, run, end } = discarded();
  end();
  await run;
  assert.deepEqual(page.opened, [["Untitled.curvyo"]]);
});

test("S12: a runner started beside the open folder (Connect) hands its link to the editor that asks", async () => {
  const holders = new WorkspaceHolders<Runner>();
  holders.editorOpens("w");
  const announced = holders.announce("w");
  const runner: Runner = {
    joinSettled: async () => undefined,
    handOff: async () => {
      holders.runners.delete("w");
      return "link:w";
    },
  };
  assert.equal(await holders.start("w", async () => runner), runner);
  announced();
  const held = holders.held("w");
  assert.equal(openStep({ id: "w", room: null, complete: false, store: false, held, synced: true }), "claim");
  const taken: unknown[] = [];
  assert.equal(await holders.claim("w", () => true, async (link) => void taken.push(link)), true);
  assert.deepEqual([taken, holders.held("w")], [["link:w"], false]);
});
