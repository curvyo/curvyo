// `specs/3q0n-machine-setup-and-jog` slice 15 in the front end (S15-C13): the Height field of a
// CNC page's fixture row (its default, its Use button, Not set, locked), the decoded Raise over
// fixtures switch and You rows, and the Play bar's tail. The pieces render to static markup; the
// check and the file are tested in Rust.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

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

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

const FIELD = "/src/components/workbench/FixtureHeightField.tsx";
const api = new Proxy({}, { get: () => () => false });

function row(height: unknown) {
  return { id: "1@1", name: "Clamp 1", kind: "clamp", height };
}

test("s15_c01 a typed height shows its value and the word above stock", async () => {
  const html = await render(FIELD, "FixtureHeightField", { row: row({ mm: 12.5, origin: "typed" }), api, locked: false });
  assert.match(html, /aria-label="Height above the stock&#x27;s top, millimetres"/);
  assert.match(html, /value="12.5"/);
  assert.match(html, /above stock/);
  assert.doesNotMatch(html, /Use 12.5 mm as the height/);
});

test("s15_c02 a default shows the word default and the Use button, and counts as not the maker's own", async () => {
  const html = await render(FIELD, "FixtureHeightField", { row: row({ mm: 20, origin: "default" }), api, locked: false });
  assert.match(html, /value="20"/);
  assert.match(html, /default/);
  assert.match(html, /aria-label="Use 20 mm as the height"/);
  assert.match(html, /field-derived-fg/);
});

test("s15_c02 a fixture with no height shows Not set and no Use button", async () => {
  const html = await render(FIELD, "FixtureHeightField", { row: row({ mm: null, origin: "none" }), api, locked: false });
  assert.match(html, /placeholder="Not set"/);
  assert.doesNotMatch(html, /Use .* as the height/);
});

test("s15_c01 a locked fixture shows the value as text, no field", async () => {
  const html = await render(FIELD, "FixtureHeightField", { row: row({ mm: 20, origin: "default" }), api, locked: true });
  assert.doesNotMatch(html, /<input/);
  assert.match(html, /20 mm/);
});

test("s15_c01 a laser page's row has no height field", async () => {
  const html = await render(FIELD, "FixtureHeightField", { row: row(null), api, locked: false });
  assert.equal(html, "");
});

test("s15_c07 s15_c06 the output group decodes the switch and the You rows", async () => {
  const { readFileSync, readdirSync } = await import("node:fs");
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const decode = view.decodeOutputGroup as (value: unknown) => { raiseOver: boolean | null; youRows: string[] } | null;
  const dir = new URL("../../curvyo-editor-wasm/tests/fixtures/output_view/", import.meta.url);
  const name = readdirSync(dir).find((file) => file.endsWith(".json"));
  assert.ok(name);
  const base = (JSON.parse(readFileSync(new URL(name, dir), "utf8")) as { output: Record<string, unknown> }).output;
  const withRows = decode({ ...base, raiseOver: true, youRows: ["The toolpath enters Clamp 3."] });
  assert.equal(withRows?.raiseOver, true);
  assert.deepEqual(withRows?.youRows, ["The toolpath enters Clamp 3."]);
  const without = decode(base);
  assert.equal(without?.raiseOver, null);
  assert.deepEqual(without?.youRows, []);
});
