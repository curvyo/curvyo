// The cloud admin view, Delete my account and the typed-name confirm in every state
// (`specs/yccg-cloud/ux-notes.md` 15.6 to 15.10, 15.13), rendered on the server through the vite
// harness with the wasm module for the words (the method of `accountUi.test.ts`).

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
      sessionStorage: storage,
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

async function mount(path: string, name: string, props: Record<string, unknown>) {
  const loaded = await server.ssrLoadModule(path);
  const element = react.createElement(
    tooltip.TooltipProvider as never,
    null,
    react.createElement((loaded[name] ?? loaded.default) as never, props as never),
  );
  return dom.renderToString(element as never).replaceAll("&#x27;", "'");
}

const ACCOUNT = {
  id: "9c2e41d07b4a55c0de11aa98b2f310aa",
  name: "marc",
  provider: "Keycloak",
  created: "2026-12-13",
  lastSignIn: "2026-12-14",
  admin: false,
  own: false,
  rooms: 3,
  bytes: 1_400_000_000,
  quota: 5_000_000_000,
  status: "enabled",
};
const SETTINGS = { roomQuota: 2_000_000_000, totalQuota: null, login: "optional", graceDays: 30, graceEnd: null, createOnFirstLogin: true };
const OVERVIEW = {
  settings: SETTINGS,
  effectiveLogin: "optional",
  offBecause: null,
  rooms: { total: 40, unlinked: 12, unlinkedBytes: 5000 },
  providers: [
    { id: "keycloak", name: "Keycloak", issuer: "https://id.example/realms/curvyo", emailDomain: "example.org", group: "", ready: true },
    { id: "corp", name: "Corp", issuer: "https://corp.example", emailDomain: "", group: "curvyo-users", ready: false },
  ],
  admins: [
    { provider: "keycloak", subject: "3f1c9e2a-77b0-4c1e-9a52-0d8e1f6b2c11", group: "" },
    { provider: "corp", subject: "", group: "curvyo-admins" },
  ],
};
function api(over: Record<string, unknown> = {}) {
  return {
    page: { phase: "view", ended: false },
    overview: OVERVIEW,
    accounts: [ACCOUNT, { ...ACCOUNT, id: "bb".repeat(16), name: "ben", status: "disabled", lastSignIn: "2026-12-01", quota: null, admin: true }],
    refused: [],
    status: "",
    say: noop,
    call: async () => ({ kind: "offline" }),
    refresh: noop,
    refreshAccounts: noop,
    setOverview: noop,
    setAccounts: noop,
    ...over,
  };
}

// ---- the Account block ----------------------------------------------------------------

function view(over: Record<string, unknown> = {}, admin = false) {
  return {
    me: { signedIn: true, name: "marc", providerId: "keycloak", provider: "Keycloak", admin },
    providers: [{ id: "keycloak", name: "Keycloak" }],
    busy: null,
    alert: null,
    ended: false,
    still: "",
    signingOut: false,
    name: "marc",
    linkedGroup: undefined,
    usage: { rooms: 4, bytes: 1_200_000_000 },
    deleted: false,
    deleteAlert: null,
    deleting: false,
    ...over,
  };
}
const block = (v: Record<string, unknown>) =>
  mount("/src/components/panel/AccountBlock.tsx", "AccountBlockView", { view: v, onSignIn: noop, onSignOut: noop, onSignOutEverywhere: noop, onDelete: noop });

test("only an admin sees the Open cloud admin link, which opens a new tab", async () => {
  const html = await block(view({}, true));
  assert.match(html, /<a[^>]*href="\/#admin"[^>]*>/);
  assert.match(html, /<a[^>]*target="_blank"[^>]*rel="noopener"|<a[^>]*rel="noopener"[^>]*target="_blank"/);
  assert.match(html, /aria-label="Open cloud admin \(opens in a new tab\)"/);
  const plain = await block(view({}, false));
  assert.ok(!plain.includes("Open cloud admin"));
  assert.ok(!plain.includes("#admin"));
});

