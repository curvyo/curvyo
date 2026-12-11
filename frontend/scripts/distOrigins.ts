// Criterion 3 of `specs/yccg-cloud`, the build audit: every URL of another origin in the built
// `dist/` must be on the reviewed list below, each with the reason it never becomes a request of
// the page on a cloud's origin. A new one fails the check until someone reviews it. The browser
// itself enforces the rule with the server's CSP (`connect-src 'self' blob: https://models.curvyo.org`); the tester's Chromium run
// with the network log is the proof at run time.
//
// Run after `npm run build`: `node --experimental-strip-types scripts/distOrigins.ts [dist]`.

import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** Hosts that appear in the build and why each is never fetched by the page on a cloud. */
export const REVIEWED_HOSTS: Readonly<Record<string, string>> = {
  "www.w3.org": "XML namespace names of SVG, XLink, MathML and XML; identifiers, never fetched",
  "github.com": "font sources in licence texts, and the guide link the maker opens in a new tab",
  "gitlab.com": "font source in a licence text",
  "scripts.sil.org": "SIL Open Font Licence text",
  "openfontlicense.org": "SIL Open Font Licence text",
  "www.apache.org": "Apache licence text",
  "fonts.google.com": "font source in a licence text",
  "www.adobe.com": "font vendor URL inside a font file",
  "www.typesetit.com": "font vendor URL inside a font file",
  "www.thingiverse.com": "attribution of a library design",
  "tailwindcss.com": "licence comment of the stylesheet",
  "react.dev": "text of React's error message, never fetched",
  "huggingface.co": "source of the OCR model in its attribution text; the model ships in dist",
  "lucide.dev": "icon library link in the library browser, opened by the maker",
  "tabler.io": "icon library link in the library browser, opened by the maker",
  "pictogrammers.com": "icon library link in the library browser, opened by the maker",
  "example.com": "placeholder text of the QR content fields",
  "example.commodule": "`example.com` followed by the next string in the wasm module (a module name)",
  "opensource.org": "licence names in the library's licence list",
  "creativecommons.org": "licence URLs of library items, shown as text",
  "fsf.org": "licence text",
  "www.gnu.org": "licence text",
  "purl.org": "Dublin Core namespace name in exported SVG metadata, never fetched",
  "www.inkscape.org": "Inkscape namespace name in imported and exported SVG, never fetched",
  "sodipodi.sourceforge.net": "Sodipodi namespace name in imported and exported SVG, never fetched",
  "docs.rs": "link text in an error message",
  "id.gs1.org": "GS1 Digital Link written into a QR code, never fetched",
  "id.gs1.orgassertion": "`id.gs1.org` followed by the next string in the wasm module (an assertion text)",
  "wa.me": "QR code content template, never fetched",
  "t.me": "QR code content template, never fetched",
  "x.com": "QR code content template, never fetched",
  "www.facebook.com": "QR code content template, never fetched",
  "www.instagram.com": "QR code content template, never fetched",
  "www.linkedin.com": "QR code content template, never fetched",
  "www.tiktok.com": "QR code content template, never fetched",
  "www.youtube.com": "QR code content template, never fetched",
  "open.spotify.com": "QR code content template, never fetched",
  "maps.apple.com": "QR code location template, never fetched",
  "www.google.com": "QR code location template, never fetched",
  "www.openstreetmap.org": "QR code location template, never fetched",
  "models.curvyo.org":
    "AI model download the maker starts in Adjust (Run); the one foreign origin a cloud's CSP allows in connect-src (Frage fhad A, 2026-12-12)",
  "raw.githubusercontent.com":
    "online library catalogue address compiled into the wasm module; desktop host only, the browser build never fetches it",
};

const URL_PATTERN = /(?:https?|wss?):\/\/([a-z0-9.-]+)/gi;

/** The hosts of every `http(s)://` and `ws(s)://` URL in `text`, lower case; a name without an inner dot (a
 * format string's `https://{}`, `localhost`) names no other origin. */
export function hostsIn(text: string): Set<string> {
  const hosts = new Set<string>();
  for (const match of text.matchAll(URL_PATTERN)) {
    const host = match[1].toLowerCase().replace(/\.$/, "");
    if (/^[a-z0-9-]+\.[a-z0-9.-]+$/.test(host)) {
      hosts.add(host);
    }
  }
  return hosts;
}

/** Whether `host` is a reviewed one. Strings in the wasm module stand next to each other without
 * a separator, so `models.curvyo.orghttps` is `models.curvyo.org` followed by the next URL; only
 * that rest (`http`, `https`, `ws`, `wss`) is taken off. Any other glued text is a host of its own
 * and must be on the list as it appears. */
function isReviewed(host: string): boolean {
  return Object.keys(REVIEWED_HOSTS).some(
    (known) => host === known || (host.startsWith(known) && /^(?:https?|wss?)$/.test(host.slice(known.length))),
  );
}

/** Hosts that are not on the reviewed list. */
export function unreviewed(hosts: Iterable<string>): string[] {
  return [...hosts].filter((host) => !isReviewed(host)).sort();
}

function filesUnder(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    return statSync(full).isDirectory() ? filesUnder(full) : [full];
  });
}

/** Each unreviewed host with the first file it is in. Binary files are read as Latin-1, so a
 * URL inside the wasm module or a font is found too. */
export function auditDist(dist: string): string[] {
  const found = new Map<string, string>();
  for (const file of filesUnder(dist)) {
    for (const host of unreviewed(hostsIn(readFileSync(file).toString("latin1")))) {
      if (!found.has(host)) {
        found.set(host, path.relative(dist, file));
      }
    }
  }
  return [...found].map(([host, file]) => `${host} (in ${file})`);
}

// Run as a script (Node 22 in CI has no `import.meta.main`), not when a test imports it.
if (process.argv[1] !== undefined && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const dist = process.argv[2] ?? path.join(import.meta.dirname, "..", "dist");
  const problems = auditDist(dist);
  for (const problem of problems) {
    console.error(`another origin in the build, not reviewed: ${problem}`);
  }
  console.log(`${problems.length} unreviewed origin(s) in ${dist}`);
  process.exit(problems.length === 0 ? 0 : 1);
}
