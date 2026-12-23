// Second tester pass on PR a0 (criteria 126, 128, 131), written from the spec and ADR 7xv5 and
// driven through the wasm module's public exports (the same ones the hooks call) with the real
// wasm binary. Sockets are counted by a fake socket class installed as the browser's; transport
// actions are counted by pumping `sync_next_action()` directly (not through `SyncTransport`).
// Every entry has a loopback or wss control that does connect.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, beforeEach, test } from "node:test";

// biome-ignore lint/suspicious/noExplicitAny: modules are loaded by the bundler at run time
type Loaded = any;
type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };

const PLAINS = ["ws://192.168.1.20:8787", "http://cloud.lan", "ws://0.0.0.0:8787", "ws://localhost.:8787", "ws://[::ffff:127.0.0.1]:8787"];
const LOOPBACK = "ws://127.0.0.1:8787";
const WSS = "wss://cloud.example";
const T1 =
  "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.";

let server: Server;
let wasm: Loaded;
let relay: Loaded;
let roomProbe: Loaded;
let keyBackup: Loaded;
let addressChange: Loaded;
let plainRestore: Loaded;

const sockets: string[] = [];
class CountingSocket {
  binaryType = "blob";
  onopen: unknown = null;
  onclose: unknown = null;
  onerror: unknown = null;
  onmessage: unknown = null;
  readyState = 0;
  constructor(address: string) {
    sockets.push(address);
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
  wasm = await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js");
  await wasm.default({
    module_or_path: readFileSync(new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url)),
  });
  relay = await server.ssrLoadModule("/src/lib/relaySocket.ts");
  roomProbe = await server.ssrLoadModule("/src/lib/roomProbe.ts");
  keyBackup = await server.ssrLoadModule("/src/lib/keyBackup.ts");
  addressChange = await server.ssrLoadModule("/src/lib/addressChange.ts");
  plainRestore = await server.ssrLoadModule("/src/lib/plainRestore.ts");
  Object.defineProperty(globalThis, "WebSocket", { value: CountingSocket, configurable: true, writable: true });
  Object.defineProperty(globalThis, "window", {
    value: { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout, crypto: globalThis.crypto },
    configurable: true,
    writable: true,
  });
});
after(async () => {
  await server.close();
});
beforeEach(() => {
  sockets.length = 0;
});

const filled = (n: number, v: number) => new Uint8Array(n).fill(v);
const NOW = 1_800_000_000_000;

/** Every connect address a session/group/pairing asks for while it is nudged every way a trigger can. */
function connectsOf(entry: Loaded): string[] {
  const out: string[] = [];
  const pump = () => {
    for (let a = entry.sync_next_action(); a; a = entry.sync_next_action()) {
      if (a.kind === "connect") {
        out.push(a.address);
      }
    }
  };
  pump();
  entry.sync_network_back(NOW + 1_000);
  pump();
  entry.sync_tick(NOW + 60_000);
  pump();
  entry.sync_disconnected(NOW + 61_000);
  pump();
  entry.sync_tick(NOW + 120_000);
  pump();
  return out;
}

/** What the page does with a connect action: opens it through the one helper. */
function openAll(addresses: string[]) {
  for (const a of addresses) {
    relay.openChecked(a);
  }
}

// ---- 126: device group resume (devices/group.json planted by hand) -----------------------------