test("Delete my account is the last control, destructive, after Sign out", async () => {
  const html = await block(view());
  assert.ok(html.indexOf("Sign out everywhere") < html.indexOf("Delete my account"));
  assert.match(html, /<button[^>]*data-variant="destructive"[^>]*data-account-delete=""|<button[^>]*data-account-delete=""[^>]*data-variant="destructive"/);
  assert.ok(!html.includes('aria-disabled="true"') || !/data-account-delete[^>]*aria-disabled/.test(html));
});

test("Delete my account is greyed with its reason while the usage is unknown", async () => {
  const html = await block(view({ usage: null }));
  const button = (html.match(/<button[^>]*data-account-delete=""[^>]*>/) ?? [""])[0];
  assert.match(button, /aria-disabled="true"/);
  assert.match(button, /aria-description="Not connected\. Try again when connected\."/);
});

test("an outcome that deleted nothing is one alert under the button; a deletion is a state line", async () => {
  const html = await block(view({ deleteAlert: { kind: "notFresh", provider: "keycloak" } }));
  assert.equal((html.match(/role="alert"/g) ?? []).length, 1);
  assert.ok(html.indexOf("Delete my account") < html.indexOf("Keycloak did not ask for your sign-in again. Nothing was deleted."));
  const failed = await block(view({ deleteAlert: { kind: "failed" } }));
  assert.ok(failed.includes("Could not delete your account. Try again."));
  const gone = await block(view({ me: { signedIn: false, providers: [{ id: "keycloak", name: "Keycloak" }] }, deleted: true, name: "" }));
  assert.ok(gone.includes("Your account was deleted. Every device keeps its work as local files."));
  assert.ok(gone.indexOf("Your account was deleted.") < gone.indexOf("Sign in with Keycloak"));
  assert.ok(!gone.includes('role="status"'), "the line is a state, the announcement is the panel's one live region");
});

// ---- the typed-name confirm -----------------------------------------------------------

test("the typed-name confirm: a group named by its sentence, the field, the action greyed with its reason", async () => {
  const html = await mount("/src/components/ui/typed-name-confirm.tsx", "TypedNameConfirm", {
    sentence: "Delete marc and their 3 rooms (1.4 GB) from this cloud?",
    label: "Type marc to delete",
    reason: "Type marc to delete.",
    name: "marc",
    actionLabel: "Delete",
    actionIcon: (await server.ssrLoadModule("lucide-react")).Trash2,
    cancelLabel: "Cancel",
    onCancel: noop,
    onAct: noop,
  });
  // Named by its first sentence, which the paragraph keeps out of the tree: read once.
  const id = (html.match(/role="group"[^>]*aria-labelledby="([^"]+)"/) ?? [])[1] ?? "";
  assert.notEqual(id, "");
  assert.ok(html.includes(`<span id="${id}" aria-hidden="true">Delete marc and their 3 rooms (1.4 GB) from this cloud?</span>`));
  assert.match(html, /Type marc to delete/);
  const field = (html.match(/<input[^>]*>/) ?? [""])[0];
  assert.match(field, /autocomplete="off"/i);
  assert.match(field, /spellcheck="false"/i);
  const buttons = html.match(/<button[^>]*>/g) ?? [];
  assert.equal(buttons.length, 2);
  assert.ok(html.indexOf("Cancel") < html.indexOf(">Delete<") || html.indexOf("Cancel") < html.lastIndexOf("Delete"));
  assert.match(buttons[1] ?? "", /aria-disabled="true"/);
  assert.match(buttons[1] ?? "", /aria-description="Type marc to delete\."/);
  assert.match(buttons[1] ?? "", /data-variant="destructive"/);
});

// ---- the tables -----------------------------------------------------------------------

const room = (n: number) => ({
  id: `3fa9c2d${n}`,
  bytes: (n + 1) * 1_000_000,
  lastWrite: "2026-12-09",
  members: 3,
  online: 2,
  alsoUsedBy: ["ben"],
  withoutAccount: 1,
});

