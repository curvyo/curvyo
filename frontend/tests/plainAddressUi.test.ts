// The slots of a stored plain address that `specs/yccg-cloud/ux-notes.md` 3.2 and 3.6 name beside
// the notice: the state word S1 on the File tab header line, the pill and the device rows, Invite
// person and the Sync switch greyed with R1, Add device and Back up with passkey greyed, and the
// passkey restore that meets a plain record. Rendered on the server through the vite harness of
// `acceptance_0116_tester.test.ts`, with the wasm module for the words.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
// biome-ignore lint/suspicious/noExplicitAny: modules loaded by the bundler at run time
type Loaded = any;

const S1 = "Address must change";
const T2 = "Not encrypted: this server's address must change";
const R1 = "Use the server's wss:// address.";
const T1 =
  "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";
const PLAIN = "ws://192.168.1.20:8787";

let server: Server;
let view: Loaded;
let devicesApi: Loaded;
let react: Loaded;
let dom: Loaded;
let tooltip: Loaded;

before(async () => {
  // The page's modules read the browser's `window` when they load; a bare one is enough here. The
  // wasm module reads `crypto` through it.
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
  view = await server.ssrLoadModule("/src/lib/plainAddressView.ts");
  devicesApi = await server.ssrLoadModule("/src/lib/devicesApi.ts");
  react = await import("react");
  dom = await import("react-dom/server");
  tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
});

