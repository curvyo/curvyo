// The lines of a cloud that refuses or warns a device (`specs/yccg-cloud/ux-notes.md` 15.3 to
// 15.5, 15.13), rendered on the server through the vite harness with the wasm module for the
// words (the method of `accountUi.test.ts`).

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
  lines = await server.ssrLoadModule("/src/components/panel/CloudAccessLines.tsx");
  cloud = await server.ssrLoadModule("/src/lib/cloudAccess.ts");
});

after(async () => {
  await server.close();
});

const ACCESS = {
  kind: "login-required",
  word: "Login required",
  state: "Login required",
  line: "This cloud requires a login. Sign in to keep syncing. Your work stays on this device.",
  signInAgain: false,
};

function html(element: unknown): string {
  return dom.renderToString(element as never);
}

test("an access alert is one assertive line the first time and silent when it mounts again", () => {
  cloud.forgetAnnouncements();
  const make = () => react.createElement(lines.AccessAlert as never, { access: ACCESS, scope: "group" } as never);
  const first = html(make());
  assert.ok(first.includes(ACCESS.line));
  assert.equal((first.match(/role="alert"/g) ?? []).length, 1);
  // The effect that remembers the announcement runs in a browser; simulate it.
  cloud.rememberAnnounced("access:group:login-required:Login required");
  const again = html(make());
  assert.ok(again.includes(ACCESS.line));
  assert.ok(!again.includes('role="alert"'), "not announced again on a tab switch");
});

test("nothing is drawn where the cloud admits the device or the kind has no line", () => {
  assert.equal(html(react.createElement(lines.AccessAlert as never, { access: null, scope: "group" } as never)), "");
  const noLine = { ...ACCESS, kind: "needs-newer", word: "Needs a newer Curvyo", line: "" };
  assert.equal(html(react.createElement(lines.AccessAlert as never, { access: noLine, scope: "workspace" } as never)), "");
});

test("Sign in again is one button with the words of the notes", () => {
  const out = html(react.createElement(lines.SignInAgainButton as never, { onPress: () => undefined } as never));
  assert.match(out, /<button[^>]*>.*Sign in again<\/button>/);
});

test("the grace line is a polite status until 7 days before its end, then an alert", () => {
  cloud.forgetAnnouncements();
  const end = 1_799_798_400;
  const text = "Your devices need an account on this cloud from 13 Jan 2027. Link them in the web app at cloud.lan.";
  const far = html(
    react.createElement(lines.GraceLine as never, { grace: { end, line: text }, text, now: (end - 30 * 86400) * 1000 } as never),
  );
  assert.ok(far.includes(text));
  assert.match(far, /role="status"/);
  assert.ok(!far.includes('role="alert"'));
  const near = html(
    react.createElement(lines.GraceLine as never, { grace: { end, line: text }, text, now: (end - 2 * 86400) * 1000 } as never),
  );
  assert.match(near, /role="alert"/);
  assert.equal(html(react.createElement(lines.GraceLine as never, { grace: null, text } as never)), "");
  assert.equal(html(react.createElement(lines.GraceLine as never, { grace: { end, line: "" }, text: "" } as never)), "");
});
