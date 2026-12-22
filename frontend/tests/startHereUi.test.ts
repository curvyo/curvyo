// Start in this browser (`specs/yccg-cloud/ux-notes.md` 19, criterion 133), rendered on the server
// through the vite harness with the wasm module for the words (the method of `startOverUi.test.ts`).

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
const CONFIRM =
  "Start in this browser? Keycloak asks you to sign in once more. This browser then becomes the first of your devices, and only it holds the keys to your documents until you make a recovery code, back up with a passkey or add another device.";
const ALREADY =
  "Your account has devices already, so this browser did not start its own. Nothing changed here. Press Restore my devices to join them.";

function here(over: Record<string, unknown> = {}) {
  return {
    show: "button",
    first: "",
    tabReason: "",
    provider: "Keycloak",
    line: "",
    refused: "",
    already: false,
    busy: false,
    held: false,
    status: "",
    press: noop,
    cancel: noop,
    start: noop,
    toAction: false,
    actionFocused: noop,
    ...over,
  };
}

/** The slot's link and restore as a browser that is not linked and an account with a group have them. */
const LINK = { shown: true, linked: false, oldGroup: false, accountHasNoGroup: true, admin: true, state: { phase: "idle", alert: null, asked: null, settled: false } };
const RESTORE = { api: { form: null, running: false, joinedStatus: "", open: noop }, backup: {}, server: "wss://cloud.lan", joinFocus: noop, reason: "" };

function code(over: Record<string, unknown> = {}) {
  return {
    rows: [],
    reason: "",
    form: { where: "account", step: 1, code: "ABCDE-FGHJK-MNPQR-STVWX-YZ2345", replaces: false, typed: "", caret: 0, saving: false, error: "", copied: false, ...over },
    removing: false,
    cancel: noop,
    next: noop,
    back: noop,
    copy: noop,
    saveFile: noop,
  };
}

async function block(props: Record<string, unknown>) {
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
  const loaded = await server.ssrLoadModule("/src/components/panel/AccountBlock.tsx");
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded.AccountBlockView as never, { view, onSignIn: noop, onSignOut: noop, onSignOutEverywhere: noop, ...props } as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'") as string;
}

const tag = (html: string, mark: string) => html.match(new RegExp(`<button[^>]*${mark}[^>]*>`))?.[0] ?? "";

test("133a: the button sits under the provider line, above Sign out, with its tooltip as description", async () => {
  const html = await block({ startHere: here() });
  assert.match(tag(html, "data-start-here"), /aria-description="Makes this browser the first of your devices\."/);
  assert.doesNotMatch(tag(html, "data-start-here"), / aria-disabled=/);
  assert.ok(html.indexOf("Keycloak") < html.indexOf("data-start-here"));
  assert.ok(html.indexOf("data-start-here") < html.indexOf("data-account-sign-out"));
  assert.ok(!html.includes('role="alert"'));
  assert.ok(!html.includes(">Makes this browser"), "no standing hint text");
});

test("133a: nothing of it where the slot says none", async () => {
  const html = await block({ startHere: here({ show: "none" }) });
  assert.ok(!html.includes("Start in this browser"));
});

test("133a: greyed in a tab that is not the browser's device, with its reason", async () => {
  const reason = "This device is open in another tab.";
  const html = await block({ startHere: here({ tabReason: reason }) });
  assert.match(tag(html, "data-start-here"), /aria-disabled="true"/);
  assert.ok(tag(html, "data-start-here").includes(`aria-description="${reason}"`));
});

test("133c: the confirm says who holds the keys, and offers Cancel and the act; no typed name", async () => {
  const html = await block({ startHere: here({ show: "confirm" }) });
  assert.ok(html.includes(`aria-label="${CONFIRM}"`), html);
  assert.ok(html.indexOf(">Cancel") < html.lastIndexOf(">Start in this browser"));
  assert.ok(!html.includes("<input"));
  const busy = await block({ startHere: here({ show: "confirm", busy: true }) });
  assert.equal((busy.match(/aria-busy="true"/g) ?? []).length, 1);
  assert.ok((busy.match(/aria-disabled="true"/g) ?? []).length >= 2, "Cancel waits with the act");
});

test("a refusal at the start stands under the confirm, an outcome under the button", async () => {
  const full = "Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed.";
  const confirm = await block({ startHere: here({ show: "confirm", refused: full }) });
  assert.ok(confirm.lastIndexOf(full) > confirm.lastIndexOf(">Start in this browser"));
  const line = "Sign-in did not complete. Nothing changed. Try again.";
  const returned = await block({ startHere: here({ line }) });
  assert.ok(returned.indexOf(line) > returned.indexOf("data-start-here"));
  for (const html of [confirm, returned]) {
    assert.equal((html.match(/role="alert"/g) ?? []).length, 1);
  }
});

test("Starting... is one busy control: no Link row, no Restore entry, no line", async () => {
  const html = await block({ startHere: here({ show: "starting", held: true, line: "x" }), link: LINK, restore: RESTORE });
  assert.match(tag(html, "data-start-here"), /aria-busy="true"/);
  assert.ok(html.includes("Starting..."));
  assert.ok(!html.includes("data-account-link") && !html.includes("data-restore-open") && !html.includes('role="alert"'));
});

test("133d: the recovery code follows in the same slot, with Not now in place of Cancel", async () => {
  const html = await block({ startHere: here({ show: "code" }), recovery: code(), link: LINK });
  assert.match(html, /role="group"[^>]*aria-label="Make a recovery code"/);
  assert.ok(html.includes("Not now") && !html.includes("Cancel"));
  assert.ok(html.includes("ABCDE"));
  assert.ok(!html.includes("data-start-here") && !html.includes("data-account-link"));
  const second = await block({ startHere: here({ show: "code" }), recovery: code({ step: 2 }) });
  assert.ok(!second.includes("Not now") && !second.includes("ABCDE"));
});

