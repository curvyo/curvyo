// Tester cases for `specs/cb8k-image-sharpen` slice 2 in the frontend's pure rules, written from
// the criteria: the Remove background toggle's flow (21, 22: no request while the toggle is off,
// none before Download, Cancel writes nothing, Download makes the one request to the fixed model
// URL with no body; off cancels and keeps the stored result), and the decoders of the Rust
// contract fixtures for the Preset strip and the add toolbar (21, 23, 24, 25).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { AiSteps, type AiRun, type AiSession } from "../src/lib/aiSteps.ts";
import { decodeAdjustmentsText } from "../src/lib/adjustmentsView.ts";
import type { PinnedModel } from "../src/lib/modelDownload.ts";
import { memoryModelStore } from "../src/lib/modelStore.ts";

const ROOT = new URL("../../curvyo-editor-wasm/tests/fixtures/adjustments_view/", import.meta.url);

function view(name: string) {
  const decoded = decodeAdjustmentsText(readFileSync(new URL(`${name}.json`, ROOT), "utf8"));
  assert.ok(decoded, `${name} decodes`);
  return decoded;
}

const FILE = new Uint8Array([9, 8, 7, 6, 5, 4, 3, 2]);
const MODEL: PinnedModel = {
  kind: "background",
  name: "u2netp",
  version: "1",
  bytes: FILE.length,
  sha256: "ab".repeat(32),
  url: "https://models.curvyo.org/u2netp/1/model.onnx",
  licence_url: "",
  licence: "Apache-2.0",
  copyright: "",
  upstream: "",
  training_data: "",
  placeholder: false,
};

function flow(current = false) {
  const calls: string[] = [];
  const requests: { url: string; body: unknown; method: unknown }[] = [];
  const session: AiSession = {
    set_ai_model_state: (kind, state) => {
      calls.push(`state ${kind} ${state}`);
      return true;
    },
    ai_run_input_json: () => JSON.stringify({ kind: "background", factor: 1, width: 2, height: 1, hash: "cd".repeat(32) }),
    take_ai_run_pixels: () => new Uint8Array(8),
    set_ai_progress: () => undefined,
    end_ai_run: () => calls.push("end"),
    store_ai_result: (row) => {
      calls.push(`store ${row}`);
      return "";
    },
    remove_ai_result: () => true,
    set_background_toggle: (on) => {
      calls.push(`toggle ${on}`);
      return 3;
    },
    ai_result_current: () => current,
  };
  const runner: AiRun = {
    hasModel: () => false,
    run: async () => ({ pixels: new Uint8Array(4), width: 2, height: 2, grey: true }),
    cancel: () => calls.push("cancel"),
  };
  const store = memoryModelStore();
  const steps = new AiSteps({
    session: () => session,
    models: [MODEL],
    store,
    fetch: async (url, init) => {
      requests.push({ url, body: init.body, method: init.method });
      return new Response(FILE, { status: 200 });
    },
    verify: () => true,
    runner,
    storage: undefined,
    changed: () => undefined,
  });
  return { steps, calls, requests, store };
}

test("cb8k 22: nothing is requested or written until Download, and Cancel leaves no write", async () => {
  const { steps, calls, requests } = flow();
  // Toggle off, picture on Laser (auto): no request at all.
  assert.deepEqual(requests, []);
  await steps.toggleBackground(true);
  assert.deepEqual(requests, [], "turning it on makes no request before Download");
  assert.ok(calls.includes("state background asking"), "the consent line is shown");
  assert.ok(!calls.some((c) => c.startsWith("toggle")), "nothing is written before Download");
  steps.dismiss("background");
  assert.ok(calls.includes("state background absent"));
  assert.ok(!calls.some((c) => c.startsWith("toggle")), "Cancel: no write, so no undo step");
  assert.deepEqual(requests, []);
});

