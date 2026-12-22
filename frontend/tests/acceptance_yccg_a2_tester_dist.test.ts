// Acceptance tests of the yccg epic's PR a2 on the built `dist` (criteria 2, 3 and the texts of
// criteria 2, 125, 128): written by the tester from `specs/yccg-cloud/specification.md` before the
// implementation was read. They need `frontend/dist` (run `npm run build` first; skipped without).
//
// The host list below is the tester's review of every absolute URL in the build (`dist`), done
// by hand: INERT strings are namespaces, licence and attribution texts; NAVIGATION links only
// open when the maker chooses them (share and map links); FETCH hosts are requested by a feature
// the maker starts (model and catalogue downloads); on a cloud the server's
// `connect-src` allows exactly `https://models.curvyo.org` among them (Frage fhad A, 2026-12-12)
// and refuses the others (checked by the Rust header test, criterion 3).

import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { auditDist, hostsIn } from "../scripts/distOrigins.ts";

const DIST = path.join(import.meta.dirname, "..", "dist");
const skip = { skip: !existsSync(path.join(DIST, "index.html")) && "frontend/dist is not built" };

const INERT = new Set([
  "www.w3.org", "w3.org", "purl.org", "creativecommons.org", "scripts.sil.org", "www.inkscape.org",
  "inkscape.org", "sodipodi.sourceforge.net", "www.gnu.org", "fsf.org", "opensource.org",
  "www.apache.org", "openfontlicense.org", "www.adobe.com", "www.thingiverse.com", "react.dev",
  "tailwindcss.com", "tabler.io", "lucide.dev", "pictogrammers.com", "example.com", "gitlab.com",
  "github.com", "id.gs1.org", "payment_versionEPC", "payment_version", "www.tiktok.com",
  // Help text examples and a crate's error message, not links the app requests.
  "Latitude", ".Enter", ".Pair", ".the", "docs.rs", "www.typesetit.com", "fonts.google.com",
]);
// Links the app shows; they open only when the maker chooses them (no request by the app).
const NAVIGATION = new Set([
  "x.com", "www.linkedin.com", "www.instagram.com", "www.facebook.com", "t.me", "wa.me",
  "www.youtube.com", "open.spotify.com", "www.google.com", "maps.apple.com", "www.openstreetmap.org",
]);
// Requests the app makes when the maker starts a feature. On a cloud the CSP allows only models.curvyo.org.
const FETCH = new Set(["models.curvyo.org", "huggingface.co", "raw.githubusercontent.com"]);

function files(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) {
      out.push(...files(full));
    } else {
      out.push(full);
    }
  }
  return out;
}

// Latin-1 reads every byte once, so a URL inside the wasm module's data is seen as text too.
function allText(): Map<string, string> {
  const texts = new Map<string, string>();
  for (const file of files(DIST)) {
    texts.set(path.relative(DIST, file), readFileSync(file).toString("latin1"));
  }
  return texts;
}

function hostsOf(text: string): Map<string, string> {
  const hosts = new Map<string, string>();
  for (const match of text.matchAll(/\b(?:https?|wss?):\/\/([A-Za-z0-9._-]+)/g)) {
    // Two strings packed together in the wasm data: `https://models.curvyo.orghttps://`.
    const host = match[1].replace(/(?<=\.[a-z]{2,6})https?$/i, "");
    // A sentence that ends with `wss://.` packed before the next string (`wss://.This`): a host
    // never starts with a dot, so this is text, not an address (lead, cloud PR c1).
    if (host.startsWith(".")) continue;
    hosts.set(host, match[0]);
  }
  return hosts;
}

test("criterion 3: every absolute URL in dist is a reviewed host", skip, () => {
  const unreviewed: string[] = [];
  const fetching = new Set<string>();
  for (const [name, text] of allText()) {
    for (const [host, shown] of hostsOf(text)) {
      if (FETCH.has(host)) {
        fetching.add(host);
      } else if (!INERT.has(host) && !NAVIGATION.has(host)) {
        unreviewed.push(`${name}: ${shown}`);
      }
    }
  }
  assert.deepEqual(unreviewed, [], "criterion 3: a host nobody reviewed is in dist");
  console.log(`fetch targets in dist (on a cloud only models.curvyo.org is allowed by connect-src): ${[...fetching].join(", ")}`);
});

test("criterion 3: index.html loads nothing from another origin", skip, () => {
  const html = readFileSync(path.join(DIST, "index.html"), "latin1");
  assert.doesNotMatch(html, /<(script|link|img|iframe|source)[^>]*(src|href)=["']?(https?:|\/\/)/i);
  for (const [host] of hostsOf(html)) {
    assert.ok(INERT.has(host) || NAVIGATION.has(host), `index.html names ${host}`);
  }
});

test("criterion 2: dist carries the version the server reports", skip, () => {
  const version = readFileSync(path.join(DIST, "version.txt"), "utf8").trim();
  const cargo = readFileSync(
    path.join(import.meta.dirname, "..", "..", "curvyo-sync-server", "Cargo.toml"),
    "utf8",
  );
  const crateVersion = /^version = "([^"]+)"/m.exec(cargo)?.[1];
  assert.equal(version, crateVersion, "criterion 2: the web app is of the server's version");
});

test("criteria 2, 125, 128: the three texts are in the build", skip, () => {
  const all = [...allText().values()].join("\n");
  for (const text of [
    "This cloud needs https for browsers.",
    "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.",
    "Not encrypted: this server's address must change",
  ]) {
    assert.ok(all.includes(text), `missing text: ${text}`);
  }
});

// Second pass: the audit must refuse a host that only starts with a reviewed name, and must see
// `wss://` URLs. Planted files in the scratchpad; the audit is `scripts/distOrigins.ts`.
const PLANT = "/tmp/claude-1000/-home-marc-curvyo/10aac815-1c4f-4539-befb-904e91ea04f0/scratchpad/a2/tester2/planted";

test("the audit refuses a host that merely starts with a reviewed name, and sees wss://", () => {
  mkdirSync(PLANT, { recursive: true });
  const dirty = mkdtempSync(path.join(PLANT, "dirty-"));
  writeFileSync(
    path.join(dirty, "planted.js"),
    "fetch('https://t.mevil.io/x'); new URL('https://www.w3.org.evil.io/'); " +
      "const relay = 'wss://relay.example.org/socket'; const svg = 'https://www.w3.org/2000/svg';",
  );
  const reported = auditDist(dirty).join("\n");
  assert.match(reported, /t\.mevil\.io/, "criterion 3: a look-alike host is refused");
  assert.match(reported, /www\.w3\.org\.evil\.io/, "criterion 3: a suffixed reviewed name is refused");
  assert.match(reported, /relay\.example\.org/, "criterion 3: a wss:// host is seen and refused");
  assert.doesNotMatch(reported, /www\.w3\.org[^.]/, "the reviewed namespace itself is not reported");
  assert.ok(hostsIn("wss://relay.example.org/x").has("relay.example.org"), "wss:// is parsed");
  const clean = mkdtempSync(path.join(PLANT, "clean-"));
  writeFileSync(path.join(clean, "svg.js"), "const ns = 'https://www.w3.org/2000/svg';");
  assert.deepEqual(auditDist(clean), [], "a reviewed namespace alone passes");
  // The tester's own classification is exact too.
  assert.equal(INERT.has("t.mevil.io"), false);
});
