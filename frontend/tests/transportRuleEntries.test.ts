// Criterion 126 (R-SYS-014, ADR 7xv5), the page's side: for every entry point a plain non-loopback
// address (stored or supplied) yields no connect action and no socket. Each test is driven through
// the entry the app uses (the wasm binding the hook calls, the `SyncTransport` with the socket
// factory the hooks pass, `openChecked`, `runExchange`, `runRoomProbe`) with the real wasm module
// and a counting socket class in place of the browser's, so "no socket" is counted, not assumed.
// Every test has a loopback control. The session's entries (share, join by invite link, resume of a
// stored marker, move to another address) are `curvyo-editor-wasm`'s
// `session/transport_rule_entries_tests.rs`; the glue's are `src/transport_rule_tests.rs`.
//
// Entry point                         | test below
// device group start (create, join)   | "device group start"
// pairing, opener and joiner          | "pairing"
// backup restore (read at an address) | "backup restore"
// the room probe                      | "the room probe"
// every other socket (reach check, background sync, collaboration) | "the socket factory"

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, beforeEach, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
// biome-ignore lint/suspicious/noExplicitAny: the wasm module and the app's modules are loaded by the bundler at run time
type Loaded = any;

const PLAIN = "ws://192.168.1.20:8787";
const LOOPBACK = "ws://127.0.0.1:8787";
const T1 =
  "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";

let server: Server;
let bindings: Loaded;
let relay: Loaded;
let transportModule: Loaded;
let keyBackup: Loaded;
let roomProbe: Loaded;

/** Every address a socket was made for. */
const made: string[] = [];

class CountingSocket {
  binaryType = "blob";
  onopen: unknown = null;
  onclose: unknown = null;
  onerror: unknown = null;
  onmessage: unknown = null;
  readyState = 0;
  constructor(address: string) {
    made.push(address);
  }
  send() {}
  close() {}
}

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
  bindings = await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js");
  await bindings.default({
    module_or_path: readFileSync(new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url)),
  });
  relay = await server.ssrLoadModule("/src/lib/relaySocket.ts");
  transportModule = await server.ssrLoadModule("/src/lib/syncTransport.ts");
  keyBackup = await server.ssrLoadModule("/src/lib/keyBackup.ts");
  roomProbe = await server.ssrLoadModule("/src/lib/roomProbe.ts");
  Object.defineProperty(globalThis, "WebSocket", { value: CountingSocket, configurable: true, writable: true });
  Object.defineProperty(globalThis, "window", {
    // `crypto` stays reachable: the wasm module reads it through `window` when there is one.
    value: { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout, crypto: globalThis.crypto },
    configurable: true,
    writable: true,
  });
});

after(async () => {
  await server.close();
});

beforeEach(() => {
  made.length = 0;
});

const identity = () => new Uint8Array(64).fill(3);
const bytes = (length: number, fill: number) => new Uint8Array(length).fill(fill);

/** The transport the hooks build: the same socket factory. */
function transportFor(session: unknown) {
  const transport = new transportModule.SyncTransport(relay.relaySocketFor, undefined, () => true);
  transport.attach(session);
  return transport;
}

test("device group start: create and join never open a socket on a plain address", () => {
  for (const make of [
    (server: string) =>
      bindings.WasmDeviceGroup.create(server, bytes(16, 7), "Workshop", identity(), bytes(32, 4), bytes(32, 5), 0x1234_5678_9abc_def0n, Date.now()),
    (server: string) =>
      bindings.WasmDeviceGroup.join(server, "07".repeat(16), "Workshop", identity(), bytes(32, 4), bytes(32, 5), 0x1234_5678_9abc_def0n, Date.now()),
  ]) {
    made.length = 0;
    const plain = make(PLAIN);
    assert.ok(plain, "the group exists (it is shown with its notice)");
    const transport = transportFor(plain);
    transport.drain();
    transport.tick();
    transport.networkBack();
    assert.deepEqual(made, [], "no socket for a plain address");
    plain.free();
    const loopback = make(LOOPBACK);
    const control = transportFor(loopback);
    control.drain();
    assert.equal(made.length, 1, "the control connects");
    loopback.free();
  }
});

test("pairing: the opener and the joiner are refused before any action", () => {
  assert.equal(bindings.WasmPairing.open(PLAIN, identity(), "Workshop", bytes(32, 1), Date.now()), undefined);
  assert.equal(bindings.WasmPairing.join(PLAIN, "not even a code", identity(), "Workshop", bytes(32, 1), Date.now()), undefined);
  const control = bindings.WasmPairing.open(LOOPBACK, identity(), "Workshop", bytes(32, 1), Date.now());
  assert.ok(control, "a loopback opener is accepted");
  control.free();
  assert.deepEqual(made, []);
});

test("backup restore: a plain record is never written and a plain address is never read from", async () => {
  // A record never names a plain address.
  assert.equal(
    bindings.WasmKeyBackup.write(bytes(32, 1), bytes(64, 2), "07".repeat(16), PLAIN, "Workshop", bytes(24, 3)),
    undefined,
  );
  const control = bindings.WasmKeyBackup.write(bytes(32, 1), bytes(64, 2), "07".repeat(16), "wss://relay.example", "Workshop", bytes(24, 3));
  assert.ok(control, "an encrypted record is written");
  control.free();
  // Reading at a plain address (the typed server, or the address in a record) opens no socket:
  // the exchange ends at once as a failure, with the passkey's secret unused.
  const outcome = await keyBackup.runExchange(PLAIN, bindings.WasmKeyBackup.read(bytes(32, 1)));
  assert.notEqual(outcome.kind, "read");
  assert.deepEqual(made, []);
  assert.equal(relay.openChecked(LOOPBACK).ok, true, "the control opens a socket");
  assert.equal(made.length, 1);
});

test("the room probe: a plain address gets no socket and nothing is sent", async () => {
  const touched: string[] = [];
  const probe = new Proxy({}, { get: (_, name) => () => touched.push(String(name)) });
  assert.equal(await roomProbe.runRoomProbe(PLAIN, probe, relay.openChecked), "refused");
  assert.deepEqual(made, []);
  assert.deepEqual(touched, [], "the probe was never asked for a frame");
});

test("the socket factory: every other caller (reach check, background sync, collaboration) is refused with the text", () => {
  const opened = relay.openChecked(PLAIN);
  assert.equal(opened.ok, false);
  assert.equal(opened.kind, "plain");
  assert.equal(opened.refusal, T1);
  assert.throws(() => relay.relaySocketFor(PLAIN), { message: T1 });
  assert.equal(relay.addressRefusal(PLAIN), T1);
  assert.deepEqual(made, []);
  assert.equal(relay.addressRefusal(LOOPBACK), "");
  assert.equal(relay.addressRefusal("wss://relay.example"), "");
});
