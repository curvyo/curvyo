// A `.curvyo` file handed over at launch is opened before the wasm module is loaded
// (`specs/0001-project-file-foundation` criterion 5, issue 807).
import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { whileBusy } from "../src/lib/whileBusy.ts";

const bindings = (await import(
  new URL("../src/wasm-bindings/curvyo_editor_wasm.js", import.meta.url).href
)) as {
  initSync: (options: { module: BufferSource }) => unknown;
  svg_busy_notice: (open: boolean, name: string) => string;
};
const WASM = new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url);

function stubPage(): Map<string, string> {
  const attributes = new Map<string, string>();
  Object.assign(globalThis, {
    document: {
      documentElement: {
        style: { cursor: "" },
        setAttribute: (name: string, value: string) => attributes.set(name, value),
        removeAttribute: (name: string) => attributes.delete(name),
      },
    },
    requestAnimationFrame: (run: () => void) => setTimeout(run, 0),
  });
  return attributes;
}

test("issue 807: a file that arrives before the wasm module waits for it, then opens", async () => {
  const attributes = stubPage();
  const shown: string[] = [];
  const notice = () => bindings.svg_busy_notice(true, "Plan.curvyo");
  assert.throws(notice, "the notice cannot be built before the module is loaded");

  let load = () => {};
  const ready = new Promise<void>((resolve) => {
    load = () => {
      bindings.initSync({ module: readFileSync(WASM) });
      resolve();
    };
  });
  let worked = false;
  const opening = whileBusy(() => ready, (text) => shown.push(text), 1024 * 1024, notice, () => {
    worked = true;
    return "opened";
  });
  await new Promise((resolve) => setTimeout(resolve, 20));
  assert.equal(worked, false);
  assert.equal(attributes.get("aria-busy"), "true", "the page is busy while it waits");

  load();
  assert.equal(await opening, "opened");
  assert.match(shown[0] ?? "", /Plan\.curvyo/);
  assert.equal(shown[1], "");
  assert.equal(attributes.has("aria-busy"), false);
});

test("issue 807: a module that does not load ends the busy state and reports", async () => {
  const attributes = stubPage();
  const failed = whileBusy(() => Promise.reject(new Error("no module")), () => {}, 10, () => "", () => "opened");
  await assert.rejects(failed, /no module/);
  assert.equal(attributes.has("aria-busy"), false);
});
