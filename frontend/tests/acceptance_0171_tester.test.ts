// Tester's black-box acceptance tests for `specs/0171-machine-list-and-pills` criteria 2, 6, 7 and 8
// (the flat collapsible list, Collapse all, the closed row keeps Delete and Copy), written from the
// specification. The tab renders on the server through the vite harness of `machinesTabRows.test.ts`.
// Criterion 1 (the pick's grouping) is tested in Rust; the open-on-add and the 28 px height need a
// browser and are not covered here.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

import {
  collapseAll,
  MACHINE_ROWS_OPEN_KEY,
  readOpenRows,
  withRow,
  writeOpenRows,
} from "../src/lib/machinesTabMemory.ts";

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

function storage(initial: string | null) {
  const kept = new Map<string, string>(initial === null ? [] : [[MACHINE_ROWS_OPEN_KEY, initial]]);
  return {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  };
}

async function renderTab(open: string | null, rows: Array<[string, string, boolean]>): Promise<string> {
  (globalThis as Record<string, unknown>).window = {
    localStorage: storage(open),
  };
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MachinesTab.tsx");
  const row = (id: string, name: string, builtin: boolean) => ({
    used: false,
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
      {
        family: "cnc",
        process: "curvyo.cnc",
        word: "CNC",
        active: true,
        notices: [],
        rows: rows.map(([id, name, builtin]) => row(id, name, builtin)),
      },
    ],
    follow: null,
  };
  const props = {
    workbenches: { machines: { predefined: () => [], view, sizeApi: () => ({}) }, addPage: noop },
    onReturnFocus: noop,
  };
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded.MachinesTab as never, props as never),
  );
  return dom.renderToString(element as never);
}

const TWO: Array<[string, string, boolean]> = [
  ["g1", "Generic GRBL router", true],
  ["o1", "Garage", false],
];

// ---- criterion 6: one flat list, each machine a collapsible row, closed unless opened -----------

test("c6: a machine never seen is closed: no body, every row header aria-expanded false", async () => {
  const html = await renderTab(null, TWO);
  assert.equal([...html.matchAll(/data-machine-body/g)].length, 0, "no body shown");
  assert.equal([...html.matchAll(/aria-expanded="false" aria-controls="machine-body-/g)].length, 2, "two closed row headers");
  assert.doesNotMatch(html, /aria-expanded="true" aria-controls="machine-body-/);
});

test("c6: an opened machine shows its body and its header is expanded", async () => {
  const html = await renderTab(JSON.stringify(["o1"]), TWO);
  assert.equal([...html.matchAll(/data-machine-body/g)].length, 1, "only the open row has a body");
  assert.match(html, /aria-expanded="true" aria-controls="machine-body-o1"/);
  assert.match(html, /aria-expanded="false" aria-controls="machine-body-g1"/);
});

test("c6: a row header's accessible name carries line 2 (600 x 400 mm, GRBL), open or closed", async () => {
  const closed = await renderTab(null, TWO);
  assert.match(closed, /aria-controls="machine-body-o1" aria-label="Garage, 600 × 400 mm · GRBL/, "closed header name");
  const open = await renderTab(JSON.stringify(["o1"]), TWO);
  assert.match(open, /aria-expanded="true" aria-controls="machine-body-o1" aria-label="Garage, 600 × 400 mm · GRBL/, "open header name");
});

test("c6: the list has no family section headers of its own (one flat list)", async () => {
  const html = await renderTab(null, TWO);
  assert.doesNotMatch(html, /aria-expanded="(true|false)"[^>]*aria-label="(Laser|Plotter|Embroidery|CNC) section/);
});

// ---- criterion 7: Collapse all in the top row, Expand all when all are closed ------------------

test("c7: Collapse all shows with more than one machine, right of Add machine", async () => {
  const html = await renderTab(JSON.stringify(["o1"]), TWO);
  assert.match(html, /aria-label="Collapse all"/);
  assert.ok(html.indexOf("Add machine") < html.indexOf('aria-label="Collapse all"'), "right of Add machine");
});

test("c7: with every row closed the button reads Expand all", async () => {
  const html = await renderTab(null, TWO);
  assert.match(html, /aria-label="Expand all"/);
  assert.doesNotMatch(html, /aria-label="Collapse all"/);
});

test("c7: one machine shows no Collapse all", async () => {
  const html = await renderTab(null, [["o1", "Garage", false]]);
  assert.doesNotMatch(html, /Collapse all|Expand all/);
});

test("c7: Collapse all closes every row, the active page's one too; Expand all opens them all", () => {
  const ids = ["g1", "o1"];
  const closing = collapseAll(ids, new Set(["g1", "o1"]));
  assert.equal(closing.label, "Collapse all");
  assert.deepEqual([...closing.next], [], "one press closes every row");
  const opening = collapseAll(ids, new Set());
  assert.equal(opening.label, "Expand all");
  assert.deepEqual([...opening.next].sort(), ["g1", "o1"]);
});

// ---- criterion 6 persistence: per user, not synced, a row never seen starts closed --------------

test("c6: an open row is kept across reads; a row that is gone is dropped at the next write", () => {
  const kept = storage(null);
  assert.equal(readOpenRows(kept).size, 0, "nothing kept: all closed");
  writeOpenRows(new Set(["o1", "removed"]), ["g1", "o1"], kept);
  assert.deepEqual([...readOpenRows(kept)], ["o1"]);
});

test("c6: withRow opens and closes one row and leaves the set it is given unchanged", () => {
  const open = new Set(["o1"]);
  assert.deepEqual([...withRow(open, "g1", true)].sort(), ["g1", "o1"]);
  assert.deepEqual([...withRow(open, "o1", false)], []);
  assert.deepEqual([...open], ["o1"]);
});

test("c6: unreadable storage reads as every row closed and a failing write does not throw", () => {
  const broken = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(readOpenRows(broken).size, 0);
  assert.doesNotThrow(() => writeOpenRows(new Set(["o1"]), ["o1"], broken));
});

// ---- criterion 2 and 8: every row keeps Delete and Copy, the closed one too --------------------

test("c2: a built-in row has its Delete (inline confirm trash), not only own machines", async () => {
  const html = await renderTab(null, TWO);
  assert.match(html, /data-arm-trash="machine:g1"/, "built-in has Delete");
  assert.match(html, /data-arm-trash="machine:o1"/, "own machine has Delete");
});

test("c8: a closed row keeps Delete and Copy reachable from its header", async () => {
  const html = await renderTab(null, TWO);
  assert.match(html, /aria-label="Duplicate Generic GRBL router"/);
  assert.match(html, /aria-label="Duplicate Garage"/);
  assert.match(html, /data-arm-trash="machine:o1"/);
});

test("c2: an empty list shows Add machine and the plain state, with no Collapse all", async () => {
  const html = await renderTab(null, []);
  assert.match(html, /Add machine/);
  assert.match(html, /No machines\./);
  assert.doesNotMatch(html, /Collapse all|Expand all/);
});
