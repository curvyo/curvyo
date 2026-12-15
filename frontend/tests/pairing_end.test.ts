// b2a UX third pass, S5a, S5b and S6: what the browser saw, as tests. Pure steps are loaded as
// they are; the markup is rendered on the server (the method of `cloudAccessUi.test.ts`).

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
let end: Loaded;
let api: Loaded;
let blocks: Loaded;
let devicesBlock: Loaded;
let lines: Loaded;
let cloud: Loaded;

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
  end = await server.ssrLoadModule("/src/lib/pairingEnd.ts");
  api = await server.ssrLoadModule("/src/lib/devicesApi.ts");
  blocks = await server.ssrLoadModule("/src/components/panel/PairingBlocks.tsx");
  devicesBlock = await server.ssrLoadModule("/src/components/panel/MyDevicesBlock.tsx");
  lines = await server.ssrLoadModule("/src/components/panel/CloudAccessLines.tsx");
  cloud = await server.ssrLoadModule("/src/lib/cloudAccess.ts");
});

after(async () => {
  await server.close();
});

const html = (element: unknown): string => dom.renderToString(element as never);

const ACCESS = {
  kind: "login-required",
  word: "Login required",
  state: "Login required",
  line: "This cloud requires a login. Sign in to keep syncing. Your work stays on this device.",
  signInAgain: false,
};

test("S5a: the group alert is quiet through the whole sequence the browser showed", () => {
  // The group alert appears while the pairing is in its code step, and only then is marked refused.
  const sequence = [{ phase: "code" }, { phase: "compare" }, { phase: "failed", problem: "not-added" }];
  for (const step of sequence) {
    assert.equal(end.accessAlertQuiet(step), true, step.phase);
  }
  assert.equal(end.accessAlertQuiet(null), false, "no pairing block: the alert announces");
});

test("S5a: the access alert mounted beside an open pairing block is not assertive", () => {
  cloud.forgetAnnouncements();
  const alert = (quiet: boolean) =>
    html(react.createElement(lines.AccessAlert as never, { access: ACCESS, scope: "group", quiet } as never));
  assert.ok(!alert(end.accessAlertQuiet({ phase: "code" })).includes('role="alert"'));
  assert.ok(alert(end.accessAlertQuiet(null)).includes('role="alert"'));
});

test("S5b: the reason is stored when the pairing ends and kept on later views", () => {
  const failed = { phase: "failed", problem: "not-added", text: "Pairing stopped." };
  const ended = end.stampRefusal(failed, { phase: "pairing" }, true);
  assert.equal(ended.reason, "login-required");
  // The access state clears on the re-check: the flag is false then, the view does not change.
  const later = end.stampRefusal({ ...failed }, ended, false);
  assert.deepEqual(later, ended);
  // A failure for another reason carries none; a view before the end is untouched.
  assert.equal(end.stampRefusal(failed, { phase: "pairing" }, false).reason, undefined);
  assert.equal(end.stampRefusal({ phase: "pairing" }, null, true).reason, undefined);
});

function openerHtml(view: Record<string, unknown>, access: unknown): string {
  const devices = { view: { access }, cancelPairing: () => undefined, closePairing: () => undefined, addDevice: () => undefined };
  return html(react.createElement(blocks.OpenerBlock as never, { devices, view, server: "cloud.lan" } as never));
}

test("S5b: the panel keeps the add-rooms sentence and no New code after the access state cleared", () => {
  const failed = { phase: "failed", problem: "not-added", text: "Could not add Chrome on Linux. Pairing stopped." };
  const view = end.stampRefusal(failed, { phase: "pairing" }, true);
  const withAccess = openerHtml(view, ACCESS);
  const cleared = openerHtml(view, null);
  assert.equal(cleared, withAccess, "the markup does not depend on the live access state");
  assert.match(cleared, /requires a login to add rooms/);
  assert.ok(!cleared.includes("New code"));
  assert.ok(!cleared.includes("Pairing stopped."));
  // A pairing that failed for another reason still offers a new code.
  assert.ok(openerHtml(failed, null).includes("New code"));
});

const row = (seen: string, own = true) => ({ member: own ? "" : "b", label: "d", fingerprint: "", own, seen });
const group = (...rows: unknown[]) => ({ rows, workspaces: [] });

test("S6: a re-check in progress keeps the own row's last word, and only for a short time", () => {
  const before = group(row("Login required"), row("Online", false));
  const blank = group(row(""), row("Online", false));
  const kept = api.keepLastWord(before, blank, 1000, 2000);
  assert.equal(kept.rows[0].seen, "Login required");
  assert.equal(kept.rows[1].seen, "Online");
  assert.equal(api.keepLastWord(before, blank, null, 2000), blank, "no re-check: the blank word shows");
  assert.equal(api.keepLastWord(before, blank, 1000, 1000 + api.RECHECK_KEEP_MS), blank, "after the keep time");
  const admitted = { ...blank, online: true };
  assert.equal(api.keepLastWord(before, admitted, 1000, 2000), admitted, "an admitted group drops the refusal word at once");
  const changed = group(row("Online"));
  assert.equal(api.keepLastWord(before, changed, 1000, 2000), changed, "a new word replaces the old one");
});

test("S6: the state line is always in the markup, empty without a word", () => {
  const line = (word: string) =>
    html(react.createElement(devicesBlock.DeviceStateLine as never, { word } as never)).replace(/<!-- -->/g, "");
  assert.match(line("Login required"), /<p[^>]*role="status"[^>]*aria-live="polite"[^>]*>Login required<\/p>/);
  assert.match(line(""), /<p[^>]*role="status"[^>]*aria-live="polite"[^>]*><\/p>/);
});

test("D: a group built again keeps the device name of the one it replaces", () => {
  const view = (label: string) => JSON.stringify({ rows: [{ own: false, label: "Other" }, { own: true, label }] });
  assert.equal(api.ownLabelToKeep(view("navi")), "navi");
  assert.equal(api.ownLabelToKeep(view("A device")), "", "Rust's fallback is no name");
  assert.equal(api.ownLabelToKeep("not json"), "");
  assert.equal(api.ownLabelToKeep(JSON.stringify({ rows: [] })), "");
});

test("C: one alert only when the cloud refused the pairing's group", () => {
  assert.equal(end.accessAlertShown({ phase: "failed", problem: "not-added", reason: "login-required" }), false);
  assert.equal(end.accessAlertShown({ phase: "failed", problem: "not-added" }), true);
  assert.equal(end.accessAlertShown({ phase: "code" }), true);
  assert.equal(end.accessAlertShown(null), true);
});