after(async () => {
  await server.close();
});

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement(loaded[name] as never, props as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

const refusal = (address: string) => (address.startsWith("ws://192.") ? "Not encrypted" : "");

function shareView(server: string, over: Record<string, unknown> = {}) {
  return {
    shared: true,
    live: true,
    server,
    serverShown: server,
    state: "not-connected",
    stateLine: "Not connected",
    pillText: "",
    pillName: "Collaboration",
    subject: "",
    online: true,
    participants: [
      { member: "a", label: "Anna", initials: "A", colour: 1, fingerprint: "1", self: true, online: true, admin: true, removable: false },
      { member: "b", label: "Ben", initials: "B", colour: 2, fingerprint: "2", self: false, online: true, admin: false, removable: false },
    ],
    workspace: {
      id: "w",
      name: "Box job",
      headerLine: "Shared, 2 people",
      receiving: "Receiving 3 of 9",
      openInWorkspace: true,
      documentLine: "",
      people: "2 people",
      joining: false,
    },
    ...over,
  };
}

test("a workspace on a stored plain address shows the state word, never offline, on header, pill and tab", () => {
  const shown = view.plainAddressView(shareView(PLAIN), refusal, S1);
  assert.equal(shown.workspace.headerLine, S1, "File tab header line");
  assert.equal(shown.workspace.receiving, null);
  assert.equal(shown.pillText, S1);
  assert.equal(shown.pillName, "Collaboration, workspace Box job, address must change");
  assert.equal(shown.stateLine, S1);
  assert.equal(shown.state, view.ADDRESS_STATE);
  assert.equal(shown.online, false);
  assert.deepEqual(shown.participants.map((p: { online: boolean }) => p.online), [false, false], "all as last known: offline");
});

test("an encrypted or loopback workspace, or none, is left exactly as the session describes it", () => {
  const encrypted = shareView("wss://relay.example:443");
  assert.equal(view.plainAddressView(encrypted, refusal, S1), encrypted);
  const none = { shared: false, live: false, subject: "", participants: [] };
  assert.equal(view.plainAddressView(none, refusal, S1), none);
  const joining = shareView(PLAIN, { workspace: { ...shareView(PLAIN).workspace, joining: true } });
  assert.equal(view.plainAddressView(joining, refusal, S1), joining);
});

test("the pill says the state word with the cloud-off glyph and a name that says why", async () => {
  const shown = view.plainAddressView(shareView(PLAIN), refusal, S1);
  const html = await render("/src/components/CollaborationPill.tsx", "CollaborationPill", { view: shown, onOpen: () => undefined });
  assert.match(html, /aria-label="Collaboration, workspace Box job, address must change"/);
  assert.match(html, new RegExp(`<span>${S1}</span>`));
  assert.match(html, /lucide-cloud-off/);
  assert.doesNotMatch(html, /lucide-radio/);
});

function devicesView() {
  return {
    room: "r",
    online: false,
    removed: false,
    count: "2 devices",
    workspaces: [
      { id: "w1", name: "Box job", on: true, left: false },
      { id: "w2", name: "Poster", on: true, left: false },
    ],
    rows: [
      {
        member: "a",
        label: "Laptop",
        fingerprint: "AA",
        own: true,
        seen: "Offline, 3 waiting",
        details: [
          { name: "Box job", state: "Offline, 3 waiting" },
          { name: "Poster", state: "In sync" },
        ],
      },
      { member: "b", label: "Desk", fingerprint: "BB", own: false, seen: "Last seen 12:03", details: [{ name: "Box job", state: "Last seen 12:03" }] },
    ],
  };
}

test("the device rows: the own row's third line and its plain workspaces say the state word; other rows keep their last seen", () => {
  const shown = devicesApi.plainDevicesView(devicesView(), true, ["w1"], S1);
  const [own, other] = shown.rows;
  assert.equal(own.seen, S1);
  assert.deepEqual(own.details, [
    { name: "Box job", state: S1 },
    { name: "Poster", state: "In sync" },
  ]);
  assert.equal(other.seen, "Last seen 12:03");
  assert.equal(other.details[0].state, "Last seen 12:03");
  assert.ok(!JSON.stringify(shown).includes("Online"));
});

test("only a plain workspace is marked when the group's own address is encrypted", () => {
  const shown = devicesApi.plainDevicesView(devicesView(), false, ["w2"], S1);
  assert.equal(shown.rows[0].seen, "Offline, 3 waiting");
  assert.equal(shown.rows[0].details[1].state, S1);
  assert.equal(shown.rows[0].details[0].state, "Offline, 3 waiting");
  const untouched = devicesView();
  assert.equal(devicesApi.plainDevicesView(untouched, false, [], S1), untouched);
  assert.equal(devicesApi.plainDevicesView(null, true, ["w1"], S1), null);
});

const noop = () => undefined;
const address = { groupPlain: "", workspacePlain: "", plainWorkspaceIds: [], form: null, open: noop, cancel: noop, submit: noop };
const formOf = (over: Record<string, unknown> = {}) => ({ scope: "group", old: PLAIN, usedBy: "Used by My devices.", checking: "", problem: "", text: "", retry: false, ...over });

function workspaceProps(context: Record<string, boolean>, devicesOn: boolean) {
  return {
    name: "Box job",
    view: shareView("wss://relay.example:443"),
    collab: { invite: null, createInvite: () => "", clearInvite: noop },
    invite: { desktop: true, serverSet: true, serverReachable: true, nameSet: true, serverPlain: false, workspacePlain: false, groupPlain: false, ...context },
    others: [],
    sync: { share: { kind: "idle" }, notAdded: [] },
    devices: {
      on: devicesOn,
      switching: "",
      failure: "",
      otherNames: [],
      switchOn: noop,
      switchOff: () => "",
      cancel: noop,
      reconnect: noop,
    },
    participants: null,
    serverDelete: { state: { phase: "idle", error: "", asked: null }, open: noop, cancel: noop, request: noop, ok: noop, wentLocal: 0 },
    onReturnFocus: noop,
  };
}

test("on a stored plain workspace address Invite person and the Sync switch are greyed, with R1 under the switch", async () => {
  const html = await render("/src/components/panel/WorkspaceShareBlock.tsx", "WorkspaceShareBlock", workspaceProps({ workspacePlain: true }, false));
  const invite = html.match(/<button[^>]*>(?:(?!<\/button>).)*Invite person<\/button>/s)?.[0] ?? "";
  assert.match(invite, /aria-disabled="true"/);
  assert.match(invite, new RegExp(`aria-description="${R1}"`));
  const toggle = html.match(/<button[^>]*aria-pressed[^>]*>/)?.[0] ?? "";
  assert.match(toggle, /aria-disabled="true"/);
  assert.ok(html.includes(`>${R1}</p>`), "the reason line under the switch");
});

test("on an encrypted workspace address neither is greyed for the address", async () => {
  const html = await render("/src/components/panel/WorkspaceShareBlock.tsx", "WorkspaceShareBlock", workspaceProps({}, false));
  assert.ok(!html.includes(R1));
  const toggle = html.match(/<button[^>]*aria-pressed[^>]*>/)?.[0] ?? "";
  assert.doesNotMatch(toggle, /aria-disabled="true"/);
});

function devicesFor(over: Record<string, unknown>) {
  return {
    view: devicesView(),
    pairing: null,
    deviceName: "Laptop",
    browser: false,
    justPaired: "",
    decisions: [],
    syncAlerts: [],
    syncProgress: "",
    pairReason: "",
    browserLines: [],
    address,
    ...over,
  };
}

test("My devices on a stored plain group address: the notice, Add device greyed with R1, the own row's state word", async () => {
  const devices = devicesFor({
    address: { ...address, groupPlain: PLAIN },
    view: devicesApi.plainDevicesView(devicesView(), true, [], S1),
  });
  const html = await render("/src/components/panel/MyDevicesBlock.tsx", "MyDevicesBlock", {
    devices,
    server: "wss://relay.example:443",
    reason: "",
    onReturnFocus: noop,
  });
  assert.ok(html.includes(T2), "the notice");
  assert.ok(html.includes(">Change address…<"), "with its one action");
  const add = html.match(/<button[^>]*>(?:(?!<\/button>).)*Add device<\/button>/s)?.[0] ?? "";
  assert.match(add, /aria-disabled="true"/);
  assert.equal(html.split(`>${R1}</p>`).length - 1, 1, "the reason line under Add device, once");
  assert.ok(html.includes(`>${S1}</p>`), "the own row's third line");
});

test("Back up with passkey is greyed with R1 on a plain group address, Remove backup is not", async () => {
  const backup = (backedUp: boolean) => ({
    backedUp,
    busy: "",
    message: null,
    available: true,
    backUp: noop,
    remove: noop,
    forget: noop,
    restore: noop,
    plainRestore: null,
  });
  const row = async (backedUp: boolean) =>
    render("/src/components/panel/KeyBackupBlock.tsx", "KeyBackupRow", { backup: backup(backedUp), plainReason: R1, reasonId: "why" });
  const off = await row(false);
  const button = off.match(/<button[^>]*>/)?.[0] ?? "";
  assert.match(button, /aria-disabled="true"/);
  // Its reason is the line under Add device, tied by aria-describedby; the row does not repeat it.
  assert.match(button, /aria-describedby="why"/);
  assert.ok(!off.includes(R1), "the row shows no line of its own");
  const on = await row(true);
  assert.doesNotMatch(on.match(/<button[^>]*>/)?.[0] ?? "", /aria-disabled="true"|aria-describedby/);
});

test("a passkey restore that read a plain record shows T2 and the form, prefilled with the server it came from", async () => {
  const restore = {
    form: { scope: "group", old: PLAIN, usedBy: "Used by My devices.", checking: "", problem: "", text: "", retry: false },
    initial: "cloud.lan",
    submit: noop,
    cancel: noop,
  };
  const html = await render("/src/components/panel/KeyBackupBlock.tsx", "PlainRestoreForm", {
    backup: { plainRestore: restore },
  });
  assert.ok(html.includes(T2));
  assert.ok(html.includes(`>${PLAIN}</p>`), "the old address");
  assert.ok(html.includes("Used by My devices."));
  assert.match(html, /<input[^>]*value="cloud.lan"/);
  assert.ok(html.includes(">Cancel<") && html.includes(">Restore<"));
  const none = await render("/src/components/panel/KeyBackupBlock.tsx", "PlainRestoreForm", { backup: { plainRestore: null } });
  assert.equal(none, "");
});

test("the restore's same-cloud proof reads the backup record at the typed server", async () => {
  const { backupProof } = (await server.ssrLoadModule("/src/lib/plainRestore.ts")) as Loaded;
  const read = (room: string) => ({ kind: "read", identity: "", room, server: PLAIN, label: "" });
  assert.equal(backupProof(read("r1"), "r1"), "same-cloud");
  assert.equal(backupProof(read("r2"), "r1"), "not-held", "another cloud's record of another room");
  assert.equal(backupProof({ kind: "refused-unknown", text: "" }, "r1"), "not-held", "an empty server");
  assert.equal(backupProof({ kind: "failed", text: "" }, "r1"), "unanswered");
  assert.equal(backupProof(null, "r1"), "unanswered");
});

test("the Change address form is an inline form box with its old address cut in the middle and the full text in a tooltip", async () => {
  const long = `ws://${"a".repeat(30)}.cloud.example.org:8787`;
  const html = await render("/src/components/panel/ChangeAddressForm.tsx", "ChangeAddressForm", {
    form: formOf({ old: long }),
    address,
  });
  assert.match(html, /role="group"[^>]*aria-label="Change address"/);
  assert.match(html, /rounded-\[5px\]/, "the box surface of the inline forms");
  assert.match(html, /border:1px solid color-mix/, "its 1 px border");
  assert.ok(html.includes(`title="${long}"`), "the full address as the tooltip");
  assert.ok(html.includes("\u2026") && !html.includes(`>${long}<`), "cut in the middle, not shown whole");
  assert.ok(html.includes("ws://aaaa") && html.includes("org:8787"), "start and end stay readable");
});

test("Try again after unreachable and timed out, not after the other problems", async () => {
  const withProblem = async (problem: string, retry: boolean) =>
    render("/src/components/panel/ChangeAddressForm.tsx", "ChangeAddressForm", {
      form: formOf({ problem, retry }),
      address,
    });
  const unreachable = await withProblem("Cannot reach cloud.lan. Nothing was changed.", true);
  assert.match(unreachable, /aria-label="Try again"/);
  const notHeld = await withProblem("This server does not hold your devices.", false);
  assert.doesNotMatch(notHeld, /Try again/);
  const { canRetry } = (await server.ssrLoadModule("/src/hooks/useAddressChange.ts")) as Loaded;
  for (const [problem, yes] of [
    ["unreachable", true],
    ["timed-out", true],
    ["not-held", false],
    ["not-curvyo", false],
    ["removed", false],
    ["plain", false],
    ["write-refused", false],
  ] as const) {
    assert.equal(canRetry(problem), yes, problem);
  }
});

test("the focus after the form closes: the button after Cancel, the own row after a change", async () => {
  const { focusAfterForm } = (await server.ssrLoadModule("/src/lib/changeFocus.ts")) as Loaded;
  assert.equal(focusAfterForm(true, false, true), "change-button", "Escape and Cancel");
  assert.equal(focusAfterForm(true, false, false), "own-row", "a change that went through removed the notice");
  assert.equal(focusAfterForm(true, true, true), "", "still open");
  assert.equal(focusAfterForm(false, false, true), "", "never opened");
});

test("long addresses are cut in the middle only when they are long", async () => {
  const { cutMiddle } = (await server.ssrLoadModule("/src/lib/cutMiddle.ts")) as Loaded;
  assert.equal(cutMiddle("ws://192.168.1.20:8787"), "ws://192.168.1.20:8787");
  const cut = cutMiddle(`wss://${"x".repeat(80)}.example.org:8443`);
  assert.equal([...cut].length, 36);
  assert.ok(cut.startsWith("wss://xx") && cut.endsWith("org:8443") && cut.includes("\u2026"));
});

test("the plain-address notice cuts a long address in the middle with the full text as tooltip", async () => {
  const long = `ws://${"b".repeat(60)}.lan:8787`;
  const html = await render("/src/components/panel/PlainAddressNotice.tsx", "PlainAddressNotice", {
    scope: "group",
    address,
    shown: long,
  });
  assert.ok(html.includes(`title="${long}"`));
  assert.ok(!html.includes(`>${long}<`) && html.includes("\u2026"));
});

test("Connect for a device code is greyed with R1 while the tab's server is plain", async () => {
  const joiner = async (plainServer: boolean) =>
    render("/src/components/panel/PairingBlocks.tsx", "JoinerBlock", {
      devices: { ...devicesFor({}), plainServer, setDeviceName: noop, joinDevices: noop, cancelPairing: noop, syncedFolder: { path: "", refusal: "" }, browser: true },
      view: null,
      server: PLAIN,
      code: "ABCD-EFGH",
      onClose: noop,
    });
  const plain = await joiner(true);
  const connect = plain.match(/<button[^>]*>(?:(?!<\/button>).)*Connect<\/button>/s)?.[0] ?? "";
  assert.match(connect, /aria-disabled="true"/);
  assert.ok(plain.includes(`>${R1}</p>`), "the reason line");
  const good = await joiner(false);
  const ok = good.match(/<button[^>]*>(?:(?!<\/button>).)*Connect<\/button>/s)?.[0] ?? "";
  assert.doesNotMatch(ok, /aria-disabled="true"/);
});

test("the needs-tls reason is for an https page with a loopback ws:// address only", async () => {
  const { needsTls } = (await server.ssrLoadModule("/src/hooks/useDevices.ts")) as Loaded;
  assert.equal(needsTls(false, "ws://localhost:8787", "https:"), true);
  assert.equal(needsTls(false, "ws://localhost:8787", "http:"), false, "http://localhost opens ws://localhost");
  assert.equal(needsTls(false, "wss://cloud.lan:443", "https:"), false);
  assert.equal(needsTls(true, "ws://localhost:8787", "https:"), false, "the desktop has no mixed content");
});

test("the Server field shows the display form with the stored form as tooltip, and the reach line is absent under a refusal", async () => {
  const { SettingField } = (await server.ssrLoadModule("/src/components/panel/ShareSettingField.tsx")) as Loaded;
  const { viewShown } = (await server.ssrLoadModule("/src/lib/relaySocket.ts")) as Loaded;
  // The page's own "loaded" flag: the bindings were initialised by hand in `before`.
  await ((await server.ssrLoadModule("/src/lib/editorSession.ts")) as Loaded).wasmReady();
  const below = react.createElement("p", null, "Cannot reach cloud.lan.");
  const field = (props: Record<string, unknown>) =>
    dom
      .renderToString(
        react.createElement(
          tooltip.TooltipProvider as never,
          null,
          react.createElement(SettingField, { label: "Server", onCommit: () => "", below, ...props }),
        ),
      )
      .replaceAll("&#x27;", "'");
  // Shown, typed back, gives the same address (ux-notes 2.1).
  assert.equal(viewShown("wss://cloud.lan:443"), "cloud.lan");
  assert.equal(viewShown("wss://cloud.lan:8443"), "cloud.lan:8443");
  assert.equal(viewShown("ws://localhost:8787"), "localhost:8787");
  assert.equal(viewShown(PLAIN), PLAIN);
  const shown = field({ value: "cloud.lan", title: "wss://cloud.lan:443" });
  assert.match(shown, /value="cloud.lan"/);
  assert.match(shown.match(/<input[^>]*>/)?.[0] ?? "", /data-state="closed"/, "the full form is the field's tooltip");
  assert.doesNotMatch(shown, /<input[^>]*\stitle=/, "not a native title");
  assert.doesNotMatch(field({ value: "cloud.lan" }).match(/<input[^>]*>/)?.[0] ?? "", /data-state/, "no tooltip without a longer form");
  assert.ok(shown.includes("Cannot reach cloud.lan."), "no refusal: the reach line stands under the field");
  const refused = field({ value: "cloud.lan", standing: T1 });
  assert.ok(refused.includes(T1));
  assert.ok(!refused.includes("Cannot reach"), "a refusal under the field: no reach line");
});

test("the Join field's refusal is tied to the field", async () => {
  const html = await render("/src/components/panel/ShareInviteJoin.tsx", "JoinEntry", {
    collab: { name: "Ann", view: { join: { phase: "refused", text: "That link has expired." } } },
    devices: undefined,
    server: "wss://cloud.lan:443",
  });
  const id = html.match(/aria-describedby="([^"]+)"/)?.[1] ?? "";
  assert.notEqual(id, "");
  assert.match(html, new RegExp(`<p id="${id}"[^>]*role="alert"`));
});

