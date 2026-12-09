// The page's first frame is drawn while the wasm module is still loading. A render body that
// calls into the module then throws, React unmounts the whole app and the page stays blank (found
// in the first browser run of yccg a0: `useCollaboration` called `normalize_server_address`).
//
// Why the other render tests never saw it: every one of them loads the module in `before` and
// only then renders, so no render ever happened without the words. This suite renders with the
// module deliberately NOT initialised, with a stored plain address (the worst case: every
// address helper has something to say), and asserts nothing throws. The real mount of the whole
// app is `acceptance_yccg_a0_mount_browser.test.ts`.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
// biome-ignore lint/suspicious/noExplicitAny: modules loaded by the bundler at run time
type Loaded = any;

const PLAIN = "ws://192.168.1.20:8787";

let server: Server;
let react: Loaded;
let dom: Loaded;
let tooltip: Loaded;

before(async () => {
  const items = new Map<string, string>([["curvyo.share-server", PLAIN]]);
  const storage = {
    length: 0,
    key: () => null,
    getItem: (key: string) => items.get(key) ?? null,
    setItem: () => undefined,
    removeItem: () => undefined,
  };
  Object.defineProperty(globalThis, "window", {
    value: {
      location: { search: "", protocol: "https:", hostname: "localhost" },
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
  react = await import("react");
  dom = await import("react-dom/server");
  tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
});

after(async () => {
  await server.close();
});

test("the address helpers of a render body answer before the module is ready", async () => {
  const relay = (await server.ssrLoadModule("/src/lib/relaySocket.ts")) as Loaded;
  const session = (await server.ssrLoadModule("/src/lib/editorSession.ts")) as Loaded;
  assert.equal(session.wasmLoaded(), false, "this suite never initialises the module");
  assert.equal(relay.normalizedAddress(PLAIN), "");
  assert.equal(relay.viewRefusal(PLAIN), "");
  assert.equal(relay.viewShown(PLAIN), PLAIN);
});

test("the hooks of the app root render with the module not loaded", async () => {
  const collabHook = (await server.ssrLoadModule("/src/hooks/useCollaboration.ts")) as Loaded;
  const devicesHook = (await server.ssrLoadModule("/src/hooks/useDevices.ts")) as Loaded;
  const editor = { getSession: () => null, showHistoryNotice: () => undefined, sync: () => undefined };
  const workspace = { open: false, name: "", path: "" };
  const workspaceSync = {};
  let seen: Loaded = null;
  function Probe() {
    const collab = collabHook.useCollaboration(editor);
    // The stored plain address says nothing yet: the words are not there.
    assert.equal(collab.serverRefusal, "");
    const devices = devicesHook.useDevices(editor, collab, workspace, workspaceSync);
    seen = { collab, devices };
    return null;
  }
  dom.renderToString(react.createElement(Probe));
  assert.equal(seen.collab.server, PLAIN, "the stored text is kept as it is");
  assert.equal(seen.devices.address.groupPlain, "");
});
