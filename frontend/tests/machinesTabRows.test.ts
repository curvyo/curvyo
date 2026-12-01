// The Machines tab's rows (customer 2026-11-29): every row is unfolded, the trash is the house
// Inline delete confirm (`specs/0081`), and every row has Add page. The tab renders on the server
// through the vite harness of `librarySyncRows.test.ts`.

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

async function renderTab(): Promise<string> {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MachinesTab.tsx");
  const row = (id: string, name: string, builtin: boolean) => ({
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
      { family: "plotter", process: "curvyo.cutter", word: "Plotter", active: true, notices: [], rows: [row("p0", "Cricut", true), row("p1", "Garage", false)] },
    ],
    follow: null,
  };
  const props = { workbenches: { machines: { view, sizeApi: () => ({}) }, addPage: noop }, onReturnFocus: noop };
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded.MachinesTab as never, props as never));
  return dom.renderToString(element as never);
}

test("every machine row shows its body and has no fold", async () => {
  const html = await renderTab();
  assert.equal([...html.matchAll(/data-machine-body/g)].length, 2, "both rows unfolded");
  assert.doesNotMatch(html, /aria-label="Garage, [^"]*"[^>]*aria-expanded/, "the name is no fold button");
});

test("every row has Add page", async () => {
  const html = await renderTab();
  assert.match(html, /aria-label="Add page of Cricut"/);
  assert.match(html, /aria-label="Add page of Garage"/);
});

test("the trash is the house inline delete confirm, not a copy", async () => {
  const html = await renderTab();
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
