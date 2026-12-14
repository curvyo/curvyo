// The Account block's rules (`specs/yccg-cloud/ux-notes.md` 14, criteria 22 to 27): what the
// cloud's answers mean, how a return in the URL fragment is read, which outcome stands under
// which button, the per-browser flag and the start and sign-out answers.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type FlagStorage,
  type Me,
  NO_WISH,
  PROVIDER_FLAG,
  SIGNED_IN_FLAG,
  STATUS_MS,
  alertHome,
  alertOfReturn,
  blockShown,
  buttonSelector,
  endedShown,
  flagAfterMe,
  focusStep,
  noAnswer,
  readFlag,
  readProviderFlag,
  readLogin,
  readMe,
  readReturn,
  readSignOut,
  readStart,
  returnCheck,
  signInAgainStep,
  startBody,
  statusAfterMe,
  withoutFragment,
  writeFlag,
  writeProviderFlag,
} from "../src/lib/account.ts";

const OUT: Me = { signedIn: false, providers: [{ id: "keycloak", name: "Keycloak" }, { id: "authentik", name: "Authentik" }] };
const IN: Me = { signedIn: true, name: "Marc", providerId: "keycloak", provider: "Keycloak", admin: true };

test("the well-known login: optional and required offer it, anything else is off, no document is null", () => {
  assert.equal(readLogin('{"name":"W","protocols":[1,4],"login":"optional"}'), "optional");
  assert.equal(readLogin('{"login":"required"}'), "required");
  assert.equal(readLogin('{"login":"off"}'), "off");
  assert.equal(readLogin('{"name":"W"}'), "off");
  assert.equal(readLogin('{"login":"sometimes"}'), "off");
  assert.equal(readLogin("<html>"), null);
  assert.equal(readLogin("null"), null);
});

test("/api/me: signed out with providers in order, signed in with the display name and admin", () => {
  assert.deepEqual(
    readMe('{"signed_in":false,"providers":[{"id":"keycloak","name":"Keycloak"},{"id":"authentik","name":"Authentik"}]}'),
    OUT,
  );
  assert.deepEqual(
    readMe('{"signed_in":true,"display_name":"Marc","provider_id":"keycloak","provider":"Keycloak","admin":true}'),
    IN,
  );
  assert.deepEqual(
    readMe('{"signed_in":true,"display_name":"Marc","provider_id":"keycloak","provider":"Keycloak","admin":false}'),
    { ...IN, admin: false },
  );
});

test("/api/me: a damaged or foreign answer is none", () => {
  assert.equal(readMe(""), null);
  assert.equal(readMe("[]"), null);
  assert.equal(readMe('{"signed_in":true}'), null);
  assert.equal(readMe('{"signed_in":false}'), null);
  assert.equal(readMe('{"signed_in":false,"providers":[{"id":1}]}'), null);
});

test("the block shows only where login is offered and /api/me answered", () => {
  assert.equal(blockShown("optional", OUT), true);
  assert.equal(blockShown("required", IN), true);
  assert.equal(blockShown("off", OUT), false);
  assert.equal(blockShown(null, OUT), false);
  assert.equal(blockShown("optional", null), false);
});

test("a return: every outcome with its provider, reference and wait", () => {
  assert.deepEqual(readReturn("#signin=ok&provider=keycloak"), { outcome: "ok", provider: "keycloak", ref: "", wait: 0 });
  assert.deepEqual(readReturn("#signin=refused&provider=keycloak&ref=K7QD"), {
    outcome: "refused",
    provider: "keycloak",
    ref: "K7QD",
    wait: 0,
  });
  assert.deepEqual(readReturn("#signin=unreachable&provider=authentik"), {
    outcome: "unreachable",
    provider: "authentik",
    ref: "",
    wait: 0,
  });
  assert.deepEqual(readReturn("#signin=throttled&provider=keycloak&wait=240"), {
    outcome: "throttled",
    provider: "keycloak",
    ref: "",
    wait: 240,
  });
  assert.deepEqual(readReturn("#signin=incomplete&provider=keycloak"), {
    outcome: "incomplete",
    provider: "keycloak",
    ref: "",
    wait: 0,
  });
});

