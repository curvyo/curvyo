// The order of a device group's writes (`specs/yccg-cloud` ux-notes 19.3, architect review R2): the
// keys first, no record without them, and nothing that was not written is lost.
import assert from "node:assert/strict";
import { test } from "node:test";

import { NOTHING_DUE, mayRevive, writeGroup } from "../src/lib/groupWrites.ts";

/** A group that offers each change once, and two stores that can refuse. */
function rig(withoutKeys: "withhold" | "store" = "withhold") {
  const log: string[] = [];
  const state = { keys: "", files: "", keysOk: true, filesOk: true, held: true };
  const take = (name: "keys" | "files") => () => {
    const value = state[name];
    state[name] = "";
    return value;
  };
  const deps = {
    withoutKeys,
    takeKeys: take("keys"),
    takeFiles: take("files"),
    writeKeys: async (keys: string) => {
      log.push(`keys ${keys}${state.keysOk ? "" : " refused"}`);
      return state.keysOk;
    },
    writeFiles: async (files: string) => {
      log.push(`files ${files}${state.filesOk ? "" : " refused"}`);
      return state.filesOk;
    },
    held: () => state.held,
  };
  return { log, state, deps };
}

test("the keys are written before the files", async () => {
  const { log, state, deps } = rig();
  Object.assign(state, { keys: "k1", files: "f1" });
  assert.deepEqual(await writeGroup(NOTHING_DUE, deps), { stored: true, due: NOTHING_DUE });
  assert.deepEqual(log, ["keys k1", "files f1"]);
});

test("R2: a refused key write stores no group record, and the next call writes both", async () => {
  const { log, state, deps } = rig();
  Object.assign(state, { keys: "k1", files: "f1", keysOk: false });
  const first = await writeGroup(NOTHING_DUE, deps);
  assert.equal(first.stored, false);
  assert.deepEqual(log, ["keys k1 refused"], "no record: a reload would resume the group");
  const second = await writeGroup(first.due, deps);
  assert.equal(second.stored, false, "still refused, still due");
  state.keysOk = true;
  assert.deepEqual(await writeGroup(second.due, deps), { stored: true, due: NOTHING_DUE });
  assert.deepEqual(log.slice(-2), ["keys k1", "files f1"]);
});

test("a refused file write is due again with the keys stored", async () => {
  const { log, state, deps } = rig();
  Object.assign(state, { keys: "k1", files: "f1", filesOk: false });
  const first = await writeGroup(NOTHING_DUE, deps);
  assert.deepEqual(first, { stored: false, due: { keys: "", files: "f1" } });
  state.filesOk = true;
  assert.equal((await writeGroup(first.due, deps)).stored, true);
  assert.deepEqual(log.slice(-1), ["files f1"]);
});

test("files that were due stay due while the keys are refused, and a newer change replaces them", async () => {
  const { log, state, deps } = rig();
  Object.assign(state, { keys: "k2", keysOk: false });
  const first = await writeGroup({ keys: "", files: "f1" }, deps);
  assert.deepEqual(first.due, { keys: "k2", files: "f1" });
  Object.assign(state, { keysOk: true, files: "f2" });
  assert.equal((await writeGroup(first.due, deps)).stored, true);
  assert.deepEqual(log.slice(-2), ["keys k2", "files f2"]);
});

test("a group let go during the key write gets no record", async () => {
  const { log, state, deps } = rig();
  Object.assign(state, { keys: "k1", files: "f1" });
  const writeKeys = async (keys: string) => {
    state.held = false;
    return deps.writeKeys(keys);
  };
  await writeGroup(NOTHING_DUE, { ...deps, writeKeys });
  assert.deepEqual(log, ["keys k1"]);
});

test("F1: a group that is not hidden keeps its record written while its keys are refused; only the keys stay due", async () => {
  const { log, state, deps } = rig("store");
  Object.assign(state, { keys: "k2", files: "f2", keysOk: false });
  const first = await writeGroup(NOTHING_DUE, deps);
  assert.deepEqual(log, ["keys k2 refused", "files f2"]);
  assert.deepEqual(first, { stored: false, due: { keys: "k2", files: "" } }, "not stored: no Link follows");
  state.keysOk = true;
  assert.deepEqual(await writeGroup(first.due, deps), { stored: true, due: NOTHING_DUE });
  assert.deepEqual(log.slice(2), ["keys k2"]);
});

test("F1: both writes refused leave both due, and a group let go during a refused key write gets no record", async () => {
  const both = rig("store");
  Object.assign(both.state, { keys: "k1", files: "f1", keysOk: false, filesOk: false });
  assert.deepEqual(await writeGroup(NOTHING_DUE, both.deps), { stored: false, due: { keys: "k1", files: "f1" } });
  const gone = rig("store");
  Object.assign(gone.state, { keys: "k1", files: "f1", keysOk: false, held: false });
  await writeGroup(NOTHING_DUE, gone.deps);
  assert.deepEqual(gone.log, ["keys k1 refused"]);
});

test("F1: a refused group is built again from its files unless the files are still due", () => {
  assert.equal(mayRevive(NOTHING_DUE), true);
  assert.equal(mayRevive({ keys: "k2", files: "" }), true, "the stored keyring wraps every key for this device");
  assert.equal(mayRevive({ keys: "", files: "f1" }), false, "the stored files are older than the group");
  assert.equal(mayRevive({ keys: "k2", files: "f1" }), false);
});