test("the room table is a real table named Rooms of marc with column headers and the summary row", async () => {
  const rooms = Array.from({ length: 14 }, (_, i) => room(i % 10)).map((r, i) => ({ ...r, id: `3fa9c2${String(i).padStart(2, "0")}` }));
  const html = await mount("/src/components/admin/RoomImpactTable.tsx", "RoomImpactTable", { name: "marc", rooms });
  assert.match(html, /<caption[^>]*>Rooms of marc<\/caption>/);
  const heads = (html.match(/<th scope="col"/g) ?? []).length;
  assert.equal(heads, 6);
  for (const word of ["Room", "Size", "Last write", "Members", "Online", "Also used by"]) {
    assert.ok(html.includes(`>${word}</th>`), word);
  }
  assert.equal((html.match(/<tr>/g) ?? []).length, 1 + 10 + 1, "header, the 10 largest, the summary");
  assert.match(html, /and 4 more rooms, /);
  assert.ok(html.includes("ben, 1 member without an account"));
  assert.ok(html.includes("9 Dec 2026"));
});

test("the own row greys Disable and Delete with the reason and keeps the quota", async () => {
  const props = (own: boolean) => ({ account: { ...ACCOUNT, own }, api: api(), quotaRef: noop, onDeleted: noop, onClose: noop });
  const mine = await mount("/src/components/admin/AccountDetails.tsx", "AccountDetails", props(true));
  const buttons = mine.match(/<button[^>]*>/g) ?? [];
  const greyed = buttons.filter((b) => b.includes('aria-disabled="true"') && b.includes("Delete it with Delete my account in the Share tab."));
  assert.equal(greyed.length, 2, "Disable and Delete");
  assert.ok(mine.includes("Quota") && mine.includes(">Disable<") && mine.includes(">Delete<"));
  const other = await mount("/src/components/admin/AccountDetails.tsx", "AccountDetails", props(false));
  assert.ok(!other.includes("Delete it with Delete my account in the Share tab."));
});

test("no rooms draws no table", async () => {
  const html = await mount("/src/components/admin/RoomImpactTable.tsx", "RoomImpactTable", { name: "marc", rooms: [] });
  assert.ok(!html.includes("<table"));
});

test("the accounts table: headers, newest sign-in first, state words, the filter, no details closed", async () => {
  const html = await mount("/src/components/admin/AccountsSection.tsx", "AccountsSection", { api: api() });
  assert.match(html, /<h2[^>]*>Accounts<\/h2>/);
  assert.match(html, /aria-label="Find account"/);
  for (const word of ["Name", "Provider", "Created", "Last sign-in", "Rooms", "Stored", "Quota", "State"]) {
    assert.ok(html.includes(`>${word}</th>`), word);
  }
  assert.ok(html.indexOf("marc, details") < html.indexOf("ben, details"));
  assert.match(html, /aria-expanded="false"/);
  assert.ok(html.includes("13 Dec 2026") && html.includes("14 Dec 2026"));
  assert.ok(html.includes("1.4 GB") && html.includes("5 GB") && html.includes("None"));
  assert.ok(html.includes("Disabled"));
  assert.ok(!html.includes("Quota</span>") && !html.includes(">Enable<"), "no details until a row opens");
});

