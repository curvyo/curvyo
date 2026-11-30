// Run with `npm test`. Every slider has the wheel (`specs/0168-slider-wheel/` criterion 12): a
// file that draws a `role="slider"` or `role="spinbutton"` calls `useSliderWheel` once for each.

import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { test } from "node:test";

function sources(dir: URL): URL[] {
  return readdirSync(dir).flatMap((name) => {
    const url = new URL(name, dir);
    if (statSync(url).isDirectory()) {
      return name === "wasm-bindings" ? [] : sources(new URL(`${name}/`, dir));
    }
    return /\.tsx$/.test(name) ? [url] : [];
  });
}

test("every file with a slider role calls useSliderWheel for each of them", () => {
  const found: string[] = [];
  for (const file of sources(new URL("../src/", import.meta.url))) {
    const text = readFileSync(file, "utf8")
      .split("\n")
      .filter((line) => !/^\s*(\*|\/\/|\/\*)/.test(line))
      .join("\n");
    const roles = text.match(/\srole="(slider|spinbutton)"/g)?.length ?? 0;
    if (roles === 0) {
      continue;
    }
    found.push(file.pathname.split("/src/")[1]);
    const calls = text.match(/useSliderWheel\(/g)?.length ?? 0;
    assert.ok(calls >= roles, `${file.pathname}: ${roles} slider role(s) but ${calls} useSliderWheel call(s)`);
  }
  // The five slider components and the colour picker's two; a rename shows up here.
  assert.ok(found.length >= 6, `only ${found.length} slider files found: ${found.join(", ")}`);
});
