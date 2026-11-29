// The shape builder's controls (`specs/0158-pen-display` slice 5 criteria 15, 24, 34; UX notes
// 14.1, 14.2, 14.6): Shape mode and Hold on the main bar's row 1 for Round, the pen window's
// Shapes rail tool with Hold in its strip, the frame clock, the cursor, and the session calls.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { cursorForHint } from "../src/lib/cursors.ts";
import { HOLD_PARAM, HOLD_TOOLTIP, SHAPE_MODE_TOOLTIP } from "../src/lib/pencilBar.ts";
import { PENCIL_DEFAULTS, applyShapeSettings } from "../src/lib/pencilSettings.ts";
import { clampValue, stepOnGrid, valueText } from "../src/lib/traceText.ts";
import { type PenLayoutActions, type PenLayoutState, penControls } from "../src/pen/penLayout.ts";
import { PEN_SAMPLE_STRIDE, PenSampleFeed, type PointerLike } from "../src/platform/penSamples.ts";

const src = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

test("criterion 15: Shape mode is off and Hold is 0.5 s by default, 0 to 2 in tenths", () => {
  assert.equal(PENCIL_DEFAULTS.shapeMode, false);
  assert.equal(PENCIL_DEFAULTS.hold, 0.5);
  assert.equal(HOLD_PARAM.min, 0);
  assert.equal(HOLD_PARAM.max, 2);
  assert.equal(HOLD_PARAM.unit, "s");
  assert.equal(valueText(HOLD_PARAM, 0), "0.0", "0 shows 0.0 s");
  assert.equal(valueText(HOLD_PARAM, 0.5), "0.5");
  assert.equal(clampValue(HOLD_PARAM, 1.26), 1.3);
  assert.equal(clampValue(HOLD_PARAM, 9), 2);
  assert.equal(stepOnGrid(HOLD_PARAM, 0.5, 1, "normal"), 0.6, "arrows 0.1");
  assert.equal(stepOnGrid(HOLD_PARAM, 0.5, 1, "coarse"), 1, "Shift 0.5");
});

test("criteria 15, 24: the settings reach this window's session and nowhere else", () => {
  const calls: string[] = [];
  applyShapeSettings(
    {
      set_pencil_shape: (on) => void calls.push(`shape ${on}`),
      set_pencil_hold: (seconds) => {
        calls.push(`hold ${seconds}`);
        return true;
      },
    },
    { ...PENCIL_DEFAULTS, shapeMode: true, hold: 1.2 },
  );
  assert.deepEqual(calls, ["shape true", "hold 1.2"]);
});

test("criterion 34: the main bar has Shape mode and Hold with names, Round only", () => {
  const bar = src("components/PencilBar.tsx");
  assert.match(bar, /<ShapeModeToggle/);
  assert.match(bar, /<HoldField/);
  const controls = src("components/PencilBrushControls.tsx");
  assert.match(controls, /label="Shape mode"/);
  assert.match(controls, /name="Hold time"/);
  assert.match(controls, /icon=\{Shapes\}/);
  assert.ok(SHAPE_MODE_TOOLTIP.startsWith("Shape mode: "));
  assert.ok(HOLD_TOOLTIP.endsWith("0 turns it off"));
});

const STATE: PenLayoutState = {
  tool: "pencil",
  undo: null,
  redo: null,
  canDelete: false,
  panning: false,
  follow: false,
  canvasOnly: false,
};

function recording(calls: string[]): PenLayoutActions {
  return {
    tool: (tool) => calls.push(`tool:${tool}`),
    undo: () => undefined,
    redo: () => undefined,
    delete: () => undefined,
    zoom: () => undefined,
    fit: () => undefined,
    pan: () => undefined,
    follow: () => undefined,
    canvasOnly: () => undefined,
  };
}

test("criterion 15: the pen window's Shapes tool sits after the Eraser; a second tap returns to the Pencil", () => {
  const calls: string[] = [];
  const shapes = penControls(STATE, recording(calls)).find((c) => c.id === "shapes");
  assert.equal(shapes?.label, "Shapes");
  shapes?.press();
  penControls({ ...STATE, tool: "shapes" }, recording(calls))
    .find((c) => c.id === "shapes")
    ?.press();
  assert.deepEqual(calls, ["tool:shapes", "tool:pencil"]);
  const on = penControls({ ...STATE, tool: "shapes" }, recording([]));
  assert.equal(on.find((c) => c.id === "shapes")?.pressed, true);
  assert.equal(on.find((c) => c.id === "pencil")?.pressed, false);
  assert.match(src("pen/PenApp.tsx"), /set_pencil_shapes_tool\(next === "shapes"\)/);
  assert.match(src("pen/PenStrip.tsx"), /<HoldField settings=\{settings\} tall/);
});

test("criterion 18: the frame clock is fed before the samples and while a still pen sends nothing", () => {
  const feed = src("hooks/usePencilFeed.ts");
  assert.ok(feed.indexOf("session.pen_frame(now)") < feed.indexOf("session.pen_samples(batch.flat)"));
  assert.match(feed, /feed\.inContact\) session\.pen_frame\(now\)/);
});

test("criterion 18, host contract: each flush hands over only the frame's samples, right after its frame time", () => {
  const feed = new PenSampleFeed();
  const rect = { left: 0, top: 0, width: 800, height: 600 };
  const at = (type: string, x: number, time: number): PointerLike => ({
    type, pointerType: "pen", clientX: x, clientY: 10, pressure: 0.5, tiltX: 0, tiltY: 0,
    buttons: 1, timeStamp: time,
  });
  feed.pointer(at("pointerdown", 1, 1), rect);
  feed.pointer(at("pointermove", 2, 5), rect);
  assert.equal(feed.take()?.flat.length, 2 * PEN_SAMPLE_STRIDE, "the first frame's two samples");
  feed.pointer(at("pointermove", 3, 20), rect);
  assert.equal(feed.take()?.flat.length, PEN_SAMPLE_STRIDE, "the next frame's one sample, no more");
  assert.equal(feed.take(), null, "a frame without samples hands over nothing");
  const flush = src("hooks/usePencilFeed.ts");
  const frame = flush.indexOf("session.pen_frame(now);");
  const samples = flush.indexOf("session.pen_samples(batch.flat);");
  assert.ok(frame > 0 && samples > frame, "pen_frame before pen_samples");
  assert.doesNotMatch(flush.slice(frame, samples), /take\(|pen_samples/, "nothing in between takes or sends");
  assert.match(flush, /const now = performance\.now\(\);/, "the frame time is this frame's");
});

test("UX 14.2: Shape mode has its own cursor with the hotspot at the centre", () => {
  const cursor = cursorForHint("pencil-shapes") ?? "";
  assert.match(cursor, /^url\("data:image\/svg\+xml,/);
  assert.match(cursor, /\) 12 12, crosshair$/);
});
