import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));

test("S2-C13: the docs say a lock is not a safety device and name what gets past it", () => {
  const text = readFileSync(root("docs/guides/connector-settings.md"), "utf8").replace(/\s+/g, " ");
  assert.match(text, /not a safety device/);
  for (const bypass of ["console on the controller|controller's own console", "USB cable", "owner token", "tunnel"]) {
    assert.match(text, new RegExp(bypass), bypass);
  }
});

test("S2-C13: no text of the Machine pane calls a lock secure", () => {
  const dir = root("frontend/src/components/machinePane");
  const files = readdirSync(dir).map((name) => `${dir}/${name}`);
  files.push(root("frontend/src/lib/machineSettingsView.ts"), root("frontend/src/lib/machineSetupView.ts"));
  for (const file of files) {
    assert.doesNotMatch(readFileSync(file, "utf8"), /\bsecur/i, file);
  }
});
