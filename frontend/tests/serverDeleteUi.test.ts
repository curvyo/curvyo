// The Workspace block's server storage and "Delete from server" in every state
// (`specs/yccg-cloud/ux-notes.md` 7.1 to 7.5), rendered on the server through the vite harness
// with the wasm module for the words (the method of `plainAddressUi.test.ts`).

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
const SENTENCE =
  "Delete Box job from the server? Its data there is deleted for your 3 devices and for Ben. Every device keeps its copy as local files.";
const STORAGE = "Server storage: 1.2 GB of 2 GB.";

async function render(name: string, props: Record<string, unknown>, module = "/src/components/panel/WorkspaceShareBlock.tsx") {
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded[name] as never, props as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

function blockProps(over: { storage?: object; delete?: object; deleted?: object | null; live?: boolean; stateLine?: string; phase?: string; error?: string } = {}) {
  return {
    name: "Box job",
    view: {
      shared: true,
      live: over.live ?? true,
      state: "connected",
      stateLine: over.stateLine ?? "Connected",
      subject: "",
      online: true,
      admin: true,
      participants: [],
      deleted: over.deleted ?? null,
      workspace: {
        id: "w",
        name: "Box job",
        headerLine: "Shared, 2 people",
        receiving: null,
        openInWorkspace: true,
        documentLine: "",
        people: "2 people",
        joining: false,
        storage: { description: STORAGE, line: "", alert: "", ...over.storage },
        delete: { admin: true, blocker: "", sentence: SENTENCE, deleting: false, failed: "", ...over.delete },
      },
    },
    collab: { invite: null, createInvite: () => "", clearInvite: noop },
    invite: { desktop: true, serverSet: true, serverReachable: true, nameSet: true, serverPlain: false, workspacePlain: false, groupPlain: false },
    others: [],
    sync: { share: { kind: "idle" }, notAdded: [] },
    participants: null,
    serverDelete: {
      state: { phase: over.phase ?? "idle", error: over.error ?? "", asked: null },
      open: noop,
      cancel: noop,
      request: noop,
      ok: noop,
      wentLocal: 0,
    },
    onReturnFocus: noop,
  };
}

test("below 90 percent the use is only the section's description, never a line", async () => {
  const html = await render("WorkspaceShareBlock", blockProps());
  assert.ok(html.includes(`aria-description="${STORAGE}"`));
  assert.ok(!html.includes("almost full"));
  assert.ok(!html.includes("role=\"alert\""));
});

test("from 90 percent a status line, at 100 percent the alert, and a server that cannot store says so", async () => {
  const almost = "Box job is almost full on the server: 1.8 GB of 2 GB.";
  let html = await render("WorkspaceShareBlock", blockProps({ storage: { line: almost } }));
  assert.match(html, new RegExp(`<p role="status"[^>]*>${almost}</p>`));
  const full =
    "Box job is full on the server (2 GB). New changes stay on this device until the cloud's operator raises the limit.";
  html = await render("WorkspaceShareBlock", blockProps({ storage: { alert: full } }));
  assert.ok(html.includes('<p role="alert"') && html.includes(full));
  const cannot = "The server cannot store changes. They are kept on this device. Ask the cloud's operator to check its disk.";
  html = await render("WorkspaceShareBlock", blockProps({ storage: { alert: cannot } }));
  assert.ok(html.includes(cannot));
});

test("Delete from server: the button for an admin, greyed with the reason for a member", async () => {
  let html = await render("WorkspaceShareBlock", blockProps());
  let button = html.match(/<button[^>]*>(?:(?!<\/button>).)*Delete from server<\/button>/s)?.[0] ?? "";
  assert.ok(button, "the button is there, last");
  assert.doesNotMatch(button, /aria-disabled="true"/);
  const reason = "Only an admin can delete it from the server.";
  html = await render("WorkspaceShareBlock", blockProps({ delete: { admin: false, blocker: reason } }));
  button = html.match(/<button[^>]*>(?:(?!<\/button>).)*Delete from server<\/button>/s)?.[0] ?? "";
  assert.match(button, /aria-disabled="true"/);
  assert.ok(button.includes(`aria-description="${reason}"`));
});

test("the confirm replaces the button: its sentence names the group, Cancel before Delete", async () => {
  const html = await render("WorkspaceShareBlock", blockProps({ phase: "confirming" }));
  assert.ok(html.includes(`role="group" aria-label="${SENTENCE}"`));
  assert.ok(html.indexOf(">Cancel<") < html.indexOf(">Delete<"));
  assert.ok(!html.includes("Delete from server</button>"), "the button gave way to the confirm");
  const withError = await render("WorkspaceShareBlock", blockProps({ phase: "confirming", error: "Not connected. Try again when connected." }));
  assert.ok(withError.includes("Not connected. Try again when connected."));
  assert.ok(withError.includes(`aria-label="${SENTENCE}"`), "the confirm stays");
});

test("while deleting: Deleting... as a status and aria-busy on the block", async () => {
  const html = await render("WorkspaceShareBlock", blockProps({ phase: "deleting" }));
  assert.match(html, /<p[^>]*role="status"[^>]*>Deleting\.\.\.<\/p>/);
  assert.match(html, /<p[^>]*tabindex="-1"[^>]*>Deleting\.\.\.<\/p>/, "the line can take the focus the confirm left");
  assert.match(html, /<section[^>]*aria-busy="true"/);
});

test("no answer or not stored: the failure with Try again, nothing deleted", async () => {
  const text = "Could not delete Box job from the server: the server did not answer in time.";
  const html = await render("WorkspaceShareBlock", blockProps({ phase: "failed", error: text }));
  assert.ok(html.includes(text));
  assert.match(html, /aria-label="Try again"/);
});

test("a device that learns of the deletion: one alert with OK; the device that asked shows none", async () => {
  const alert = "Box job was deleted on the server. Your copy stays here as local files.";
  let html = await render(
    "WorkspaceShareBlock",
    blockProps({ deleted: { requested: false, alert } }),
  );
  // The tests run as a browser: the sentence about local files is a desktop's (UX review b4b N1).
  assert.match(html, /<p role="alert"[^>]*>.*Box job was deleted on the server\.<\/span>/);
  assert.ok(!html.includes("local files"));
  assert.match(html, /<button[^>]*>(?:(?!<\/button>).)*OK<\/button>/s);
  html = await render("WorkspaceShareBlock", blockProps({ deleted: { requested: true, alert } }));
  assert.ok(!html.includes(alert));
});

test("the confirm's two buttons are 118 px wide each", async () => {
  const html = await render("WorkspaceShareBlock", blockProps({ phase: "confirming" }));
  const widths = html.match(/<button[^>]*w-\[118px\][^>]*>/g) ?? [];
  assert.equal(widths.length, 2);
});

test("before OK the Share tab says Deleted on the server and offers no Invite person", async () => {
  const alert = "Box job was deleted on the server. Your copy stays here as local files.";
  const html = await render(
    "WorkspaceShareBlock",
    blockProps({ live: false, stateLine: "Deleted on the server", deleted: { requested: false, alert } }),
  );
  assert.ok(html.includes(">Deleted on the server<"));
  assert.ok(!html.includes("data-invite-person"));
  const after = await render("WorkspaceShareBlock", blockProps({ live: false }));
  assert.ok(after.includes("data-invite-person"), "Local again: Invite person is there");
});

test("a notice never takes the focus: the deleted alert has no focus call", () => {
  const source = readFileSync(new URL("../src/components/panel/ServerDelete.tsx", import.meta.url), "utf8");
  const alert = source.slice(source.indexOf("export function DeletedAlert"), source.indexOf("function DeleteConfirm"));
  assert.ok(!alert.includes(".focus("));
});
