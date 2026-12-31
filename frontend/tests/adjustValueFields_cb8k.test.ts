// `specs/cb8k-image-sharpen` slice 3. Criterion 29: every number of a picture's Adjustments
// group is the panel's Value field (no slider, no plain entry field), with the field's range; a
// wheel notch steps one step, Shift+wheel the large step. Criterion 30: a changed value waits
// 1000 ms for its picture (fake clock), a step switch recomputes at once, and the ticks find the
// look the next frame's draw queues.
import { initWasmIn } from "./support/wasm.ts"; // the log curves live in Rust (src/lib/sliderCurve.ts)
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { decodeAdjustmentsText, type AdjustmentsView } from "../src/lib/adjustmentsView.ts";
import {
  STRENGTH_TRACK,
  adjustBar,
  adjustStepped,
  adjustValueAt,
  adjustZero,
  ditherFieldTrack,
  stepFieldTrack,
} from "../src/lib/adjustTrack.ts";
import { keyFor } from "../src/lib/sliderWheel.ts";
import { IMAGE_FIELD_LOOK } from "../src/lib/imageSettingsRows.ts";
import { PICTURE_ON_CHANGE, PICTURE_WAIT_MS, PictureWait, viewWhileWaiting } from "../src/lib/pictureWait.ts";
import { IDLE_FRAMES, idleTick, type JobTickSession } from "../src/lib/jobTicks.ts";

const ROOT = new URL("../../curvyo-editor-wasm/tests/fixtures/adjustments_view/", import.meta.url);
const view = (name: string): AdjustmentsView => {
  const decoded = decodeAdjustmentsText(readFileSync(new URL(`${name}.json`, ROOT), "utf8"));
  assert.ok(decoded, name);
  return decoded;
};

// ---- server render of the group's parts ---------------------------------------------------

type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };
let server: Server;

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  await initWasmIn(server as never);
});

after(async () => {
  await server.close();
});

async function render(build: (h: typeof import("react").createElement, c: Record<string, never>) => unknown): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const c = {
    AdjustStepRow: (await server.ssrLoadModule("/src/components/panel/AdjustStepRow.tsx")).AdjustStepRow,
    AdjustStrength: (await server.ssrLoadModule("/src/components/panel/AdjustStrength.tsx")).AdjustStrength,
    PictureDitherFields: (await server.ssrLoadModule("/src/components/panel/PictureDitherFields.tsx")).PictureDitherFields,
    AdjustmentsGroup: (await server.ssrLoadModule("/src/components/panel/AdjustmentsGroup.tsx")).AdjustmentsGroup,
  } as Record<string, never>;
  const node = build(react.createElement, c);
  return dom.renderToString(react.createElement(tooltip.TooltipProvider as never, null, node as never));
}

const noop = () => undefined;
/** A text entry (the strips' radio inputs are hidden parts of their cells, no entry field). */
const ENTRY = /<input(?![^>]*type="radio")/;
/** Every command of the group or a row: does nothing. */
const inert = new Proxy({}, { get: (_t, key) => (key === "cropBarRow" ? null : key === "ai" ? null : () => "") });

/** The spinbutton named `name` with its range, or `null`. */
function spin(html: string, name: string): { min: number; max: number } | null {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const m = html.match(new RegExp(`role="spinbutton"[^>]*aria-label="${escaped}"[^>]*aria-valuemin="([-\\d.]+)"[^>]*aria-valuemax="([-\\d.]+)"`));
  return m ? { min: Number(m[1]), max: Number(m[2]) } : null;
}

