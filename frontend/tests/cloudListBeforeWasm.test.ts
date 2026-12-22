// `specs/yccg-cloud` c1 UX pass 1, finding 1: the File tab's cloud hooks are mounted by the
// Properties panel's first render, before the wasm module is loaded. A render that calls a
// binding then throws ("Cannot read properties of undefined (reading '__wbindgen_free')") and the
// whole app stays on "Curvyo stopped working.". This suite renders the hooks with the module
// deliberately NOT initialised. What it does not cover: the components (`CloudSection`, the two
// forms) call bindings too; they only mount once `useCloudList` lists a section, which it does
// not before the module is loaded. The real mount of the app is a browser run.

import assert from "node:assert/strict";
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

before(async () => {
  const storage = { length: 0, key: () => null, getItem: () => null, setItem: () => undefined, removeItem: () => undefined };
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
});

after(async () => {
  await server.close();
});

const GROUP = "wss://cloud.lan";

function devices(inGroup: boolean) {
  return {
    view: null,
    tabReason: "",
    cloud: {
      server: GROUP,
      held: () => new Set<string>(),
      group: () => (inGroup ? {} : null),
      newWorkspaceBlock: () => "",
      otherKeyHolder: () => "unknown",
    },
  };
}

test("useCloudList renders with the module not loaded and lists no section yet", async () => {
  const session = (await server.ssrLoadModule("/src/lib/editorSession.ts")) as Loaded;
  assert.equal(session.wasmLoaded(), false, "this suite never initialises the module");
  const hook = (await server.ssrLoadModule("/src/hooks/useCloudList.ts")) as Loaded;
  let seen: Loaded = null;
  function Probe() {
    seen = hook.useCloudList({
      devices: devices(true),
      workspace: { recents: [], open: false, name: "" },
      collab: { server: GROUP, view: { workspace: null } },
      projectInWorkspace: false,
      signedIn: false,
    });
    return null;
  }
  dom.renderToString(react.createElement(Probe));
  assert.deepEqual(seen.sections, [], "no words, so no section, until the module is there");
  assert.deepEqual(seen.taken(GROUP), []);
});

test("useNewWorkspace renders with the module not loaded", async () => {
  const hook = (await server.ssrLoadModule("/src/hooks/useNewWorkspace.ts")) as Loaded;
  let seen: Loaded = null;
  function Probe() {
    seen = hook.useNewWorkspace({
      cloud: devices(true).cloud,
      taken: () => [],
      project: {},
      workspace: {},
      otherTab: false,
      signedIn: false,
      showRecoveryCode: () => undefined,
      recoveryReason: "",
      room: "",
      returnFocus: () => undefined,
    });
    return null;
  }
  dom.renderToString(react.createElement(Probe));
  assert.equal(typeof seen.reason, "string");
  assert.equal(seen.open, false);
});
