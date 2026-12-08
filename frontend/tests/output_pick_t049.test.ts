// Run with `npm test`. `specs/t049-cnc-controllers` criterion 30, UX 3: the Output format rows carry
// their status and the chosen one is marked; a row without them reads as before.

import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeMachinesView } from "../src/lib/machinesView.ts";

const view = (rows: unknown[]) =>
  JSON.stringify({
    sections: [
      {
        family: "cnc",
        process: "curvyo.cnc",
        word: "CNC",
        active: true,
        rows: [
          {
            id: "m1",
            name: "Shop router",
            line2: "Shop router · Duet / RRF",
            builtin: false,
            fields: [{ key: "output", label: "Output", value: "duet", unit: "", kind: "pick", rows }],
          },
        ],
      },
    ],
  });

test("t049 30: a pick row keeps its status and its chosen mark, a plain row neither", () => {
  const decoded = decodeMachinesView(
    view([
      { id: "grbl", name: "GRBL", detail: ".nc", status: "Untested on hardware" },
      { id: "duet", name: "Duet / RRF", detail: ".g", status: "Untested on hardware", selected: true },
      { id: "dst", name: "DST", detail: "Tajima" },
      { id: "x", name: "X", detail: ".x", status: 3, selected: false },
    ]),
  );
  const rows = decoded?.sections[0]?.rows[0]?.fields[0]?.rows;
  assert.deepEqual(rows, [
    { id: "grbl", name: "GRBL", detail: ".nc", status: "Untested on hardware" },
    { id: "duet", name: "Duet / RRF", detail: ".g", status: "Untested on hardware", selected: true },
    { id: "dst", name: "DST", detail: "Tajima" },
    { id: "x", name: "X", detail: ".x" },
  ]);
});
