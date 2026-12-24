// The cloud channel's states and greeting (`specs/yccg-cloud` plan D3.2; criteria 69, 71, 75, 84,
// 85): a stand-in machine room and socket drive `createCloudChannel`.
import { test } from "node:test";
import assert from "node:assert/strict";

import { type MachineRoomLike, type SocketLike, NOT_VERIFIED_PAUSE_MS, TICKET_MS, createCloudChannel, endState, refusalState } from "../src/lib/cloudChannel.ts";

const NO_TIMERS = { set: () => 0, clear: () => undefined, every: () => 0 };

function standIn(script: { onOpen: string; onSend?: (text: string) => string }) {
  const sent: string[] = [];
  let keyring = 0;
  const room: MachineRoomLike = {
    next_send: () => undefined,
    receive: () => "[]",
    open_channel: () => script.onOpen,
    send_message: (text) => {
      sent.push(text);
      return script.onSend ? script.onSend(text) : "[]";
    },
    send_keyring_entries: () => {
      keyring += 1;
      return "[]";
    },
    close_channel: () => "[]",
    tick: () => "[]",
    admitted: () => true,
    has_channel: () => false,
    connector_in_room: () => true,
  };
  const socket: SocketLike = { binaryType: "", readyState: 1, send: () => undefined, close: () => undefined, onopen: null, onmessage: null, onclose: null, onerror: null };
  return { room, socket, sent, keyring: () => keyring };
}

const message = (m: object) => ({ kind: "message", text: JSON.stringify(m) });
const greeting = JSON.stringify([
  { kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null },
  { kind: "ready" },
  message({ type: "Hello", version: "0.1.0", protocol: 1 }),
  message({ type: "Welcome", connector_name: "Shop laser", controller: null }),
  message({ type: "Authenticated", client_name: "Laptop (A7KQ)", role: "Owner" }),
  message({ type: "Status", state: { name: "Idle" }, job: null }),
]);

test("d3_69 a channel answers with the connector's greeting once its first status came", async () => {
  const s = standIn({ onOpen: "[]" });
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS });
  const opened = channel.open();
  // The room session was dialled; the record and the channel arrive as the relay answers.
  s.room.open_channel = () => greeting;
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  s.room.receive = () => JSON.stringify([{ kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null }]);
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  const answer = await opened;
  assert.equal(typeof answer, "object");
  if (typeof answer === "object") {
    assert.equal(answer.connectorName, "Shop laser");
    assert.equal(answer.role, "Owner");
    assert.equal(answer.version, "0.1.0");
  }
  assert.equal(channel.state(), "ready");
  assert.deepEqual(channel.record(), { name: "Shop laser", fingerprint: "K3QF" });
});

test("d3_75 a KeyringBehind error sends this device's keyring entries", () => {
  const s = standIn({ onOpen: "[]", onSend: () => JSON.stringify([message({ type: "Error", code: "KeyringBehind" })]) });
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS });
  void channel.open();
  channel.send({ type: "ListJobs" });
  assert.equal(s.keyring(), 1);
});

test("d3_71 a channel that did not verify is not opened again for 60 s", async () => {
  let now = 0;
  const s = standIn({ onOpen: JSON.stringify([{ kind: "ended", word: "not-verified" }]) });
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => now, random: (n) => new Uint8Array(n), timers: NO_TIMERS });
  void channel.open();
  s.room.receive = () => JSON.stringify([{ kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null }]);
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(channel.state(), "notVerified");
  now = NOT_VERIFIED_PAUSE_MS - 1;
  assert.equal(await channel.open(), "notVerified");
});

test("d3_84 the relay's refusals and the channel's ends map to the row's states", () => {
  assert.equal(refusalState("account-disabled"), "ownerDisabled");
  assert.equal(refusalState("deleted"), "deleted");
  assert.equal(refusalState("removed"), "removed");
  assert.equal(refusalState("protocol"), "cloudTooOld");
  assert.equal(endState("offline"), "offline");
  assert.equal(endState("not-verified"), "notVerified");
  assert.equal(endState("lost"), "lost");
  assert.equal(endState("limited"), null);
});

test("d3_93 a job sent through the cloud names its device and fingerprint group; this app's own reads as such", async () => {
  const { countsLine } = await import("../src/lib/jobList.ts");
  const entry = { job_id: "j", name: "Lid", lines: 412, bytes: 4300, sent_by: "Laptop (K3QF)", position: 0 };
  assert.match(countsLine(entry, "Workshop PC (A7KQ)"), /Laptop \(K3QF\)$/);
  assert.match(countsLine(entry, "Laptop (K3QF)"), /this app$/);
});

