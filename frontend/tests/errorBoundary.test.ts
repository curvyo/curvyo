// The error boundary and its two fallbacks, and the pad's cell size. A child that throws while
// rendering is NOT tested: the server renderer does not run `getDerivedStateFromError`, and there
// is no DOM test setup, so the catch itself is covered by hand only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;
let mod: Record<string, any>;

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  mod = await server.ssrLoadModule("/src/components/ui/ErrorBoundary.tsx");
});

after(async () => {
  await server.close();
});

async function html(element: unknown): Promise<string> {
  const dom = await import("react-dom/server");
  return dom.renderToString(element as never);
}

test("ErrorBoundary: healthy children are drawn; a thrown error becomes the failed state", async () => {
  const { createElement } = await import("react");
  const out = await html(createElement(mod.ErrorBoundary, { where: "x", fallback: () => "failed" }, createElement("b", null, "child")));
  assert.match(out, /<b>child<\/b>/);
  assert.deepEqual(mod.ErrorBoundary.getDerivedStateFromError(new Error("boom")).failed, true);
});

test("errorMessage: the message of an Error, the text of anything else", () => {
  assert.equal(mod.errorMessage(new Error("Too many re-renders")), "Too many re-renders");
  assert.equal(mod.errorMessage("plain"), "plain");
  assert.equal(mod.errorMessage(new Error("")), "Error");
});

test("PaneFailure: the line, the message and one Try again", async () => {
  const { createElement } = await import("react");
  const out = await html(createElement(mod.PaneFailure, { error: new Error("Too many re-renders"), onRetry: () => undefined }));
  assert.match(out, /This panel stopped working\./);
  assert.match(out, /Too many re-renders/);
  assert.equal(out.match(/<button/g)?.length, 1);
  assert.match(out, /Try again/);
});

test("RootFailure: the line, the message and Reload, with no class of the app", async () => {
  const { createElement } = await import("react");
  const out = await html(createElement(mod.RootFailure, { error: new Error("boom") }));
  assert.match(out, /Curvyo stopped working\./);
  assert.match(out, /boom/);
  assert.match(out, />Reload<\/button>/);
  assert.doesNotMatch(out, /class=/);
});

test("the Machine pane and the app root mount a boundary", () => {
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), "utf8");
  assert.match(src("components/machinePane/MachinePane.tsx"), /<ErrorBoundary\s+key=\{`\$\{row\.id\}-\$\{shown\}`\}/);
  assert.match(src("main.tsx"), /<ErrorBoundary where="Curvyo"/);
});

test("the jog pad's cells are 40 px with 20 px glyphs", () => {
  const src = (f: string) => readFileSync(new URL(`../src/components/machinePane/${f}`, import.meta.url), "utf8");
  assert.match(src("JogPad.tsx"), /grid-cols-\[repeat\(3,40px\)\] grid-rows-\[repeat\(3,40px\)\]/);
  assert.match(src("PadCells.tsx"), /PAD_BUTTON = `\$\{ICON_BUTTON\} size-10!/);
  assert.match(src("PadCells.tsx"), /RAIL_GLYPH/);
});
