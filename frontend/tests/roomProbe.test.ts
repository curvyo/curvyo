import assert from "node:assert/strict";
import { test } from "node:test";

import type { RelaySocket } from "../src/lib/openRelaySocket.ts";
import { type ProbeLike, type Timers, runRoomProbe } from "../src/lib/roomProbe.ts";

class FakeSocket {
  binaryType = "blob";
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  sent: number[][] = [];
  closedWith: number | undefined;
  send(data: Uint8Array) {
    this.sent.push(Array.from(data));
  }
  close(code?: number) {
    this.closedWith = code;
  }
}

/** A probe stand-in: decides at the third message, answers the first one with two frames. */
class FakeProbe implements ProbeLike {
  decide = "same-cloud";
  private outbox: Uint8Array[] = [];
  private heard = 0;
  private result = "";
  first_frame() {
    return new Uint8Array([1]);
  }
  receive() {
    this.heard += 1;
    if (this.heard === 1) {
      this.outbox.push(new Uint8Array([2]), new Uint8Array([3]));
    }
    if (this.heard === 3) {
      this.result = this.decide;
    }
  }
  restart = false;
  take_frame() {
    return this.outbox.shift();
  }
  take_restart() {
    const restart = this.restart;
    this.restart = false;
    return restart;
  }
  closed() {}
  verdict() {
    return this.result;
  }
}

/** Timers a test fires by hand. */
function manualTimers() {
  const pending = new Map<number, () => void>();
  let next = 0;
  const timers: Timers = {
    set: (callback) => {
      pending.set(++next, callback);
      return next;
    },
    clear: (handle) => void pending.delete(handle as number),
  };
  return { timers, fire: () => [...pending.values()].forEach((callback) => callback()) };
}

const bytes = (...values: number[]) => ({ data: new Uint8Array(values).buffer });

function rig() {
  const socket = new FakeSocket();
  const opened: string[] = [];
  const open = (address: string): RelaySocket => {
    opened.push(address);
    return { ok: true, socket: socket as unknown as WebSocket };
  };
  return { socket, opened, open };
}

test("the probe sends its first frame on open, answers, and ends at the verdict", async () => {
  const { socket, opened, open } = rig();
  const probe = new FakeProbe();
  const done = runRoomProbe("wss://cloud.lan:443", probe, open);
  assert.deepEqual(opened, ["wss://cloud.lan:443"]);
  socket.onopen?.();
  socket.onmessage?.(bytes(9));
  socket.onmessage?.(bytes(9));
  socket.onmessage?.(bytes(9));
  assert.equal(await done, "same-cloud");
  assert.deepEqual(socket.sent, [[1], [2], [3]]);
  assert.equal(socket.closedWith, 1000);
});

test("a refused address is never opened: no socket, nothing sent", async () => {
  const sent: string[] = [];
  const result = await runRoomProbe("ws://192.168.1.20:8787", new FakeProbe(), (address) => {
    sent.push(address);
    return { ok: false, kind: "plain", refusal: "Not encrypted" };
  });
  assert.equal(result, "refused");
});

test("30 seconds of silence end as timed out and close the socket", async () => {
  const { socket, open } = rig();
  const { timers, fire } = manualTimers();
  const done = runRoomProbe("wss://cloud.lan:443", new FakeProbe(), open, undefined, timers);
  socket.onopen?.();
  fire();
  assert.equal(await done, "timed-out");
  assert.equal(socket.closedWith, 1000);
});

test("Cancel aborts the probe at once", async () => {
  const { socket, open } = rig();
  const controller = new AbortController();
  const done = runRoomProbe("wss://cloud.lan:443", new FakeProbe(), open, controller.signal);
  socket.onopen?.();
  controller.abort();
  assert.equal(await done, "cancelled");
  assert.equal(socket.closedWith, 1000);
  assert.equal(await runRoomProbe("wss://x:443", new FakeProbe(), open, controller.signal), "cancelled");
});

test("a socket that closes or fails before a verdict is unanswered", async () => {
  for (const event of ["onclose", "onerror"] as const) {
    const { socket, open } = rig();
    const done = runRoomProbe("wss://cloud.lan:443", new FakeProbe(), open);
    socket[event]?.();
    assert.equal(await done, "unanswered", event);
  }
});

test("the verdict of the probe is the result", async () => {
  const { socket, open } = rig();
  const probe = new FakeProbe();
  probe.decide = "not-held";
  const done = runRoomProbe("wss://cloud.lan:443", probe, open);
  socket.onmessage?.(bytes(9));
  socket.onmessage?.(bytes(9));
  socket.onmessage?.(bytes(9));
  assert.equal(await done, "not-held");
});

test("a socket that never opened is unanswered and never asks the probe for a verdict", async () => {
  let asked = false;
  class Spy extends FakeProbe {
    closed() {
      asked = true;
    }
  }
  const { socket, open } = rig();
  const done = runRoomProbe("wss://cloud.lan:443", new Spy(), open);
  socket.onerror?.();
  assert.equal(await done, "unanswered");
  assert.equal(asked, false, "the probe's own closed() would read as not a Curvyo server");
});

test("a socket that opened and then closed without an answer goes to the probe's verdict", async () => {
  class Closing extends FakeProbe {
    private done = "";
    closed() {
      this.done = "not-curvyo";
    }
    verdict() {
      return this.done;
    }
  }
  const { socket, open } = rig();
  const done = runRoomProbe("wss://cloud.lan:443", new Closing(), open);
  socket.onopen?.();
  socket.onclose?.();
  assert.equal(await done, "not-curvyo");
});

test("a probe asking for a new socket gets one and starts again on it", async () => {
  const sockets: FakeSocket[] = [];
  const open = (): RelaySocket => {
    const socket = new FakeSocket();
    sockets.push(socket);
    return { ok: true, socket: socket as unknown as WebSocket };
  };
  const probe = new FakeProbe();
  const done = runRoomProbe("wss://cloud.lan:443", probe, open);
  sockets[0].onopen?.();
  probe.restart = true;
  sockets[0].onmessage?.(bytes(9));
  assert.equal(sockets.length, 2, "a new socket");
  assert.equal(sockets[0].closedWith, 1000);
  assert.equal(sockets[0].onclose, null, "the old socket decides nothing");
  sockets[1].onopen?.();
  assert.deepEqual(sockets[1].sent, [[1]]);
  sockets[1].onmessage?.(bytes(1));
  sockets[1].onmessage?.(bytes(2));
  assert.equal(await done, "same-cloud");
});
