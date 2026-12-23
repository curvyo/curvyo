// Tester's cases for `specs/cac8` slice 3 in the front end (criteria 17, 32, 33; UX notes section 10):
// the pick's pure helpers in lib/machinePick.ts, the one component MachinePick rendered on the server
// (aria-disabled for the unavailable rows, the release line, the search field), the exact texts of
// UX 10.10 found in the source, and that the Machines tab and the Add page group both render it.
// Written from the specification and the UX notes before the component's tests were read.

import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { after, before, test } from "node:test";

import {
  decodeChoice,
  decodeListing,
  defaultChoice,
  filterRows,
  pickable,
  type PickListing,
  type PickRow,
  releaseLine,
  variantsText,
} from "../src/lib/machinePick.ts";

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

const SRC = path.resolve(import.meta.dirname, "..", "src");
function readdirRecursive(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = path.join(dir, n);
    return statSync(p).isDirectory() ? readdirRecursive(p) : [p];
  });
}

const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

function row(over: Partial<PickRow> & { id: string; state: PickRow["state"] }): PickRow {
  return {
    name: over.id,
    vendor: "Acme",
    line2: "400 × 400 mm · GRBL",
    axes: [],
    ...over,
  } as PickRow;
}

const LISTING: PickListing = {
  release: { tag: "main", commit: "71ac7d9" },
  rows: [
    row({ id: "acme-diode-20", name: "Acme Diode 20", vendor: "Acme", state: "pickable" }),
    row({ id: "acme-mega-x", name: "Acme Mega X", vendor: "Acme", state: "pickable" as const, axes: [
      { name: "module", label: "Laser module", choices: [{ id: "10w", name: "10 W diode" }, { id: "20w", name: "20 W diode" }] },
      { name: "extension", label: "Extension", choices: [{ id: "none", name: "None" }] },
    ] }),
    row({ id: "ruida-x", name: "Ruida Thing", vendor: "Ruida", state: "unsupported", line2: "Not supported yet (ruida)" }),
    row({ id: "acme-placeholder", name: "Acme Future", vendor: "Acme", state: "placeholder", line2: "Known, not yet described" }),
    row({ id: "broken", name: "Broken Entry", vendor: "Acme", state: "unreadable", line2: "Cannot be read: machine.work_area" }),
  ],
};

// ---- Criterion 17 and the UX rules: pure helpers ----

test("c17 only a pickable row can be picked", () => {
  assert.equal(pickable(row({ id: "a", state: "pickable" })), true);
  for (const state of ["unsupported", "placeholder", "unreadable"] as const) {
    assert.equal(pickable(row({ id: "a", state })), false, `${state} is not pickable`);
  }
});

test("c17 the release line reads 'Machine database <tag> · <sha7>' as UX 10.2", () => {
  assert.equal(releaseLine(LISTING), "Machine database main · 71ac7d9");
  assert.equal(
    releaseLine({ release: { tag: "v1", commit: "abcdef0" }, rows: [] }),
    "Machine database v1 · abcdef0",
  );
});

test("c17 the search matches name or vendor, case-insensitive; blank matches all", () => {
  assert.equal(filterRows(LISTING.rows, "").length, LISTING.rows.length);
  assert.equal(filterRows(LISTING.rows, "   ").length, LISTING.rows.length);
  assert.deepEqual(filterRows(LISTING.rows, "MEGA").map((r) => r.id), ["acme-mega-x"]);
  assert.deepEqual(
    filterRows(LISTING.rows, "ruida").map((r) => r.id),
    ["ruida-x"],
    "the vendor counts too",
  );
});

test("c17 a search that matches nothing matches no row (the empty line of UX 10.8)", () => {
  assert.deepEqual(filterRows(LISTING.rows, "acme 50"), []);
});

test("c32 the preselected choice is the first choice of every axis", () => {
  assert.deepEqual(defaultChoice(LISTING.rows[1]), ["10w", "none"]);
  assert.deepEqual(defaultChoice(LISTING.rows[0]), [], "no axes, no choice");
});

test("c32 the choice is sent as comma-separated variant ids", () => {
  assert.equal(variantsText(["10w", "none"]), "10w,none");
  assert.equal(variantsText([]), "");
});

test("decodeListing reads the session's JSON and gives an empty listing for other text", () => {
  const parsed = decodeListing(JSON.stringify(LISTING));
  assert.equal(parsed.rows.length, LISTING.rows.length);
  assert.equal(parsed.release.commit, "71ac7d9");
  const empty = decodeListing("not json");
  assert.equal(empty.rows.length, 0);
});

