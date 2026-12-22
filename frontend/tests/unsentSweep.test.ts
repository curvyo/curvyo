// `specs/yccg-cloud/adrs.md` note 2026-12-17, S1 and S6: the holder's sweep reads each due
// document once and sends it; the stored marks are written on the holder's chain.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type SweepFiles, type SweepPlace, type SweepSession, sweepUnsent, writeStoredMarks } from "../src/lib/unsentSweep.ts";

function fakeSession(due: { document: string; path: string[] }[], stored: string[]) {
  const log: string[] = [];
  let handed = false;
  const session: SweepSession = {
    workspace_sweep_due: () => {
      // Each due document is listed once.
      const out = handed ? [] : due;
      handed = true;
      return JSON.stringify(out);
    },
    workspace_send_unsent: (document, file) => log.push(`send ${document} ${file.length}`),
    workspace_swept: (document) => log.push(`swept ${document}`),
    workspace_stored_documents: () => JSON.stringify(stored),
    workspace_mark_stored: (document, file) => {
      log.push(`mark ${document} ${Array.from(file).join(",")}`);
      // The acknowledged version joins the file read now: one byte more.
      return new Uint8Array([...file, 9]);
    },
    workspace_stored_written: (document) => log.push(`written ${document}`),
    workspace_document_place: (document) => JSON.stringify({ path: [`${document}.curvyo`] }),
  };
  return { session, log };
}

function fakeFiles(contents: Map<string, Uint8Array>, log: string[]): SweepFiles {
  return {
    place: (raw) => {
      const parsed = JSON.parse(raw) as { path?: string[] };
      return parsed.path ? { kind: "file", path: parsed.path } : { kind: "unknown" };
    },
    read: async (place: SweepPlace) => {
      const key = place.kind === "file" ? place.path.join("/") : "";
      log.push(`read ${key}`);
      return contents.get(key) ?? null;
    },
    write: async (place: SweepPlace, _document, bytes) => {
      const key = place.kind === "file" ? place.path.join("/") : "";
      log.push(`write ${key} ${Array.from(bytes).join(",")}`);
      contents.set(key, bytes);
      return true;
    },
  };
}

test("due documents are read once and sent, each reported swept", async () => {
  const { session, log } = fakeSession(
    [
      { document: "aa", path: ["A.curvyo"] },
      { document: "bb", path: ["B.curvyo"] },
    ],
    [],
  );
  const files = fakeFiles(new Map([["A.curvyo", new Uint8Array([1, 2])]]), log);
  await sweepUnsent(session, files, () => true);
  await sweepUnsent(session, files, () => true);
  assert.deepEqual(log, ["read A.curvyo", "send aa 2", "swept aa", "read B.curvyo", "swept bb"]);
});

test("a stored mark is written on the chain into the file as it is now", async () => {
  const { session, log } = fakeSession([], ["cc"]);
  const contents = new Map([["cc.curvyo", new Uint8Array([1])]]);
  const files = fakeFiles(contents, log);
  // The file changed after the acknowledgement: the mark joins the bytes read now.
  contents.set("cc.curvyo", new Uint8Array([1, 5]));
  let chain = Promise.resolve();
  chain = chain.then(() => writeStoredMarks(session, files, () => true));
  await chain;
  assert.deepEqual(log, ["read cc.curvyo", "mark cc 1,5", "write cc.curvyo 1,5,9", "written cc"]);
});

test("a session that went away stops the sweep", async () => {
  const { session, log } = fakeSession([{ document: "aa", path: ["A.curvyo"] }], ["cc"]);
  const files = fakeFiles(new Map([["A.curvyo", new Uint8Array([1])]]), log);
  await sweepUnsent(session, files, () => false);
  await writeStoredMarks(session, files, () => false);
  assert.deepEqual(log, ["read A.curvyo", "read cc.curvyo"]);
});