test("133e: the account has devices: the line stands under Restore my devices", async () => {
  const html = await block({ startHere: here({ show: "none", already: true }), restore: RESTORE });
  assert.ok(html.indexOf("data-restore-open") < html.indexOf(ALREADY));
  assert.ok(!html.includes("cloud admin"));
  assert.equal((html.match(/role="alert"/g) ?? []).length, 1);
});

test("S2: Join waits while a founding runs, with Starting... as its reason", async () => {
  const loaded = await server.ssrLoadModule("/src/components/panel/ShareInviteJoin.tsx");
  const join = (props: Record<string, unknown>) =>
    dom.renderToString(
      react.createElement(
        tooltip.TooltipProvider as never,
        null,
        react.createElement(loaded.JoinEntry as never, { collab: { view: {}, name: "ada" }, server: "wss://cloud.lan", ...props } as never),
      ) as never,
    ) as string;
  assert.match(tag(join({ held: "Starting..." }), "data-join-open"), /aria-disabled="true".*aria-description="Starting\.\.\."|aria-description="Starting\.\.\.".*aria-disabled="true"/);
  assert.doesNotMatch(tag(join({}), "data-join-open"), / aria-disabled=/);
  // A pairing or an open field behind it draws no Connect while held.
  const devices = { tabReason: "", view: null, pairing: { opener: false, view: { phase: "failed", problem: "wrong" } } };
  assert.ok(!join({ held: "Starting...", devices }).includes("Connect"));
});

test("the sentences of every outcome are Rust's, word for word", async () => {
  const { firstText, hereAlertText, hereNotStartedText } = await server.ssrLoadModule("/src/lib/startHereText.ts") as Loaded;
  const said = (alert: unknown) => hereAlertText(alert, "Keycloak", "marc");
  assert.equal(said({ kind: "incomplete" }), "Sign-in did not complete. Nothing changed. Try again.");
  assert.equal(said({ kind: "otherAccount" }), "You signed in as another account. Nothing changed. Try again as marc.");
  assert.equal(said({ kind: "notFresh" }), "Keycloak did not ask for your sign-in again. Nothing changed. Sign out at Keycloak, then try again.");
  assert.equal(said({ kind: "unreachable" }), "Cannot reach Keycloak. Nothing changed. Try again later.");
  assert.equal(said({ kind: "throttled", wait: 240 }), "Too many sign-in attempts from this network. Try again in 4 minutes. Nothing changed.");
  assert.equal(said({ kind: "full", hasOld: false }), "Your account's storage on this cloud is full: ask your cloud admin for more. Nothing changed.");
  assert.equal(said({ kind: "notConnected" }), "Not connected. Try again when connected.");
  assert.equal(said({ kind: "failed" }), "Could not start in this browser. Nothing changed. Try again.");
  assert.equal(hereNotStartedText("not-connected"), "This browser could not start your devices: not connected. Nothing was linked to your account. Try again.");
  assert.ok(hereNotStartedText("keys").startsWith("This browser could not store the keys of your devices"));
  assert.equal(firstText("start-here"), "Press Start in this browser in the Share tab first.");
  assert.equal(firstText("restore"), "Press Restore my devices in the Share tab first.");
  assert.equal(firstText("none"), "");
});

test("M1: the other tab's line stands under the greyed button", async () => {
  const { startHereTexts } = (await server.ssrLoadModule("/src/lib/startHereText.ts")) as Loaded;
  const line = startHereTexts().otherTab;
  assert.equal(line, "This device is open in another tab. Nothing changed. Close the other tab, then try again.");
  const html = await block({ startHere: here({ tabReason: "This device is open in another tab.", line }) });
  assert.match(tag(html, "data-start-here"), /aria-disabled="true"/);
  assert.ok(html.indexOf(line) > html.indexOf("data-start-here"));
  const free = await block({ startHere: here({ line }) });
  assert.doesNotMatch(tag(free, "data-start-here"), / aria-disabled=/, "this tab has the lock: the button is free");
});

test("N1, S2: the greyed reason stands directly under Add device, above Restore my devices", async () => {
  const loaded = await server.ssrLoadModule("/src/components/panel/MyDevicesBlock.tsx");
  const reason = "Press Restore my devices in the Share tab first.";
  const devices = {
    view: null, pairing: null, deviceName: "Firefox", browser: true, browserLines: [], justPaired: "", offered: [], decisions: [], syncAlerts: [],
    syncProgress: "", tabReason: "", pairReason: "", address: { groupPlain: "", workspacePlain: "", form: null }, library: { askFirstSync: false },
    restore: { form: null, running: false, joinedStatus: "", open: noop },
  };
  const backup = { backedUp: false, available: false, busy: "", message: null, plainRestore: null, forget: noop };
  const html = dom
    .renderToString(
      react.createElement(
        tooltip.TooltipProvider as never,
        null,
        react.createElement(loaded.MyDevicesBlock as never, { devices, backup, server: "wss://cloud.lan", reason: "", onReturnFocus: noop, restoreWhere: "devices", startFirst: reason } as never),
      ) as never,
    ) as string;
  const at = [">Add device", `>${reason}`, "data-restore-open"].map((part) => html.indexOf(part));
  assert.ok(at.every((i) => i >= 0), JSON.stringify(at));
  assert.deepEqual([...at].sort((a, b) => a - b), at, "Add device, its reason, Restore my devices");
  assert.ok(!html.includes("Pair this device from a desktop device first."));
});