test("the Share tab's Server field holds the shown form of the stored address, the full form as its tooltip", async () => {
  await ((await server.ssrLoadModule("/src/lib/editorSession.ts")) as Loaded).wasmReady();
  const tab = (await server.ssrLoadModule("/src/components/panel/ShareTab.tsx")) as Loaded;
  const collabFor = (stored: string, over: Record<string, unknown> = {}) => ({
    view: { shared: false, live: false, subject: "Not shared", participants: [] },
    cloud: { kind: "none" },
    server: stored,
    name: "Ann",
    setServer: () => "",
    serverRefusal: "",
    replaceServer: noop,
    setName: () => "",
    reach: "idle",
    checkServer: noop,
    reconnect: noop,
    leave: noop,
    invite: null,
    createInvite: () => "",
    clearInvite: noop,
    remove: () => "",
    passphrase: null,
    submitPassphrase: noop,
    deviceKeys: async () => null,
    drive: noop,
    ...over,
  });
  const html = async (stored: string, over: Record<string, unknown> = {}) =>
    render("/src/components/panel/ShareTab.tsx", "ShareTab", {
      collab: collabFor(stored, over),
      onReturnFocus: noop,
      desktop: true,
      makeWorkspace: { browser: true },
      visible: false,
      membership: { ended: null },
    });
  assert.ok(tab.ShareTab);
  const good = await html("wss://cloud.lan:443");
  assert.match(good, /value="cloud.lan"/);
  assert.match(good.match(/<input[^>]*value="cloud.lan"[^>]*>/)?.[0] ?? "", /data-state="closed"/, "tooltip with the stored form");
  const lan = await html(PLAIN, { serverRefusal: T1 });
  assert.match(lan, /value="ws:\/\/192.168.1.20:8787"/, "a stored plain address is shown in full");
  assert.ok(lan.includes(T1));
});

