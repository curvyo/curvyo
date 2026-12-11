// `specs/0161-cnc-output` slice 15 in the front end (criteria 151, 153, 158, UX 30): a one-pass
// Pocket keeps its row and gains + Pass; two or more passes show only Depth, Direction and the
// pass list, each pass row with its name, detail and armed trash, the last pass open; an Edge
// radius pass shows the read-only radius line and no Radius or Steps field. The pieces render to
// static markup; the session side is tested in Rust.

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

const noop = () => undefined;

async function row(fields: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/panel/FamilyBody.tsx");
  const props = {
    row: { id: { peer: "1", counter: 2 }, name: "Pocket 1", thread: null },
    rowKey: "r1",
    onHeight: noop,
    body: {
      family: "cnc",
      kind: "pocket",
      fields: { depth_mm: 10, tool: "f", direction: "conventional", clearing: "rings", offset_mm: 0, leave_mm: 0, feed_mm_min: 800, plunge_mm_min: 300, ...fields },
      tools: [{ id: "f", name: "Flat 3.175 mm", line2: "" }],
    },
    onEdit: () => "",
    onReturnToRow: noop,
  };
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded.FamilyBodyView as never, props));
  return dom.renderToString(element as never);
}

const pass = (index: number, name: string, over: Record<string, unknown> = {}) => ({
  index,
  name,
  kind: "clear",
  tool: "f",
  toolKind: "flat",
  detail: "Flat 3.175 mm",
  edgeLine: null,
  edgeDepth: null,
  depthOwn: index > 0,
  maxDepth: 10,
  numbers: { depth_mm: 10, clearing: "rings", offset_mm: 0, leave_mm: 0, step_down_mm: 1, feed_mm_min: 800, plunge_mm_min: 300 },
  tools: [{ id: "f", name: "Flat 3.175 mm", line2: "" }],
  ...over,
});

test("c151 a one-pass Pocket keeps its row and gains + Pass", async () => {
  const html = await row({ passList: [pass(0, "Rough")] });
  assert.match(html, /Clearing/);
  assert.match(html, />Pass</);
  assert.doesNotMatch(html, /aria-label="Passes"/);
});

test("c151 c153 c158 three passes: the list with names, details and trash, the Edge radius pass read-only", async () => {
  const edge = pass(2, "Edge", {
    kind: "edge",
    tool: "b",
    toolKind: "ball",
    detail: "Ball 6 mm · R 3 mm",
    edgeLine: "Edge radius R 3 mm, from the tool",
    edgeDepth: "Depth 3 mm, from the tool",
    depthOwn: false,
    tools: [{ id: "b", name: "Ball 6 mm", line2: "R 3" }],
  });
  const html = await row({ passList: [pass(0, "Rough", { detail: "Flat 3.175 mm · −0.5 mm" }), pass(1, "Floor"), edge] });
  assert.match(html, /aria-label="Passes"/);
  for (const name of ["Rough", "Floor", "Edge"]) assert.match(html, new RegExp(`aria-label="Delete pass ${name}"`));
  assert.match(html, /Flat 3\.175 mm · −0\.5 mm/);
  assert.match(html, /Ball 6 mm · R 3 mm/);
  // The last pass is open: its kind strip and the radius line from the tool, no Radius or Steps field.
  assert.match(html, /Edge radius R 3 mm, from the tool/);
  assert.match(html, /Depth 3 mm, from the tool/);
  assert.doesNotMatch(html, /Radius, mm|Steps/);
  // The operation keeps Depth and Direction; its own Tool pick and Clearing move into the passes.
  assert.match(html, /Conventional/);
  assert.doesNotMatch(html, /Clearing/, "only the open Edge radius pass's fields show");
});
