// `specs/cb8k-image-sharpen` slice 6: the picture block's simple view and its Advanced fold.
// Criteria 41 (folded and open parts per preset), 42 (the disclosure's word, chevron, ARIA and
// regions; no visible "Adjustments" title), 43 (the changed marker), 44 (one app-session state
// above the block), 45 (auto-open for Expert), 46 (busy AI rows, never twice) and 51 (open is the
// block as built). Server renders only: presses, focus, Tab order and positions (criteria 42, 47)
// are browser checks. The views are the session's contract fixtures.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { decodeAdjustmentsText, type AdjustmentsView } from "../src/lib/adjustmentsView.ts";

const ROOT = new URL("../../curvyo-editor-wasm/tests/fixtures/adjustments_view/", import.meta.url);
const view = (name: string): AdjustmentsView => {
  const decoded = decodeAdjustmentsText(readFileSync(new URL(`${name}.json`, ROOT), "utf8"));
  assert.ok(decoded, name);
  return decoded;
};

type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };
let server: Server;
let fold: {
  setAdvancedOpen: (open: boolean) => void;
  advancedOpen: () => boolean;
  autoOpen: (before: boolean | null, expert: boolean, current: boolean, fromStrip: boolean) => boolean;
  foldedRows: (view: AdjustmentsView, focused: number | null) => AdjustmentsView["steps"];
};

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  fold = (await server.ssrLoadModule("/src/lib/advancedFold.ts")) as never;
});

after(async () => {
  await server.close();
});

const inert = new Proxy({}, { get: (_t, key) => (key === "cropBarRow" ? null : key === "ai" ? null : () => "") });

async function render(shown: AdjustmentsView, open: boolean): Promise<string> {
  fold.setAdvancedOpen(open);
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const group = (await server.ssrLoadModule("/src/components/panel/AdjustmentsGroup.tsx")).AdjustmentsGroup;
  const node = react.createElement(group as never, {
    adjust: { ...inert, view: shown, ai: null },
    view: shown,
    name: "Photo 1",
    onToggleBeforeAfter: () => undefined,
    onReturnFocus: () => undefined,
    onEscape: () => undefined,
  } as never);
  const html = dom.renderToString(react.createElement(tooltip.TooltipProvider as never, null, node as never));
  fold.setAdvancedOpen(false);
  return html;
}

/** The parts behind the fold (criterion 41). */
const HIDDEN = [
  /role="radiogroup"[^>]*aria-label="Preset"|aria-label="Preset"[^>]*role="radiogroup"/,
  /role="radiogroup"[^>]*aria-label="Dither"|aria-label="Dither"[^>]*role="radiogroup"/,
  /aria-label="Steps from preset"/,
  /aria-label="Add adjustment"/,
  /aria-label="Adjustment steps"/,
];

function advanced(html: string): string {
  const m = html.match(/<button[^>]*data-advanced=""[^>]*>[\s\S]*?<\/button>/);
  assert.ok(m, "the disclosure");
  return m[0];
}

test("cb8k 41, 42, 43: folded, Laser (auto) shows the header, Strength and the toggle; Advanced with its marker", async () => {
  const html = await render(view("laser_auto_toggle"), false);
  for (const part of HIDDEN) assert.doesNotMatch(html, part);
  assert.match(html, /data-adjust-strength/);
  assert.match(html, /Remove background/);
  const button = advanced(html);
  assert.match(button, /aria-expanded="false"/);
  assert.match(button, />Advanced</);
  assert.doesNotMatch(button, /data-state="delayed-open"|title=/, "no tooltip");
  assert.match(button, /data-changed-marker/);
  assert.match(html, /Changed: 1 step/);
  assert.match(html, /Adjustments of Photo 1/, "the group keeps its name");
  assert.doesNotMatch(html, /<h3[^>]*>Adjustments<\/h3>/, "no visible title");
  for (const name of ["Before and after", "Copy adjustments", "Paste adjustments", "Restore original"]) {
    assert.match(html, new RegExp(`aria-label="${name}"`));
  }
});