// `specs/yccg-cloud/ux-notes.md` 5.1 to 5.3 (a2, W3): the Share tab on a cloud's origin.
test("on the cloud's origin the Server row is read-only with Copy; insecure or elsewhere it is gone with Join", async () => {
  await ((await server.ssrLoadModule("/src/lib/editorSession.ts")) as Loaded).wasmReady();
  const collab = (cloud: Record<string, unknown>) => ({
    view: { shared: false, live: false, subject: "Not shared", participants: [] },
    cloud,
    server: "wss://cloud.lan:443",
    name: "Ann",
    setServer: () => "",
    serverRefusal: "",
    replaceServer: noop,
    setName: () => "",
    reach: "idle",
    checkServer: noop,
    reconnect: noop,
    leave: noop,
    invite: null,
    createInvite: () => "",
    clearInvite: noop,
    remove: () => "",
    passphrase: null,
    submitPassphrase: noop,
    deviceKeys: async () => null,
    drive: noop,
  });
  const html = (cloud: Record<string, unknown>) =>
    render("/src/components/panel/ShareTab.tsx", "ShareTab", {
      collab: collab(cloud),
      onReturnFocus: noop,
      desktop: false,
      makeWorkspace: { browser: true },
      visible: false,
      membership: { ended: null },
    });
  const onCloud = await html({ kind: "cloud", address: "wss://cloud.lan:443" });
  assert.ok(onCloud.includes(">cloud.lan</p>"), "the shown form, read-only");
  assert.ok(!/<input[^>]*value="cloud.lan"/.test(onCloud), "no editable field");
  assert.match(onCloud, /aria-label="Copy address"/);
  const none = await html({ kind: "none" });
  assert.match(none, /value="cloud.lan"/, "off a cloud the field stays editable");
  for (const cloud of [{ kind: "insecure" }, { kind: "elsewhere", url: "https://cloud.example.org", address: "wss://cloud.example.org:443" }]) {
    const page = await html(cloud);
    assert.ok(!page.includes(">Server<"), `${cloud.kind}: no Server row`);
    assert.ok(!page.includes("Copy address"), `${cloud.kind}: no Copy`);
  }
});

