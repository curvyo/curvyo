// M3: a connection opened under the other session state reconnects once, so it presents a ticket.
import assert from "node:assert/strict";
import { test } from "node:test";

import { RelayCredentials, type SessionState } from "../src/lib/relayCredential.ts";
import { reconnectStep } from "../src/lib/sessionReconnect.ts";
import { SyncTransport, type SocketLike, type SyncSessionPort } from "../src/lib/syncTransport.ts";

test("unknown, then signed in with a ticketless connection: reconnect once", () => {
  let opened: SessionState | null = "out";
  let step = reconnectStep(opened, "unknown");
  assert.equal(step.reconnect, false, "unknown never redoes a connection");
  step = reconnectStep(opened, "in");
  assert.equal(step.reconnect, true);
  opened = step.opened;
  assert.equal(reconnectStep(opened, "in").reconnect, false, "no loop");
});

test("signed in to signed in, or no connection: no reconnect", () => {
  assert.equal(reconnectStep("in", "in").reconnect, false);
  assert.equal(reconnectStep(null, "in").reconnect, false);
  assert.equal(reconnectStep("unknown", "in").reconnect, false);
});

test("signed in to signed out reconnects once too", () => {
  const step = reconnectStep("in", "out");
  assert.equal(step.reconnect, true);
  assert.equal(reconnectStep(step.opened, "out").reconnect, false);
});

class Session implements SyncSessionPort {
  actions: { kind: string; address: string; bytes: Uint8Array }[] = [];
  told: string[] = [];
  sync_next_action() {
    return this.actions.shift();
  }
  sync_connected() {
    this.told.push("connected");
  }
  sync_disconnected() {
    this.told.push("disconnected");
    this.actions.push({ kind: "connect", address: "wss://cloud.lan/", bytes: new Uint8Array() });
  }
  sync_received() {}
  sync_tick() {}
  sync_network_back() {
    this.told.push("back");
  }
}

class Socket implements SocketLike {
  binaryType = "blob";
  onopen: ((event: unknown) => void) | null = null;
  onclose: ((event: unknown) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  closed = false;
  send() {}
  close() {
    this.closed = true;
  }
}

test("the transport reconnects once when the session turns in, never again", async () => {
  const credentials = new RelayCredentials(
    {
      fetchTicket: async () => ({ kind: "signed-out" }),
      desktop: false,
      hadSession: () => false,
      onSignedOut: () => undefined,
      sameServer: (a, b) => a === b,
    },
    10,
  );
  credentials.setPlace(true, "wss://cloud.lan/");
  credentials.setGroup("", "");
  const sockets: Socket[] = [];
  const transport = new SyncTransport(
    () => {
      const socket = new Socket();
      sockets.push(socket);
      return socket;
    },
    () => 0,
    () => true,
    async (_session, address) => {
      await credentials.prepare(address);
      return true;
    },
    { stateFor: (a) => credentials.sessionFor(a), onChange: (l) => credentials.onSessionChange(l) },
  );
  const session = new Session();
  transport.attach(session);
  session.actions.push({ kind: "connect", address: "wss://cloud.lan/", bytes: new Uint8Array() });
  transport.drain();
  await new Promise((resolve) => setTimeout(resolve, 40));
  assert.equal(sockets.length, 1, "opened under the ready backstop, signed out");
  credentials.setSession(true);
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(sockets.length, 2, "reconnected once with the session in");
  assert.equal(sockets[0].closed, true);
  credentials.setSession(true);
  credentials.setSession(false);
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(sockets.length, 3, "signed out reconnects once");
  credentials.setSession(false);
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(sockets.length, 3, "same state: no loop");
});