test("a return without a provider (no transaction found) keeps the outcome and no provider", () => {
  assert.deepEqual(readReturn("#signin=incomplete&provider="), { outcome: "incomplete", provider: "", ref: "", wait: 0 });
  assert.deepEqual(readReturn("#signin=throttled&provider=&wait=900"), {
    outcome: "throttled",
    provider: "",
    ref: "",
    wait: 900,
  });
});

test("a fragment that is not ours is none; a damaged one of ours is incomplete, never a guess", () => {
  assert.equal(readReturn(""), null);
  assert.equal(readReturn("#section-2"), null);
  assert.equal(readReturn("#other=1"), null);
  assert.equal(readReturn("#signin=bogus&provider=keycloak")?.outcome, "incomplete");
  assert.equal(readReturn("#signin=refused&provider=keycloak")?.outcome, "incomplete");
  assert.equal(readReturn("#signin=refused&provider=keycloak&ref=k7qd")?.outcome, "incomplete");
  assert.equal(readReturn("#signin=refused&provider=keycloak&ref=K7Q")?.outcome, "incomplete");
  assert.equal(readReturn("#signin=throttled&provider=keycloak&wait=soon")?.outcome, "incomplete");
  // A provider id that is no id is dropped, not shown.
  assert.equal(readReturn("#signin=ok&provider=<script>")?.provider, "");
});

test("the address without its fragment keeps the path and the query", () => {
  assert.equal(withoutFragment({ pathname: "/", search: "" }), "/");
  assert.equal(withoutFragment({ pathname: "/app/", search: "?a=1" }), "/app/?a=1");
});

test("a return's alert; ok has none, and ok with nobody signed in did not complete", () => {
  const ok = readReturn("#signin=ok&provider=keycloak");
  assert.ok(ok);
  assert.equal(alertOfReturn(ok), null);
  assert.equal(returnCheck(ok, IN), null);
  assert.deepEqual(returnCheck(ok, OUT), { kind: "incomplete", provider: "keycloak" });
  const refused = readReturn("#signin=refused&provider=authentik&ref=R2XW");
  assert.ok(refused);
  assert.deepEqual(returnCheck(refused, OUT), { kind: "refused", provider: "authentik", ref: "R2XW" });
});

test("an outcome stands under the button of its provider, else under the last button", () => {
  const providers = [{ id: "keycloak", name: "Keycloak" }, { id: "authentik", name: "Authentik" }];
  assert.equal(alertHome({ kind: "refused", provider: "keycloak", ref: "K7QD" }, providers), "keycloak");
  assert.equal(alertHome({ kind: "unreachable", provider: "authentik" }, providers), "authentik");
  assert.equal(alertHome({ kind: "incomplete", provider: "" }, providers), "authentik");
  assert.equal(alertHome({ kind: "incomplete", provider: "gone" }, providers), "authentik");
  assert.equal(alertHome({ kind: "incomplete", provider: "" }, []), null);
  // The Sign out row's own failure belongs to no button.
  assert.equal(alertHome({ kind: "signOutFailed", offline: false }, providers), null);
});

test("the start: the location is followed, the refusals become their outcome", () => {
  assert.deepEqual(readStart("keycloak", 200, '{"location":"https://id.example.org/auth?x=1"}'), {
    kind: "go",
    location: "https://id.example.org/auth?x=1",
  });
  assert.deepEqual(readStart("keycloak", 429, '{"outcome":"throttled","wait":240}'), {
    kind: "alert",
    alert: { kind: "throttled", provider: "keycloak", wait: 240 },
  });
  assert.deepEqual(readStart("keycloak", 503, '{"outcome":"unreachable"}'), {
    kind: "alert",
    alert: { kind: "unreachable", provider: "keycloak" },
  });
  // No answer: the existing "Not connected" text.
  assert.deepEqual(readStart("keycloak", 0, ""), { kind: "alert", alert: { kind: "notConnected", provider: "keycloak" } });
});

test("the start never navigates to a scheme other than https or http", () => {
  for (const location of ["javascript:alert(1)", "data:text/html,x", "//evil.example", "not a url", ""]) {
    const answer = readStart("keycloak", 200, JSON.stringify({ location }));
    assert.deepEqual(answer, { kind: "alert", alert: { kind: "incomplete", provider: "keycloak" } }, location);
  }
});

