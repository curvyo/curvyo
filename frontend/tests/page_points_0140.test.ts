import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

// `specs/0140-laser-positioning` slice 1: the Page points block and the crosses. The decoder is
// loaded through vite as the other output tests do; the components are checked in their source,
// as `points_3q0n_s4c.test.ts` does, because no window renders them here.

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});
after(async () => {
  await server.close();
});

const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

const base = () => {
  const file = new URL("../../curvyo-editor-wasm/tests/fixtures/output_view/empty.json", import.meta.url);
  return (JSON.parse(readFileSync(file, "utf8")) as { output: Record<string, unknown> }).output;
};

test("C9: the output group decodes the page's points with the eye and the fixed user origin row", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const decode = view.decodeOutputGroup as (value: unknown) => { pagePoints: unknown } | null;
  assert.deepEqual(decode(base())?.pagePoints, { points: [], full: false, userOrigin: null });
  const filled = decode({
    ...base(),
    pagePoints: { points: [{ name: "Corner jig", x: 12.5, y: 30, shown: true }], full: false, userOrigin: [120, 85.5] },
  });
  assert.deepEqual(filled?.pagePoints, {
    points: [{ name: "Corner jig", x: 12.5, y: 30, shown: true }],
    full: false,
    userOrigin: [120, 85.5],
  });
  assert.equal(decode({ ...base(), pagePoints: undefined })?.pagePoints, null, "a family page has none");
  assert.equal(decode({ ...base(), pagePoints: { points: [{ name: 3 }], full: false } }), null, "a broken block shows nothing");
});

test("C13: the crosses decode, a broken text is no marks", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const decode = view.decodePointMarks as (text: string) => unknown[];
  assert.deepEqual(decode('[{"at":[10.5,20],"name":"Zero"}]'), [{ at: [10.5, 20], name: "Zero" }]);
  assert.deepEqual(decode("[]"), []);
  assert.deepEqual(decode("not json"), []);
  assert.deepEqual(decode('[{"at":[1],"name":"x"}]'), []);
});

test("C10: Store position is absent without a paired machine and carries the causes of Set origin here", () => {
  const output = source("components/panel/OutputGroup.tsx");
  assert.match(output, /present: usable && send !== null && entry\.link === "paired"/);
  assert.match(output, /cause: setOriginCause\(entry\)/);
  const block = source("components/panel/PagePointsBlock.tsx");
  assert.match(block, /head\.present \? \(\s*<Cell label="Store position"/);
  assert.match(block, /100 points at most/);
  assert.match(block, /pointStoredWords/);
});

test("LP14: each row has the eye, Set here and the armed trash; rename is F2 or a double click", () => {
  const block = source("components/panel/PagePointsBlock.tsx");
  assert.match(block, /<EyeCell name=\{point\.name\}/);
  assert.match(block, /Set \$\{point\.name\} here/);
  assert.match(block, /Press again to delete \$\{point\.name\}/);
  assert.match(block, /event\.key === "F2"/);
  assert.match(block, /onDoubleClick/);
  assert.match(source("components/machinePane/PointRow.tsx"), /aria-pressed": String\(props\.shown\)/);
});

test("LP11, LP13: the Jog tab's list is Profile points with the eye and its own Store position", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /Profile points \{"·"\} machine coordinates/);
  assert.match(section, /label="Store position"/);
  assert.match(section, /eye=\{<EyeCell/);
});

test("C13: the crosses are on the canvas beside the user origin's, view only", () => {
  assert.match(source("components/PageFrames.tsx"), /<PagePointMarks getSession=\{getSession\} \/>/);
  const marks = source("components/PagePointMarks.tsx");
  assert.match(marks, /aria-hidden/);
  assert.match(marks, /pointer-events-none/);
});
