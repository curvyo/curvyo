import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

// `specs/0140-laser-positioning` slice 2: the Start point pick and the Anchor. The decoder is
// loaded through vite as the other output tests do; the components are checked in their source
// because no window renders them here.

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

const base = () => {
  const file = new URL("../../curvyo-editor-wasm/tests/fixtures/output_view/empty.json", import.meta.url);
  return (JSON.parse(readFileSync(file, "utf8")) as { output: Record<string, unknown> }).output;
};

type Decoded = { start: { value: string; point: unknown; anchor: unknown; options: { value: string }[] } | null } | null;

test("LP18 to LP21: the Start view decodes the stored point, the point pick and the anchor", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const decode = view.decodeOutputGroup as (value: unknown) => Decoded;
  const start = (base().start ?? {}) as Record<string, unknown>;
  const read = decode({
    ...base(),
    start: {
      ...start,
      value: "stored_point",
      options: [{ value: "machine_origin", label: "Machine origin" }, { value: "stored_point", label: "Stored point" }],
      point: {
        options: [{ name: "Sensor", note: "Profile" }, { name: "Jig", note: "Page" }],
        selected: 1,
        missing: false,
        notice: "Work offset unknown, taken as 0.",
      },
      anchor: { pressed: "bottom_left" },
    },
  });
  assert.equal(read?.start?.value, "stored_point");
  assert.deepEqual(read?.start?.point, {
    options: [{ name: "Sensor", note: "Profile" }, { name: "Jig", note: "Page" }],
    selected: 1,
    missing: false,
    notice: "Work offset unknown, taken as 0.",
  });
  assert.deepEqual(read?.start?.anchor, { pressed: "bottom_left" });
  const gone = decode({ ...base(), start: { ...start, value: "stored_point", options: [], point: { options: [], missing: true }, anchor: { pressed: null } } });
  assert.deepEqual(gone?.start?.point, { options: [], selected: null, missing: true, notice: null });
  assert.deepEqual(gone?.start?.anchor, { pressed: null }, "none pressed");
  const plain = decode({ ...base(), start });
  assert.equal(plain?.start?.point, null);
  assert.equal(plain?.start?.anchor, null);
});

test("LP21: the nine anchors have their names in grid order", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const keys = view.ANCHOR_KEYS as string[];
  const names = view.ANCHOR_NAMES as Record<string, string>;
  assert.deepEqual(
    keys.map((key) => names[key]),
    ["Top left", "Top centre", "Top right", "Left middle", "Centre", "Right middle", "Bottom left", "Bottom centre", "Bottom right"],
  );
});

test("LP21, LP22: the anchor is a named group of toggle buttons with a roving stop and arrow keys", () => {
  const grid = source("components/panel/AnchorGrid.tsx");
  assert.match(grid, /role="group"\s+aria-label="Anchor"/);
  assert.match(grid, /aria-pressed=\{on\}/);
  assert.match(grid, /tabIndex=\{index === stop \? 0 : -1\}/);
  assert.match(grid, /onPress\(on \? "" : key\)/, "pressing the pressed one releases it");
  // The arrow, Home and End targets are `anchorFocusTarget` (UX review 2026-12-31, `ux_review_0140.test.ts`).
  assert.match(grid, /anchorFocusTarget\(index, event\.key\)/);
  const keys = source("lib/outputView.ts");
  for (const key of ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"]) assert.match(keys, new RegExp(`case "${key}"`));
});

test("LP20, LP20a: the point pick reads Point missing and shows the work offset notice", () => {
  const pick = source("components/panel/StartPointPick.tsx");
  assert.match(pick, /POINT_MISSING = "Point missing"/);
  assert.match(pick, /label="Point"/);
  assert.match(pick, /view\.notice === null/);
  const group = source("components/panel/OutputGroup.tsx");
  assert.match(group, /setWorkOffset\(offsetX, offsetY\)/);
  assert.match(group, /start\.anchor === null/);
});