test("c126 device group resume: a stored plain address is never dialled, by any trigger", () => {
  const made = wasm.WasmDeviceGroup.create(LOOPBACK, filled(16, 7), "Bench", filled(64, 3), filled(32, 4), filled(32, 5), 11n, NOW);
  assert.ok(made, "a group on loopback can be made");
  const room: string = made.room();
  const files = JSON.parse(made.take_files_json(true) || "{}");
  made.free();
  const keyring = Uint8Array.from(files.keyring_log ?? []);
  const list = Uint8Array.from(files.list ?? []);
  const library = Uint8Array.from(files.library ?? []);
  assert.ok(keyring.length > 0 && list.length > 0, `the group's files exist: ${Object.keys(files)}`);
  const resume = (server: string) =>
    wasm.WasmDeviceGroup.resume(server, room, keyring, list, library, files.server_seq ?? 0, "[]", filled(64, 3), filled(32, 4), filled(32, 5), 12n, NOW);
  const control = resume(LOOPBACK);
  assert.ok(control, "the control resumes");
  const controlConnects = connectsOf(control);
  assert.ok(controlConnects.length >= 1, "loopback control connects");
  openAll(controlConnects);
  assert.ok(sockets.length >= 1, "control opened a socket");
  control.free();
  for (const plain of PLAINS) {
    sockets.length = 0;
    const group = resume(plain);
    if (group) {
      const connects = connectsOf(group);
      assert.deepEqual(connects, [], `${plain}: no connect action`);
      openAll(connects);
      group.free();
    }
    assert.deepEqual(sockets, [], `${plain}: no socket`);
  }
});

// ---- 126: synced workspace resume (share.json planted), join, invite link ----------------------

test("c126 workspace resume with a planted plain share.json: no connect action by any trigger (no JS control, see comment)", () => {
  // A valid workspace marker (keyring of the workspace room) cannot be built from the page's
  // public exports without a shared workspace, so the resume itself may return false here and a
  // loopback control cannot be shown from JS. The control for this entry is the implementer's
  // `session/transport_rule_entries_tests.rs::c126_entry_a_stored_plain_workspace_address_is_never_dialled`
  // (Rust, a real marker, loopback connects). This test only pins that no trigger yields a connect.
  const fixture = readFileSync(new URL("../../curvyo-document-core/tests/fixtures/workspace_marker_share_v1.json", import.meta.url), "utf8");
  const group = wasm.WasmDeviceGroup.create(LOOPBACK, filled(16, 9), "Bench", filled(64, 3), filled(32, 4), filled(32, 5), 11n, NOW);
  const files = JSON.parse(group.take_files_json(true) || "{}");
  group.free();
  const keyring = Uint8Array.from(files.keyring_log ?? []);
  const list = Uint8Array.from(files.list ?? []);
  for (const plain of PLAINS) {
    sockets.length = 0;
    const session = new wasm.WasmSession(5n);
    session.resume_workspace(new TextEncoder().encode(fixture.replace("ws://192.168.1.20:8787", plain)), keyring, list, "Box job", "Bench", "[]", filled(64, 3), filled(32, 4), filled(32, 5), NOW);
    const connects = connectsOf(session);
    assert.deepEqual(connects, [], plain);
    openAll(connects);
    assert.deepEqual(sockets, [], plain);
    session.free();
  }
});

test("c126/c128 invite link with a plain address: refused with the text and the new-invite line; join starts nothing", () => {
  const encode = (s: string) => `curvyo://join?server=${encodeURIComponent(s)}#2.${"A".repeat(64)}`;
  for (const plain of PLAINS) {
    const link = encode(plain);
    assert.equal(wasm.invite_link_refusal(link), `${T1} Ask for a new invite.`, plain);
    const session = new wasm.WasmSession(6n);
    const answer: string = session.join_workspace(link, "Bench", "Box job", filled(64, 3), filled(32, 4), filled(32, 5), NOW);
    assert.notEqual(answer, "", `${plain}: the join must be refused`);
    assert.deepEqual(connectsOf(session), [], plain);
    session.free();
  }
  assert.equal(wasm.invite_link_refusal(encode(WSS)), "");
  assert.equal(wasm.invite_link_refusal(encode(LOOPBACK)), "");
  // join_synced_workspace with a plain address (a device of the group arriving)
  for (const plain of PLAINS) {
    const session = new wasm.WasmSession(7n);
    assert.equal(session.join_synced_workspace(plain, "07".repeat(16), "Box job", "Bench", filled(64, 3), filled(32, 4), filled(32, 5), NOW), false, plain);
    assert.deepEqual(connectsOf(session), [], plain);
    session.free();
  }
  const control = new wasm.WasmSession(8n);
  assert.equal(control.join_synced_workspace(WSS, "07".repeat(16), "Box job", "Bench", filled(64, 3), filled(32, 4), filled(32, 5), NOW), true);
  assert.ok(connectsOf(control).length >= 1);
  control.free();
});