test("the start follows http only to a loopback host, as the server's own rule does", () => {
  for (const location of ["http://127.0.0.1:9000/auth", "http://localhost:9000/auth", "http://[::1]:9000/auth"]) {
    assert.deepEqual(readStart("keycloak", 200, JSON.stringify({ location })), { kind: "go", location }, location);
  }
  for (const location of ["http://id.example.org/auth", "http://127.0.0.1.example.org/auth"]) {
    const answer = readStart("keycloak", 200, JSON.stringify({ location }));
    assert.deepEqual(answer, { kind: "alert", alert: { kind: "incomplete", provider: "keycloak" } }, location);
  }
});

test("the start: any other answer did not complete", () => {
  for (const [status, text] of [
    [403, '{"error":"forbidden"}'],
    [400, '{"error":"invalid"}'],
    [404, '{"error":"not-found"}'],
    [500, "oops"],
    [200, "{}"],
    [200, "not json"],
  ] as const) {
    assert.deepEqual(readStart("keycloak", status, text), {
      kind: "alert",
      alert: { kind: "incomplete", provider: "keycloak" },
    });
  }
});

test("the start's body names the provider, as JSON", () => {
  assert.equal(startBody("keycloak"), '{"provider":"keycloak"}');
});

test("a sign-out: 200 is done, no answer is not connected, anything else could not", () => {
  assert.equal(readSignOut(200), null);
  assert.deepEqual(readSignOut(0), { kind: "signOutFailed", offline: true });
  assert.deepEqual(readSignOut(500), { kind: "signOutFailed", offline: false });
  assert.deepEqual(readSignOut(403), { kind: "signOutFailed", offline: false });
});

test("the session-ended line: only a page that was signed in and now is not", () => {
  assert.equal(endedShown(true, OUT), true);
  assert.equal(endedShown(false, OUT), false);
  assert.equal(endedShown(true, IN), false);
  assert.equal(flagAfterMe(false, IN), true);
  assert.equal(flagAfterMe(true, OUT), true);
  assert.equal(flagAfterMe(false, OUT), false);
});

function memory(): FlagStorage & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => void values.set(key, value),
    removeItem: (key) => void values.delete(key),
  };
}

test("the per-browser flag holds no name and survives storage that throws", () => {
  const store = memory();
  assert.equal(readFlag(() => store), false);
  writeFlag(() => store, true);
  assert.equal(store.values.get(SIGNED_IN_FLAG), "1");
  assert.equal(readFlag(() => store), true);
  writeFlag(() => store, false);
  assert.equal(store.values.size, 0);
  const broken = () => {
    throw new Error("blocked");
  };
  assert.equal(readFlag(broken), false);
  assert.doesNotThrow(() => writeFlag(broken, true));
});

test("a request for the first provider button waits until the button is there (M1)", () => {
  const asked = { ...NO_WISH, button: "" };
  // signed out page, the providers not read yet: nothing to focus, the wish stays
  const early = focusStep(asked, { heading: false, button: false });
  assert.equal(early.act, null);
  assert.deepEqual(early.wish, asked);
  // the providers came: the button is focused and the wish is used up
  const later = focusStep(early.wish, { heading: false, button: true });
  assert.equal(later.act, "button");
  assert.deepEqual(later.wish, NO_WISH);
  // once used up, nothing steals the focus again
  assert.equal(focusStep(later.wish, { heading: true, button: true }).act, null);
});

test("the heading's request is used up once, whatever tab mounts later (M2)", () => {
  const asked = { ...NO_WISH, heading: true };
  assert.equal(focusStep(asked, { heading: false, button: false }).act, null, "the Share tab is not shown yet");
  const done = focusStep(asked, { heading: true, button: false });
  assert.equal(done.act, "heading");
  assert.deepEqual(done.wish, NO_WISH);
  assert.equal(focusStep(done.wish, { heading: true, button: true }).act, null, "a later mount asks nothing");
});

test("the heading goes before a button, and the button keeps its wish meanwhile", () => {
  const both = { heading: true, button: "keycloak" };
  const first = focusStep(both, { heading: true, button: true });
  assert.equal(first.act, "heading");
  assert.deepEqual(first.wish, { heading: false, button: "keycloak" });
  assert.equal(focusStep(first.wish, { heading: true, button: true }).act, "button");
});

test("a button wish names the first button or a provider (S1)", () => {
  assert.equal(buttonSelector(""), "[data-account-first]");
  assert.equal(buttonSelector("keycloak"), '[data-account-provider="keycloak"]');
  assert.equal(buttonSelector('x"] , body'), "[data-account-first]", "an id that is no provider id falls back");
});

