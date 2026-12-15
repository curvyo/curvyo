// b3 UX review Major 1: a refused link asks again at once when the session changed, never in a loop,
// and the desktop's first dial waits for the host's answer when it holds a session.
import assert from "node:assert/strict";
import { test } from "node:test";

import { AccessAsk } from "../src/lib/accessAsk.ts";
import { ACCESS_RETRY_MS } from "../src/lib/cloudAccess.ts";
import { RelayCredentials, type CredentialDeps, type TicketAnswer } from "../src/lib/relayCredential.ts";

const ORIGIN = "wss://cloud.lan:443";
const TICKET: TicketAnswer = { kind: "ticket", account: new Uint8Array(16).fill(1), ticket: new Uint8Array(32).fill(2) };

function desktop(overrides: Partial<CredentialDeps> = {}, answers: TicketAnswer[] = [TICKET]) {
  let fetches = 0;
  const credentials = new RelayCredentials(
    {
      fetchTicket: async () => {
        fetches += 1;
        return answers.shift() ?? { kind: "busy" };
      },
      desktop: true,
      hadSession: () => false,
      onSignedOut: () => undefined,
      ...overrides,
    },
    30,
  );
  return { credentials, fetches: () => fetches };
}

test("a sign-in while a room is refused asks again on the next tick, not after ten minutes", () => {
  const { credentials } = desktop();
  const ask = new AccessAsk((l) => credentials.onSessionChange(l));
  assert.equal(ask.tick(true, 1000), false, "first sight of the refusal");
  assert.equal(ask.tick(true, 2000), false, "nothing happened");
  credentials.setSession(true);
  assert.equal(ask.tick(true, 3000), true, "the sign-in readmits it at once");
  assert.equal(ask.tick(true, 4000), false, "once, no loop");
  assert.equal(ask.tick(true, 3000 + ACCESS_RETRY_MS), true, "the ten-minute ask stays");
});

test("a session change before the refusal was noticed is not lost", () => {
  const { credentials } = desktop();
  const ask = new AccessAsk((l) => credentials.onSessionChange(l));
  credentials.setSession(true);
  assert.equal(ask.tick(false, 1000), false, "not refused: nothing to ask");
  credentials.setSession(false);
  credentials.setSession(true);
  assert.equal(ask.tick(true, 2000), true, "refused with a fresh session: ask once");
  assert.equal(ask.tick(true, 3000), false);
});

test("a link that is not refused never asks; focus asks only a refused one", () => {
  const { credentials } = desktop();
  const ask = new AccessAsk((l) => credentials.onSessionChange(l));
  ask.focus();
  assert.equal(ask.tick(false, 1000), false);
  assert.equal(ask.tick(true, 2000), false);
  ask.focus();
  assert.equal(ask.tick(true, 3000), true);
  ask.dispose();
  credentials.setSession(true);
  assert.equal(ask.tick(true, 4000), false, "a disposed watcher hears nothing");
});

test("a desktop that held a session waits for the host's answer, then presents a ticket", async () => {
  const { credentials, fetches } = desktop({ hadSession: () => true });
  credentials.setGroup("6e".repeat(16), ORIGIN);
  let done = false;
  const pending = credentials.prepare(ORIGIN).then((p) => {
    done = true;
    return p;
  });
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(done, false, "the first dial is held until cloud_me answered");
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  const prepared = await pending;
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.ticket.length, 32);
  }
  assert.equal(fetches(), 1);
});

test("a desktop that held a session but has no cloud, or no session now, is released by the answer", async () => {
  const noCloud = desktop({ hadSession: () => true });
  noCloud.credentials.setGroup("");
  const first = noCloud.credentials.prepare(ORIGIN);
  noCloud.credentials.setPlace(false);
  const a = await first;
  assert.notEqual(a, "retry");
  const out = desktop({ hadSession: () => true });
  out.credentials.setGroup("");
  const second = out.credentials.prepare(ORIGIN);
  out.credentials.setPlace(true, ORIGIN);
  out.credentials.setSession(false);
  const b = await second;
  assert.notEqual(b, "retry");
  if (b !== "retry") {
    assert.equal(b.ticket.length, 0);
    assert.equal(b.who, "ended", "a session that was there and is gone says so");
  }
  assert.equal(out.fetches(), 0);
});

test("a desktop that never held a session is not delayed", async () => {
  const { credentials } = desktop();
  credentials.setGroup("");
  const started = Date.now();
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  assert.ok(Date.now() - started < 25, "no wait for an answer nobody will give");
});

test("a revoked app session: the ticket request says signed-out, the page learns it and says so", async () => {
  let told = 0;
  const { credentials } = desktop(
    { hadSession: () => true, onSignedOut: () => (told += 1) },
    [{ kind: "signed-out" }],
  );
  credentials.setGroup("");
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  const changes: string[] = [];
  credentials.onSessionChange(() => changes.push(credentials.sessionFor(ORIGIN)));
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.who, "ended");
  }
  assert.equal(told, 1, "the Account block reads cloud_me again and shows Sign in again");
  assert.equal(credentials.sessionFor(ORIGIN), "out");
});
