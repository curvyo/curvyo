import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

// `specs/0140-laser-positioning` slice 5 (criterion 14, `ux-notes.md` LP25, LP26): the offers
// decoder, loaded through vite, and the button and its places checked in their source, as
// `page_points_0140.test.ts` does, because no window renders them here.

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

test("C14: the offers decode by fixture id and anything that is not an offer is left out", async () => {
  const view = await server.ssrLoadModule("/src/lib/fixturesView.ts");
  const decode = view.decodeUseAsPoint as (text: string) => Map<string, { list: string; full: boolean }>;
  const offers = decode(
    JSON.stringify({
      a: { list: "page", full: false },
      b: { list: "profile", full: true },
      c: { list: "elsewhere", full: false },
      d: { list: "page" },
      e: 3,
    }),
  );
  assert.deepEqual([...offers.keys()], ["a", "b"]);
  assert.deepEqual(offers.get("b"), { list: "profile", full: true });
  assert.equal(decode("not json").size, 0);
  assert.equal(decode("[]").size, 0);
});

test("LP25: the button ends the unfolded body of a pin and of a grid, named after its fixture", () => {
  const button = source("components/workbench/UseAsPointButton.tsx");
  assert.match(button, /MapPinPlus/);
  assert.match(button, /Use as reference point/);
  assert.match(button, /aria-label=\{label\}/);
  assert.match(button, /`Use \$\{row\.name\} as reference point`/);
  assert.match(button, /offer === undefined\) return null/, "absent when the session offers none");
  assert.match(source("components/workbench/PinScrewBody.tsx"), /<UseAsPointButton row=\{row\} api=\{api\} \/>\s*<\/div>/);
  assert.match(source("components/workbench/FixtureBody.tsx"), /<PaddingFields[^\n]*\/>\s*<UseAsPointButton row=\{row\} api=\{api\} \/>/);
});

test("LP26: greyed at 100 points with its cause, one status sentence, a copy through the session", () => {
  const button = source("components/workbench/UseAsPointButton.tsx");
  assert.match(button, /aria-disabled=\{offer\.full \|\| undefined\}/);
  assert.match(button, /100 points at most/);
  assert.match(button, /role="status" className="sr-only"/);
  assert.match(source("hooks/useFixtureSets.ts"), /use_fixture_as_reference_point\(id, Date\.now\(\)\)/);
  assert.match(source("hooks/useFixtures.ts"), /fixture_point_offers_json\(\)/);
});