test("a status is dropped when the person signs in or out elsewhere (S3)", () => {
  const status = "Signed in as Marc.";
  assert.equal(statusAfterMe(status, IN, OUT), "", "the session ended");
  assert.equal(statusAfterMe("x", OUT, IN), "", "signed in elsewhere");
  assert.equal(statusAfterMe(status, IN, IN), status, "nothing changed");
  assert.equal(statusAfterMe(status, null, IN), status, "the first answer of the page");
  assert.ok(STATUS_MS >= 3000 && STATUS_MS <= 10000);
});

test("a cloud that is down behind its proxy is no answer (S4)", () => {
  for (const status of [0, 502, 504]) {
    assert.equal(noAnswer(status, ""), true, String(status));
    assert.equal(noAnswer(status, '{"outcome":"unreachable"}'), true, String(status));
  }
  assert.equal(noAnswer(503, "<html>Bad gateway</html>"), true);
  assert.equal(noAnswer(503, ""), true);
  assert.equal(noAnswer(503, '{"outcome":"unreachable"}'), false, "the cloud's own 503");
  assert.equal(noAnswer(500, '{"error":"store"}'), false);
  assert.equal(noAnswer(429, '{"outcome":"throttled","wait":60}'), false);
  assert.deepEqual(readStart("keycloak", 502, "<html>"), { kind: "alert", alert: { kind: "notConnected", provider: "keycloak" } });
  assert.deepEqual(readStart("keycloak", 504, ""), { kind: "alert", alert: { kind: "notConnected", provider: "keycloak" } });
  assert.deepEqual(readStart("keycloak", 503, "nope"), { kind: "alert", alert: { kind: "notConnected", provider: "keycloak" } });
  assert.deepEqual(readStart("keycloak", 503, '{"outcome":"unreachable"}'), { kind: "alert", alert: { kind: "unreachable", provider: "keycloak" } });
  assert.deepEqual(readSignOut(502, ""), { kind: "signOutFailed", offline: true });
  assert.deepEqual(readSignOut(503, "<html>"), { kind: "signOutFailed", offline: true });
  assert.deepEqual(readSignOut(500, '{"error":"store"}'), { kind: "signOutFailed", offline: false });
  assert.equal(readSignOut(200, '{"ok":true}'), null);
});

test("/api/me names the admin right in words since b2; an admin whose rights ended is still an admin", () => {
  const signedIn = (admin: string) =>
    `{"signed_in":true,"display_name":"Marc","provider_id":"keycloak","provider":"Keycloak","admin":${admin}}`;
  assert.equal((readMe(signedIn('"active"')) as { admin: boolean }).admin, true);
  assert.equal((readMe(signedIn('"renew"')) as { admin: boolean }).admin, true);
  assert.equal((readMe(signedIn('"none"')) as { admin: boolean }).admin, false);
  assert.equal((readMe(signedIn("false")) as { admin: boolean }).admin, false);
});

test("the provider of the ended session is kept as an id and nothing else", () => {
  const store = memory();
  assert.equal(readProviderFlag(() => store), "");
  writeProviderFlag(() => store, "keycloak");
  assert.equal(store.values.get(PROVIDER_FLAG), "keycloak");
  assert.equal(readProviderFlag(() => store), "keycloak");
  writeProviderFlag(() => store, "Key Cloak!");
  assert.equal(store.values.get(PROVIDER_FLAG), "keycloak", "a name or any other text is not written");
  store.values.set(PROVIDER_FLAG, "<script>");
  assert.equal(readProviderFlag(() => store), "");
  const broken = () => {
    throw new Error("blocked");
  };
  assert.equal(readProviderFlag(broken), "");
  writeProviderFlag(broken, "keycloak");
});

test("Sign in again goes straight to the provider the cloud still lists, else to the Account heading", () => {
  const providers = [{ id: "keycloak", name: "Keycloak" }, { id: "authentik", name: "Authentik" }];
  assert.deepEqual(signInAgainStep("authentik", providers), { act: "sign-in", provider: "authentik" });
  assert.deepEqual(signInAgainStep("gone", providers), { act: "heading" });
  assert.deepEqual(signInAgainStep("", providers), { act: "heading" });
  assert.deepEqual(signInAgainStep("keycloak", []), { act: "heading" });
});
