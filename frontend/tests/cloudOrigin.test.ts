// `specs/yccg-cloud` W3 (criteria 2, 3, 7): the page's relay address from its origin by the
// wasm module's transport rule, where it asks for the well-known document, and its place.

import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { before, mock, test } from "node:test";

import {
  type AddressRule,
  NO_CLOUD,
  asksWellKnown,
  cloudPlace,
  elsewhereLink,
  holdsSockets,
  originAddress,
  qrSide,
  readWellKnown,
} from "../src/lib/cloudOrigin.ts";
import { COPIED_MS, copyFeedback } from "../src/lib/copyFeedback.ts";
import { auditDist, hostsIn, unreviewed } from "../scripts/distOrigins.ts";

const BINDINGS = path.join(import.meta.dirname, "..", "src", "wasm-bindings");
const WASM = path.join(BINDINGS, "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };

let rule: AddressRule;
let texts: { cloud_texts_json: () => string; cloud_elsewhere: (shown: string) => string };

before(async () => {
  if (!existsSync(WASM)) {
    return;
  }
  const bindings = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    normalize_server_address: (text: string) => string;
    check_server_address: (address: string) => string;
    cloud_texts_json: () => string;
    cloud_elsewhere: (shown: string) => string;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  rule = { normalize: bindings.normalize_server_address, refusal: bindings.check_server_address };
  texts = bindings;
});

const page = (protocol: string, hostname: string, port = "") => ({ protocol, hostname, port });

test("an https origin is its wss address, the port written out", skipWasm, () => {
  assert.equal(originAddress(page("https:", "cloud.lan"), rule), "wss://cloud.lan:443");
  assert.equal(originAddress(page("https:", "cloud.lan", "8443"), rule), "wss://cloud.lan:8443");
});

test("an http origin on this computer is its ws address, port 80 when the origin names none", skipWasm, () => {
  assert.equal(originAddress(page("http:", "localhost", "8787"), rule), "ws://localhost:8787");
  assert.equal(originAddress(page("http:", "127.0.0.1", "8787"), rule), "ws://127.0.0.1:8787");
  assert.equal(originAddress(page("http:", "[::1]", "8787"), rule), "ws://[::1]:8787");
  assert.equal(originAddress(page("http:", "localhost"), rule), "ws://localhost:80");
});

test("a plain origin on another address has no relay address: the rule refuses it", skipWasm, () => {
  assert.equal(originAddress(page("http:", "192.168.1.20", "8787"), rule), "");
  assert.equal(originAddress(page("http:", "cloud.lan"), rule), "");
  assert.equal(originAddress(page("tauri:", "localhost"), rule), "");
  assert.equal(originAddress(page("file:", ""), rule), "");
});

test("the well-known document is asked for only by a secure browser page the rule accepts", () => {
  assert.equal(asksWellKnown(false, true, "wss://cloud.lan:443"), true);
  assert.equal(asksWellKnown(true, true, "wss://cloud.lan:443"), false, "the desktop app");
  assert.equal(asksWellKnown(false, false, "wss://cloud.lan:443"), false, "not a secure context");
  assert.equal(asksWellKnown(false, true, ""), false, "a plain LAN origin");
});

test("the well-known document is read, anything else is not a cloud", () => {
  assert.deepEqual(readWellKnown('{"name":"Workshop","protocols":[1,4],"login":"off"}'), { publicUrl: "" });
  assert.deepEqual(
    readWellKnown('{"name":"W","protocols":[1,4],"login":"off","public_url":"https://cloud.lan"}'),
    { publicUrl: "https://cloud.lan" },
  );
  assert.equal(readWellKnown("<!doctype html><title>404</title>"), null);
  assert.equal(readWellKnown("null"), null);
  assert.equal(readWellKnown('{"protocols":[1,4]}'), null);
});

test("the place: none, insecure, the cloud, or a cloud that names another address", skipWasm, () => {
  const own = "wss://cloud.lan:443";
  assert.deepEqual(cloudPlace(true, false, own, { publicUrl: "" }, rule), NO_CLOUD, "the desktop app");
  assert.deepEqual(cloudPlace(false, false, "", null, rule), { kind: "insecure" });
  assert.deepEqual(cloudPlace(false, true, own, null, rule), NO_CLOUD, "no well-known document");
  assert.deepEqual(cloudPlace(false, true, own, { publicUrl: "" }, rule), { kind: "cloud", address: own });
  assert.deepEqual(cloudPlace(false, true, own, { publicUrl: "https://cloud.lan" }, rule), { kind: "cloud", address: own });
  assert.deepEqual(cloudPlace(false, true, own, { publicUrl: "https://cloud.example.org" }, rule), {
    kind: "elsewhere",
    url: "https://cloud.example.org",
    address: "wss://cloud.example.org:443",
  });
  // A plain public URL of another computer is never followed.
  assert.deepEqual(cloudPlace(false, true, own, { publicUrl: "http://192.168.1.20:8787" }, rule), { kind: "cloud", address: own });
});

test("the fixed texts are the ux-notes words", skipWasm, () => {
  const t = JSON.parse(texts.cloud_texts_json()) as Record<string, string>;
  assert.equal(t.needsHttps, "This cloud needs https for browsers.");
  assert.equal(t.howToSetUpHttps, "How to set up https");
  assert.equal(t.openItThere, "Open it there");
  assert.equal(t.copyAddress, "Copy address");
  assert.equal(t.copied, "Copied");
  assert.equal(texts.cloud_elsewhere("cloud.example.org"), "This cloud's address is cloud.example.org.");
});

test("the dist audit finds an unreviewed origin in text and in binary files", () => {
  assert.deepEqual([...hostsIn('a "https://Fonts.Google.com/x" and http://www.w3.org/2000/svg')].sort(), [
    "fonts.google.com",
    "www.w3.org",
  ]);
  assert.deepEqual(unreviewed(["www.w3.org", "telemetry.example.net"]), ["telemetry.example.net"]);
  // Strings side by side in a binary: only a following URL scheme is taken off a reviewed name.
  assert.deepEqual(unreviewed(["models.curvyo.orghttps", "models.curvyo.orgwss", "www.w3.orghttp"]), []);
  assert.deepEqual(unreviewed(["github.com.evil.net", "github.com-x.net", "t.mevil.io", "x.comfoo.net", "wa.mex.org"]), [
    "github.com-x.net",
    "github.com.evil.net",
    "t.mevil.io",
    "wa.mex.org",
    "x.comfoo.net",
  ]);
  assert.deepEqual([...hostsIn("https://{} and https://localhost:8787")], []);
  assert.deepEqual([...hostsIn("wss://relay.example.net/ and ws://other.example.net")].sort(), [
    "other.example.net",
    "relay.example.net",
  ]);
  const dist = mkdtempSync(path.join(tmpdir(), "dist-"));
  writeFileSync(path.join(dist, "index.html"), '<svg xmlns="http://www.w3.org/2000/svg"></svg>');
  assert.deepEqual(auditDist(dist), []);
  writeFileSync(path.join(dist, "app.wasm"), Buffer.from([0, 1, ...Buffer.from("https://cdn.example.net/x"), 0xff]));
  assert.deepEqual(auditDist(dist), ["cdn.example.net (in app.wasm)"]);
});

// The real build, when one exists (CI runs the same check after `npm run build`).
const DIST = path.join(import.meta.dirname, "..", "dist");
test("the built dist holds no unreviewed origin", { skip: !existsSync(path.join(DIST, "version.txt")) }, () => {
  assert.deepEqual(auditDist(DIST), []);
});

// UX review of a2, should-fix 2 and the socket rule of ux-notes 5.3.
test("another address links only to an https origin; an http one is named without a link", () => {
  assert.equal(elsewhereLink({ kind: "elsewhere", url: "https://cloud.example.org/", address: "wss://cloud.example.org:443" }), "https://cloud.example.org");
  assert.equal(elsewhereLink({ kind: "elsewhere", url: "http://localhost:8787", address: "ws://localhost:8787" }), "");
  assert.equal(elsewhereLink({ kind: "elsewhere", url: "javascript:alert(1)", address: "" }), "");
  assert.equal(elsewhereLink({ kind: "cloud", address: "wss://cloud.lan:443" }), "");
});

test("an insecure page and a cloud that names another address dial nothing", () => {
  assert.equal(holdsSockets({ kind: "insecure" }), true);
  assert.equal(holdsSockets({ kind: "elsewhere", url: "http://localhost:8787", address: "ws://localhost:8787" }), true);
  assert.equal(holdsSockets({ kind: "cloud", address: "wss://cloud.lan:443" }), false);
  assert.equal(holdsSockets(NO_CLOUD), false);
});

// UX review of a2, should-fix 1: the Copy feedback lasts 2 s and a second copy starts it again.
test("the Copy feedback shows for 2 s after a copy", () => {
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const seen: boolean[] = [];
    const feedback = copyFeedback((copied) => seen.push(copied), {
      setTimeout: (run, ms) => setTimeout(run, ms) as unknown as number,
      clearTimeout: (id) => clearTimeout(id),
    });
    feedback.copied();
    assert.deepEqual(seen, [true]);
    mock.timers.tick(COPIED_MS - 1);
    assert.deepEqual(seen, [true], "still shown just before 2 s");
    feedback.copied();
    mock.timers.tick(COPIED_MS - 1);
    assert.deepEqual(seen, [true, true], "a second copy starts the time again");
    mock.timers.tick(1);
    assert.deepEqual(seen, [true, true, false], "gone after 2 s");
    feedback.copied();
    feedback.dispose();
    mock.timers.tick(COPIED_MS);
    assert.deepEqual(seen, [true, true, false, true], "an unmount stops the timer");
  } finally {
    mock.timers.reset();
  }
});

test("the QR code is drawn in whole pixels per module, within 160 px", () => {
  assert.equal(qrSide(37), 148);
  assert.equal(qrSide(29), 145);
  assert.equal(qrSide(160), 160);
  assert.equal(qrSide(200), 200);
});