test("d3_80 an owner's app moves the room to the identity a pending rotation names; a member's does not", async () => {
  for (const role of ["owner", "member"]) {
    const moves: [string, string, number][] = [];
    const s = standIn({ onOpen: "[]" });
    s.room.role = () => role;
    s.room.has_channel = () => true;
    s.room.move_connector = (next, lan, nonce) => {
      moves.push([next, lan, nonce.length]);
      return "[]";
    };
    const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS });
    void channel.open();
    s.room.receive = () =>
      JSON.stringify([
        { kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null },
        message({ type: "Welcome", connector_name: "Shop laser", controller: null, cloud: { rotation_next: "ab".repeat(64), lan_spki_sha256: "cd".repeat(32) } }),
      ]);
    s.socket.onmessage?.({ data: new Uint8Array([1]) });
    assert.deepEqual(moves, role === "owner" ? [["ab".repeat(64), "cd".repeat(32), 24]] : [], role);
  }
});

test("m1 the heads the room verified a channel with are handed to the page's store", () => {
  const stored: string[][] = [];
  const s = standIn({ onOpen: JSON.stringify([{ kind: "ready" }, { kind: "heads", heads: ["ab".repeat(32)] }]) });
  let opened = false;
  const open = s.room.open_channel;
  s.room.open_channel = (now, nonce) => {
    opened = true;
    return open(now, nonce);
  };
  s.room.has_channel = () => opened;
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS, heads: (h) => stored.push(h) });
  void channel.open();
  s.room.receive = () => JSON.stringify([{ kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null }]);
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  assert.deepEqual(stored, [["ab".repeat(32)]]);
});

test("m1 a reopen after the rotation stores the post-rotation heads, never older ones", () => {
  const OLD = "01".repeat(32);
  const NEW = "02".repeat(32);
  const stored: string[][] = [];
  // The room as the Rust side behaves: its pin is the heads it last verified, and the switch-over's
  // confirmation moves it to the full replay, so a reopen on the same room emits the new heads.
  let pin = OLD;
  let opened = false;
  const s = standIn({ onOpen: "[]" });
  s.room.role = () => "owner";
  s.room.has_channel = () => opened;
  s.room.open_channel = () => {
    opened = true;
    return JSON.stringify([{ kind: "ready" }, { kind: "heads", heads: [pin] }]);
  };
  s.room.move_connector = () => {
    pin = NEW;
    return JSON.stringify([{ kind: "heads", heads: [NEW] }]);
  };
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS, heads: (h) => stored.push(h) });
  void channel.open();
  s.room.receive = () =>
    JSON.stringify([
      { kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null },
      message({ type: "Welcome", connector_name: "Shop laser", controller: null, cloud: { rotation_next: "ab".repeat(64), lan_spki_sha256: "cd".repeat(32) } }),
    ]);
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  // The relay drops the old connector's channel; the page opens it again on the same room.
  s.room.receive = () => JSON.stringify([{ kind: "ended", word: "lost" }]);
  opened = false;
  s.socket.onmessage?.({ data: new Uint8Array([1]) });
  s.room.receive = () => "[]";
  void channel.open();
  assert.equal(stored.at(-1)?.[0], NEW, JSON.stringify(stored));
  assert.ok(stored.slice(stored.findIndex((h) => h[0] === NEW)).every((h) => h[0] === NEW), "no older heads after the switch-over");
});