test("decodeChoice gives the second line, or the reason, and an error text for anything else", () => {
  assert.deepEqual(decodeChoice('{"line2":"400 × 400 mm · GRBL"}'), { line2: "400 × 400 mm · GRBL" });
  assert.deepEqual(decodeChoice('{"error":"No work area for this choice."}'), {
    error: "No work area for this choice.",
  });
  assert.ok("error" in decodeChoice("garbage"));
});

// ---- Criterion 17 and 33: the one component, rendered on the server ----

test("c17 MachinePick lists every row, unavailable ones with aria-disabled and their reason", async () => {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const mod = await server.ssrLoadModule("/src/components/workbench/MachinePick.tsx");
  const MachinePick = mod.MachinePick as (p: Record<string, unknown>) => unknown;
  const html = dom.renderToStaticMarkup(
    react.createElement(MachinePick, {
      label: "Machines to add",
      listing: LISTING,
      choiceLine: () => '{"line2":""}',
      onPick: () => {},
      onCancel: () => {},
    }),
  );
  assert.ok(html.includes("Acme Diode 20"), "a row of the release is listed");
  assert.ok(html.includes("Known, not yet described"), "a placeholder says why");
  assert.ok(html.includes("Not supported yet (ruida)"), "an unsupported entry says why");
  assert.ok(html.includes("Cannot be read: machine.work_area"), "an unreadable entry says why");
  assert.ok(html.includes("Machine database main · 71ac7d9"), "the release line");
  // The unavailable rows are aria-disabled, the pickable one is not.
  const disabledCount = (html.match(/aria-disabled="true"/g) ?? []).length;
  assert.ok(disabledCount >= 3, `placeholder, unsupported and unreadable are aria-disabled, got ${disabledCount}`);
});

test("c17 an empty listing renders without a row and without an error", async () => {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const mod = await server.ssrLoadModule("/src/components/workbench/MachinePick.tsx");
  const MachinePick = mod.MachinePick as (p: Record<string, unknown>) => unknown;
  const html = dom.renderToStaticMarkup(
    react.createElement(MachinePick, {
      label: "Machines to add",
      listing: { release: { tag: "main", commit: "71ac7d9" }, rows: [] },
      choiceLine: () => "{}",
      onPick: () => {},
      onCancel: () => {},
    }),
  );
  assert.ok(html.length > 0);
  assert.ok(!html.includes("aria-disabled=\"true\""));
});

// ---- Criterion 33: one component in both places; the texts of UX 10.10 ----

test("c33 the Machines tab and the Add page group both render the one MachinePick", () => {
  assert.match(source("components/workbench/MachinesTab.tsx"), /MachinePick/);
  assert.match(source("components/panel/AddPageGroup.tsx"), /MachinePick/);
  assert.match(source("components/workbench/MachinePick.tsx"), /export function MachinePick/);
});

test("c33 there is no second pick list component for the database", () => {
  const files = ["components/workbench/MachinesTab.tsx", "components/panel/AddPageGroup.tsx"];
  for (const f of files) {
    assert.doesNotMatch(source(f), /function\s+\w*DatabasePick\w*\(/, `${f} has no second pick`);
  }
});

test("UX 10.10 exact texts of the front end are in the front end source", () => {
  const all = [
    "components/workbench/MachinePick.tsx",
    "lib/machinePick.ts",
    "components/workbench/MachinesTab.tsx",
    "components/panel/AddPageGroup.tsx",
  ]
    .map(source)
    .join("\n");
  for (const text of [
    "Add machine",
    "Search machines",
    "Clear search",
    "Machines to add",
    "Machine database",
    "Built in",
    "No machine matches",
    "Cancel",
    "Add",
  ]) {
    assert.ok(all.includes(text), `"${text}" is in the front end source`);
  }
});

test("UX 10.10 texts that the session produces are in the editor's pick source", () => {
  const dir = path.resolve(SRC, "..", "..", "curvyo-editor-wasm", "src", "session", "machines");
  const rust = readdirRecursive(dir)
    .filter((f) => f.endsWith(".rs"))
    .map((f) => readFileSync(f, "utf8"))
    .join("\n");
  for (const text of [
    "Known, not yet described",
    "No work area for this choice.",
    "Not supported yet (",
    "Cannot be read: ",
    "Default numbers",
  ]) {
    assert.ok(rust.includes(text), `"${text}" is in the session source`);
  }
});

test("the pick never sends a machine command from the component", () => {
  const src = source("components/workbench/MachinePick.tsx");
  assert.doesNotMatch(src, /connector|curvyo-connector|send\(|fetch\(/i, "no I/O in the pick");
});

test("the pick has no toast, no dialog and no success notice", () => {
  const src = source("components/workbench/MachinePick.tsx");
  assert.doesNotMatch(src, /toast|<Dialog|role="dialog"/i);
});
