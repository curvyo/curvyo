// `specs/yccg-cloud` N3 (criterion 5, ux-notes 6.1): the list of clouds found on the network, its
// one status line, the plain entry that can never be picked, and the confirm: nothing is asked of
// a cloud before the confirm, and never over a plain address. The rule and the words are the wasm
// module's (`npm run build:wasm` first); without it these tests are skipped.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { before, test } from "node:test";

import {
  type CloudFound,
  type ConnectWords,
  type Confirmed,
  type FindRule,
  type FindTexts,
  connect,
  createAttempts,
  noteOf,
  runConnect,
  pickable,
  rowsOf,
  usable,
} from "../src/lib/cloudFind.ts";
import { createFindSession } from "../src/lib/connectorDiscover.ts";

const BINDINGS = path.join(import.meta.dirname, "..", "src", "wasm-bindings");
const WASM = path.join(BINDINGS, "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };

let rule: FindRule;
let texts: FindTexts;
let words: ConnectWords;
let confirmName: (name: string) => string;

before(async () => {
  if (!existsSync(WASM)) {
    return;
  }
  const w = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as Record<string, (...a: string[]) => string> & {
    initSync: (options: { module: BufferSource }) => unknown;
  };
  w.initSync({ module: readFileSync(WASM) });
  rule = { normalize: w.normalize_server_address, refusal: w.check_server_address, shown: w.server_shown };
  texts = JSON.parse(w.cloud_find_texts_json()) as FindTexts;
  words = { cannotReach: w.cloud_find_cannot_reach, notACloud: w.cloud_find_not_a_cloud, elsewhere: w.cloud_elsewhere };
  confirmName = w.cloud_find_confirm_name;
});

const cloud = (entries: { name: string; url: string }[], over: Partial<CloudFound> = {}): CloudFound => ({
  available: true,
  reason: null,
  searching: false,
  entries,
  ...over,
});

test("the words are the ux-notes words, from Rust", skipWasm, () => {
  assert.equal(texts.button, "Connect to a Curvyo cloud");
  assert.equal(texts.list, "Clouds on this network");
  assert.equal(texts.searching, "Searching...");
  assert.equal(texts.noneFound, "No clouds found.");
  assert.equal(texts.unavailable, "Clouds cannot be found on this system. Type the address.");
  assert.equal(confirmName("Workshop"), "Connect to Workshop");
  assert.equal(words.cannotReach("cloud.lan"), "Cannot reach cloud.lan. Nothing was changed.");
  assert.equal(words.notACloud("cloud.lan"), "cloud.lan is not a Curvyo cloud. Nothing was changed.");
});

test("a row shows the name over the https address in its shown form", skipWasm, () => {
  const rows = rowsOf(
    cloud([
      { name: "Workshop", url: "https://cloud.lan" },
      { name: "Lab", url: "https://lab.example.org:8443" },
    ]),
    rule,
    texts,
  );
  assert.deepEqual(
    rows.map((r) => [r.name, r.second, r.disabled]),
    [
      ["Workshop", "cloud.lan", false],
      ["Lab", "lab.example.org:8443", false],
    ],
  );
});

test("a plain entry is shown disabled with the rule's own words and can never be picked", skipWasm, () => {
  const found = cloud([
    { name: "Old", url: "http://cloud.lan" },
    { name: "Local", url: "http://localhost:8787" },
    { name: "Odd", url: "ws://cloud.lan:8787" },
    { name: "Path", url: "https://cloud.lan/x" },
    { name: "Good", url: "https://cloud.lan" },
  ]);
  const rows = rowsOf(found, rule, texts);
  assert.deepEqual(
    rows.map((r) => [r.name, r.disabled]),
    [
      ["Old", true],
      ["Local", true],
      ["Odd", true],
      ["Path", true],
      ["Good", false],
    ],
  );
  // The row says "Not encrypted"; T1 whole is its tooltip and description (ux-notes 6.1).
  assert.equal(rows[0]?.second, "Not encrypted");
  assert.equal(
    rows[0]?.full,
    "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.",
  );
  for (const row of rows.slice(0, 4)) {
    assert.equal(pickable(found, row.id, rule), null, row.name);
  }
  assert.equal(pickable(found, rows[4]?.id ?? "", rule)?.name, "Good");
  assert.equal(usable("HTTPS://Cloud.LAN", rule), true);
});

test("the status line: searching, none found with Try again, unavailable, rows", skipWasm, () => {
  assert.deepEqual(noteOf(null, texts), { text: "Searching...", retry: false });
  assert.deepEqual(noteOf(cloud([], { searching: true }), texts), { text: "Searching...", retry: false });
  assert.deepEqual(noteOf(cloud([]), texts), { text: "No clouds found.", retry: true });
  assert.deepEqual(noteOf(cloud([], { available: false, reason: "Avahi is not running" }), texts), {
    text: "Clouds cannot be found on this system. Type the address.",
    retry: false,
  });
  assert.equal(noteOf(cloud([{ name: "W", url: "https://cloud.lan" }]), texts), undefined);
  assert.deepEqual(rowsOf(cloud([{ name: "W", url: "https://cloud.lan" }], { available: false }), rule, texts), []);
});

/** A host that records every command and answers `cloud_confirm` with `answer`. */
function host(answer: Confirmed | "throws") {
  const asked: string[] = [];
  const confirmed: string[] = [];
  return {
    asked,
    confirmed,
    invoke: (command: string) => {
      asked.push(command);
      return Promise.resolve(command === "read" ? cloud([]) : undefined);
    },
    confirm: (url: string) => {
      confirmed.push(url);
      return answer === "throws" ? Promise.reject(new Error("no")) : Promise.resolve(answer);
    },
  };
}

test("listing, reading and closing the list never ask a cloud: only the confirm does", skipWasm, async () => {
  const h = host({ kind: "ok", url: "https://cloud.lan", takenOver: false });
  let stop = () => {};
  const session = createFindSession<CloudFound>({
    invoke: h.invoke,
    commands: {
      start: () => h.invoke("start"),
      read: () => h.invoke("read"),
      stop: () => h.invoke("stop"),
    },
    every: (run) => {
      run();
      stop = () => {};
      return stop;
    },
    onFound: () => {},
  });
  session.open();
  await Promise.resolve();
  session.close();
  await Promise.resolve();
  assert.deepEqual(new Set(h.asked), new Set(["start", "read", "stop"]));
  assert.deepEqual(h.confirmed, []);
  // The confirm is the one step that asks.
  const outcome = await connect({ name: "Workshop", url: "https://cloud.lan" }, { rule, words, confirm: h.confirm });
  assert.deepEqual(h.confirmed, ["https://cloud.lan"]);
  assert.deepEqual(outcome, { kind: "connected", address: "wss://cloud.lan:443", note: "" });
});

test("a plain entry is never confirmed, whatever the caller does", skipWasm, async () => {
  const h = host({ kind: "ok", url: "http://cloud.lan", takenOver: false });
  for (const url of ["http://cloud.lan", "http://localhost:8787", "ws://cloud.lan", "cloud.lan", ""]) {
    const outcome = await connect({ name: "x", url }, { rule, words, confirm: h.confirm });
    assert.equal(outcome.kind, "failed", url);
  }
  assert.deepEqual(h.confirmed, []);
});

test("another public URL is used and said; one that fails the rule is not", skipWasm, async () => {
  const taken = host({ kind: "ok", url: "https://cloud.example.org:443", takenOver: true });
  assert.deepEqual(await connect({ name: "W", url: "https://cloud.lan" }, { rule, words, confirm: taken.confirm }), {
    kind: "connected",
    address: "wss://cloud.example.org:443",
    note: "This cloud's address is cloud.example.org.",
  });
  // A host that answered with a plain address (it must not) is not taken over.
  const plain = host({ kind: "ok", url: "http://evil.example", takenOver: true });
  assert.deepEqual(await connect({ name: "W", url: "https://cloud.lan" }, { rule, words, confirm: plain.confirm }), {
    kind: "connected",
    address: "wss://cloud.lan:443",
    note: "",
  });
});

test("the failures stay in the confirm with their words; only 'cannot reach' offers Try again", skipWasm, async () => {
  const entry = { name: "W", url: "https://cloud.lan" };
  assert.deepEqual(await connect(entry, { rule, words, confirm: host({ kind: "unreachable" }).confirm }), {
    kind: "failed",
    text: "Cannot reach cloud.lan. Nothing was changed.",
    retry: true,
  });
  assert.deepEqual(await connect(entry, { rule, words, confirm: host("throws").confirm }), {
    kind: "failed",
    text: "Cannot reach cloud.lan. Nothing was changed.",
    retry: true,
  });
  assert.deepEqual(await connect(entry, { rule, words, confirm: host({ kind: "notACloud" }).confirm }), {
    kind: "failed",
    text: "cloud.lan is not a Curvyo cloud. Nothing was changed.",
    retry: false,
  });
});

test("a long address keeps its end, the port, in the row; the full address is the tooltip", skipWasm, () => {
  const url = "https://curvyo-cloud.werkstatt-nord.example.org:8443";
  const [row] = rowsOf(cloud([{ name: "Workshop", url }]), rule, texts);
  const full = rule.shown(rule.normalize(url));
  assert.equal(row?.full, full);
  assert.ok((row?.second.length ?? 99) <= 32);
  assert.ok(row?.second.includes("\u2026"));
  assert.ok(row?.second.endsWith(":8443"));
  assert.ok(full.startsWith(row?.second.split("\u2026")[0] ?? "?"));
  const [short] = rowsOf(cloud([{ name: "W", url: "https://cloud.lan" }]), rule, texts);
  assert.equal(short?.second, "cloud.lan");
  assert.equal(short?.full, "cloud.lan");
});

/** A confirm whose answer the test releases by hand. */
function pending() {
  let release: (answer: Confirmed) => void = () => {};
  const promise = new Promise<Confirmed>((resolve) => {
    release = resolve;
  });
  return { promise, release: (answer: Confirmed) => release(answer) };
}

const WORKSHOP = { name: "Workshop", url: "https://cloud.lan" };

test("Cancel while connecting drops the answer: the Server field is not set", skipWasm, async () => {
  const attempts = createAttempts();
  const held = pending();
  const settled: string[] = [];
  const run = runConnect(WORKSHOP, { rule, words, confirm: () => held.promise }, attempts, (outcome) => {
    settled.push(outcome.kind);
  });
  attempts.drop(); // Cancel or Escape
  held.release({ kind: "ok", url: "https://cloud.lan", takenOver: false });
  await run;
  assert.deepEqual(settled, []);
});

test("the unmounted confirm drops the answer too: no state is written", skipWasm, async () => {
  const attempts = createAttempts();
  const held = pending();
  const settled: string[] = [];
  const run = runConnect(WORKSHOP, { rule, words, confirm: () => held.promise }, attempts, (outcome) =>
    settled.push(outcome.kind),
  );
  attempts.drop(); // the effect's clean-up on unmount
  held.release({ kind: "unreachable" });
  await run;
  assert.deepEqual(settled, []);
});

test("an answer that stays current is delivered; a newer press drops the older answer", skipWasm, async () => {
  const attempts = createAttempts();
  const first = pending();
  const second = pending();
  const settled: string[] = [];
  const done = (tag: string) => (outcome: { kind: string }) => settled.push(`${tag}:${outcome.kind}`);
  const a = runConnect(WORKSHOP, { rule, words, confirm: () => first.promise }, attempts, done("a"));
  const b = runConnect(WORKSHOP, { rule, words, confirm: () => second.promise }, attempts, done("b"));
  second.release({ kind: "ok", url: "https://cloud.lan", takenOver: false });
  first.release({ kind: "ok", url: "https://cloud.lan", takenOver: false });
  await Promise.all([a, b]);
  assert.deepEqual(settled, ["b:connected"]);
});
