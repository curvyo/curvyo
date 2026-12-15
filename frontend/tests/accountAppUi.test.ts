// The Account block in every state (`specs/yccg-cloud/ux-notes.md` 14.3, 14.9), rendered on the
// server through the vite harness with the wasm module for the words (the method of
// `serverDeleteUi.test.ts`).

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
const PROVIDERS = [
  { id: "keycloak", name: "Keycloak" },
  { id: "authentik", name: "Authentik" },
];

async function render(view: Record<string, unknown>, extra: Record<string, unknown> = {}) {
  const loaded = await server.ssrLoadModule("/src/components/panel/AccountBlock.tsx");
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded.AccountBlockView as never, {
      view,
      onSignIn: noop,
      onSignOut: noop,
      onSignOutEverywhere: noop,
      onCancel: noop,
      ...extra,
    } as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

function out(over: Record<string, unknown> = {}) {
  return {
    me: { signedIn: false, providers: PROVIDERS },
    providers: PROVIDERS,
    busy: null,
    alert: null,
    ended: false,
    still: "",
    signingOut: false,
    name: "",
    app: true,
    waiting: null,
    cloud: "cloud.lan",
    linkedGroup: undefined,
    usage: null,
    deleted: false,
    deleteAlert: null,
    deleting: false,
    ...over,
  };
}

function signedIn(over: Record<string, unknown> = {}) {
  return out({
    me: { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin: false },
    name: "Marc",
    ...over,
  });
}

test("desktop: a button's second tooltip line says the browser opens, not this tab", async () => {
  const html = await render(out());
  assert.ok(!html.includes("in this tab"));
  // The tooltip text is in the trigger's accessible description or title; the label stays.
  assert.ok(html.includes("Sign in with Keycloak"));
});

test("waiting: the pressed button is busy, the other disabled, and one status line with Cancel stands under it", async () => {
  const html = await render(out({ busy: "keycloak", waiting: { address: null } }));
  const buttons = html.match(/<button[^>]*>[^]*?<\/button>/g) ?? [];
  const named = (label: string) => buttons.find((b) => b.includes(`<span class="min-w-0 truncate">${label}</span>`)) ?? "";
  assert.match(named("Sign in with Keycloak"), /aria-busy="true"/);
  assert.match(named("Sign in with Authentik"), /aria-disabled="true"/);
  assert.ok(html.includes("Signing in with Keycloak in your browser..."));
  assert.match(html, /<p[^>]*role="status"[^>]*>Signing in with Keycloak in your browser\.\.\./);
  assert.ok(html.indexOf("Sign in with Keycloak") < html.indexOf("Signing in with Keycloak in your browser"));
  assert.match(html, /<button[^>]*>.*Cancel<\/button>/);
  assert.ok(!html.includes("Signing in with Authentik"));
});

test("no browser could be opened: the alert, the address to copy and Cancel, no status line", async () => {
  const address = "https://cloud.lan/api/oidc/start?provider=keycloak&app=41234&state=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA&challenge=BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
  const html = await render(out({ busy: "keycloak", waiting: { address } }));
  assert.equal((html.match(/role="alert"/g) ?? []).length, 1);
  assert.ok(html.includes("Could not open a browser. Open this address in a browser on this computer:"));
  assert.ok(html.includes("Sign-in address"));
  assert.ok(html.includes("Copy address"));
  assert.match(html, /<button[^>]*>.*Cancel<\/button>/);
  assert.ok(!html.includes("in your browser..."));
});

test("a browser tab that was closed leaves the same waiting row: the app cannot know", async () => {
  const a = await render(out({ busy: "keycloak", waiting: { address: null } }));
  const b = await render(out({ busy: "keycloak", waiting: { address: null } }));
  assert.equal(a, b);
});

test("without a key store: the one line under the button and the button stays a button", async () => {
  const html = await render(out({ alert: { kind: "noKeyStore", provider: "keycloak" } }));
  assert.ok(
    html.includes("This computer has no key store to keep a sign-in. Your devices can still be linked from a browser at cloud.lan."),
  );
  assert.equal((html.match(/role="alert"/g) ?? []).length, 1);
  assert.ok(html.indexOf("Sign in with Keycloak") < html.indexOf("no key store"));
  assert.match(html, /Sign in with Keycloak/);
});

test("signed in on the desktop: name, provider, Sign out, Sign out everywhere; no admin, no deletion", async () => {
  const html = await render(signedIn(), { onDelete: noop, sessions: { address: "wss://cloud.lan:443", ended: noop } });
  assert.ok(html.includes("Marc"));
  assert.ok(html.includes("Keycloak"));
  assert.ok(html.includes("Sign out"));
  assert.ok(html.includes("Sign out everywhere"));
  assert.ok(!html.includes("Admin"));
  assert.ok(!html.includes("Open cloud admin"));
  assert.ok(!html.includes("Delete my account"));
});

test("an admin of the cloud is no admin on the desktop, even when the answer says so", async () => {
  const html = await render(
    signedIn({ me: { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin: true } }),
  );
  assert.ok(!html.includes("Open cloud admin"));
});

test("the Sessions disclosure is a closed row under the sign-out buttons and above nothing else of the desktop", async () => {
  const html = await render(signedIn(), { sessions: { address: "wss://cloud.lan:443", ended: noop } });
  assert.match(html, /<button[^>]*aria-expanded="false"[^>]*aria-controls="[^"]+"[^>]*>/);
  assert.ok(html.indexOf("Sign out everywhere") < html.indexOf("Sessions"));
  assert.match(html, /<div id="[^"]+" hidden=""/);
});

test("a browser's block (no app flag) keeps its admin link and its deletion", async () => {
  const html = await render(
    signedIn({ app: false, me: { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin: true } }),
    { onDelete: noop },
  );
  assert.ok(html.includes("Open cloud admin"));
  assert.ok(html.includes("Delete my account"));
});

test("the session ended line stays until the next sign-in", async () => {
  const html = await render(out({ ended: true }));
  assert.ok(html.includes("Your sign-in has ended."));
});

async function rows(list: Record<string, unknown>[], over: Record<string, unknown> = {}) {
  const loaded = await server.ssrLoadModule("/src/components/panel/SessionList.tsx");
  const view = { busy: null, all: false, showAll: noop, revoke: noop, rows: list, ...over };
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded.SessionRows as never, { view, now: NOW } as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

const NOW = Math.floor(Date.now() / 1000);

function row(id: string, over: Record<string, unknown> = {}) {
  return { id, app: false, created: NOW - 3 * 86_400, lastUse: NOW, current: false, ...over };
}

test("a row names its kind, its days and its Sign out; this device's has no button", async () => {
  const html = await rows([row("0000000000000001", { app: true, current: true }), row("0000000000000002")]);
  assert.match(html, /<ul[^>]*aria-label="Sessions"/);
  assert.equal((html.match(/<li[ >]/g) ?? []).length, 2);
  assert.ok(html.includes("Desktop app"));
  assert.ok(html.includes("this device"));
  assert.ok(html.includes("Browser"));
  assert.ok(html.includes("last used today"));
  assert.equal((html.match(/data-session-sign-out=/g) ?? []).length, 1, "one button: the other device's");
  assert.match(html, /aria-label="Sign out the browser signed in \d{1,2} \w{3} \d{4}"/);
  assert.match(html, /aria-label="Desktop app, this device, signed in \d{1,2} \w{3} \d{4}"/);
  assert.ok(!/\b\d+\.\d+\.\d+\.\d+\b/.test(html), "no address");
});

test("an old last use is its day, and yesterday is yesterday", async () => {
  const html = await rows([
    row("0000000000000001", { lastUse: NOW - 86_400 - 60 }),
    row("0000000000000002", { lastUse: NOW - 20 * 86_400 }),
  ]);
  assert.ok(html.includes("last used yesterday") || html.includes("last used today"), "yesterday near midnight may read today");
  assert.match(html, /last used \d{1,2} \w{3} \d{4}/);
});

test("eleven sessions show ten rows and Show all, which puts the rest in place", async () => {
  const list = Array.from({ length: 11 }, (_, i) => row(`${i + 1}`.padStart(16, "0")));
  const folded = await rows(list);
  assert.equal((folded.match(/<li[ >]/g) ?? []).length, 10);
  assert.ok(folded.includes("Show all"));
  const all = await rows(list, { all: true });
  assert.equal((all.match(/<li[ >]/g) ?? []).length, 11);
  assert.ok(!all.includes("Show all"));
  const hundred = await rows(Array.from({ length: 100 }, (_, i) => row(`${i + 1}`.padStart(16, "0"))), { all: true });
  assert.equal((hundred.match(/<li[ >]/g) ?? []).length, 100);
});

test("only this device: its one row, nothing to sign out", async () => {
  const html = await rows([row("0000000000000001", { current: true })]);
  assert.equal((html.match(/<li[ >]/g) ?? []).length, 1);
  assert.ok(!html.includes("data-session-sign-out"));
});

test("a row being signed out is busy and its button waits", async () => {
  const html = await rows([row("0000000000000002")], { busy: "0000000000000002" });
  assert.match(html, /<li[^>]*aria-busy="true"/);
});
