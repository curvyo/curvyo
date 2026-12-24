// What the cloud's `/api/admin/*` answers mean (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10): one
// reader per shape, the status and error word of every call and the request bodies.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  accountBody,
  allowBody,
  readAccounts,
  readAdminWindow,
  readCall,
  readCloudName,
  readIdentities,
  readOk,
  readOverview,
  readRooms,
  readSettingsAnswer,
  roomsPath,
  settingBody,
} from "../src/lib/cloudAdmin.ts";

const SETTINGS = {
  room_quota: 2_000_000_000,
  total_quota: null,
  login: "optional",
  grace_days: 30,
  grace_end: null,
  create_on_first_login: true,
};
const OVERVIEW = {
  settings: SETTINGS,
  effective_login: { login: "optional", off_because: null },
  rooms: { total: 40, unlinked: 12, unlinked_bytes: 5000 },
  providers: [
    { id: "keycloak", name: "Keycloak", issuer: "https://id.example/realms/a", email_domain: "example.org", allow_group: null, ready: true },
    { id: "corp", name: "Corp", issuer: "https://corp.example", email_domain: null, allow_group: "curvyo-users", ready: false },
  ],
  admins: [{ provider: "keycloak", subject: "3f1c9e2a" }, { provider: "corp", group: "curvyo-admins" }],
};
const call = <T>(status: number, body: unknown, read: Parameters<typeof readCall<T>>[2]) =>
  readCall(status, typeof body === "string" ? body : JSON.stringify(body), read);

test("the overview carries settings, counts, providers and admins", () => {
  const result = call(200, OVERVIEW, readOverview);
  assert.equal(result.kind, "ok");
  const value = (result as { kind: "ok"; value: ReturnType<typeof readOverview> }).value!;
  assert.deepEqual(value.settings, {
    roomQuota: 2_000_000_000,
    totalQuota: null,
    login: "optional",
    graceDays: 30,
    graceEnd: null,
    createOnFirstLogin: true,
  });
  assert.deepEqual(value.rooms, { total: 40, unlinked: 12, unlinkedBytes: 5000 });
  assert.deepEqual(value.providers[0], {
    id: "keycloak", name: "Keycloak", issuer: "https://id.example/realms/a", emailDomain: "example.org", group: "", ready: true,
  });
  assert.equal(value.providers[1].group, "curvyo-users");
  assert.deepEqual(value.admins, [
    { provider: "keycloak", subject: "3f1c9e2a", group: "" },
    { provider: "corp", subject: "", group: "curvyo-admins" },
  ]);
});

test("a damaged overview is unreadable, never half read", () => {
  for (const damaged of [
    { ...OVERVIEW, settings: { ...SETTINGS, login: "sometimes" } },
    { ...OVERVIEW, settings: { ...SETTINGS, grace_days: -1 } },
    { ...OVERVIEW, settings: { ...SETTINGS, total_quota: "5" } },
    { ...OVERVIEW, rooms: { total: 1 } },
    { ...OVERVIEW, providers: [{ id: "x" }] },
    { ...OVERVIEW, admins: "none" },
    { ...OVERVIEW, effective_login: null },
  ]) {
    assert.deepEqual(call(200, damaged, readOverview), { kind: "word", word: "unreadable" });
  }
});

test("a settings answer carries the counts the Require login sentence needs", () => {
  const answer = { settings: SETTINGS, effective_login: { login: "required", off_because: null }, rooms: OVERVIEW.rooms, unreachable: [] };
  const result = call(200, answer, readSettingsAnswer);
  assert.equal(result.kind, "ok");
  assert.equal((result as { value: { effectiveLogin: string } }).value.effectiveLogin, "required");
  assert.deepEqual(call(200, { settings: SETTINGS }, readSettingsAnswer), { kind: "word", word: "unreadable" });
});

const ACCOUNT = {
  account: "9c2e41d07b4a55c0de11aa98b2f310aa",
  name: "marc",
  provider: "Keycloak",
  created: "2026-12-13",
  last_sign_in: "2026-12-14",
  admin: false,
  own: false,
  rooms: 4,
  bytes: 1_200_000_000,
  quota: null,
  status: "enabled",
  sessions: 2,
};

test("the accounts list is read with its provider names, days, numbers and status", () => {
  const result = call(200, { accounts: [ACCOUNT, { ...ACCOUNT, account: "bb".repeat(16), quota: 5_000_000_000, status: "disabled", admin: true }] }, readAccounts);
  assert.equal(result.kind, "ok");
  const rows = (result as { value: ReturnType<typeof readAccounts> & object[] }).value;
  assert.equal(rows.length, 2);
  assert.deepEqual(rows[0], {
    id: ACCOUNT.account, name: "marc", provider: "Keycloak", created: "2026-12-13", lastSignIn: "2026-12-14",
    admin: false, own: false, rooms: 4, bytes: 1_200_000_000, quota: null, status: "enabled",
  });
  assert.equal(rows[1].quota, 5_000_000_000);
  assert.equal(rows[1].status, "disabled");
  for (const bad of [{ status: "gone" }, { quota: "5" }, { rooms: null }, { admin: "yes" }, { own: "yes" }, { name: 3 }]) {
    assert.deepEqual(call(200, { accounts: [{ ...ACCOUNT, ...bad }] }, readAccounts), { kind: "word", word: "unreadable" });
  }
});