test("cb8k 41: folded, Photo shows the header and Strength; a clone its override row without a second label", async () => {
  const photo = await render(view("preset_photo"), false);
  for (const part of HIDDEN) assert.doesNotMatch(photo, part);
  assert.match(photo, /data-adjust-strength/);
  assert.doesNotMatch(photo, /Remove background/);
  assert.match(photo, /Changed: Preset/);
  const clone = await render(view("clone_own"), false);
  assert.match(clone, /role="radiogroup"[^>]*aria-label="Adjustments"/);
  assert.doesNotMatch(clone, /<span class="text-xs[^"]*">Adjustments<\/span>/, "customer review: no duplicate title");
  assert.ok(clone.indexOf('aria-label="Adjustments"') < clone.indexOf("data-adjust-strength"), "override row, then Strength");
});

test("cb8k 41, 42, 51: open, the block is the built block: strips, Strength, derived block, steps; no marker", async () => {
  for (const name of ["laser_auto_toggle", "preset_photo", "expert_steps", "clone_own"]) {
    const html = await render(view(name), true);
    const button = advanced(html);
    assert.match(button, /aria-expanded="true"/, name);
    assert.doesNotMatch(button, /data-changed-marker/, name);
    assert.match(html, HIDDEN[0], name);
    assert.match(html, HIDDEN[1], name);
    const controls = button.match(/aria-controls="([^"]+)"/)?.[1].split(" ") ?? [];
    assert.equal(controls.length, 2, name);
    for (const id of controls) assert.match(html, new RegExp(`id="${id.replace(/[:«»]/g, ".")}"`), `${name}: region ${id}`);
    const preset = html.search(HIDDEN[0]);
    const strength = html.indexOf("data-adjust-strength");
    if (strength > 0) assert.ok(preset < strength, `${name}: the strips above Strength`);
  }
  const expert = await render(view("expert_steps"), true);
  assert.match(expert, HIDDEN[3]);
  assert.match(expert, HIDDEN[4]);
  const photo = await render(view("preset_photo"), true);
  assert.match(photo, HIDDEN[2]);
});

test("cb8k 44, 45: one app-session state, folded at start; an Expert picture opens by itself without writing it", async () => {
  assert.equal(fold.advancedOpen(), false, "folded at start");
  const html = await render(view("expert_steps"), false);
  assert.match(advanced(html), /aria-expanded="true"/, "auto-open on mount");
  assert.match(html, HIDDEN[4]);
  assert.equal(fold.advancedOpen(), false, "the state is not written");
  // On mount: Expert opens; afterwards only an outside change to Expert opens; nothing folds.
  assert.equal(fold.autoOpen(null, true, false, false), true);
  assert.equal(fold.autoOpen(null, false, false, false), false);
  assert.equal(fold.autoOpen(false, true, false, false), true, "Paste, undo, Original's");
  assert.equal(fold.autoOpen(false, true, false, true), false, "a pick in the strip keeps it");
  assert.equal(fold.autoOpen(true, true, false, false), false, "a press that folded wins");
  assert.equal(fold.autoOpen(true, false, true, false), true, "leaving Expert never folds");
});

test("cb8k 46: a busy AI row stays in view folded, after a hairline, and is never drawn twice", async () => {
  // Under Photo (an Expert picture would open by itself).
  const ai = view("slice3_ai_steps");
  const busy = { ...ai, busyRows: [1], presets: ai.presets.map((p) => ({ ...p, pressed: p.key === "photo" })) };
  const folded = await render(busy, false);
  assert.match(folded, /aria-label="Steps in progress"/);
  assert.equal(folded.match(/data-adjust-row="/g)?.length, 1);
  assert.match(folded, /data-adjust-row="1"/);
  assert.doesNotMatch(folded, /aria-label="Adjustment steps"/);
  const open = await render(busy, true);
  assert.doesNotMatch(open, /Steps in progress/);
  assert.equal(open.match(/data-adjust-row="1"/g)?.length, 1, "only in the step list");
  // The row holding the focus stays until it blurs; a gone row is dropped.
  assert.deepEqual(fold.foldedRows({ ...busy, busyRows: [] }, 1).map((r) => r.index), [1]);
  assert.deepEqual(fold.foldedRows({ ...busy, busyRows: [2, 0] }, null).map((r) => r.index), [0, 2], "stack order");
  assert.deepEqual(fold.foldedRows({ ...busy, busyRows: [] }, 9), []);
});
