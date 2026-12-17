// Delete my account (`specs/yccg-cloud/ux-notes.md` 15.6, criterion 36): the fragment of a
// return, what each outcome leaves, the typed name and its guard, and the cloud's answers.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  TYPED_GUARD_MS,
  deleteAlertOfReturn,
  deleteBody,
  deleteReturnStep,
  enabledSince,
  firstSentence,
  nameMatches,
  readAccountUsage,
  readDeleteReturn,
  readDeleteStart,
  typedActAllowed,
} from "../src/lib/accountDelete.ts";

test("every outcome word of the fragment is read, with its provider and wait", () => {
  for (const word of ["deleted", "other-account", "not-fresh", "unreachable", "incomplete", "failed"]) {
    assert.deepEqual(readDeleteReturn(`#delete=${word}&provider=keycloak`), { outcome: word, provider: "keycloak", wait: 0 });
  }
  assert.deepEqual(readDeleteReturn("#delete=throttled&provider=keycloak&wait=240"), {
    outcome: "throttled",
    provider: "keycloak",
    wait: 240,
  });
  assert.deepEqual(readDeleteReturn("#delete=deleted&provider="), { outcome: "deleted", provider: "", wait: 0 });
});

test("a fragment that is not ours is none, and a damaged one never reads as deleted", () => {
  assert.equal(readDeleteReturn(""), null);
  assert.equal(readDeleteReturn("#signin=ok&provider=keycloak"), null);
  assert.equal(readDeleteReturn("#admin"), null);
  assert.equal(readDeleteReturn("#delete=exploded")?.outcome, "incomplete");
  assert.equal(readDeleteReturn("#delete=throttled&wait=soon")?.outcome, "incomplete");
  assert.equal(readDeleteReturn("#delete=deleted&provider=Key%20Cloak")?.provider, "");
});

test("each outcome leaves its alert, deleted none", () => {
  const kinds = (word: string) => deleteAlertOfReturn(readDeleteReturn(`#delete=${word}&provider=k&wait=61`)!)?.kind ?? null;
  assert.equal(kinds("deleted"), null);
  assert.equal(kinds("other-account"), "otherAccount");
  assert.equal(kinds("not-fresh"), "notFresh");
  assert.equal(kinds("unreachable"), "unreachable");
  assert.equal(kinds("throttled"), "throttled");
  assert.equal(kinds("incomplete"), "incomplete");
  assert.equal(kinds("failed"), "failed");
});

test("deleted counts only when nobody is signed in any more", () => {
  const back = readDeleteReturn("#delete=deleted&provider=k")!;
  assert.deepEqual(deleteReturnStep(back, false), { deleted: true, alert: null });
  assert.deepEqual(deleteReturnStep(back, true), { deleted: false, alert: { kind: "failed" } });
  const other = readDeleteReturn("#delete=other-account&provider=k")!;
  assert.deepEqual(deleteReturnStep(other, true), { deleted: false, alert: { kind: "otherAccount" } });
});

test("the typed name must equal the display name after trimming, and nothing less", () => {
  assert.equal(nameMatches("marc", "marc"), true);
  assert.equal(nameMatches("  marc  ", "marc"), true);
  assert.equal(nameMatches("Marc", "marc"), false);
  assert.equal(nameMatches("mar", "marc"), false);
  assert.equal(nameMatches("marc x", "marc"), false);
  assert.equal(nameMatches("", ""), false);
  assert.equal(nameMatches("ma rc", "marc"), false);
});

test("the guard counts from the moment the field matched", () => {
  assert.equal(enabledSince(null, false, 100), null);
  assert.equal(enabledSince(null, true, 100), 100);
  assert.equal(enabledSince(100, true, 900), 100);
  assert.equal(enabledSince(100, false, 900), null);
  assert.equal(typedActAllowed(null, 5000), false);
  assert.equal(typedActAllowed(100, 100 + TYPED_GUARD_MS - 1), false);
  assert.equal(typedActAllowed(100, 100 + TYPED_GUARD_MS), true);
});

test("the usage answer needs whole numbers", () => {
  assert.deepEqual(readAccountUsage('{"rooms":4,"bytes":1200000000,"linked_group":null}'), { rooms: 4, bytes: 1_200_000_000 });
  assert.equal(readAccountUsage('{"rooms":-1,"bytes":3}'), null);
  assert.equal(readAccountUsage('{"rooms":1.5,"bytes":3}'), null);
  assert.equal(readAccountUsage('{"rooms":"4","bytes":3}'), null);
  assert.equal(readAccountUsage("nope"), null);
  assert.equal(readAccountUsage("[]"), null);
});

test("the body carries the typed name", () => {
  assert.equal(deleteBody("marc"), '{"name":"marc"}');
});

test("the start answer is the provider's address or one alert", () => {
  const go = readDeleteStart("Keycloak", 200, '{"location":"https://id.example/auth?x=1"}');
  assert.deepEqual(go, { kind: "go", location: "https://id.example/auth?x=1" });
  assert.deepEqual(readDeleteStart("K", 200, '{"location":"javascript:alert(1)"}'), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readDeleteStart("K", 200, '{"location":"http://localhost:9000/a"}').kind, "go");
  assert.deepEqual(readDeleteStart("K", 401, '{"error":"signed-out"}'), { kind: "signedOut" });
  assert.deepEqual(readDeleteStart("K", 400, '{"error":"name"}'), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readDeleteStart("K", 503, '{"outcome":"unreachable"}'), { kind: "alert", alert: { kind: "unreachable", provider: "K" } });
  assert.deepEqual(readDeleteStart("K", 429, '{"outcome":"throttled","wait":90}'), { kind: "alert", alert: { kind: "throttled", wait: 90 } });
  assert.deepEqual(readDeleteStart("K", 0, ""), { kind: "alert", alert: { kind: "notConnected" } });
  assert.deepEqual(readDeleteStart("K", 502, "<html>"), { kind: "alert", alert: { kind: "notConnected" } });
  assert.deepEqual(readDeleteStart("K", 500, "oops"), { kind: "alert", alert: { kind: "failed" } });
});

test("the confirm's group is named by its first sentence only, a number's full stop ends nothing", () => {
  assert.equal(firstSentence("Start over with an empty cloud space? Your old documents stay."), "Start over with an empty cloud space?");
  assert.equal(firstSentence("Delete your old cloud space, 4 rooms (1.2 GB)? Rooms you shared go."), "Delete your old cloud space, 4 rooms (1.2 GB)?");
  assert.equal(firstSentence("One sentence only."), "One sentence only.");
  assert.equal(firstSentence("No end"), "No end");
});
