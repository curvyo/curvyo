// Independent acceptance tests of `specs/0160-embroidery` criteria 183 to 186 (slice 16: the
// catalogue specimen and "No preview", Install all, its run rules). Written from the specification
// before the implementation was read; the source-text checks are the convention of this folder
// (no DOM here), so the rendered pixel tests of criterion 183 are not covered (see the report).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { failureLine, runInstallAll, type InstallItem, type InstallOutcome } from "../src/lib/installAll.ts";

const SRC = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

const three: InstallItem[] = [
  { path: "abril", name: "Abril" },
  { path: "bodoni", name: "Bodoni" },
  { path: "cursive", name: "Cursive" },
];

// --- 183: the specimen on the catalogue tiles, and "No preview" -------------------------------

test("183: a failed specimen shows the font's name and the quiet line 'No preview'", () => {
  const source = SRC("components/libraryBrowser/FontSpecimen.tsx");
  assert.match(source, /No preview/);
});

test("183: the 'No preview' line is not hidden on a small tile (a missing preview is never an empty box)", () => {
  const source = SRC("components/libraryBrowser/FontSpecimen.tsx");
  // Criterion 183 names no size gate; the current `height >= 96` gate hides the line on smaller tiles.
  assert.doesNotMatch(source, /height\s*>=\s*96\s*\?/);
});

test("183: every Online catalogue row draws the specimen (the rows call the specimen loader)", () => {
  const source = SRC("components/panel/OnlineRows.tsx");
  assert.match(source, /FontSpecimen|fontSpecimen|specimen/i);
});

// --- 184: the stitch preview PNG in the font's place -------------------------------------------

test("184: the font's place shows the stitch preview PNG (stitch_preview picture) before its facts", () => {
  const source = SRC("components/libraryBrowser/FontPlace.tsx");
  assert.match(source, /stitch_preview/);
  assert.match(source, /StitchPreview/);
});

test("184: the detail box shows the specimen, not the stitch preview", () => {
  const source = SRC("components/libraryBrowser/ItemPreview.tsx");
  assert.doesNotMatch(source, /stitch_preview/);
});

// --- 185: Install all -------------------------------------------------------------------------

test("185: three fonts, one with a wrong hash: Install all installs two and lists one", async () => {
  const outcomes: InstallOutcome[] = ["installed", "failed", "installed"];
  const result = await runInstallAll(
    three,
    async (item) => outcomes[three.indexOf(item)],
    () => false,
    () => undefined,
  );
  assert.equal(result.installed, 2);
  assert.deepEqual(result.failed.map((f) => f.name), ["Bodoni"]);
  assert.equal(result.cancelled, false);
  assert.equal(failureLine(result.failed), "1 not installed: Bodoni");
});

test("185: the end line names every failed font, comma-separated", () => {
  assert.equal(failureLine(three), "3 not installed: Abril, Bodoni, Cursive");
  assert.equal(failureLine([]), "");
});

test("185: Cancel after the first font leaves the first installed and the rest not fetched", async () => {
  const calls: string[] = [];
  let done = 0;
  const result = await runInstallAll(
    three,
    async (item) => {
      calls.push(item.name);
      return "installed";
    },
    () => done >= 1,
    (n) => {
      done = n;
    },
  );
  assert.deepEqual(calls, ["Abril"]);
  assert.equal(result.installed, 1);
  assert.equal(result.cancelled, true);
  assert.deepEqual(result.failed, []);
});

test("185: a font that throws is a failure and the run goes on", async () => {
  const result = await runInstallAll(
    three,
    async (item) => {
      if (item.name === "Abril") throw new Error("offline");
      return "installed";
    },
    () => false,
    () => undefined,
  );
  assert.equal(result.installed, 2);
  assert.deepEqual(result.failed.map((f) => f.name), ["Abril"]);
});

test("185: progress counts 0 of 3 up to 3 of 3, one step per font", async () => {
  const seen: Array<[number, number]> = [];
  await runInstallAll(
    three,
    async () => "installed",
    () => false,
    (done, total) => seen.push([done, total]),
  );
  assert.deepEqual(seen, [
    [0, 3],
    [1, 3],
    [2, 3],
    [3, 3],
  ]);
});

test("185: a font already installed by hand is skipped and not counted or listed", async () => {
  const result = await runInstallAll(three, async () => "skipped", () => false, () => undefined);
  assert.equal(result.installed, 0);
  assert.deepEqual(result.failed, []);
});

test("185: the Online row offers 'Install all' with its tooltip count and size and a Cancel", () => {
  const source = SRC("components/panel/OnlineRows.tsx");
  assert.match(source, /Install all/);
  assert.match(source, /Cancel install all/);
  assert.match(source, /Installing \$\{/);
});

// --- 186: Install all never blocks the UI -----------------------------------------------------

test("186: fonts install one after another, never two in flight", async () => {
  let inFlight = 0;
  let peak = 0;
  await runInstallAll(
    three,
    async () => {
      inFlight += 1;
      peak = Math.max(peak, inFlight);
      await new Promise((resolve) => setTimeout(resolve, 5));
      inFlight -= 1;
      return "installed";
    },
    () => false,
    () => undefined,
  );
  assert.equal(peak, 1);
});

test("186: the run is asynchronous (returns a promise, the caller is not blocked)", () => {
  const pending = runInstallAll(three, async () => "installed", () => false, () => undefined);
  assert.ok(pending instanceof Promise);
  return pending;
});
