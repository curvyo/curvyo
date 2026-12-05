// `specs/0160-embroidery` slice 16: Install all (criterion 185) and the specimen loader (183).

import assert from "node:assert/strict";
import { test } from "node:test";

import { failureLine, runInstallAll, type InstallItem } from "../src/lib/installAll.ts";
import { specimenLoader, type Specimen } from "../src/lib/specimenLoader.ts";

const fonts: InstallItem[] = [
  { path: "fonts/a", name: "Abril" },
  { path: "fonts/b", name: "Bodoni" },
  { path: "fonts/c", name: "Cursive" },
];

test("185: one wrong hash is skipped and listed, the others install", async () => {
  const seen: string[] = [];
  const result = await runInstallAll(
    fonts,
    async (f) => (f.path === "fonts/b" ? "failed" : "installed"),
    () => false,
    (done, total) => seen.push(`${done}/${total}`),
  );
  assert.equal(result.installed, 2);
  assert.deepEqual(result.failed.map((f) => f.name), ["Bodoni"]);
  assert.equal(failureLine(result.failed), "1 not installed: Bodoni");
  assert.deepEqual(seen, ["0/3", "1/3", "2/3", "3/3"]);
});

test("185: Cancel after the first leaves the first installed and does not start the rest", async () => {
  let cancel = false;
  const started: string[] = [];
  const result = await runInstallAll(
    fonts,
    async (f) => {
      started.push(f.path);
      cancel = true;
      return "installed";
    },
    () => cancel,
    () => undefined,
  );
  assert.deepEqual(started, ["fonts/a"]);
  assert.equal(result.installed, 1);
  assert.equal(result.cancelled, true);
  assert.equal(failureLine(result.failed), "");
});

test("185: a font installed by hand meanwhile is skipped, a throw is a failure", async () => {
  const result = await runInstallAll(
    fonts,
    async (f) => {
      if (f.path === "fonts/c") {
        throw new Error("offline");
      }
      return f.path === "fonts/a" ? "skipped" : "installed";
    },
    () => false,
    () => undefined,
  );
  assert.equal(result.installed, 1);
  assert.deepEqual(result.failed.map((f) => f.name), ["Cursive"]);
});

const plain: Specimen = { viewBox: [0, 0, 10, 10], paths: ["M0 0"] };

test("183: a failed specimen is not kept; the next ask fetches again", async () => {
  let calls = 0;
  const load = specimenLoader(
    async () => {
      calls += 1;
      if (calls === 1) {
        throw new Error("busy");
      }
      return new Uint8Array([1]);
    },
    () => plain,
  );
  assert.equal(await load("k", "fonts/a"), null);
  assert.deepEqual(await load("k", "fonts/a"), plain);
  assert.deepEqual(await load("k", "fonts/a"), plain);
  assert.equal(calls, 2, "a success is held");
});

test("183: an empty answer is no specimen, and no more than six are asked at once", async () => {
  let running = 0;
  let peak = 0;
  const load = specimenLoader(
    async (_k, path) => {
      running += 1;
      peak = Math.max(peak, running);
      await new Promise((go) => setTimeout(go, 5));
      running -= 1;
      return path === "fonts/none" ? new Uint8Array() : new Uint8Array([1]);
    },
    () => plain,
  );
  const all = await Promise.all([...Array.from({ length: 20 }, (_, n) => load("k", `fonts/${n}`)), load("k", "fonts/none")]);
  assert.equal(all.filter((s) => s === null).length, 1);
  assert.ok(peak <= 6, `peak ${peak}`);
});
