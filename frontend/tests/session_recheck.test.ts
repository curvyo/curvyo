// b3 UX third pass: a signed-in desktop whose start check got no answer asks again when the cloud is
// back or when a dial of it was refused, bounded; while the session is unknown the group's
// sign-in alert is not drawn.

import assert from "node:assert/strict";
import { test } from "node:test";

import { RECHECK_MAX_MS, RECHECK_MIN_MS, backoffMs, quietWhileUnknown, recheckDue, type RecheckInput } from "../src/lib/sessionRecheck.ts";

const BASE: RecheckInput = {
  desktop: true,
  hadSession: true,
  known: false,
  inFlight: false,
  reach: "unreachable",
  prevReach: "unreachable",
  refused: false,
  now: 100_000,
  lastAt: null,
  failures: 0,
};

test("cloud down at start, then up: the Connected edge asks at once", () => {
  assert.equal(recheckDue({ ...BASE, reach: "reachable", prevReach: "unreachable", lastAt: 99_900, failures: 3 }), true);
  assert.equal(recheckDue({ ...BASE, reach: "reachable", prevReach: "reaching" }), true);
});

test("a refused dial with an unknown session asks, with a back-off while the host gets no answer", () => {
  assert.equal(recheckDue({ ...BASE, refused: true }), true);
  assert.equal(recheckDue({ ...BASE, refused: true, lastAt: 100_000 - RECHECK_MIN_MS + 1 }), false);
  assert.equal(recheckDue({ ...BASE, refused: true, lastAt: 100_000 - RECHECK_MIN_MS }), true);
  assert.equal(recheckDue({ ...BASE, refused: true, failures: 2, lastAt: 100_000 - RECHECK_MIN_MS }), false);
  assert.equal(recheckDue({ ...BASE, refused: true, failures: 2, lastAt: 100_000 - backoffMs(2) }), true);
});

test("the back-off grows and is capped", () => {
  assert.equal(backoffMs(0), RECHECK_MIN_MS);
  assert.ok(backoffMs(1) > backoffMs(0));
  assert.equal(backoffMs(40), RECHECK_MAX_MS);
});

test("a hanging /api/me that answers later: one check in flight, none stacked", () => {
  assert.equal(recheckDue({ ...BASE, refused: true, inFlight: true }), false);
  assert.equal(recheckDue({ ...BASE, reach: "reachable", prevReach: "unreachable", inFlight: true }), false);
});

test("never signed in, a browser, a known session: no extra request", () => {
  const all = { refused: true, reach: "reachable" as const, prevReach: "unreachable" as const };
  assert.equal(recheckDue({ ...BASE, ...all, hadSession: false }), false);
  assert.equal(recheckDue({ ...BASE, ...all, desktop: false }), false);
  assert.equal(recheckDue({ ...BASE, ...all, known: true }), false);
});

test("nothing refused and no edge: nothing asked", () => {
  assert.equal(recheckDue(BASE), false);
  assert.equal(recheckDue({ ...BASE, reach: "reachable", prevReach: "reachable" }), false);
});

const ACCESS = { kind: "login-required", word: "Login required", state: "Login required", line: "Sign in to this cloud.", signInAgain: true } as const;

test("while the session is unknown the alert and the sign-in button are not drawn, the word stays", () => {
  const quiet = quietWhileUnknown(ACCESS, true);
  assert.equal(quiet?.line, "");
  assert.equal(quiet?.signInAgain, false);
  assert.equal(quiet?.word, "Login required");
});

test("signed out (session known) or never signed in: the alert is drawn as before", () => {
  assert.equal(quietWhileUnknown(ACCESS, false), ACCESS);
  assert.equal(quietWhileUnknown(null, true), null);
  assert.equal(quietWhileUnknown(undefined, true), undefined);
});
