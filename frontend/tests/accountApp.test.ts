// The desktop's Account block and the sessions list (`specs/yccg-cloud/ux-notes.md` 16): the
// rules of `lib/accountApp.ts` without a bundler, and the host's answer types that hold no secret.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type CloudMeAnswer,
  type Progress,
  type SessionRow,
  alertOfEnding,
  focusAfterRevoke,
  orderSessions,
  readCloudMe,
  readHostSignOut,
  readRevoke,
  readSessions,
  revokeBody,
} from "../src/lib/accountApp.ts";

const ME_OUT = JSON.stringify({ signed_in: false, providers: [{ id: "keycloak", name: "Keycloak" }] });
const ME_IN = JSON.stringify({ signed_in: true, display_name: "Marc", provider_id: "keycloak", provider: "Keycloak", admin: "none" });

function cloud(over: Partial<Extract<CloudMeAnswer, { kind: "cloud" }>> = {}): CloudMeAnswer {
  return { kind: "cloud", login: "optional", shown: "cloud.lan", ended: false, me: ME_OUT, ...over };
}

test("the block shows for a login cloud whose /api/me the host read, and for nothing else", () => {
  const out = readCloudMe(cloud());
  assert.equal(out?.login, "optional");
  assert.equal(out?.shown, "cloud.lan");
  assert.equal(out?.me.signedIn, false);
  assert.equal(readCloudMe(cloud({ me: ME_IN }))?.me.signedIn, true);
  assert.equal(readCloudMe(cloud({ login: "required" }))?.login, "required");
  assert.equal(readCloudMe({ kind: "none" }), null);
  assert.equal(readCloudMe(cloud({ login: "off" })), null);
  assert.equal(readCloudMe(cloud({ login: "weird" })), null);
  assert.equal(readCloudMe(cloud({ me: "not json" })), null);
});

test("an app session is never an admin: the cloud says none and the block reads it so", () => {
  const me = readCloudMe(cloud({ me: ME_IN }))?.me;
  assert.equal(me?.signedIn === true && me.admin, false);
});

function done(word: string, extra: Partial<Extract<Progress, { kind: "done" }>> = {}): Extract<Progress, { kind: "done" }> {
  return { kind: "done", word: word as never, provider: "keycloak", reference: "", wait: 0, ...extra };
}

test("each ending leaves its line under its provider's button, a sign-in leaves none", () => {
  assert.equal(alertOfEnding(done("ok")), null);
  assert.deepEqual(alertOfEnding(done("refused", { reference: "K7QD" })), { kind: "refused", provider: "keycloak", ref: "K7QD" });
  assert.deepEqual(alertOfEnding(done("unreachable")), { kind: "unreachable", provider: "keycloak" });
  assert.deepEqual(alertOfEnding(done("throttled", { wait: 240 })), { kind: "throttled", provider: "keycloak", wait: 240 });
  assert.deepEqual(alertOfEnding(done("notConnected")), { kind: "notConnected", provider: "keycloak" });
  assert.deepEqual(alertOfEnding(done("noKeyStore")), { kind: "noKeyStore", provider: "keycloak" });
  assert.deepEqual(alertOfEnding(done("incomplete")), { kind: "incomplete", provider: "keycloak" });
});

test("the host's sign-out words are the row's alerts", () => {
  assert.equal(readHostSignOut("done"), null);
  assert.deepEqual(readHostSignOut("offline"), { kind: "signOutFailed", offline: true });
  assert.deepEqual(readHostSignOut("failed"), { kind: "signOutFailed", offline: false });
});

const ROW = { id: "0123456789abcdef", kind: "browser", created: 100, last_use: 200, current: false };

test("the sessions list is read row by row and a damaged row is no list", () => {
  const rows = readSessions(200, JSON.stringify({ sessions: [ROW, { ...ROW, id: "fedcba9876543210", kind: "app", current: true }] }));
  assert.equal(rows?.length, 2);
  assert.deepEqual(rows?.[1], { id: "fedcba9876543210", app: true, created: 100, lastUse: 200, current: true });
  assert.deepEqual(readSessions(200, JSON.stringify({ sessions: [] })), []);
  for (const bad of [
    { ...ROW, id: "short" },
    { ...ROW, id: "0123456789ABCDEF" },
    { ...ROW, kind: "tablet" },
    { ...ROW, created: -1 },
    { ...ROW, last_use: "x" },
    { ...ROW, current: "yes" },
  ]) {
    assert.equal(readSessions(200, JSON.stringify({ sessions: [bad] })), null, JSON.stringify(bad));
  }
  assert.equal(readSessions(401, JSON.stringify({ sessions: [] })), null);
  assert.equal(readSessions(200, "no"), null);
  assert.equal(readSessions(200, JSON.stringify({})), null);
});

test("no row carries an address, a device or a place, whatever the cloud adds", () => {
  const rows = readSessions(200, JSON.stringify({ sessions: [{ ...ROW, ip: "10.0.0.1", device: "x", token: "t" }] }));
  assert.deepEqual(Object.keys(rows?.[0] ?? {}).sort(), ["app", "created", "current", "id", "lastUse"]);
});

function row(id: string, over: Partial<SessionRow>): SessionRow {
  return { id, app: false, created: 0, lastUse: 0, current: false, ...over };
}

test("this device first, then the latest use, then the latest sign-in", () => {
  const ordered = orderSessions([
    row("a", { lastUse: 5, created: 1 }),
    row("b", { lastUse: 9, created: 1 }),
    row("c", { lastUse: 9, created: 7 }),
    row("d", { lastUse: 1, created: 1, current: true }),
  ]);
  assert.deepEqual(ordered.map((r) => r.id), ["d", "c", "b", "a"]);
});

test("a revoke is done, also for a session that had ended, and tells when it was this device's", () => {
  assert.deepEqual(readRevoke(200, '{"ok":true,"current":false}'), { kind: "done", current: false });
  assert.deepEqual(readRevoke(200, '{"ok":true,"current":true}'), { kind: "done", current: true });
  assert.deepEqual(readRevoke(400, '{"error":"unknown"}'), { kind: "done", current: false });
  assert.deepEqual(readRevoke(401, '{"error":"signed-out"}'), { kind: "signed-out" });
  assert.deepEqual(readRevoke(0, ""), { kind: "offline" });
  assert.deepEqual(readRevoke(502, ""), { kind: "offline" });
  assert.deepEqual(readRevoke(500, "{}"), { kind: "failed" });
  assert.deepEqual(readRevoke(200, "not json"), { kind: "failed" });
});

test("the focus goes to the next row's button, else the previous one, else the disclosure row", () => {
  assert.equal(focusAfterRevoke(["a", "b", "c"], 1), "c");
  assert.equal(focusAfterRevoke(["a", "b", "c"], 2), "b");
  assert.equal(focusAfterRevoke(["a"], 0), null);
  assert.equal(revokeBody("0123456789abcdef"), '{"id":"0123456789abcdef"}');
});

// Criterion 40 b, the web view's side: no type the host answers with has a field that could carry
// the bearer, the one-time code, the verifier or the app's state.
test("the host's answers have no field for a secret", () => {
  const forbidden = /token|bearer|secret|code|verifier|state|password|authorization/i;
  const fields = [
    ...Object.keys(done("ok")),
    ...Object.keys({ kind: "waiting", address: null }),
    ...Object.keys(cloud()),
    ...Object.keys({ status: 0, body: "" }),
    ...Object.keys(orderSessions([row("a", {})])[0] ?? {}),
  ];
  for (const name of fields) {
    assert.doesNotMatch(name, forbidden, name);
  }
});
