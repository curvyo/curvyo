// `specs/0151-generator-ui-polish` slice 3: the decoders of the preset row and the Library's
// Generators set, and the per-preset sync toggle's default (off until switched on, also while
// no device is paired, criterion 25).

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  decodeGeneratorTiles,
  decodeGhost,
  decodePresetRow,
  decodePresetWrites,
  presetError,
  presetNotice,
  pressPlaces,
} from "../src/lib/generatorPresetsView.ts";
import { decodeLibrarySync, librarySyncOn } from "../src/lib/librarySyncView.ts";

const ROW = {
  kind: "curvyo.generators/gear",
  label: "Custom",
  applied: null,
  content: false,
  rows: [{ id: "a", name: "Gear preset", line: "Teeth 12", content: false }],
  empty: "No gear presets yet.",
  list_name: "Gear presets",
};

test("the preset row decodes and a wrong shape is no row", () => {
  const row = decodePresetRow(JSON.stringify(ROW));
  assert.equal(row?.label, "Custom");
  assert.equal(row?.listName, "Gear presets");
  assert.equal(row?.rows[0]?.line, "Teeth 12");
  assert.equal(decodePresetRow("null"), null);
  assert.equal(decodePresetRow(JSON.stringify({ ...ROW, rows: [{ id: 1 }] })), null);
});

test("the Library set decodes with disabled reasons", () => {
  const tiles = decodeGeneratorTiles(
    JSON.stringify([
      { kind: "curvyo.generators/path-box", label: "Path box", disabled: "Select one closed shape first.", presets: [] },
      {
        kind: "",
        label: "Not available",
        disabled: null,
        presets: [{ id: "b", name: "Spring", line: "curvyo.future/spring", content: false, disabled: "Generator not available" }],
      },
    ]),
  );
  assert.equal(tiles.length, 2);
  assert.equal(tiles[0]?.disabled, "Select one closed shape first.");
  assert.equal(tiles[1]?.presets[0]?.disabled, "Generator not available");
  assert.deepEqual(decodeGeneratorTiles("{}"), []);
});

test("answers, notices and host writes decode", () => {
  assert.equal(presetError('{"error":"A preset of that name exists."}'), "A preset of that name exists.");
  assert.equal(presetError('{"id":"a"}'), null);
  assert.equal(presetNotice('{"notice":"Teeth limited to 200."}'), "Teeth limited to 200.");
  assert.deepEqual(decodePresetWrites('[{"op":"remove","id":"a"}]'), [{ op: "remove", id: "a" }]);
  assert.deepEqual(decodePresetWrites("oops"), []);
});

test("a preset's toggle is off until switched on, also without a paired device", () => {
  assert.equal(librarySyncOn(null, "generator_presets", "a"), false);
  assert.equal(librarySyncOn(null, "machines", "a"), true, "machines keep Frage 214 A");
  const view = decodeLibrarySync(
    JSON.stringify({
      machines: [],
      materials: [],
      generator_presets: [{ id: "a", sync: true }],
      online: true,
      acked: true,
      state: "In sync with 1 device.",
    }),
  );
  assert.ok(view);
  assert.equal(librarySyncOn(view, "generator_presets", "a"), true);
  assert.equal(librarySyncOn(view, "generator_presets", "b"), false, "no entry: off");
  const older = decodeLibrarySync(JSON.stringify({ machines: [], materials: [], online: true, acked: true, state: "" }));
  assert.equal(librarySyncOn(older ?? null, "generator_presets", "a"), false, "a glue without presets reads as none");
});

test("a tile drawing decodes and a wrong shape is no drawing (slice 4, P9 ghost tiles)", () => {
  const ghost = decodeGhost('{"d":"M0 0L10 0L10 5Z","width":10,"height":5}');
  assert.deepEqual(ghost, { d: "M0 0L10 0L10 5Z", width: 10, height: 5 });
  assert.equal(decodeGhost(""), null);
  assert.equal(decodeGhost('{"d":"M0 0","width":0,"height":5}'), null);
  assert.equal(decodeGhost('{"d":1,"width":3,"height":5}'), null);
});

test("a double-click places one object and a drag never places by its press (slice 4, P9)", () => {
  assert.equal(pressPlaces(1, 0), true);
  assert.equal(pressPlaces(2, 0), false);
  assert.equal(pressPlaces(1, 9), false);
  assert.equal(pressPlaces(1, 4), true);
});
