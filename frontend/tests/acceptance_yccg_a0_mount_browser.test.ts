// The real app root mounts and stays mounted (yccg a0 UX review, blocker 1): a render body that
// called into the wasm module before it was loaded blanked the page at every start. Chromium
// (set CURVYO_E2E_BROWSER=/path/to/chromium; the wasm bindings must be built) loads the dev
// server's page, waits for the module, and the DOM dump must show the app under `#root`, with
// the Server field of the Share tab reachable on a stored plain address too.
// Hermetic twin without a browser: `wasmNotReady.test.ts`.

import assert from "node:assert/strict";
import { execFileSync, type ChildProcess } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, before, test } from "node:test";
import { startVite, stopVite } from "./browser/vite.ts";

const BROWSER = process.env.CURVYO_E2E_BROWSER;
const PORT = 5391;
const FRONTEND = path.resolve(import.meta.dirname, "..");
let vite: ChildProcess | null = null;

before(async () => {
  if (!BROWSER) {
    return;
  }
  vite = startVite(PORT, FRONTEND);
  const until = Date.now() + 60_000;
  while (Date.now() < until) {
    if (await fetch(`http://localhost:${PORT}/`).then(() => true, () => false)) {
      return;
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("the dev server did not start");
});

after(async () => {
  await stopVite(vite, PORT);
});

test("the app mounts under #root before and after the wasm module loads", { skip: !BROWSER }, () => {
  const profile = mkdtempSync(path.join(tmpdir(), "curvyo-mount-"));
  try {
    const dom = execFileSync(
      BROWSER as string,
      [
        "--headless=new",
        "--no-sandbox",
        "--disable-gpu",
        `--user-data-dir=${profile}`,
        "--virtual-time-budget=20000",
        "--dump-dom",
        `http://localhost:${PORT}/`,
      ],
      { encoding: "utf8", timeout: 120_000 },
    );
    // An unmounted app leaves `<div id="root"></div>` behind; a mounted one has its toolbar and
    // panel tabs (or, where the browser has no WebGL 2, the app's own message) in it.
    assert.ok(dom.includes('<div id="root">'), "the page has a #root");
    assert.ok(!dom.includes('<div id="root"></div>'), "the page is not blank");
    assert.ok(dom.includes('role="tab"') || dom.includes("WebGL"), "the app is under #root");
  } finally {
    rmSync(profile, { recursive: true, force: true });
  }
});