// ---- 126: pairing, both roles, no DNS (no socket) ---------------------------------------------

test("c126 pairing: opener and joiner on a plain address are refused; loopback and wss control connect", () => {
  for (const plain of PLAINS) {
    assert.equal(wasm.WasmPairing.open(plain, filled(64, 3), "Bench", filled(32, 1), NOW), undefined, `open ${plain}`);
    assert.equal(wasm.WasmPairing.join(plain, "AAAA-AAAA", filled(64, 3), "Bench", filled(32, 1), NOW), undefined, `join ${plain}`);
  }
  for (const fine of [LOOPBACK, WSS]) {
    const p = wasm.WasmPairing.open(fine, filled(64, 3), "Bench", filled(32, 1), NOW);
    assert.ok(p, fine);
    const connects = connectsOf(p);
    assert.ok(connects.length >= 1, `${fine} connects`);
    p.free();
  }
});

// ---- 126: passkey backup write and read, record naming a plain server --------------------------

test("c126 backup: a plain address is not written, not read from; the control reads and writes", async () => {
  for (const plain of PLAINS) {
    assert.equal(wasm.WasmKeyBackup.write(filled(32, 1), filled(64, 2), "07".repeat(16), plain, "Bench", filled(24, 3)), undefined, plain);
    const outcome = await keyBackup.runExchange(plain, wasm.WasmKeyBackup.read(filled(32, 1)));
    assert.notEqual(outcome.kind, "read", plain);
    assert.deepEqual(sockets, [], plain);
  }
  const control = wasm.WasmKeyBackup.write(filled(32, 1), filled(64, 2), "07".repeat(16), WSS, "Bench", filled(24, 3));
  assert.ok(control);
  control.free();
  // Control: the same helper the exchange uses opens a socket for loopback.
  assert.equal(relay.openChecked(LOOPBACK).ok, true);
  assert.equal(sockets.length, 1, "control: one socket for loopback");
});

// ---- 126/128: the room probe -----------------------------------------------------------------

test("c126 room probe: plain addresses get no socket and the probe is never asked for a frame", async () => {
  for (const plain of PLAINS) {
    const asked: string[] = [];
    const probe = new Proxy({}, { get: (_t, name) => () => asked.push(String(name)) });
    assert.equal(await roomProbe.runRoomProbe(plain, probe, relay.openChecked), "refused", plain);
    assert.deepEqual(sockets, [], plain);
    assert.deepEqual(asked, [], plain);
  }
  // Control: a wss address does get a socket (the fake never answers; the clock stub ends it).
  const sent: string[] = [];
  const result = roomProbe.runRoomProbe(
    WSS,
    { first_frame: () => new Uint8Array([1]), receive() {}, take_frame: () => undefined, take_restart: () => false, closed() {}, verdict: () => "" },
    relay.openChecked,
    new AbortController().signal,
    { set: (cb: () => void) => setTimeout(cb, 5), clear() {} },
    5,
  );
  assert.equal(await result, "timed-out");
  assert.equal(sockets.length, 1, "control: a wss address opens a socket");
  void sent;
});

// ---- 128: the change sequence against the real wasm rule --------------------------------------