test("cb8k 29: every field of every number step is a Value field with its range, no slider, no entry field", async () => {
  const every = view("every_number_step");
  const kinds = every.steps.map((row) => row.kind).sort();
  assert.deepEqual(kinds, ["channel_mix", "contours", "crop", "denoise", "laser_grey", "levels", "local_contrast", "resize", "sharpen"]);
  for (const row of [...every.steps, ...view("slice2_steps").steps.filter((r) => r.kind === "curves")]) {
    const html = await render((h, c) =>
      h(c.AdjustStepRow, {
        row,
        position: 0,
        total: 1,
        unfolded: true,
        armed: false,
        dragSource: false,
        insertion: null,
        tabStop: true,
        onFocusRow: noop,
        actions: inert,
      } as never),
    );
    assert.doesNotMatch(html, /role="slider"/, row.kind);
    assert.doesNotMatch(html, ENTRY, `${row.kind}: no plain entry field at rest`);
    // Curves shows the picked point's In and Out only.
    const shown = row.kind === "curves" ? row.fields.filter((f) => f.key === "in_0" || f.key === "out_0") : row.fields;
    assert.ok(shown.length > 0, row.kind);
    assert.equal(html.match(/role="spinbutton"/g)?.length ?? 0, shown.length, `${row.kind}: one Value field per number`);
    for (const field of shown) {
      const name = `${row.name} ${field.label}${field.unit === "" ? "" : `, ${field.unit}`}`;
      assert.deepEqual(spin(html, name), { min: field.min, max: field.max }, `${row.kind} ${field.key}`);
    }
  }
});

test("cb8k 29: Strength is one Value field from 0 to 100 %, without slider and without Gentle and Strong", async () => {
  const photo = view("preset_photo");
  assert.ok(photo.strength);
  const html = await render((h, c) =>
    h(c.AdjustStrength, { value: photo.strength?.value, onHold: noop, onCancel: noop, onSet: () => "", onReturnFocus: noop } as never),
  );
  assert.deepEqual(spin(html, "Strength"), { min: 0, max: 100 });
  assert.doesNotMatch(html, /role="slider"|Gentle|Strong/);
  assert.doesNotMatch(html, ENTRY);
});

test("cb8k 29: the picture's dither fields are Value fields with the session's ranges", async () => {
  for (const [name, fields] of [
    ["every_number_step", { "Threshold, percent": [0, 100] }],
    ["dot_raster_open", { "Cell size or line pitch, millimetres": [0.2, 5], "Screen angle, degrees": [0, 89] }],
  ] as const) {
    const dither = view(name).dither;
    const html = await render((h, c) => h(c.PictureDitherFields, { dither, onEdit: () => "", onReturnFocus: noop } as never));
    assert.doesNotMatch(html, /role="slider"/, name);
    assert.doesNotMatch(html, ENTRY, name);
    for (const [label, [min, max]] of Object.entries(fields)) assert.deepEqual(spin(html, label), { min, max }, `${name} ${label}`);
  }
});

test("cb8k 29: the whole group has no slider and no entry field", async () => {
  // Slice 6 (criterion 51): the whole group is the group with Advanced open.
  ((await server.ssrLoadModule("/src/lib/advancedFold.ts")).setAdvancedOpen as (open: boolean) => void)(true);
  for (const name of ["preset_photo", "every_number_step", "dot_raster_open", "laser_grey_step"]) {
    const shown = view(name);
    const html = await render((h, c) =>
      h(c.AdjustmentsGroup, { adjust: { ...inert, view: shown, ai: null }, view: shown, onToggleBeforeAfter: noop, onReturnFocus: noop } as never),
    );
    assert.doesNotMatch(html, /role="slider"/, name);
    assert.doesNotMatch(html, ENTRY, name);
    assert.doesNotMatch(html, /Gentle|Strong/, name);
  }
});

/** The grid a wheel notch's key gives (`useSliderWheel` presses the field's own key; the Value
 * field reads Shift as coarse). The fields take the wheel's "shift" mode. */
const notch = (shift: boolean) => (keyFor(1, shift, "shift").shiftKey ? "coarse" : "normal");