test("the rooms of an account are read with their cut ids and the sharing", () => {
  const room = { room: "3fa9c2d1", bytes: 412_000_000, last_write: "2026-12-09", members: 3, online: 2, also_used_by: ["ben"], members_without_account: 1 };
  const result = call(200, { rooms: [room, { ...room, last_write: null }] }, readRooms);
  const rooms = (result as { value: { lastWrite: string; alsoUsedBy: string[]; withoutAccount: number }[] }).value;
  assert.equal(rooms[0].lastWrite, "2026-12-09");
  assert.equal(rooms[1].lastWrite, "");
  assert.deepEqual(rooms[0].alsoUsedBy, ["ben"]);
  assert.equal(rooms[0].withoutAccount, 1);
  assert.deepEqual(call(200, { rooms: [{ ...room, also_used_by: [3] }] }, readRooms), { kind: "word", word: "unreadable" });
  assert.equal(roomsPath("ab12"), "/api/admin/rooms?account=ab12");
});

test("d3_87 a connector's room carries its Connector cell; any other room none", () => {
  const room = { room: "3fa9c2d1", bytes: 1, last_write: null, members: 2, online: 1, also_used_by: [], members_without_account: 0 };
  const result = call(200, { rooms: [{ ...room, connector: { online_since: 1_797_172_330 } }, { ...room, connector: "offline" }, room] }, readRooms);
  const rooms = (result as { value: { connector?: number | "offline" }[] }).value;
  assert.equal(rooms[0].connector, 1_797_172_330);
  assert.equal(rooms[1].connector, "offline");
  assert.equal("connector" in rooms[2], false);
});

test("the refused sign-ins are read with their reason and no subject", () => {
  const row = { time: 1_797_172_330, provider: "keycloak", ref: "K7QD", reason: "no-account", name: "marc" };
  const result = call(200, { login: "optional", identities: [row] }, readIdentities);
  assert.deepEqual((result as { value: unknown[] }).value, [row]);
  for (const reason of ["email-domain", "group", "disabled", "full"]) {
    assert.equal(call(200, { identities: [{ ...row, reason }] }, readIdentities).kind, "ok");
  }
  assert.deepEqual(call(200, { identities: [{ ...row, reason: "because" }] }, readIdentities), { kind: "word", word: "unreadable" });
  assert.deepEqual(call(200, { identities: [] }, readIdentities), { kind: "ok", value: [] });
});

test("404 is the end of the admin window, whatever the body", () => {
  assert.deepEqual(call(404, { error: "not-found" }, readOk), { kind: "ended" });
  assert.deepEqual(call(404, "<html>nothing</html>", readOk), { kind: "ended" });
});

test("no answer, a proxy's answer and a 503 without the cloud's body are offline", () => {
  assert.deepEqual(readCall(0, "", readOk), { kind: "offline" });
  assert.deepEqual(readCall(502, "bad gateway", readOk), { kind: "offline" });
  assert.deepEqual(readCall(504, "", readOk), { kind: "offline" });
  assert.deepEqual(readCall(503, "<html>", readOk), { kind: "offline" });
});

test("every error word of the cloud is carried as it is", () => {
  for (const word of ["no-provider", "no-https", "invalid", "day-in-the-past", "not-required", "unknown-account", "unknown-ref", "filtered", "disabled", "full", "store", "name"]) {
    assert.deepEqual(call(word === "store" ? 500 : 400, { error: word }, readOk), { kind: "word", word });
  }
  assert.deepEqual(call(403, { error: "forbidden" }, readOk), { kind: "word", word: "forbidden" });
  assert.deepEqual(call(500, { error: "store", failed: 2 }, readOk), { kind: "word", word: "store" });
  assert.deepEqual(call(400, "nope", readOk), { kind: "word", word: "unreadable" });
});

test("an act answers ok true, anything else is unreadable", () => {
  assert.equal(call(200, { ok: true, changed: true }, readOk).kind, "ok");
  assert.deepEqual(call(200, { ok: false }, readOk), { kind: "word", word: "unreadable" });
});

test("the request bodies are the ones api_admin.rs reads", () => {
  assert.equal(settingBody("login", "required"), '{"key":"login","value":"required"}');
  assert.equal(settingBody("total_quota", null), '{"key":"total_quota","value":null}');
  assert.equal(settingBody("create_on_first_login", false), '{"key":"create_on_first_login","value":false}');
  assert.equal(accountBody("ab", { action: "disable" }), '{"account":"ab","action":"disable"}');
  assert.equal(accountBody("ab", { action: "quota", quota: null }), '{"account":"ab","action":"quota","quota":null}');
  assert.equal(accountBody("ab", { action: "quota", quota: 5_000_000 }), '{"account":"ab","action":"quota","quota":5000000}');
  assert.equal(accountBody("ab", { action: "delete", name: "marc" }), '{"account":"ab","action":"delete","name":"marc"}');
  assert.equal(allowBody("K7QD"), '{"ref":"K7QD"}');
});

test("/api/me names the admin window in three words", () => {
  const me = (admin: string) => `{"signed_in":true,"display_name":"m","provider_id":"k","provider":"K","admin":${admin}}`;
  assert.equal(readAdminWindow(me('"active"')), "active");
  assert.equal(readAdminWindow(me("true")), "active");
  assert.equal(readAdminWindow(me('"renew"')), "renew");
  assert.equal(readAdminWindow(me('"none"')), "none");
  assert.equal(readAdminWindow(me("false")), "none");
  assert.equal(readAdminWindow('{"signed_in":false,"providers":[]}'), "none");
  assert.equal(readAdminWindow("<html>"), "none");
});

test("the cloud's name comes from its well-known document", () => {
  assert.equal(readCloudName('{"name":"Curvyo cloud lan","protocols":[4]}'), "Curvyo cloud lan");
  assert.equal(readCloudName('{"protocols":[4]}'), "");
  assert.equal(readCloudName("<html>"), "");
});
