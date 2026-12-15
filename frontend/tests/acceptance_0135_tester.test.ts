// Tester cases for `specs/0135-image-optimisation` slice 1 in the frontend's pure rules, written
// from the specification: the Strength keys (criterion 26: Left and Down -1, Right and Up +1, Page
// Up and Page Down +-10, Home 0, End 100; since `specs/cb8k` criterion 29 on Strength's Value
// field), the bar position, the typed field (whole numbers 0 to 100, out of range refused), and the decoders of the Rust contract fixtures
// (criteria 1, 25, 28, 59: seven presets in order, Dots short cell, tooltips "<name> · Dither:
// <mode>", Restore original state, Strength hidden with Expert).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { parseStrength } from "../src/lib/adjustText.ts";
import { STRENGTH_TRACK, adjustBar, adjustStepped, adjustValueAt } from "../src/lib/adjustTrack.ts";
import { decodeAdjustmentsText } from "../src/lib/adjustmentsView.ts";
import { decodeBeforeAfterText } from "../src/lib/beforeAfterView.ts";

const ROOT = new URL("../../curvyo-editor-wasm/tests/fixtures/", import.meta.url);

function fixture(folder: string, name: string): string {
  return readFileSync(new URL(`${folder}/${name}.json`, ROOT), "utf8");
}

/** The Strength after a key on its Value field (`AdjustValueField`): the arrows a step, Page Up
 * and Page Down the large step, Home and End the bar's ends. */
function strengthAfterKey(value: number, key: string): number {
  if (key === "ArrowRight" || key === "ArrowUp") return adjustStepped(STRENGTH_TRACK, value, 1, "normal");
  if (key === "ArrowLeft" || key === "ArrowDown") return adjustStepped(STRENGTH_TRACK, value, -1, "normal");
  if (key === "PageUp" || key === "PageDown") return adjustStepped(STRENGTH_TRACK, value, key === "PageUp" ? 1 : -1, "coarse");
  return adjustValueAt(STRENGTH_TRACK, key === "Home" ? 0 : 1, "normal");
}

test("c26 the Strength keys step by 1 and 10 and jump to the ends", () => {
  assert.equal(strengthAfterKey(50, "ArrowLeft"), 49);
  assert.equal(strengthAfterKey(50, "ArrowDown"), 49);
  assert.equal(strengthAfterKey(50, "ArrowRight"), 51);
  assert.equal(strengthAfterKey(50, "ArrowUp"), 51);
  assert.equal(strengthAfterKey(50, "PageUp"), 60);
  assert.equal(strengthAfterKey(50, "PageDown"), 40);
  assert.equal(strengthAfterKey(50, "Home"), 0);
  assert.equal(strengthAfterKey(50, "End"), 100);
  assert.equal(strengthAfterKey(95, "PageUp"), 100, "clamped at 100");
  assert.equal(strengthAfterKey(5, "PageDown"), 0, "clamped at 0");
  assert.equal(strengthAfterKey(0, "ArrowLeft"), 0);
  assert.equal(strengthAfterKey(100, "ArrowRight"), 100);
});

test("c26 the bar maps to whole percent and back", () => {
  assert.equal(adjustValueAt(STRENGTH_TRACK, 0, "normal"), 0);
  assert.equal(adjustValueAt(STRENGTH_TRACK, 1, "normal"), 100);
  assert.equal(adjustValueAt(STRENGTH_TRACK, -0.1, "normal"), 0, "left of the bar is 0");
  assert.equal(adjustValueAt(STRENGTH_TRACK, 1.3, "normal"), 100, "right of the bar is 100");
  assert.equal(adjustValueAt(STRENGTH_TRACK, 101 / 200, "normal"), 51, "whole numbers");
  assert.equal(adjustValueAt(STRENGTH_TRACK, Number.NaN, "normal"), 0, "no number is safe");
  for (let v = 0; v <= 100; v += 1) {
    assert.equal(adjustValueAt(STRENGTH_TRACK, adjustBar(STRENGTH_TRACK, v), "normal"), v, `round trip ${v}`);
  }
});

