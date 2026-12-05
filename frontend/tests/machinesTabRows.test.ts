// The Machines tab's rows (`specs/0171`): a row is closed until it is opened, an open one shows its
// body, every row has the house Inline delete confirm (`specs/0081`) and Add page. The tab renders
// on the server through the vite harness of `librarySyncRows.test.ts`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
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

const noop = () => undefined;

async function renderTab(open: string[] = ["p0", "p1"], keep: string[] = ["p0", "p1"], used = ""): Promise<string> {
  (globalThis as Record<string, unknown>).window = {
    localStorage: { getItem: () => JSON.stringify(open), setItem: () => undefined },
  };
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MachinesTab.tsx");
  const row = (id: string, name: string, builtin: boolean) => ({
    used: id === used,
    id,
    name,
    line2: "600 × 400 mm · GRBL",
    builtin,
    fields: [],
    connection: null,
    workAreas: null,
    tools: null,
  });
  const view = {
    sections: [
      { family: "plotter", process: "curvyo.cutter", word: "Plotter", active: true, notices: [], rows: [row("p0", "Cricut", true), row("p1", "Garage", false)].filter((r) => keep.includes(r.id)) },
    ],
    follow: null,
  };
  const props = { workbenches: { machines: { predefined: () => [], view, sizeApi: () => ({}) }, addPage: noop }, onReturnFocus: noop };
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded.MachinesTab as never, props as never));
  return dom.renderToString(element as never);
}

test("a row is closed until opened: its header has the chevron, an open one shows its body", async () => {
  const closed = await renderTab([]);
  assert.equal([...closed.matchAll(/data-machine-body/g)].length, 0, "both rows closed");
  assert.match(closed, /aria-expanded="false"[^>]*aria-label="Garage, [^"]*"/);
  const html = await renderTab(["p1"]);
  assert.equal([...html.matchAll(/data-machine-body/g)].length, 1, "only the open row shows its body");
  assert.match(html, /aria-expanded="true"/);
  // The name is no fold button: a single press does not toggle (UX MP6).
  assert.doesNotMatch(html, /aria-label="Garage, [^"]*"[^>]*aria-expanded/);
});

test("with more than one machine Collapse all is in the top row, Expand all once every row is closed", async () => {
  assert.match(await renderTab(["p0"]), /aria-label="Collapse all"/);
  assert.match(await renderTab([]), /aria-label="Expand all"/);
});

test("every row has Add page", async () => {
  const html = await renderTab();
  assert.match(html, /aria-label="Add page of Cricut"/);
  assert.match(html, /aria-label="Add page of Garage"/);
});

test("the trash is the house inline delete confirm, on every row, not a copy", async () => {
  const html = await renderTab([]);
  assert.match(html, /data-arm-trash="machine:p0"/, "a built-in has it too");
  assert.match(html, /data-arm-trash="machine:p1"/);
  assert.match(html, /data-arm-zone="machine:p1"/);
  const source = readFileSync(new URL("../src/components/workbench/MachinesTab.tsx", import.meta.url), "utf8");
  assert.match(source, /useDeleteArm\(\)/);
  assert.match(source, /bg-\[var\(--destructive-soft\)\]/);
  assert.match(source, /bg-\[var\(--destructive\)\] text-white/);
  for (const file of ["MachinesTab.tsx", "MachineBody.tsx"]) {
    const text = readFileSync(new URL(`../src/components/workbench/${file}`, import.meta.url), "utf8");
    assert.doesNotMatch(text, /setArmed|color-mix\(in srgb, var\(--destructive\)/, `${file}: no own arm state or look`);
  }
});

test("an empty list shows Add machine and the plain state, no Collapse all", async () => {
  const html = await renderTab([], []);
  assert.match(html, /Add machine/);
  assert.match(html, /No machines\./);
  assert.doesNotMatch(html, /Collapse all|Expand all/);
});

test("one machine has no Collapse all; the page-use dot is on the machine the page uses only", async () => {
  assert.doesNotMatch(await renderTab([], ["p1"]), /Collapse all|Expand all/);
  const html = await renderTab([], ["p0", "p1"], "p1");
  assert.equal([...html.matchAll(/size-1\.5 shrink-0 rounded-full/g)].length, 1);
  assert.match(html, /aria-label="Garage, [^"]*used by this page"/);
});
