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

async function render(view: Record<string, unknown>) {
  const loaded = await server.ssrLoadModule("/src/components/panel/AccountBlock.tsx");
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded.AccountBlockView as never, {
      view,
      onSignIn: noop,
      onSignOut: noop,
      onSignOutEverywhere: noop,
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
    ...over,
  };
}

function signedIn(over: Record<string, unknown> = {}, admin = false) {
  return out({
    me: { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin },
    name: "Marc",
    ...over,
  });
}

test("signed out: the heading Account and one full-width button per provider, in order", async () => {
  const html = await render(out());
  assert.match(html, /<section[^>]*aria-label="Account"/);
  assert.match(html, /<h3[^>]*tabindex="-1"[^>]*>Account<\/h3>/);
  assert.ok(html.indexOf("Sign in with Keycloak") < html.indexOf("Sign in with Authentik"));
  assert.equal((html.match(/<button/g) ?? []).length, 2);
  assert.ok(!html.includes('role="alert"'));
  assert.ok(!html.includes("signed in at"));
  assert.ok(!html.includes("Your sign-in has ended."));
});

test("busy: the pressed button is aria-busy, the other aria-disabled", async () => {
  const html = await render(out({ busy: "keycloak" }));
  const buttons = html.match(/<button[^>]*>/g) ?? [];
  assert.match(buttons[0] ?? "", /aria-busy="true"/);
  assert.match(buttons[1] ?? "", /aria-disabled="true"/);
  assert.ok(!html.includes('role="status"'), "the announcement is the panel's one live region");
});

test("each outcome is one alert under the button of its provider", async () => {
  const cases: [Record<string, unknown>, string][] = [
    [{ kind: "refused", provider: "authentik", ref: "K7QD" }, "This cloud refused the sign-in. Ask your cloud admin and give the reference K7QD."],
    [{ kind: "unreachable", provider: "keycloak" }, "Cannot reach Keycloak. Try again later."],
    [{ kind: "throttled", provider: "keycloak", wait: 240 }, "Too many sign-in attempts from this network. Try again in 4 minutes."],
    [{ kind: "throttled", provider: "keycloak", wait: 20 }, "Too many sign-in attempts from this network. Try again in a minute."],
    [{ kind: "incomplete", provider: "keycloak" }, "Sign-in did not complete. Try again."],
    [{ kind: "notConnected", provider: "keycloak" }, "Not connected. Try again when connected."],
  ];
  for (const [alert, text] of cases) {
    const html = await render(out({ alert }));
    assert.equal((html.match(/role="alert"/g) ?? []).length, 1, text);
    assert.ok(html.includes(text), text);
    const under = alert.provider === "authentik" ? "Sign in with Authentik" : "Sign in with Keycloak";
    assert.ok(html.indexOf(under) < html.indexOf(text), `${text} stands under ${under}`);
  }
});

test("an outcome without a provider stands under the last button", async () => {
  const html = await render(out({ alert: { kind: "incomplete", provider: "" } }));
  assert.ok(html.indexOf("Sign in with Authentik") < html.indexOf("Sign-in did not complete. Try again."));
  assert.ok(html.indexOf("Sign in with Keycloak") < html.indexOf("Sign in with Authentik"));
});

test("the ended line and the still-signed-in line are plain lines above the buttons, announced by the one live region", async () => {
  let html = await render(out({ ended: true }));
  assert.match(html, /<p[^>]*>Your sign-in has ended\.<\/p>/);
  assert.ok(!html.includes('role="status"'), "mounted with their text they would be skipped");
  assert.ok(html.indexOf("Your sign-in has ended.") < html.indexOf("Sign in with Keycloak"));
  html = await render(out({ still: "You are still signed in at Keycloak." }));
  assert.match(html, /<p[^>]*>You are still signed in at Keycloak\.<\/p>/);
  assert.ok(html.indexOf("You are still signed in at Keycloak.") < html.indexOf("Sign in with Keycloak"));
});

test("signed in: the name over the provider line, a named group, Sign out and Sign out everywhere", async () => {
  const html = await render(signedIn());
  assert.match(html, /<div role="group" aria-label="Signed in as Marc with Keycloak"/);
  assert.match(html, /<p[^>]*dir="auto"[^>]*>Marc<\/p>/);
  assert.match(html, /<p[^>]*>Keycloak<\/p>/);
  assert.ok(!html.includes("Admin"));
  assert.ok(html.indexOf(">Sign out<") < html.indexOf("Sign out everywhere"));
  assert.ok(!html.includes("Sign in with"), "no provider button while signed in");
});

test("signed in as an admin: the provider line and the group say so", async () => {
  const html = await render(signedIn({}, true));
  assert.ok(html.includes('aria-label="Signed in as Marc with Keycloak, admin"'));
  assert.ok(html.includes("Keycloak \u00b7 Admin"));
});

test("Sign out everywhere is not armed at rest: its name is the plain one", async () => {
  const html = await render(signedIn());
  const button = html.match(/<button[^>]*aria-label="Sign out everywhere"[^>]*>/)?.[0] ?? "";
  assert.ok(button, "named Sign out everywhere");
  assert.ok(!button.includes("bg-[var(--destructive)]"));
  assert.ok(!html.includes("Press again to sign out everywhere"));
});

test("a sign-out that runs is busy; one that failed says why under the row", async () => {
  let html = await render(signedIn({ signingOut: true }));
  assert.match(html, /<button[^>]*aria-busy="true"[^>]*>(?:(?!<\/button>).)*Sign out<\/button>/s);
  html = await render(signedIn({ alert: { kind: "signOutFailed", offline: true } }));
  assert.ok(html.includes("Not connected. Try again when connected."));
  assert.ok(html.includes("Signed in as Marc with Keycloak"), "the signed-in state stays");
  html = await render(signedIn({ alert: { kind: "signOutFailed", offline: false } }));
  assert.ok(html.includes("Could not sign out. Try again."));
});

test("a display name is text: markup in it is escaped", async () => {
  const html = await render(signedIn({ name: "<b>x</b>" }));
  assert.ok(!html.includes("<b>x</b>"));
  assert.ok(html.includes("&lt;b&gt;x&lt;/b&gt;"));
});

test("the live region is its own component: empty at mount, the text is set into it afterwards (S2)", async () => {
  const loaded = await server.ssrLoadModule("/src/components/panel/AccountBlock.tsx");
  const empty = dom.renderToString(react.createElement(loaded.AccountStatus as never, { text: "" } as never) as never);
  assert.match(empty, /<span[^>]*role="status"[^>]*aria-live="polite"[^>]*><\/span>/);
  const said = dom.renderToString(react.createElement(loaded.AccountStatus as never, { text: "Signed in as Marc." } as never) as never);
  assert.match(said, /role="status"[^>]*>Signed in as Marc\.<\/span>/);
});

test("every provider button names its provider for the focus rules (S1)", async () => {
  const html = await render(out());
  assert.ok(html.includes('data-account-provider="keycloak"'));
  assert.ok(html.includes('data-account-provider="authentik"'));
  assert.equal((html.match(/data-account-first/g) ?? []).length, 1);
});