test("c128 change address: only a same-cloud proof lets anything be written; plain targets never reach the probe", async () => {
  const calls = { probe: [] as string[], commit: [] as string[] };
  const steps = (proof: string) => ({
    old: "ws://192.168.1.20:8787",
    normalize: wasm.normalize_server_address,
    refusal: relay.addressRefusal,
    probe: async (a: string) => {
      calls.probe.push(a);
      return proof;
    },
    commit: async (a: string) => {
      calls.commit.push(a);
      return { ok: true };
    },
  });
  const run = (typed: string, proof = "same-cloud") => addressChange.changeAddress(typed, steps(proof), new AbortController().signal);
  for (const typed of ["ws://10.0.0.7:8787", "http://cloud.lan", "ws://192.168.1.20:8787", "ws://0.0.0.0:8787", "192.168.1.20:8787/path"]) {
    const outcome = await run(typed);
    assert.equal(outcome.kind, "problem", typed);
    assert.deepEqual(calls, { probe: [], commit: [] }, `${typed}: neither probed nor written`);
  }
  for (const proof of ["not-held", "removed", "not-curvyo", "timed-out", "unanswered", "refused", "bogus-verdict"]) {
    const outcome = await run("cloud.example", proof);
    assert.equal(outcome.kind, "problem", proof);
    assert.deepEqual(calls.commit, [], `${proof}: nothing written`);
  }
  assert.equal(calls.probe.length, 7);
  assert.equal((await run("cloud.example", "cancelled")).kind, "cancelled");
  assert.deepEqual(calls.commit, []);
  assert.equal((await run("cloud.example", "same-cloud")).kind, "done");
  assert.deepEqual(calls.commit, ["wss://cloud.example:443"]);
});

// ---- 128: the restore path's proof is a record read -------------------------------------------

test("c128 restore proof: same room is same-cloud; another room, no record, a failed read are not", () => {
  const read = (room: string) => ({ kind: "read", identity: "00", room, server: "wss://x", label: "L" });
  assert.equal(plainRestore.backupProof(read("aa"), "aa"), "same-cloud");
  assert.equal(plainRestore.backupProof(read("bb"), "aa"), "not-held");
  assert.equal(plainRestore.backupProof({ kind: "refused-unknown", text: "" }, "aa"), "not-held");
  for (const kind of ["refused-forbidden", "damaged", "failed", "done"]) {
    assert.notEqual(plainRestore.backupProof({ kind, text: "" }, "aa"), "same-cloud", kind);
  }
  assert.equal(plainRestore.backupProof(null, "aa"), "unanswered");
});

// ---- 131: every plain source of the CSP, in every directive, csp and devCsp ---------------------

test("c131 csp and devCsp: no ws: or http: source except loopback spellings (every directive)", () => {
  const conf = JSON.parse(readFileSync(new URL("../../curvyo-app/tauri.conf.json", import.meta.url), "utf8"));
  // `http://ipc.localhost` is Tauri's own IPC alias on Windows/Android (handled inside the webview, not a
  // network host). It is `*.localhost`, which ADR 7xv5 decision 2 does NOT call loopback, so it is named
  // here as the single known exception; any other plain source fails.
  const KNOWN_EXCEPTION = ["http://ipc.localhost"];
  for (const key of ["csp", "devCsp"]) {
    const policy: string = conf.app.security[key];
    assert.equal(typeof policy, "string", key);
    let plainSeen = 0;
    for (const directive of policy.split(";").map((d) => d.trim()).filter(Boolean)) {
      const [name, ...tokens] = directive.split(/\s+/);
      for (const t of tokens) {
        assert.notEqual(t, "*", `${key} ${name}: a bare wildcard source`);
        assert.ok(!/^(ws|http):$/i.test(t), `${key} ${name}: scheme-only plain source ${t}`);
        if (/^(ws|http):\/\//i.test(t)) {
          plainSeen++;
          if (KNOWN_EXCEPTION.includes(t)) continue;
          assert.match(t, /^(ws|http):\/\/(localhost|127\.0\.0\.1|\[::1\])(:(\*|\d+))?$/i, `${key} ${name}: ${t}`);
        }
      }
    }
    assert.ok(plainSeen > 0, `${key}: the fence exists`);
    // A plain-page fetch of a LAN address must not be matched by any source (host match, no wildcard host).
    assert.ok(!/ws:\/\/\*|http:\/\/\*/.test(policy), `${key}: wildcard host on a plain scheme`);
  }
});
