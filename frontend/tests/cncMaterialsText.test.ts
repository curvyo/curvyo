// `specs/hhhm-cnc-materials` criterion 21: the About CNC materials strings equal the user page
// `docs/cnc-materials.md` word for word (as `traceText.ts` and `docs/tracing-images.md`), and the
// entries come in the order of the page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
  CNC_INFO_BUTTONS,
  CNC_INFO_ENTRIES,
  CNC_INFO_INTRO,
  CNC_INFO_TARGETS,
  CNC_MATERIAL_LINES,
  CNC_MATERIALS_TAIL,
  CNC_WINDOW_AFTER,
  CNC_WINDOW_HEAD,
  CNC_WINDOW_TABLES,
  cncInfoEntryId,
  formulaParts,
  infoEntryParts,
} from "../src/lib/cncMaterialsText.ts";

const page = readFileSync(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../docs/cnc-materials.md"), "utf8");

test("the intro, every entry, the window tables and the material lines are in docs/cnc-materials.md word for word", () => {
  assert.ok(page.includes(CNC_INFO_INTRO), "the intro");
  for (const entry of CNC_INFO_ENTRIES) {
    const { term, text } = infoEntryParts(entry);
    assert.ok(page.includes(`**${term}:** ${text}`), `${term} is in the page`);
  }
  for (const table of CNC_WINDOW_TABLES) {
    assert.ok(page.includes(table.caption), table.caption);
    assert.ok(page.includes(`| ${CNC_WINDOW_HEAD.join(" | ")} |`), "the table head");
    for (const row of table.rows) assert.ok(page.includes(`| ${row.join(" | ")} |`), row.join(" "));
  }
  assert.ok(page.includes(CNC_WINDOW_AFTER) && page.includes(CNC_MATERIALS_TAIL));
  for (const line of CNC_MATERIAL_LINES) assert.ok(page.includes(`- ${line}`), line);
});

test("the entries are the nine of the page, in order, with the formulas, the worked numbers and the customer's words", () => {
  const terms = CNC_INFO_ENTRIES.map((e) => infoEntryParts(e).term);
  assert.deepEqual(terms, ["Cutting speed", "Feed per tooth", "Spindle speed", "Feed", "Safe range", "Flute form and teeth", "Centre cutting", "Depth per pass", "Materials"]);
  assert.equal(terms.length, 9);
  const all = CNC_INFO_ENTRIES.join(" ");
  assert.match(all, /n = v_c × 1000 \/ \(π × d\)/);
  assert.match(all, /v_f = n × z × f_z/);
  for (const worked of ["24,000 rpm, 2,943 mm/min", "16,579 rpm, 1,865 mm/min", "24,000 rpm, 2,858 mm/min", "14,589 rpm, 1,349 mm/min"]) assert.ok(all.includes(worked), worked);
  assert.match(all, /too slow a feed at too many rpm/i);
  assert.match(all, /Too fast a feed at too few rpm/);
  assert.match(all, /tears out/);
  assert.match(all, /customer's table book, 2026-12-08/);
  assert.ok(!/estimate|starting point|test on scrap/i.test(`${CNC_INFO_INTRO} ${all} ${page}`), "no estimate anywhere");
  // The diameter rule's two constants and the nine materials.
  assert.match(all, /1\.5 % and 3 % of the cutter diameter/);
  assert.equal(CNC_MATERIAL_LINES.length, 9);
});

test("the (i) names are the four of the page and open their entries", () => {
  assert.deepEqual(Object.values(CNC_INFO_BUTTONS), ["About cutting speed", "About feed per tooth", "About safe range", "About flute form"]);
  const terms = CNC_INFO_ENTRIES.map((e) => infoEntryParts(e).term);
  for (const target of Object.values(CNC_INFO_TARGETS)) assert.ok(terms.includes(target), target);
  assert.equal(cncInfoEntryId("Cutting speed"), "cnc-info-cutting-speed");
  assert.equal(cncInfoEntryId("Flute form and teeth"), "cnc-info-flute-form-and-teeth");
});

test("v_c and f_z are set as subscripts and the plain text stays as written", () => {
  const parts = formulaParts("n = v_c × 1000 / (π × d) and f_z");
  assert.deepEqual(parts.filter((p) => p.sub).map((p) => p.text), ["c", "z"]);
  assert.equal(parts.map((p) => p.text).join(""), "n = vc × 1000 / (π × d) and fz");
});