test("cb8k 22: Download makes the one request, the fixed model URL, no body, then writes and runs", async () => {
  const { steps, calls, requests } = flow();
  await steps.toggleBackground(true);
  await steps.consentBackground();
  assert.equal(requests.length, 1, "exactly one request");
  assert.equal(requests[0].url, MODEL.url);
  assert.equal(requests[0].body, undefined, "no body");
  assert.ok(["GET", undefined].includes(requests[0].method as string | undefined), `method ${String(requests[0].method)}`);
  assert.ok(calls.includes("toggle true"));
  assert.ok(calls.some((c) => c.startsWith("store 3")), "the Run stored its result on the step's row");
});

test("cb8k 21: with the model on the device the toggle writes and runs without asking; off cancels and keeps the result", async () => {
  const { steps, calls, requests, store } = flow();
  await store.append(MODEL.sha256, 0, FILE);
  await store.commit(MODEL.sha256);
  await steps.toggleBackground(true);
  assert.deepEqual(requests, [], "no download for a model on the device");
  assert.ok(!calls.includes("state background asking"));
  assert.ok(calls.includes("toggle true") && calls.some((c) => c.startsWith("store 3")));
  await steps.toggleBackground(false);
  assert.ok(calls.includes("toggle false"));
  assert.ok(!calls.some((c) => c.startsWith("remove")), "the stored result is kept");
});

test("cb8k 21: on again with a current stored result needs no Run", async () => {
  const { steps, calls, store } = flow(true);
  await store.append(MODEL.sha256, 0, FILE);
  await store.commit(MODEL.sha256);
  await steps.toggleBackground(true);
  assert.ok(calls.includes("toggle true"));
  assert.ok(!calls.some((c) => c.startsWith("store")), "no Run");
});

test("cb8k 24: the strip holds six cells in order and the second row only behind Expert", () => {
  const six = ["laser_auto", "photo", "graphics", "black_white", "line_art", "expert"];
  const photo = view("preset_photo");
  assert.deepEqual(photo.presets.map((p) => p.key), six);
  assert.equal(photo.presets[0].tooltip, "Laser (auto) · Dither: by picture");
  const expert = view("expert_steps");
  assert.deepEqual(expert.presets.map((p) => p.key), [...six, "dot_raster", "newspaper"]);
  assert.equal(expert.presets[6].cell, "Dot raster");
  const raster = view("dot_raster_open");
  assert.deepEqual(raster.presets.map((p) => p.key), [...six, "dot_raster", "newspaper"], "a pick keeps the row");
  assert.deepEqual(raster.presets.filter((p) => p.pressed).map((p) => p.key), ["dot_raster"]);
  const group = raster.presets.find((p) => p.key === "expert");
  assert.equal(group?.openGroup, true);
  assert.equal(group?.pressed, false);
});

test("cb8k 25: Curves and Contours are offered only behind Expert", () => {
  const kinds = (name: string) => view(name).addTone.map((b) => b.kind as string);
  assert.deepEqual(kinds("preset_photo"), []);
  assert.deepEqual(kinds("laser_auto_toggle"), []);
  const expert = kinds("expert_steps");
  assert.ok(expert.includes("curves") && expert.includes("contours") && expert.includes("laser_grey"));
});

test("cb8k 21, 23: the toggle exists only with Laser (auto), as a view of the step, not a step row", () => {
  assert.equal(view("preset_photo").background, null);
  assert.equal(view("expert_steps").background, null);
  const on = view("laser_auto_toggle");
  assert.equal(on.background?.pressed, true);
  assert.ok(on.background?.row !== null);
  assert.ok(!on.addGeometry.some((b) => b.kind === "remove_background"), "no add button while Laser (auto)");
  assert.ok(!on.steps.some((s) => (s.kind as string) === "remove_background"), "not a row of the step list");
  const asking = view("laser_auto_consent");
  assert.equal(asking.background?.pressed, false);
  assert.match(asking.background?.consent ?? "", /^Downloads the .* once from .*\. Your picture does not leave this computer\.$/);
  assert.ok(view("preset_photo").addGeometry.some((b) => b.kind === "remove_background"));
});

test("cb8k 20: the Laser (auto) derived line names the kind and not the Strength", () => {
  assert.equal(view("laser_auto_toggle").derived?.line, "From preset Laser (auto) · Photo");
  assert.equal(view("preset_photo").derived?.line, "From preset Photo, Strength 50 %");
});
