import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

// The UX review of `specs/0140-laser-positioning` (2026-12-31): the Anchor's look and keys
// (LP21, LP23), the Start block's order (LP21, section 8), the "Start point is missing" check
// (LP20), the focus after Add point (LP12) and the point pick's notes (LP19). The pure rules are
// loaded through vite; the components are checked in their source, as no window renders them here.

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});
after(async () => {
  await server.close();
});

const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

test("LP23: the Anchor's keys move the focus by the 3 x 3 layout without wrapping", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const target = view.anchorFocusTarget as (index: number, key: string) => number | null;
  assert.equal(target(0, "ArrowRight"), 1);
  assert.equal(target(2, "ArrowRight"), 2, "no wrap at the row's end");
  assert.equal(target(3, "ArrowLeft"), 3, "no wrap at the row's start");
  assert.equal(target(4, "ArrowUp"), 1);
  assert.equal(target(1, "ArrowUp"), 1, "no wrap at the top");
  assert.equal(target(4, "ArrowDown"), 7);
  assert.equal(target(7, "ArrowDown"), 7, "no wrap at the bottom");
  assert.equal(target(5, "Home"), 0);
  assert.equal(target(5, "End"), 8);
  assert.equal(target(4, "a"), null, "any other key is not the grid's");
});

test("LP20: the Start point check opens the point pick while the linked point is missing", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const pick = view.startCheckPick as (start: unknown) => "point" | "start";
  const point = (missing: boolean) => ({ options: [], selected: missing ? null : 0, missing, notice: null });
  assert.equal(pick({ value: "stored_point", point: point(true) }), "point");
  assert.equal(pick({ value: "stored_point", point: point(false) }), "start");
  assert.equal(pick({ value: "user_origin", point: null }), "start");
  assert.equal(pick(null), "start");
  const group = source("components/panel/OutputGroup.tsx");
  assert.match(group, /startCheckPick\(start\) === "point"/);
  assert.match(source("components/panel/StartPointPick.tsx"), /openRequest=\{openRequest\}/);
});

test("LP21: the Anchor has the Reference control's look, the grid first, the label and value right of it", () => {
  const grid = source("components/panel/AnchorGrid.tsx");
  assert.doesNotMatch(grid, /bg-white/, "no fixed colour");
  assert.match(grid, /--toolbar-icon-active-bg/);
  assert.match(grid, /--toolbar-icon-active-fg/);
  assert.match(grid, /size-6/, "24px cells");
  assert.match(grid, /width="14" height="14"/, "the 14px square outline");
  assert.ok(grid.indexOf('role="group"') < grid.indexOf(">Anchor<"), "the grid comes before its label");
});

test("LP23: Space or Enter toggles on key down, a held key once, and the focus stays on the cell", () => {
  const grid = source("components/panel/AnchorGrid.tsx");
  assert.match(grid, /event\.key === "Enter" \|\| event\.key === " "/);
  assert.match(grid, /event\.repeat/);
  assert.match(grid, /event\.detail > 0/, "only a pointer press returns the focus to the canvas");
});

test("LP21, section 8: the Anchor sits under the User origin X and Y row", () => {
  const group = source("components/panel/OutputGroup.tsx");
  assert.ok(group.indexOf("<UserOriginRow") < group.indexOf("<AnchorGrid"));
  assert.ok(group.indexOf("<StartPointPick") < group.indexOf("<AnchorGrid"));
});

test("LP12: after the add line is kept or cancelled the focus returns to Add point", () => {
  const block = source("components/panel/PagePointsBlock.tsx");
  assert.match(block, /addButton\.current\?\.querySelector\("button"\)\?\.focus\(\)/);
  assert.match(source("components/machinePane/PointRow.tsx"), /twoLine/);
});

test("LP19: the picked option keeps its note beside the check", () => {
  const pick = source("components/panel/OutputPick.tsx");
  assert.match(pick, /option\.note \? \(\s*<span className="shrink-0 text-\[11px\]">\{option\.note\}<\/span>\s*\) : null\}\s*\{checked \?/);
});
