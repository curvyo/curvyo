// Initialises the wasm module for a node test that reaches `src/lib/sliderCurve.ts` (the curves of
// the log sliders live in Rust). Import it first: `import "./support/wasm.ts";`. It needs
// `npm run build:wasm`, which the gate runs before `npm test`; without the build it throws with
// that hint instead of failing deep inside a slider.

import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

import { initSync } from "../../src/wasm-bindings/curvyo_editor_wasm.js";

const WASM = path.resolve(import.meta.dirname, "..", "..", "src", "wasm-bindings", "curvyo_editor_wasm_bg.wasm");

if (!existsSync(WASM)) {
  throw new Error("the wasm module is not built: run `npm run build:wasm` first");
}
initSync({ module: readFileSync(WASM) });

/** Initialises the module a Vite dev server loads through `ssrLoadModule`: that graph holds its own
 * copy of the bindings, which the import above did not reach. Call it once after the server is up. */
export async function initWasmIn(server: { ssrLoadModule: (id: string) => Promise<Record<string, unknown>> }): Promise<void> {
  const copy = (await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js")) as {
    initSync: (options: { module: BufferSource }) => unknown;
  };
  copy.initSync({ module: readFileSync(WASM) });
}