test("cb8k 29: a wheel notch steps one step, Shift+wheel the large step", () => {
  const every = view("every_number_step");
  for (const row of every.steps) {
    for (const field of row.fields) {
      const track = stepFieldTrack(row.kind, field);
      const one = 10 ** -field.decimals;
      const within = (v: number) => Number(Math.min(field.max, Math.max(field.min, v)).toFixed(field.decimals));
      assert.equal(adjustStepped(track, field.value, 1, notch(false)), within(field.value + one), `${row.kind} ${field.key}`);
      assert.equal(adjustStepped(track, field.value, 1, notch(true)), within(field.value + 10 * one), `${row.kind} ${field.key} Shift`);
      assert.equal(adjustStepped(track, field.value, -1, notch(false)), within(field.value - one), `${row.kind} ${field.key} down`);
    }
  }
  assert.equal(adjustStepped(STRENGTH_TRACK, 50, 1, notch(false)), 51);
  assert.equal(adjustStepped(STRENGTH_TRACK, 50, 1, notch(true)), 60);
  assert.equal(adjustStepped(STRENGTH_TRACK, 95, 1, notch(true)), 100, "held at the end");
  for (const name of ["threshold", "screen_size", "screen_angle"] as const) {
    const look = IMAGE_FIELD_LOOK[name];
    const track = ditherFieldTrack(name);
    assert.equal(adjustStepped(track, 10, 1, notch(false)), Number((10 + look.step).toFixed(look.decimals)) > track.max ? track.max : Number((10 + look.step).toFixed(look.decimals)), name);
    assert.equal(adjustStepped(track, 1, 1, notch(true)), Number((1 + look.shiftStep).toFixed(look.decimals)), `${name} Shift`);
  }
});

test("cb8k 29 (Proposal P12): the radii, Line width, Gamma and Resize Width have a logarithmic bar; Channel mix is signed", () => {
  const every = view("every_number_step");
  const track = (kind: string, key: string) => {
    const row = every.steps.find((r) => r.kind === kind);
    const field = row?.fields.find((f) => f.key === key);
    assert.ok(row && field, `${kind} ${key}`);
    return stepFieldTrack(kind, field);
  };
  for (const [kind, key] of [
    ["laser_grey", "radius_um"],
    ["local_contrast", "radius_um"],
    ["sharpen", "radius_um"],
    ["contours", "width_um"],
    ["levels", "gamma_centi"],
    ["resize", "width_px"],
  ] as const) {
    const t = track(kind, key);
    assert.equal(t.log, true, `${kind} ${key}`);
    assert.equal(adjustBar(t, t.min), 0);
    assert.equal(adjustBar(t, t.max), 1);
    assert.equal(adjustValueAt(t, 0, "normal"), t.min);
    assert.equal(adjustValueAt(t, 1, "normal"), t.max);
    // The value under the bar's end is the value again (on the field's step).
    for (const p of [0.25, 0.5, 0.75]) {
      const v = adjustValueAt(t, p, "fine");
      assert.ok(Math.abs(adjustValueAt(t, adjustBar(t, v), "fine") - v) <= t.step + 1e-9, `${kind} ${key} at ${p}`);
    }
  }
  // Gamma 1.00 sits well inside the bar, Laser grey's 0.5 mm radius past its first third.
  assert.ok(Math.abs(adjustBar(track("levels", "gamma_centi"), 1) - 0.624) < 0.01);
  assert.ok(adjustBar(track("laser_grey", "radius_um"), 0.5) > 0.38);
  const mix = track("channel_mix", "red_pct");
  assert.equal(mix.log, false);
  assert.equal(adjustZero(mix), 0.5);
  assert.equal(track("crop", "left_pct").log, false);
  assert.equal(adjustZero(track("levels", "black_pct")), null);
});

// ---- criterion 30 ---------------------------------------------------------------------------

/** A fake clock: timers fire when `advance` passes them. */
function fakeClock() {
  let now = 0;
  let next = 1;
  const timers = new Map<number, { at: number; fire: () => void }>();
  return {
    set: (fire: () => void, ms: number) => {
      const id = next++;
      timers.set(id, { at: now + ms, fire });
      return id;
    },
    clear: (id: number) => {
      timers.delete(id);
    },
    advance(ms: number) {
      const end = now + ms;
      for (;;) {
        const due = [...timers.entries()].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
        if (!due) break;
        timers.delete(due[0]);
        now = due[1].at;
        due[1].fire();
      }
      now = end;
    },
    get now() {
      return now;
    },
  };
}

