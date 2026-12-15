// What a relay connection presents to the cloud (`specs/yccg-cloud` b2, Frage n3zg: A): a ticket
// per socket for a browser with a session, the device group named without one, nothing to
// wait for on the desktop, and a ticket request that does not answer is a failed attempt.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  RelayCredentials,
  type CredentialDeps,
  type TicketAnswer,
  base64urlBytes,
  readLinkedGroup,
  readTicket,
} from "../src/lib/relayCredential.ts";

const TICKET_TEXT = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const ACCOUNT = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const ORIGIN = "wss://cloud.lan:443";
const ELSEWHERE = "wss://other.lan:443";

function body(ticket = TICKET_TEXT, account = ACCOUNT): string {
  return JSON.stringify({ ticket, account, expires_in: 60 });
}

test("a ticket answer carries 32 ticket bytes and the 16 bytes of the account", () => {
  const answer = readTicket(200, body());
  assert.equal(answer.kind, "ticket");
  if (answer.kind === "ticket") {
    assert.deepEqual(Array.from(answer.ticket), Array.from({ length: 32 }, (_, i) => i));
    assert.deepEqual(Array.from(answer.account), Array.from({ length: 16 }, () => 0xa1));
  }
});

test("401 is the session that ended; anything else, or a damaged 200, is a cloud that cannot answer now", () => {
  assert.deepEqual(readTicket(401, '{"error":"signed-out"}'), { kind: "signed-out" });
  for (const [status, text] of [
    [0, ""],
    [503, '{"error":"busy"}'],
    [502, "bad gateway"],
    [400, "{}"],
    [200, "not json"],
    [200, "[]"],
    [200, "null"],
    [200, body("short")],
    [200, body(TICKET_TEXT, "not hex")],
    [200, body(TICKET_TEXT + "=")],
    [200, JSON.stringify({ ticket: 1, account: ACCOUNT })],
  ] as const) {
    assert.deepEqual(readTicket(status, text), { kind: "busy" }, `${status} ${text}`);
  }
});

test("base64url reads the url alphabet without padding and nothing else", () => {
  assert.deepEqual(Array.from(base64urlBytes("-_8") ?? []), [251, 255]);
  assert.equal(base64urlBytes("a+b"), null);
  assert.equal(base64urlBytes("a b"), null);
});

test("GET /api/account names the linked group room, or none", () => {
  assert.equal(readLinkedGroup('{"rooms":0,"bytes":0,"linked_group":null}'), null);
  assert.equal(readLinkedGroup(`{"rooms":2,"bytes":9,"linked_group":"${ACCOUNT}"}`), ACCOUNT);
  assert.equal(readLinkedGroup('{"rooms":0}'), undefined);
  assert.equal(readLinkedGroup('{"linked_group":"nope"}'), undefined);
  assert.equal(readLinkedGroup("x"), undefined);
});

function rig(overrides: Partial<CredentialDeps> = {}, answers: TicketAnswer[] = []) {
  const calls = { fetches: 0, signedOut: 0 };
  const credentials = new RelayCredentials(
    {
      fetchTicket: async () => {
        calls.fetches += 1;
        return answers.shift() ?? { kind: "busy" };
      },
      desktop: false,
      hadSession: () => false,
      onSignedOut: () => {
        calls.signedOut += 1;
      },
      ...overrides,
    },
    20,
  );
  return { credentials, calls };
}

const TICKET: TicketAnswer = { kind: "ticket", account: new Uint8Array(16).fill(1), ticket: new Uint8Array(32).fill(2) };

test("a connection waits until the page knows its place, its session and its device group", async () => {
  const { credentials } = rig({}, [TICKET]);
  let done = false;
  const pending = credentials.prepare(ORIGIN).then((p) => {
    done = true;
    return p;
  });
  await Promise.resolve();
  assert.equal(done, false);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  await Promise.resolve();
  assert.equal(done, false, "the group is not known yet");
  credentials.setGroup("6e".repeat(16));
  const prepared = await pending;
  assert.notEqual(prepared, "retry");
});

test("a page that never answers does not hold a connection for ever", async () => {
  const { credentials } = rig();
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.ticket.length, 0);
  }
});

test("a browser with a session fetches a ticket for each connection and presents it", async () => {
  const { credentials, calls } = rig({}, [TICKET, TICKET]);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  credentials.setGroup("6e".repeat(16));
  for (let i = 1; i <= 2; i += 1) {
    const prepared = await credentials.prepare(ORIGIN);
    assert.notEqual(prepared, "retry");
    if (prepared !== "retry") {
      assert.equal(prepared.who, "browser");
      assert.equal(prepared.ticket.length, 32);
      assert.equal(prepared.account.length, 16);
    }
    assert.equal(calls.fetches, i);
  }
});

test("a browser without a session fetches nothing and connects as a signed-out browser", async () => {
  const { credentials, calls } = rig();
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(false);
  credentials.setGroup("");
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.who, "browser");
    assert.equal(prepared.ticket.length, 0);
  }
  assert.equal(calls.fetches, 0);
});

test("a session that ended says so in who the device is", async () => {
  const { credentials } = rig({ hadSession: () => true });
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(false);
  credentials.setGroup("");
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.who, "ended");
  }
});

test("a 401 to the ticket request connects without one and tells the page", async () => {
  const { credentials, calls } = rig({ hadSession: () => true }, [{ kind: "signed-out" }]);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  credentials.setGroup("");
  credentials.wantGroupLink(true);
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.who, "ended");
    assert.equal(prepared.ticket.length, 0);
    assert.equal(prepared.linkGroup, false, "a Link needs a ticket");
  }
  assert.equal(calls.signedOut, 1);
  // The session is out from now on: no second request.
  await credentials.prepare(ORIGIN);
  assert.equal(calls.fetches, 1);
});

