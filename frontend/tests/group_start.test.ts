// The start of a device group waits for the wasm module and ends in an answer on every path.
import assert from "node:assert/strict";
import { test } from "node:test";

import { startGroup, type GroupStartDeps } from "../src/lib/groupStart.ts";

function deps(over: Partial<GroupStartDeps<string, string, string>>, log: string[]) {
  let ready = false;
  const base: GroupStartDeps<string, string, string> = {
    wasmReady: () =>
      new Promise((resolve) =>
        setTimeout(() => {
          ready = true;
          log.push("ready");
          resolve();
        }, 5),
      ),
    readSaved: async () => "saved",
    keys: async () => "keys",
    resume: () => {
      log.push(ready ? "resume-after-ready" : "resume-too-early");
      return "group";
    },
    cancelled: () => false,
  };
  return { ...base, ...over };
}

test("the resume runs after the wasm module is ready, not when the store answers", async () => {
  const log: string[] = [];
  const result = await startGroup(deps({}, log));
  assert.deepEqual(result, { kind: "group", group: "group" });
  assert.deepEqual(log, ["ready", "resume-after-ready"]);
});

test("a resume that throws is no group", async () => {
  const log: string[] = [];
  const result = await startGroup(
    deps(
      {
        resume: () => {
          throw new Error("wasm not initialised");
        },
      },
      log,
    ),
  );
  assert.deepEqual(result, { kind: "none" });
});

test("a resume that gives nothing, no saved group and no keys are no group", async () => {
  const log: string[] = [];
  assert.deepEqual(await startGroup(deps({ resume: () => null }, log)), { kind: "none" });
  assert.deepEqual(await startGroup(deps({ readSaved: async () => null }, log)), { kind: "none" });
  assert.deepEqual(await startGroup(deps({ keys: async () => null }, log)), { kind: "none" });
  assert.deepEqual(await startGroup(deps({ readSaved: async () => Promise.reject(new Error("x")) }, log)), {
    kind: "none",
  });
});

test("a page that moved on resumes nothing", async () => {
  const log: string[] = [];
  let calls = 0;
  const result = await startGroup(deps({ cancelled: () => ++calls > 2 }, log));
  assert.deepEqual(result, { kind: "cancelled" });
  assert.ok(!log.some((l) => l.startsWith("resume")));
});