test("cb8k 30: three changes 500 ms apart recompute once, 1000 ms after the third", () => {
  const clock = fakeClock();
  const wait = new PictureWait(clock.set, clock.clear);
  const recomputes: number[] = [];
  wait.onEnd(() => recomputes.push(clock.now));
  assert.equal(PICTURE_WAIT_MS, 1000);
  wait.defer();
  clock.advance(500);
  wait.defer();
  clock.advance(500);
  wait.defer();
  assert.equal(wait.waiting, true, "the old picture stays while it waits");
  clock.advance(999);
  assert.deepEqual(recomputes, [], "nothing before 1000 ms after the third change");
  clock.advance(1);
  assert.deepEqual(recomputes, [2000]);
  assert.equal(wait.waiting, false);
  clock.advance(5000);
  assert.deepEqual(recomputes, [2000], "once");
});

test("cb8k 30: a step switch, a preset pick, Make editable and Restore original recompute at once", () => {
  const clock = fakeClock();
  const wait = new PictureWait(clock.set, clock.clear);
  let ends = 0;
  wait.onEnd(() => {
    ends += 1;
  });
  for (const command of ["setEnabled", "pickPreset", "makeEditable", "restoreOriginal"] as const) {
    assert.equal(PICTURE_ON_CHANGE[command], "now", command);
    wait.defer();
    clock.advance(200);
    wait.now();
    assert.equal(wait.waiting, false, `${command}: the ticks run with the command's own sync`);
  }
  clock.advance(5000);
  assert.equal(ends, 0, "no late second recompute");
  for (const command of ["editField", "setStrength", "holdStrength", "editDitherField", "moveCurvePoint"] as const) {
    assert.equal(PICTURE_ON_CHANGE[command], "wait", command);
  }
  for (const command of ["openCrop", "copyAdjustments", "cancelStrength"] as const) {
    assert.equal(PICTURE_ON_CHANGE[command], "keep", command);
  }
});

test("cb8k 30: the ticks find a look the next frame's draw queues", () => {
  let drawn = 0;
  let made = false;
  const session: JobTickSession = {
    // The look is queued by the first frame's draw, after this sync's check.
    job_pending: () => drawn > 0 && !made,
    advance_job: () => {
      made = true;
      return true;
    },
    show_stale_words: noop,
  };
  let syncs = 0;
  const sync = () => {
    syncs += 1;
  };
  const idle = { left: IDLE_FRAMES };
  assert.equal(idleTick(session, sync, idle), true, "frame 1: nothing queued yet, look again");
  drawn += 1;
  assert.equal(idleTick(session, sync, idle), false, "frame 2: the look is made and synced");
  assert.equal(made, true);
  assert.equal(syncs, 1);
  // With nothing to make the ticks stop after the idle frames.
  const quiet: JobTickSession = { job_pending: () => false, advance_job: () => false, show_stale_words: noop };
  const rest = { left: IDLE_FRAMES };
  let frames = 1;
  while (idleTick(quiet, sync, rest)) frames += 1;
  assert.equal(frames, IDLE_FRAMES);
});

test("cb8k 30: Before and after keeps its last picture while the picture waits and reads it once at the end", () => {
  const clock = fakeClock();
  const wait = new PictureWait(clock.set, clock.clear);
  const last: { current: number | undefined } = { current: undefined };
  let reads = 0;
  const read = () => {
    reads += 1;
    return reads;
  };
  let syncs = 0;
  wait.onEnd(() => {
    syncs += 1;
    viewWhileWaiting(wait.waiting, last, read);
  });
  assert.equal(viewWhileWaiting(wait.waiting, last, read), 1, "first read");
  for (let i = 0; i < 3; i += 1) {
    wait.defer();
    assert.equal(viewWhileWaiting(wait.waiting, last, read), 1, "the change's sync keeps the old pane");
    clock.advance(500);
  }
  assert.equal(reads, 1, "no picture built inside the wait");
  clock.advance(1000);
  assert.equal(syncs, 1);
  assert.equal(reads, 2, "read once, 1000 ms after the third change");
  assert.equal(viewWhileWaiting(true, { current: undefined }, read), 3, "a pane without a last view reads");
});