test("the sign-in requests: Allow by reason, the reference, the empty list", async () => {
  const row = (ref: string, reason: string) => ({ time: 1_797_172_330, provider: "keycloak", ref, reason, name: "marc" });
  const html = await mount("/src/components/admin/SignInRequests.tsx", "SignInRequests", {
    api: api({ refused: [row("K7QD", "no-account"), row("DDDD", "disabled"), row("FFFF", "full"), row("GGGG", "group")] }),
  });
  assert.ok(html.includes("13 Dec 14:32"));
  assert.ok(html.includes("Keycloak"));
  const allows = html.match(/<button[^>]*aria-label="Allow marc, reference [0-9A-Z]{4}"[^>]*>/g) ?? [];
  assert.equal(allows.length, 3, "none for the disabled account");
  assert.ok(!allows.some((b) => b.includes("DDDD")));
  assert.ok(!(allows[0] ?? "").includes('aria-disabled="true"'));
  assert.match(allows[1] ?? "", /aria-disabled="true"[^>]*aria-description="The cloud holds 10,000 accounts\. Delete one first\."|aria-description="The cloud holds 10,000 accounts\. Delete one first\."[^>]*aria-disabled="true"/);
  assert.match(allows[2] ?? "", /aria-description="A filter in the configuration file refused it\./);
  assert.ok(html.includes("No account") && html.includes("Disabled") && html.includes("Account limit") && html.includes("Group"));
  const empty = await mount("/src/components/admin/SignInRequests.tsx", "SignInRequests", { api: api({ refused: [] }) });
  assert.ok(empty.includes("No refused sign-ins in the last 24 hours."));
  assert.ok(!empty.includes("<table"));
});

test("login and quotas: the switch pressed with its tooltip text, the grace row, the quotas", async () => {
  const optional = await mount("/src/components/admin/LoginSettings.tsx", "LoginSettings", { api: api() });
  const toggles = optional.match(/<button[^>]*>/g) ?? [];
  assert.match(toggles[0] ?? "", /aria-pressed="false"/);
  assert.match(toggles[0] ?? "", /aria-description="Rooms can be made without an account\."/);
  assert.ok(!optional.includes("Grace period ends"));
  assert.ok(optional.includes("Create accounts at first sign-in"));
  assert.ok(optional.includes("Room quota") && optional.includes("Total quota"));
  assert.match(optional, /aria-label="Room quota"[^>]*value="2"|value="2"[^>]*aria-label="Room quota"/);
  const required = await mount("/src/components/admin/LoginSettings.tsx", "LoginSettings", {
    api: api({ overview: { ...OVERVIEW, settings: { ...SETTINGS, login: "required", graceEnd: 4_102_444_800 } } }),
  });
  assert.match((required.match(/<button[^>]*>/g) ?? [])[0] ?? "", /aria-pressed="true"/);
  assert.ok(required.includes("Grace period ends"));
  assert.match(required, /value="2100-01-01"/);
  assert.match(required, /aria-description="12 rooms without an account"/);
  assert.match((required.match(/<button[^>]*>/g) ?? [])[0] ?? "", /aria-description="Rooms without an account need one from 1 Jan 2100\."/);
  const ended = await mount("/src/components/admin/LoginSettings.tsx", "LoginSettings", {
    api: api({ overview: { ...OVERVIEW, settings: { ...SETTINGS, login: "required", graceEnd: 1_600_000_000 } } }),
  });
  assert.ok(ended.includes("Grace period ended"));
});

test("providers and admins are plain tables with no control", async () => {
  const html = await mount("/src/components/admin/ProvidersAdmins.tsx", "ProvidersAdmins", { overview: OVERVIEW });
  assert.ok(html.includes("Providers and admins"));
  assert.match(html, /aria-description="Set in the configuration file on the server\."/);
  assert.ok(html.includes("e-mail domain example.org") && html.includes("group curvyo-users"));
  assert.ok(html.includes("Ready") && html.includes("Cannot be reached"));
  assert.ok(html.includes("Subject 3f1c9e2a...") && html.includes("Group curvyo-admins"));
  assert.equal((html.match(/<(button|input)/g) ?? []).length, 0);
});

// ---- the page --------------------------------------------------------------------------

const WHO = { name: "marc", providerId: "keycloak", provider: "Keycloak" };

test("the page: a main named Curvyo cloud admin, the h1, the four sections in order, Back to Curvyo", async () => {
  const html = await mount("/src/components/admin/AdminView.tsx", "default", {
    who: WHO,
    initial: { phase: "view", ended: false },
    cloudName: "cloud.lan",
    alert: null,
  });
  assert.match(html, /<main[^>]*aria-label="Curvyo cloud admin"/);
  assert.match(html, /<h1[^>]*tabindex="-1"[^>]*>Curvyo cloud admin<\/h1>/);
  assert.ok(html.includes("cloud.lan"));
  assert.match(html, /<a[^>]*href="\/"[^>]*>Back to Curvyo<\/a>/);
  const order = ["Accounts", "Sign-in requests", "Login and quotas", "Providers and admins"].map((w) => html.indexOf(`>${w}</h2>`));
  assert.ok(order.every((n) => n > 0) && [...order].sort((a, b) => a - b).join() === order.join(), `sections in order ${order}`);
  assert.equal((html.match(/role="status"/g) ?? []).length, 1, "one live region that exists empty");
  assert.match(html, /role="status"[^>]*><\/p>/);
});

test("the fresh sign-in: only the header and the sentence with one button for the session's provider", async () => {
  const fresh = await mount("/src/components/admin/AdminView.tsx", "default", { who: WHO, initial: { phase: "fresh", ended: false }, cloudName: "", alert: null });
  assert.ok(fresh.includes("Admin functions need a sign-in from the last 12 hours."));
  assert.ok(fresh.includes("Sign in with Keycloak"));
  assert.ok(!fresh.includes(">Accounts</h2>"));
  const ended = await mount("/src/components/admin/AdminView.tsx", "default", { who: WHO, initial: { phase: "fresh", ended: true }, cloudName: "", alert: null });
  assert.ok(ended.includes("Your admin rights ended. Sign in again."));
  assert.ok(!ended.includes("last 12 hours"));
  const refused = await mount("/src/components/admin/AdminView.tsx", "default", {
    who: WHO,
    initial: { phase: "fresh", ended: false },
    cloudName: "",
    alert: { kind: "unreachable", provider: "keycloak" },
  });
  assert.equal((refused.match(/role="alert"/g) ?? []).length, 1);
  assert.ok(refused.includes("Cannot reach Keycloak. Try again later."));
});

test("S4 and S7: a deleting account reads Deleting and offers only Delete; the own-row reason names the Share tab", async () => {
  const deleting = { ...ACCOUNT, status: "deleting" };
  const table = await mount("/src/components/admin/AccountsSection.tsx", "AccountsSection", { api: api({ accounts: [deleting] }) });
  assert.ok(table.includes(">Deleting<") && !table.includes(">Disabled<"));
  const details = await mount("/src/components/admin/AccountDetails.tsx", "AccountDetails", {
    account: deleting, api: api(), quotaRef: noop, onDeleted: noop, onClose: noop,
  });
  assert.ok(details.includes(">Delete<"));
  assert.ok(!details.includes(">Enable<") && !details.includes(">Disable<") && !details.includes("Quota"), "Delete only");
  const mine = await mount("/src/components/admin/AccountDetails.tsx", "AccountDetails", {
    account: { ...ACCOUNT, own: true }, api: api(), quotaRef: noop, onDeleted: noop, onClose: noop,
  });
  assert.ok(!mine.includes("account panel"));
});

test("S8: the disclosure chevron does not shrink in a truncated name", async () => {
  const html = await mount("/src/components/admin/AccountsSection.tsx", "AccountsSection", { api: api() });
  assert.match(html, /<svg[^>]*class="[^"]*shrink-0[^"]*"/);
});

test("S1: the admin rights that ended are a text in the fresh sign-in page", async () => {
  const words = await server.ssrLoadModule("/src/lib/cloudAdminText.ts");
  assert.equal((words.adminTexts as () => { rightsEnded: string })().rightsEnded, "Your admin rights ended. Sign in again.");
});

test("S5: a failed delete has its own text, not the settings' Could not save", async () => {
  const bindings = (await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js")) as Loaded;
  assert.equal(bindings.cloud_admin_delete_failed("marc"), "Could not delete marc: the cloud could not save it. Try again.");
});
