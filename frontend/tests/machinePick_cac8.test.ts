// `specs/cac8` slice 3 on the frontend: the machine database pick (UX notes section 10).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  decodeChoice,
  decodeListing,
  defaultChoice,
  buildItems,
  filterRows,
  noMatchText,
  pickable,
  releaseLine,
  variantsText,
} from "../src/lib/machinePick.ts";

const LISTING = JSON.stringify({
  release: { tag: "main", commit: "71ac7d9" },
  rows: [
    { id: "a", name: "Atomstack A5 Pro", vendor: "Atomstack", line2: "410 × 400 mm · GRBL", state: "pickable", axes: [] },
    {
      id: "o",
      name: "Ortur Laser Master 3",
      vendor: "Ortur",
      line2: "400 × 400 mm · GRBL",
      state: "pickable",
      axes: [
        { name: "module", label: "Module", choices: [{ id: "lu2-10a", name: "LU2-10A" }, { id: "lu3-20a", name: "LU3-20A" }] },
        { name: "ext", label: "Extension", choices: [{ id: "none", name: "None" }] },
      ],
    },
    { id: "n", name: "Nomad", vendor: "Carbide 3D", line2: "Not supported yet (carbide-motion)", state: "unsupported", axes: [] },
  ],
});

test("the listing decodes, names its release and keeps the unavailable rows with their reason", () => {
  const listing = decodeListing(LISTING);
  assert.equal(listing.rows.length, 3);
  assert.equal(releaseLine(listing), "Machine database main · 71ac7d9");
  assert.equal(pickable(listing.rows[2]), false);
  assert.equal(listing.rows[2].line2, "Not supported yet (carbide-motion)");
  assert.deepEqual(decodeListing("{").rows, []);
  assert.deepEqual(decodeListing("[]").rows, []);
});

test("the search finds by name or vendor, case-insensitive; blank shows all", () => {
  const { rows } = decodeListing(LISTING);
  assert.deepEqual(filterRows(rows, "ORTUR").map((r) => r.id), ["o"]);
  assert.deepEqual(filterRows(rows, "carbide").map((r) => r.id), ["n"]);
  assert.equal(filterRows(rows, "  ").length, 3);
  assert.equal(filterRows(rows, "zzz").length, 0);
});

test("the first choice of every axis is preselected and goes to the session comma separated", () => {
  const { rows } = decodeListing(LISTING);
  assert.deepEqual(defaultChoice(rows[1]), ["lu2-10a", "none"]);
  assert.equal(variantsText(defaultChoice(rows[1])), "lu2-10a,none");
  assert.equal(variantsText(defaultChoice(rows[0])), "");
});

test("a choice line is the result or the reason, and unreadable text is an error", () => {
  assert.deepEqual(decodeChoice('{"line2":"400 × 850 mm · GRBL"}'), { line2: "400 × 850 mm · GRBL" });
  assert.deepEqual(decodeChoice('{"error":"No work area for this choice."}'), { error: "No work area for this choice." });
  assert.ok("error" in decodeChoice("nope"));
});

test("an empty tag or commit leaves no stray separator in the release line", () => {
  assert.equal(releaseLine({ release: { tag: "", commit: "" } }), "Machine database");
  assert.equal(releaseLine({ release: { tag: "", commit: "71ac7d9" } }), "Machine database 71ac7d9");
});

const GROUPS = (() => {
  const { rows } = decodeListing(LISTING);
  return [
    { family: "laser", word: "Laser", database: rows.slice(0, 2), builtIn: [{ id: "generic", name: "Generic GRBL laser", line2: "600 × 400 mm · GRBL" }, { id: "blank", name: "Blank laser machine", line2: "Default numbers" }] },
    { family: "plotter", word: "Plotter", database: [], builtIn: [{ id: "p", name: "Generic plotter", line2: "A4" }] },
  ];
})();

test("the pick lists the database run, then Built in, then Blank, per family with a heading and its count", () => {
  const items = buildItems(GROUPS, "", true);
  assert.deepEqual(
    items.map((i) => (i.kind === "row" ? i.row.id : i.kind === "caption" ? i.text : `# ${i.word} ${i.count}`)),
    ["# Laser 4", "Machine database", "a", "o", "Built in", "generic", "blank", "# Plotter 1", "p"],
    "captions only in a family with database rows",
  );
});

test("a search narrows every run, counts 'k of n' and drops a family with no match", () => {
  const items = buildItems(GROUPS, "ortur", true);
  assert.deepEqual(
    items.map((i) => (i.kind === "row" ? i.row.id : i.kind === "caption" ? i.text : `# ${i.word} ${i.count}`)),
    ["# Laser 1 of 4", "Machine database", "o"],
  );
  assert.equal(buildItems(GROUPS, "ortur", false).some((i) => i.kind === "heading"), false);
  assert.equal(noMatchText("acme 50"), 'No machine matches "acme 50".');
});

test("the picks are wired: Machines tab adds a machine only, Add page group adds machine and page", () => {
  const tab = readFileSync(new URL("../src/components/workbench/MachinesTab.tsx", import.meta.url), "utf8");
  assert.match(tab, /database\?\.add\(/);
  assert.doesNotMatch(tab, /addPageFromDatabase/);
  assert.doesNotMatch(tab, /InlinePickList[^>]*label="Add machine"/, "one pick, not a second list beside the built-ins");
  const block = readFileSync(new URL("../src/components/panel/PagesBlock.tsx", import.meta.url), "utf8");
  assert.match(block, /addPageFromDatabase\(/);
  const group = readFileSync(new URL("../src/components/panel/AddPageGroup.tsx", import.meta.url), "utf8");
  assert.match(group, /New · /, "the picked machine is a New row until the group's Add");
  const pick = readFileSync(new URL("../src/components/workbench/MachinePick.tsx", import.meta.url), "utf8");
  assert.match(pick, /aria-disabled=\{ok \? undefined : true\}/);
  assert.match(pick, /event\.stopPropagation\(\);/);
  assert.match(pick, /role="radiogroup"/);
  assert.match(pick, /aria-live="polite"/);
  assert.doesNotMatch(pick, /aria-disabled=\{addable/, "Add leaves the tree instead of dimming");
});