test("c26 the typed field takes whole numbers 0 to 100 only", () => {
  assert.equal(parseStrength("0"), 0);
  assert.equal(parseStrength("100"), 100);
  assert.equal(parseStrength(" 42 % "), 42);
  assert.equal(parseStrength("101"), null);
  assert.equal(parseStrength("-1"), null);
  assert.equal(parseStrength(""), null);
  assert.equal(parseStrength("abc"), null);
  assert.equal(parseStrength("1e2"), null);
});

test("c1 c25 c28 every adjustments fixture decodes and states the spec's strip", () => {
  const names = readdirSync(new URL("adjustments_view/", ROOT))
    .filter((f) => f.endsWith(".json"))
    .map((f) => f.slice(0, -5));
  assert.ok(names.length >= 5);
  for (const name of names) {
    const text = fixture("adjustments_view", name);
    const view = decodeAdjustmentsText(text);
    if (text.trim() === "null") {
      assert.equal(view, null, `${name}: no group without one picture`);
      continue;
    }
    assert.ok(view, `${name} decodes`);
    const raw = JSON.parse(text);
    const keys = raw.presets.map((p: { key: string }) => p.key);
    // Changed by `specs/cb8k` criterion 24 ("Changes to 0135", criterion 25): Laser (auto) first,
    // Expert ends row 2, Dot raster and Newspaper behind it, shown while one of the three is
    // pressed; the cell reads "Dot raster" (E5).
    const all = ["laser_auto", "photo", "graphics", "black_white", "line_art", "expert", "dot_raster", "newspaper"];
    const pressed = raw.presets.filter((p: { pressed: boolean }) => p.pressed);
    assert.equal(pressed.length, 1, `${name}: one pressed cell`);
    const open = ["expert", "dot_raster", "newspaper"].includes(pressed[0].key);
    assert.deepEqual(keys, open ? all : all.slice(0, 6));
    if (open) assert.equal(raw.presets[6].cell, "Dot raster");
    for (const p of raw.presets.filter((p: { key: string }) => p.key !== "expert")) {
      assert.match(p.tooltip, new RegExp(`^${p.name.replace(/[()]/g, "\\$&")} · Dither: `), `${name}: tooltip of ${p.key}`);
    }
    const expert = pressed[0].key === "expert";
    assert.equal(raw.strength === null, expert, `${name}: Strength shown exactly with a preset`);
    // `specs/cb8k` criterion 20: the Laser (auto) line names the kind instead of the Strength.
    if (!expert && pressed[0].key === "laser_auto") assert.match(raw.derived.line, /^From preset Laser \(auto\)( · .+)?$/);
    else if (!expert) assert.match(raw.derived.line, /^From preset .+, Strength \d+ %$/);
  }
});

test("c25 a malformed adjustments view is refused", () => {
  const good = JSON.parse(fixture("adjustments_view", "preset_photo"));
  for (const broken of [
    { ...good, presets: "photo" },
    { ...good, restore_enabled: "yes" },
    { ...good, strength: { value: "50" } },
    { ...good, steps: [{ kind: 3 }] },
  ]) {
    assert.equal(decodeAdjustmentsText(JSON.stringify(broken)), null);
  }
  assert.equal(decodeAdjustmentsText("not json"), null);
});

test("c11 the Before and after fixtures decode; Split is the default view", () => {
  const view = decodeBeforeAfterText(fixture("before_after_view", "open_two_operations"));
  assert.ok(view);
  const raw = JSON.parse(fixture("before_after_view", "open_two_operations"));
  assert.equal(raw.view, "split");
  assert.equal(raw.operations.filter((o: { pressed: boolean }) => o.pressed).length, 1, "one operation picked");
  assert.equal(raw.operations[0].pressed, true, "the first by default");
  assert.equal(decodeBeforeAfterText("{\"open\": 3}"), null);
});
