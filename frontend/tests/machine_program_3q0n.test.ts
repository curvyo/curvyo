import assert from "node:assert/strict";
import { test } from "node:test";

import {
  PROGRAM_FIELDS,
  decodeProgramLimit,
  decodeSettingsView,
  programCount,
  programRows,
} from "../src/lib/machineSettingsView.ts";

// `specs/3q0n-machine-setup-and-jog` slice 3, UX 4: the Program group's words and shapes.

test("s3: the two fields carry the binding labels and the group's count says Curvyo", () => {
  assert.deepEqual(
    PROGRAM_FIELDS.map((f) => [f.key, f.label]),
    [
      ["program_header", "Header lines"],
      ["program_footer", "Footer lines"],
    ],
  );
  assert.equal(programCount(), "Curvyo · 2");
});

test("s3: a field is 2 lines high, grows with its lines to 8, then scrolls", () => {
  assert.equal(programRows(""), 2);
  assert.equal(programRows("G54"), 2);
  assert.equal(programRows("a\nb\nc"), 3);
  assert.equal(programRows(Array.from({ length: 30 }, () => "x").join("\n")), 8);
});

test("s3: the session's view carries the Program group, also before any read", () => {
  const view = decodeSettingsView(
    JSON.stringify({
      not_read: true,
      member: false,
      groups: [],
      program: { header: "G54", footer: "", header_flags: [], footer_flags: [], editable: true },
    }),
  );
  assert.equal(view?.program?.header, "G54");
  assert.equal(view?.program?.editable, true);
});

test("s3: a typed field's answer decodes with its sentence, anything else is null", () => {
  const cut = decodeProgramLimit('{"text":"a","cut":"At most 50 lines.","max_lines":50,"max_chars":255}');
  assert.equal(cut?.cut, "At most 50 lines.");
  assert.equal(decodeProgramLimit("null"), null);
  assert.equal(decodeProgramLimit("nonsense"), null);
});

test("s3_c02: the sentences of a controller command and a realtime character reach the view", () => {
  const sentences = [
    "Line 1 is a controller command. The connector refuses a job that changes a setting or unlocks; any other command runs as typed.",
    "Line 2 holds '!', '~' or '?', which act at once on the controller. The connector refuses such a job.",
  ];
  const view = decodeSettingsView(
    JSON.stringify({
      not_read: true,
      member: false,
      groups: [],
      program: { header: "$X\nG1 !", footer: "", header_flags: sentences, footer_flags: [], editable: true },
    }),
  );
  assert.deepEqual(view?.program?.header_flags, sentences);
});
