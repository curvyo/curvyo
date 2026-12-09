import assert from "node:assert/strict";
import { test } from "node:test";

import { openRelaySocket } from "../src/lib/openRelaySocket.ts";

/** The rule as the wasm module answers it, for the cases a test names. */
const check = (address: string) =>
  address.startsWith("ws://192.168.") ? "Not encrypted: stand-in text" : "";

test("a refused address gets no socket: the constructor is never called", () => {
  let built = 0;
  const result = openRelaySocket("ws://192.168.1.20:8787", check, () => {
    built += 1;
    return {} as WebSocket;
  });
  assert.deepEqual(result, { ok: false, kind: "plain", refusal: "Not encrypted: stand-in text" });
  assert.equal(built, 0);
});

test("an allowed address gets a socket from the constructor", () => {
  const socket = {} as WebSocket;
  const seen: string[] = [];
  const result = openRelaySocket("wss://relay.example:443/", check, (address) => {
    seen.push(address);
    return socket;
  });
  assert.deepEqual(result, { ok: true, socket });
  assert.deepEqual(seen, ["wss://relay.example:443/"]);
});

test("a constructor that throws is a typed failure, not an exception", () => {
  const result = openRelaySocket("wss://relay.example:443/", check, () => {
    throw new Error("blocked");
  });
  assert.deepEqual(result, { ok: false, kind: "failed", refusal: "" });
});