// UX review S1: a signed-in device sends its ticket first and links the room as the machine
// room's owner; signed out it sends nothing; a failed or refused link never ends the channel.
function ticketed(ticket: () => Promise<{ frame: Uint8Array; account: Uint8Array } | null>, wire: string[], known = true) {
  // The device's knowledge of itself as an admin of the room (the page keeps it in its storage).
  const flag = { value: known, get: () => flag.value, set: (v: boolean) => void (flag.value = v) };
  let tickets = 0;
  const rooms: MachineRoomLike[] = [];
  const linked: Uint8Array[] = [];
  const sockets: SocketLike[] = [];
  const mk = () => {
    const s = standIn({ onOpen: "[]" });
    let first = true;
    s.room.next_send = () => (first ? ((first = false), new Uint8Array([9])) : undefined);
    s.room.link_to_account = (account) => linked.push(account);
    s.socket.send = (bytes) => wire.push(`${rooms.length}:${bytes[0]}`);
    sockets.push(s.socket);
    rooms.push(s.room);
    return s;
  };
  const channel = createCloudChannel({
    room: () => mk().room,
    socket: () => sockets[sockets.length - 1] ?? null,
    ticket: () => {
      tickets += 1;
      return ticket();
    },
    knownOwner: flag,
    now: () => 0,
    random: (n) => new Uint8Array(n),
    timers: NO_TIMERS,
  });
  return { channel, linked, sockets, rooms, flag, tickets: () => tickets };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

test("s1 a signed-in device that knows itself as an admin sends its ticket before anything and asks for the link once per channel", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16).fill(5) }), wire);
  void t.channel.open();
  t.sockets[0]!.onopen?.();
  assert.deepEqual(wire, [], "nothing goes before the ticket is ready");
  await tick();
  assert.deepEqual(wire, ["1:7", "1:9"], "the ticket is the first frame");
  assert.equal(t.linked.length, 1);
  assert.deepEqual([...t.linked[0]!], new Array(16).fill(5));
  // The socket drops and the channel dials again: no second ticket, no second link.
  t.sockets[0]!.onclose?.();
  void t.channel.open();
  await tick();
  t.sockets[1]!.onopen?.();
  assert.equal(t.linked.length, 1);
  assert.deepEqual(wire.filter((w) => w.endsWith(":7")), ["1:7"]);
});

test("s1 a device that is not signed in sends no ticket and no link", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => null, wire);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.deepEqual(wire, ["1:9"]);
  assert.equal(t.linked.length, 0);
  const failing = ticketed(() => Promise.reject(new Error("offline")), []);
  void failing.channel.open();
  await tick();
  assert.equal(failing.channel.state(), "connecting", "a ticket that cannot be had leaves the channel as it was");
});

test("s1 a refusal of the ticketed connection dials again without the ticket and leaves the channel up", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16) }), wire);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.equal(wire[0], "1:7");
  t.rooms[0]!.receive = () => JSON.stringify([{ kind: "refused", reason: "login-required" }]);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.rooms.length, 2, "dialled again");
  assert.notEqual(t.channel.state(), "lost", "the refusal of the ticket is not the channel's state");
  t.sockets[1]!.onopen?.();
  assert.deepEqual(wire.filter((w) => w.endsWith(":7")), ["1:7"], "no ticket the second time");
  assert.equal(t.linked.length, 1);
});

// Architect review Must 1: a refusal of the ticketed connection after the channel was ready leaves
// no dead channel behind: the state goes lost, the ticketless redial opens the channel again by
// itself, and a Stop sent afterwards reaches the new room.
test("s1 a refusal of the ticketed connection after the channel was ready reopens it on the ticketless redial", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16) }), wire);
  const states: string[] = [];
  t.channel.subscribe((e) => {
    if ("state" in e) states.push(e.state);
  });
  const first = t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  t.rooms[0]!.open_channel = () => greeting;
  t.rooms[0]!.receive = () => JSON.stringify([{ kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null }]);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(typeof (await first), "object");
  assert.equal(t.channel.state(), "ready");
  // The cloud refuses the account's connection mid-session (e.g. the member's account is disabled).
  t.rooms[0]!.receive = () => JSON.stringify([{ kind: "refused", reason: "account-disabled" }]);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.rooms.length, 2, "dialled again");
  assert.equal(t.channel.state(), "lost", "the channel does not look ready while it has no channel");
  assert.equal(states.at(-1), "lost");
  // A Stop in the gap is dropped and not delivered to the new room.
  const sentBefore = t.rooms[1]!.send_message;
  let delivered = 0;
  t.rooms[1]!.send_message = (text, priority) => {
    delivered += 1;
    return sentBefore(text, priority);
  };
  t.channel.send({ type: "Stop" }, true);
  assert.equal(delivered, 0, "a Stop in the gap is not sent");
  // The ticketless connection is admitted: the channel opens again without a user action.
  let opened = false;
  t.rooms[1]!.has_channel = () => opened;
  t.rooms[1]!.open_channel = () => {
    opened = true;
    return greeting;
  };
  t.rooms[1]!.receive = () => "[]";
  t.sockets[1]!.onopen?.();
  t.sockets[1]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.channel.state(), "ready");
  assert.deepEqual(wire.filter((w) => w.endsWith(":7")), ["1:7"], "no ticket the second time");
  t.channel.send({ type: "Stop" }, true);
  assert.equal(delivered, 1, "a Stop afterwards reaches the new room");
});

