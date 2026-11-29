// The brush-first Pencil bar and pen strip (`specs/0158-pen-display` slice 4 criteria 1, 15, 23,
// 30; UX notes 13.1 to 13.3, 13.6): what each brush shows, the dim matrix, the row 2 "Changed"
// line and stored state, and the session calls.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  NEEDS_PRESSURE,
  NEEDS_PRESSURE_PROFILE,
  PENCIL_BAR_ROW2_KEY,
  changedRow2,
  dimReasons,
  readPencilRow2,
  shownControls,
  writePencilRow2,
} from "../src/lib/pencilBar.ts";
import { PENCIL_DEFAULTS, afterStroke, applyBrushSettings } from "../src/lib/pencilSettings.ts";

const src = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
const pen = afterStroke(PENCIL_DEFAULTS, true, 1);

test("criterion 1, 15, 23: the defaults are Round, 45 degrees, Blob off, Pressure", () => {
  assert.equal(PENCIL_DEFAULTS.brush, "round");
  assert.equal(PENCIL_DEFAULTS.nibAngle, 45);
  assert.equal(PENCIL_DEFAULTS.blob, false);
  assert.equal(PENCIL_DEFAULTS.profile, "pressure");
});

test("UX 13.3: each brush shows only the controls it uses", () => {
  assert.deepEqual(shownControls(PENCIL_DEFAULTS), { profile: true, editSelected: true, nibAngle: false, blob: false });
  assert.deepEqual(shownControls({ ...PENCIL_DEFAULTS, brush: "calligraphy" }), {
    profile: false,
    editSelected: false,
    nibAngle: true,
    blob: true,
  });
  assert.deepEqual(shownControls({ ...PENCIL_DEFAULTS, brush: "marker" }), {
    profile: false,
    editSelected: false,
    nibAngle: false,
    blob: true,
  });
});

test("UX 13.3: the dim matrix, first matching reason wins", () => {
  // Round, Pressure: the slice 1 rule.
  assert.deepEqual(dimReasons(PENCIL_DEFAULTS), { max: NEEDS_PRESSURE, min: NEEDS_PRESSURE, curve: NEEDS_PRESSURE, simulate: null });
  assert.deepEqual(dimReasons(pen), { max: null, min: null, curve: null, simulate: null });
  // Round, Uniform or a Taper: Max draws, the pressure controls need the Pressure profile.
  for (const profile of ["uniform", "taper-both"] as const) {
    assert.deepEqual(dimReasons({ ...pen, profile }), {
      max: null,
      min: NEEDS_PRESSURE_PROFILE,
      curve: NEEDS_PRESSURE_PROFILE,
      simulate: NEEDS_PRESSURE_PROFILE,
    });
  }
  // Outline brushes: Max is the nib without pressure; Min and Curve need pressure; the profile
  // chosen for Round changes nothing.
  for (const brush of ["calligraphy", "marker"] as const) {
    assert.deepEqual(dimReasons({ ...PENCIL_DEFAULTS, brush, profile: "taper-end" }), {
      max: null,
      min: NEEDS_PRESSURE,
      curve: NEEDS_PRESSURE,
      simulate: null,
    });
  }
});

test("UX 13.6: the expander names the changed row 2 controls", () => {
  assert.equal(changedRow2(PENCIL_DEFAULTS, true), null);
  assert.equal(changedRow2({ ...PENCIL_DEFAULTS, stabiliser: 20, curve: "firm" }, true), "Changed: Stabiliser, Curve");
  assert.equal(changedRow2({ ...PENCIL_DEFAULTS, eraseSegment: true }, true), "Changed: Erase");
  assert.equal(changedRow2({ ...PENCIL_DEFAULTS, eraseSegment: true }, false), null, "the pen strip has no Erase");
  assert.equal(changedRow2({ ...PENCIL_DEFAULTS, brush: "marker", blob: true, max: 4 }, true), null, "row 1 is never named");
});

test("UX 13.1: the main bar's row 2 is a per-user preference, closed for a new user", () => {
  const store = new Map<string, string>();
  const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) };
  assert.equal(readPencilRow2(storage), false);
  writePencilRow2(true, storage);
  assert.equal(store.get(PENCIL_BAR_ROW2_KEY), "true");
  assert.equal(readPencilRow2(storage), true);
  const broken = { getItem: () => { throw new Error("no"); }, setItem: () => { throw new Error("no"); } };
  assert.equal(readPencilRow2(broken), false);
  writePencilRow2(true, broken);
});

test("criteria 1, 15, 23: the brush settings reach the session", () => {
  const calls: string[] = [];
  applyBrushSettings({
    set_pencil_brush: (code) => (calls.push(`brush ${code}`), true),
    set_pencil_nib_angle: (deg) => (calls.push(`angle ${deg}`), true),
    set_pencil_blob: (on) => void calls.push(`blob ${on}`),
    set_pencil_profile: (code) => (calls.push(`profile ${code}`), true),
  });
  assert.deepEqual(calls, ["brush round", "angle 45", "blob false", "profile pressure"]);
});

test("criterion 30: both windows carry Brush, Profile, Nib angle and Blob with accessible names", () => {
  const controls = src("components/PencilBrushControls.tsx");
  for (const name of ['label="Brush"', 'label="Width profile"', 'name="Nib angle"', 'label="Blob"']) {
    assert.ok(controls.includes(name), name);
  }
  const bar = src("components/PencilBar.tsx");
  const strip = src("pen/PenStrip.tsx");
  for (const text of [bar, strip]) {
    for (const part of ["<BrushChoice", "<ProfileChoice", "<NibAngleField", "<BlobToggle", "shownControls", "dimReasons", "<ExpandButton"]) {
      assert.ok(text.includes(part), part);
    }
  }
  assert.ok(strip.match(/<BrushChoice[^>]*tall/), "48px in the pen strip");
  assert.ok(bar.includes('"More pencil options"') && bar.includes('"Fewer pencil options"'));
  assert.ok(strip.includes('"More pen options"') && strip.includes('"Fewer pen options"'));
  // Row 2 holds how the hand is read: Smoothing, Stabiliser, Simulate pressure, Min, Curve (and Erase
  // in the main window), after row 1.
  const row2 = bar.slice(bar.indexOf("function PencilRow2"));
  for (const name of ["Pencil smoothing", "Pencil stabiliser", "Simulate pressure", "Minimum width", "Pressure curve", 'label="Erase"']) {
    assert.ok(row2.includes(name), name);
  }
  assert.ok(!strip.includes("localStorage"), "the pen strip's row 2 is not stored (Frage 413 A)");
});