test("My devices shows the one line with its link in place of Add device and Restore with passkey", async () => {
  const cloudLine = (await server.ssrLoadModule("/src/lib/cloudLine.ts")) as Loaded;
  const insecure = cloudLine.cloudLineOf({ kind: "insecure" });
  const elsewhere = cloudLine.cloudLineOf({ kind: "elsewhere", url: "https://cloud.example.org", address: "wss://cloud.example.org:443" });
  assert.equal(cloudLine.cloudLineOf({ kind: "cloud", address: "wss://cloud.lan:443" }), null);
  assert.equal(cloudLine.cloudLineOf({ kind: "none" }), null);
  // Only an https public URL becomes a link, and only its origin; another one is named without.
  const plain = cloudLine.cloudLineOf({ kind: "elsewhere", url: "http://localhost:8787", address: "ws://localhost:8787" });
  assert.equal(plain.text, "This cloud's address is localhost:8787.");
  assert.deepEqual([plain.link, plain.href], ["", ""]);
  const linkless = await render("/src/components/panel/CloudOriginParts.tsx", "CloudLineView", { line: plain });
  assert.ok(linkless.includes("localhost:8787") && !linkless.includes("<a "), "the line without a link");
  assert.equal(cloudLine.cloudLineOf({ kind: "elsewhere", url: "https://cloud.example.org/", address: "wss://cloud.example.org:443" }).href, "https://cloud.example.org");
  for (const [line, text, link, newTab] of [
    [insecure, "This cloud needs https for browsers.", "How to set up https", true],
    [elsewhere, "This cloud's address is cloud.example.org.", "Open it there", false],
  ] as const) {
    const html = await render("/src/components/panel/MyDevicesBlock.tsx", "MyDevicesBlock", {
      devices: devicesFor({ browser: true, view: null }),
      server: "",
      reason: "",
      onReturnFocus: noop,
      cloudLine: line,
    });
    assert.ok(html.includes(text), text);
    const anchor = html.match(/<a [^>]*>(?:(?!<\/a>).)*<\/a>/s)?.[0] ?? "";
    assert.ok(anchor.includes(link), link);
    assert.equal(/target="_blank"/.test(anchor), newTab);
    assert.ok(!html.includes("Add device"), "no Add device");
    assert.ok(!html.includes("Restore with passkey"), "no Restore with passkey");
  }
  assert.match(insecure.href, /^https:\/\/github\.com\/curvyo\/curvyo\/.*sync-server\.md#behind-a-proxy$/);
});

// UX review of a2, should-fix 1: after a copy the glyph is `Check` and a hidden status says
// "Copied"; the name stays "Copy address".
test("the Copy button shows Check and a hidden Copied status while copied", async () => {
  const draw = (copied: boolean) =>
    render("/src/components/panel/CloudOriginParts.tsx", "CloudAddressRowView", {
      address: "ws://localhost:8787",
      copied,
      onCopy: noop,
    });
  const before = await draw(false);
  const after = await draw(true);
  const status = (html: string) => html.match(/<span role="status" class="sr-only">([^<]*)<\/span>/)?.[1];
  assert.equal(status(before), "");
  assert.equal(status(after), "Copied");
  assert.match(before, /lucide-copy/);
  assert.ok(!before.includes("lucide-check"));
  assert.match(after, /lucide-check/);
  assert.ok(!after.includes("lucide-copy"));
  for (const html of [before, after]) {
    assert.match(html, /aria-label="Copy address"/);
  }
});

// UX run of a2: while the cloud line stands nothing is dialled; a counting socket class sees no
// socket, and one again once the hold is released.
test("held relay sockets: no socket is built while the cloud line stands", async () => {
  let built = 0;
  class CountingSocket {
    constructor() {
      built += 1;
    }
    close() {}
  }
  const original = (globalThis as Record<string, unknown>).WebSocket;
  Object.defineProperty(globalThis, "WebSocket", { value: CountingSocket, configurable: true, writable: true });
  try {
    const relay = (await server.ssrLoadModule("/src/lib/relaySocket.ts")) as Loaded;
    relay.holdRelaySockets(true);
    assert.equal(relay.openChecked("ws://localhost:8787").ok, false);
    assert.throws(() => relay.relaySocketFor("wss://cloud.lan:443"));
    assert.equal(built, 0, "no socket while held");
    relay.holdRelaySockets(false);
    assert.equal(relay.openChecked("ws://localhost:8787").ok, true);
    assert.equal(built, 1, "a socket once released");
  } finally {
    Object.defineProperty(globalThis, "WebSocket", { value: original, configurable: true, writable: true });
  }
});

// a3 N4 (ux-notes 6.2): the cloud's address as a QR code, drawn by the Rust encoder through the wasm
// module; the toggle's names, the square's name, and no code where the page has no public https URL.
test("the QR toggle and the code: names, pressed state, and exactly the public https URL", async () => {
  const line = (await server.ssrLoadModule("/src/lib/cloudLine.ts")) as Loaded;
  const qr = line.cloudQr("wss://cloud.lan:443");
  assert.equal(qr.url, "https://cloud.lan");
  assert.equal(qr.label, "QR code of https://cloud.lan");
  assert.equal(qr.size, 25 + 8, "17 bytes at level M need version 2 (25 modules); the quiet zone adds 8");
  assert.equal(line.cloudQr("wss://cloud.lan:8443").url, "https://cloud.lan:8443");
  assert.equal(line.cloudQr("ws://localhost:8787"), null, "a page on this computer has no public URL");
  const draw = (open: boolean, code: unknown) =>
    render("/src/components/panel/CloudOriginParts.tsx", "CloudAddressRowView", {
      address: "wss://cloud.lan:443",
      copied: false,
      onCopy: noop,
      qr: code,
      qrOpen: open,
      onQrToggle: noop,
    });
  const closed = await draw(false, qr);
  assert.match(closed, /aria-label="Show QR code"/);
  assert.match(closed, /aria-pressed="false"/);
  assert.ok(!closed.includes("<svg role=\"img\""));
  const open = await draw(true, qr);
  // The name does not change with the state; `aria-pressed` and the Pressed look tell it.
  assert.match(open, /aria-label="Show QR code"/);
  assert.ok(!open.includes("Hide QR code"));
  assert.match(open, /aria-pressed="true"/);
  assert.match(open, /aria-pressed:bg-\[var\(--toolbar-icon-active-bg\)\]/);
  assert.match(open, /<svg role="img" aria-label="QR code of https:\/\/cloud.lan"[^>]*width="132" height="132"/); // 33 modules of 4 whole pixels
  assert.match(open, /<rect[^>]*fill="#ffffff"/);
  assert.match(open, /<path d="M\d+ \d+h\d+v1h-\d+z/);
  // No code, no toggle (and the earlier rows of the row stay as they were).
  const none = await draw(true, null);
  assert.ok(!none.includes("QR code") && !none.includes("aria-pressed"));
});

// a3 N3 (ux-notes 6.1, 8): a found cloud whose announced address is not https is a row that is
// shown, `aria-disabled`, with the rule's text as its description, and a press does not pick it.
test("the cloud list: a plain entry is disabled with the rule's text, a good one reads 'name, address'", async () => {
  const list = await server.ssrLoadModule("/src/components/InlinePickList.tsx");
  const found = await server.ssrLoadModule("/src/lib/cloudFind.ts");
  const wasm = await server.ssrLoadModule("/src/lib/cloudFindWasm.ts");
  const texts = wasm.findTexts();
  const rows = found
    .rowsOf(
      {
        available: true,
        reason: null,
        searching: false,
        entries: [
          { name: "Old", url: "http://cloud.lan" },
          { name: "Workshop", url: "https://cloud.lan" },
        ],
      },
      wasm.findRule,
      texts,
    )
    .map((r: Loaded) => ({ id: r.id, name: r.name, detail: "", status: r.second, statusFull: r.full, disabled: r.disabled }));
  const html = await render("/src/components/InlinePickList.tsx", "InlinePickList", {
    label: texts.button,
    listLabel: texts.list,
    className: "",
    dense: true,
    initiallyOpen: true,
    rows,
    onPick: noop,
  });
  assert.ok(list.InlinePickList);
  assert.match(html, /aria-label="Clouds on this network"/);
  assert.match(html, /aria-label="Workshop, cloud.lan"/);
  const old = html.slice(html.indexOf('data-id="http://cloud.lan|Old"') - 80, html.indexOf("Old</span>") + 400);
  assert.match(old, /aria-disabled="true"/);
  assert.ok(old.includes(`aria-description="${T1}"`), old);
  assert.ok(old.includes("--field-invalid"), "the reason is drawn in the invalid colour");
});