test("a cloud that cannot hand a ticket out is a failed attempt, tried again by the session", async () => {
  const { credentials } = rig({}, [{ kind: "busy" }]);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  credentials.setGroup("");
  assert.equal(await credentials.prepare(ORIGIN), "retry");
});

test("the desktop never asks and presents who it is", async () => {
  const { credentials, calls } = rig({ desktop: true });
  credentials.setGroup("6e".repeat(16));
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.who, "desktop");
    assert.equal(prepared.ticket.length, 0);
  }
  assert.equal(calls.fetches, 0);
  assert.equal(credentials.groupRoom, "6e".repeat(16));
});

test("b3: a desktop with a session of the cloud presents a ticket there and only there", async () => {
  const { credentials, calls } = rig({ desktop: true }, [TICKET, TICKET]);
  credentials.setGroup("6e".repeat(16), ORIGIN);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  const own = await credentials.prepare(ORIGIN);
  assert.notEqual(own, "retry");
  if (own !== "retry") {
    assert.equal(own.who, "desktop");
    assert.equal(own.ticket.length, 32);
    assert.equal(own.account.length, 16);
    assert.equal(own.group, "6e".repeat(16));
  }
  const foreign = await credentials.prepare(ELSEWHERE);
  assert.notEqual(foreign, "retry");
  if (foreign !== "retry") {
    assert.equal(foreign.ticket.length, 0);
    assert.equal(foreign.who, "desktop");
  }
  assert.equal(calls.fetches, 1, "one ticket for one connection");
});

test("b3: a desktop whose session ended is the one that says so, and one without a session is not", async () => {
  const ended = rig({ desktop: true, hadSession: () => true }, [{ kind: "signed-out" }]);
  ended.credentials.setGroup("");
  ended.credentials.setPlace(true, ORIGIN);
  ended.credentials.setSession(true);
  const first = await ended.credentials.prepare(ORIGIN);
  assert.notEqual(first, "retry");
  if (first !== "retry") {
    assert.equal(first.who, "ended");
    assert.equal(first.ticket.length, 0);
  }
  assert.equal(ended.calls.signedOut, 1);
  const plain = rig({ desktop: true });
  plain.credentials.setGroup("");
  plain.credentials.setPlace(true, ORIGIN);
  plain.credentials.setSession(false);
  const second = await plain.credentials.prepare(ORIGIN);
  assert.notEqual(second, "retry");
  if (second !== "retry") {
    assert.equal(second.who, "desktop");
  }
  assert.equal(plain.calls.fetches, 0);
});

test("b3: the ticket request is told which cloud's relay it is for", async () => {
  const asked: string[] = [];
  const credentials = new RelayCredentials(
    {
      fetchTicket: async (address) => {
        asked.push(address);
        return TICKET;
      },
      desktop: true,
      hadSession: () => false,
      onSignedOut: () => undefined,
      sameServer: (a, b) => a === b,
    },
    20,
  );
  credentials.setGroup("");
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  await credentials.prepare(ORIGIN);
  assert.deepEqual(asked, [ORIGIN]);
});

test("S3: a ticket is fetched only for the relay of this page's own cloud", async () => {
  const { credentials, calls } = rig({}, [TICKET, TICKET]);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  credentials.setGroup("");
  const foreign = await credentials.prepare(ELSEWHERE);
  assert.notEqual(foreign, "retry");
  if (foreign !== "retry") {
    assert.equal(foreign.ticket.length, 0);
    assert.equal(foreign.linkRooms, false, "no link rides on a connection without a ticket");
  }
  assert.equal(calls.fetches, 0, "the cloud never hears of a foreign relay");
  await credentials.prepare(ORIGIN);
  assert.equal(calls.fetches, 1);
});

test("S1: the device group is named only to the relay the group lives on", async () => {
  const { credentials } = rig({ desktop: true });
  const room = "6e".repeat(16);
  credentials.setGroup(room, "wss://cloud.lan:443");
  const own = await credentials.prepare("wss://cloud.lan:443");
  const lan = await credentials.prepare("ws://192.168.1.5:8787");
  const none = await credentials.prepare("");
  assert.notEqual(own, "retry");
  assert.notEqual(lan, "retry");
  assert.notEqual(none, "retry");
  if (own !== "retry" && lan !== "retry" && none !== "retry") {
    assert.equal(own.group, room);
    assert.equal(lan.group, "");
    assert.equal(none.group, "");
  }
  credentials.setGroup(room, "");
  const unknown = await credentials.prepare("wss://cloud.lan:443");
  assert.notEqual(unknown, "retry");
  if (unknown !== "retry") {
    assert.equal(unknown.group, "", "a group whose server is not known is named to nobody");
  }
});

test("a page off a cloud has no session to wait for", async () => {
  const { credentials, calls } = rig();
  credentials.setPlace(false);
  credentials.setGroup("");
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  assert.equal(calls.fetches, 0);
});

test("the links wanted ride on the connection while a ticket is presented", async () => {
  const { credentials } = rig({}, [TICKET]);
  credentials.setPlace(true, ORIGIN);
  credentials.setSession(true);
  credentials.setGroup("");
  credentials.wantGroupLink(true);
  credentials.wantRoomLinks(true);
  const prepared = await credentials.prepare(ORIGIN);
  assert.notEqual(prepared, "retry");
  if (prepared !== "retry") {
    assert.equal(prepared.linkGroup, true);
    assert.equal(prepared.linkRooms, true);
  }
});