test("s1 a ticket that never arrives does not hold the connection back for more than 3 s", async () => {
  const wire: string[] = [];
  let limit: (() => void) | null = null;
  const timers = {
    set: (run: () => void, ms: number) => {
      if (ms === TICKET_MS) limit = run;
      return 1;
    },
    clear: () => undefined,
    every: () => 0,
  };
  const s = standIn({ onOpen: "[]" });
  let sentHello = false;
  s.room.next_send = () => (sentHello ? undefined : ((sentHello = true), new Uint8Array([9])));
  s.room.link_to_account = () => undefined;
  s.socket.send = (bytes) => wire.push(`h:${bytes[0]}`);
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, ticket: () => new Promise(() => undefined), knownOwner: { get: () => true, set: () => undefined }, now: () => 0, random: (n) => new Uint8Array(n), timers });
  void channel.open();
  s.socket.onopen?.();
  assert.deepEqual(wire, [], "held back while the ticket is pending");
  assert.ok(limit, "a time limit was set for the ticket");
  (limit as unknown as () => void)();
  await tick();
  assert.deepEqual(wire, ["h:9"], "the Hello goes without a ticket after the limit");
});

// Frage 7zr0: B (customer, 2026-12-24): only a device that already knows itself as an admin of the
// room sends its ticket; the knowledge is learned from a verified channel's keyring only.
const verified = (role: string, rooms: MachineRoomLike[], n: number) => {
  rooms[n]!.role = () => role;
  rooms[n]!.has_channel = () => true;
  rooms[n]!.receive = () => JSON.stringify([{ kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null }, { kind: "heads", heads: ["ab".repeat(32)] }]);
};

test("7zr0 a member signed in sends no ticket request and no ticket frame, across reconnects", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16) }), wire, false);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  verified("member", t.rooms, 0);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  for (let i = 1; i < 3; i += 1) {
    t.sockets[i - 1]!.onclose?.();
    void t.channel.open();
    await tick();
    t.sockets[i]!.onopen?.();
    verified("member", t.rooms, i);
    t.sockets[i]!.onmessage?.({ data: new Uint8Array([1]) });
  }
  assert.equal(t.tickets(), 0, "the ticket is never even asked for");
  assert.equal(t.linked.length, 0);
  assert.deepEqual(wire.filter((w) => w.endsWith(":7")), []);
  assert.equal(t.flag.value, false);
});

test("7zr0 an owner in a fresh browser dials without a ticket, learns the flag from the verified keyring, then sends ticket and link", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16).fill(3) }), wire, false);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.equal(t.tickets(), 0);
  assert.deepEqual(wire, ["1:9"], "the first dial carries no ticket");
  assert.equal(t.flag.value, false, "nothing is learned before a verified keyring");
  verified("owner", t.rooms, 0);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.flag.value, true, "the flag is stored after the verified keyring");
  assert.equal(t.tickets(), 0, "no extra redial just to link");
  t.sockets[0]!.onclose?.();
  void t.channel.open();
  await tick();
  t.sockets[1]!.onopen?.();
  assert.equal(t.tickets(), 1);
  assert.deepEqual(wire.slice(1), ["2:7", "2:9"], "the second dial sends the ticket first");
  assert.equal(t.linked.length, 1);
});

test("7zr0 a keyring that shows no admin role clears the flag; the next dial sends no ticket", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16) }), wire, false);
  t.flag.value = true;
  // The first dial of a channel that was never ticketed: demoted before it sent anything.
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.equal(t.tickets(), 1, "the flag was set at this dial");
  verified("member", t.rooms, 0);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.flag.value, false, "the verified keyring shows a member: the flag is gone");
});

test("7zr0 a demoted owner's next dial after the flag was cleared sends no ticket", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => ({ frame: new Uint8Array([7]), account: new Uint8Array(16) }), wire, true);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.equal(t.tickets(), 1);
  verified("member", t.rooms, 0);
  t.sockets[0]!.onmessage?.({ data: new Uint8Array([1]) });
  assert.equal(t.flag.value, false);
  t.sockets[0]!.onclose?.();
  void t.channel.open();
  await tick();
  t.sockets[1]!.onopen?.();
  assert.equal(t.tickets(), 1, "no second ticket request");
});

test("7zr0 a signed-out owner sends nothing", async () => {
  const wire: string[] = [];
  const t = ticketed(async () => null, wire, true);
  void t.channel.open();
  await tick();
  t.sockets[0]!.onopen?.();
  assert.deepEqual(wire, ["1:9"]);
  assert.equal(t.linked.length, 0);
});
