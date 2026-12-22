// Start over, Start with an empty cloud space and the Old cloud space row (`specs/yccg-cloud/ux-notes.md` 17.7,
// 17.8, 17.13), rendered on the server through the vite harness with the wasm module for the words (the method of
// `accountUi.test.ts`).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
// biome-ignore lint/suspicious/noExplicitAny: modules loaded by the bundler at run time
type Loaded = any;

let server: Server;
let react: Loaded;
let dom: Loaded;
let tooltip: Loaded;

before(async () => {
  const storage = { length: 0, key: () => null, getItem: () => null, setItem: () => undefined, removeItem: () => undefined };
  Object.defineProperty(globalThis, "window", {
    value: {
      location: { search: "", protocol: "http:", hostname: "localhost" },
      crypto: globalThis.crypto,
      localStorage: storage,
      setTimeout: globalThis.setTimeout,
      clearTimeout: globalThis.clearTimeout,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    },
    configurable: true,
    writable: true,
  });
  Object.defineProperty(globalThis, "localStorage", { value: storage, configurable: true, writable: true });
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  const bindings = (await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js")) as Loaded;
  await bindings.default({
    module_or_path: readFileSync(new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url)),
  });
  react = await import("react");
  dom = await import("react-dom/server");
  tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
});

after(async () => {
  await server.close();
});

const noop = () => undefined;
const OLD = { rooms: 4, bytes: 1_200_000_000, lastWrite: 1_796_256_000, backups: 1, groups: [] };
const REFUSED = { "start-over": "", "delete-old": "" };
const IDLE = { "start-over": false, "delete-old": false };

function api(over: Record<string, unknown> = {}) {
  return {
    name: "Marc",
    offered: false,
    continuation: false,
    starting: false,
    held: false,
    notStarted: "",
    returnAlert: "",
    old: null,
    oldRow: false,
    deleteAlert: "",
    refused: REFUSED,
    busy: IDLE,
    begin: noop,
    continueEmpty: noop,
    status: "",
    ...over,
  };
}

async function render(file: string, name: string, props: Record<string, unknown>) {
  const loaded = await server.ssrLoadModule(`/src/components/panel/${file}.tsx`);
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded[name] as never, props as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

async function block(startOver: Record<string, unknown>) {
  const view = {
    me: { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin: false },
    providers: [],
    busy: null,
    alert: null,
    ended: false,
    still: "",
    signingOut: false,
    name: "Marc",
  };
  return render("AccountBlock", "AccountBlockView", {
    view,
    onSignIn: noop,
    onSignOut: noop,
    onSignOutEverywhere: noop,
    startOver,
  });
}

test("the Old cloud space row: its label, the button, the numbers only as a description", async () => {
  const html = await render("OldSpaceRow", "OldSpaceRow", { startOver: api({ old: OLD, oldRow: true }) });
  assert.match(html, /role="group"[^>]*aria-label="Old cloud space"/);
  assert.match(html, /Delete old cloud space/);
  assert.match(html, /aria-description="4 rooms, 1\.2 GB, last changed [0-9]{1,2} [A-Z][a-z]{2} 2026\. Stored until you delete them\."/);
  // no hint or status line: the numbers are not visible text
  assert.ok(!html.includes("</span><p"), "no line under the label");
  assert.ok(!/>4 rooms/.test(html));
});

test("the row shows the outcome of a return under its button", async () => {
  const text = "Could not delete all of your old cloud space. Try again to delete what is left.";
  const html = await render("OldSpaceRow", "OldSpaceRow", { startOver: api({ old: OLD, oldRow: true, deleteAlert: text }) });
  assert.ok(html.includes(text));
  assert.match(html, /role="alert"/);
});

test("Start over under the honest text is the destructive button with its words", async () => {
  const html = await render("StartOverForm", "StartOverForm", { startOver: api({ offered: true }) });
  assert.match(html, /<button[^>]*data-variant="destructive"[^>]*data-start-over=""/);
  assert.ok(html.includes("Start over with an empty cloud space"));
  assert.ok(!html.includes("Sign in and start over"), "the confirm opens on the press");
});

test("state S: the continuation sits above the Restore row and has its tooltip as description", async () => {
  const html = await block(api({ continuation: true, old: OLD, oldRow: true }));
  assert.match(html, /data-start-empty=""/);
  assert.ok(html.includes("Start with an empty cloud space"));
  assert.ok(html.includes("Makes this browser the first of your new devices. Your old cloud space stays as it is."));
  assert.ok(html.includes("Old cloud space"));
  assert.ok(html.indexOf("data-start-empty") < html.indexOf("Old cloud space"));
  assert.ok(!html.includes("Sign in and start over"));
});

test("the continuation reads Starting... and is busy; a refusal is one alert with the retry", async () => {
  const running = await block(api({ continuation: true, starting: true }));
  assert.match(running, /<button[^>]*aria-busy="true"[^>]*data-start-empty=""|<button[^>]*data-start-empty=""[^>]*aria-busy="true"/);
  assert.ok(running.includes("Starting..."));
  assert.ok(!running.includes('role="alert"'));
  const line = "This browser could not start your new devices: not connected. Your old cloud space stays as it is.";
  const refused = await block(api({ continuation: true, notStarted: line }));
  assert.ok(refused.includes(line));
  assert.ok(refused.includes("Start with an empty cloud space"));
  assert.equal((refused.match(/role="alert"/g) ?? []).length, 1);
});

test("the old space row counts workspaces and device lists apart, with no ids or names", async () => {
  const group = "ab".repeat(16);
  const html = await render("OldSpaceRow", "OldSpaceRow", {
    startOver: api({ old: { ...OLD, rooms: 3, groups: [group] }, oldRow: true }),
  });
  assert.ok(html.includes("2 workspaces and your device list, 1.2 GB"), html);
  assert.ok(!html.includes("3 rooms") && !html.includes(group));
});

test("a Start over outcome is one alert under the Restore area; nothing shows without a startOver", async () => {
  const line = "Sign-in did not complete. Nothing changed.";
  const html = await block(api({ returnAlert: line }));
  assert.ok(html.includes(line));
  const plain = await block(api());
  assert.ok(!plain.includes("Old cloud space"));
  assert.ok(!plain.includes("Start with an empty cloud space"));
  assert.ok(!plain.includes('role="alert"'));
});

test("M1: Start over's line in another tab does not say that nothing changed: the old space is set aside by then", async () => {
  const { startOverTexts } = (await server.ssrLoadModule("/src/lib/startOverText.ts")) as { startOverTexts: () => { otherTab: string } };
  const line = startOverTexts().otherTab;
  assert.equal(line, "This device is open in another tab. Close the other tab, then try again.");
  const html = await block(api({ continuation: true, old: OLD, oldRow: true, notStarted: line }));
  assert.ok(html.indexOf("data-start-empty") < html.indexOf(line) && html.indexOf(line) < html.indexOf("Old cloud space"));
});
