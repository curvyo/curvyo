// The source guard of R-SYS-015 (ADR 7xv5 decision 3, criteria 126 and 131): the page opens a
// connection only through `lib/openRelaySocket.ts`, which runs the transport rule first. The
// rule is a word rule, so no spelling of "the socket class" gets past it:
//
//   - the identifier of the socket class appears in exactly one file of `src`, the helper (code
//     and comments alike, so `window.<it>`, `globalThis.<it>`, `self.<it>`, `["<it>"]`, an alias
//     and `Reflect.construct(<it>` all name it and all fail); every other file spells the type
//     and the open state through the helper's exports (`RelayWebSocket`, `SOCKET_OPEN`);
//   - the same for `EventSource`, `XMLHttpRequest` and `sendBeacon`;
//   - a computed member of the global object (`window[...]`, `globalThis[...]`, `self[...]`)
//     fails, because it can spell a name the word rule cannot see;
//   - a `fetch(` whose first argument is a string or template that starts with an absolute
//     `http://` or `ws://` address other than the computer's own fails (the app's own fetches
//     are relative to the page's base path).
//
// The guard is a fence on the source; the runtime fences are the check in the helper and the
// desktop CSP (criterion 131).

import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";

const SRC = new URL("../src/", import.meta.url).pathname;
/** The one file that names the socket class. */
const ALLOWED = ["lib/openRelaySocket.ts"];

const PATTERNS: { name: string; pattern: RegExp }[] = [
  { name: "socket class", pattern: /\bWebSocket\b/ },
  { name: "event source", pattern: /\bEventSource\b/ },
  { name: "xml http request", pattern: /\bXMLHttpRequest\b/ },
  { name: "send beacon", pattern: /\bsendBeacon\b/ },
  { name: "computed global member", pattern: /\b(?:window|globalThis|self)\s*\[/ },
  {
    name: "fetch of an absolute plain address",
    pattern: /\bfetch\s*\(\s*["'`](?:https?|wss?):\/\/(?!localhost\b|127\.|\[::1\])/,
  },
];

/** The files under `root` (relative, `/`-separated) that break a rule and are not allowed to,
 * with the rule's name. `.ts` and `.tsx` only; `wasm-bindings` is generated. */
function offenders(root: string, allowed: string[]): string[] {
  const found: string[] = [];
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const full = path.join(dir, name);
      if (statSync(full).isDirectory()) {
        if (name !== "wasm-bindings") {
          walk(full);
        }
      } else if (/\.tsx?$/.test(name)) {
        const relative = path.relative(root, full).split(path.sep).join("/");
        const text = readFileSync(full, "utf8");
        if (!allowed.includes(relative)) {
          for (const { name: rule, pattern } of PATTERNS) {
            if (pattern.test(text)) {
              found.push(`${relative} (${rule})`);
            }
          }
        }
      }
    }
  };
  walk(root);
  return found.sort();
}

/** Plants `source` as `hooks/planted.ts` in a fresh tree next to a clean file and scans it. */
function plant(source: string): string[] {
  const dir = mkdtempSync(path.join(tmpdir(), "guard-"));
  mkdirSync(path.join(dir, "hooks"));
  writeFileSync(path.join(dir, "hooks", "planted.ts"), `${source}\n`);
  writeFileSync(path.join(dir, "hooks", "fine.ts"), "export const t = 'a socket is a word';\n");
  return offenders(dir, ALLOWED);
}

test("no file of the frontend names a way to open a connection except the one helper", () => {
  assert.deepEqual(offenders(SRC, ALLOWED), []);
});

test("the helper does name the socket class (the scan finds it)", () => {
  assert.deepEqual(offenders(SRC, []), ["lib/openRelaySocket.ts (socket class)"]);
});

const SOCKET_FORMS: Record<string, string> = {
  "a direct constructor": "const s = new WebSocket(address);",
  "a constructor with odd spacing": "const s = new   WebSocket (a);",
  "window member": "const s = new window.WebSocket(address);",
  "globalThis member": "const s = new globalThis.WebSocket(address);",
  "self member": "const s = new self.WebSocket(address);",
  "bracket access": 'const s = new window["WebSocket"](address);',
  "bracket access with a split name": 'const s = new window["Web" + "Socket"](address);',
  "bracket access on globalThis": "const C = globalThis[name]; new C(address);",
  "an alias": "const W = WebSocket;\nconst s = new W(address);",
  "Reflect.construct": "const s = Reflect.construct(WebSocket, [address]);",
  "a type annotation": "let s: WebSocket | null = null;",
  "an event source": "const s = new EventSource(address);",
  "an event source member": "const s = new window.EventSource(address);",
  "an xml http request": "const x = new XMLHttpRequest();",
  "a beacon": "navigator.sendBeacon(target, data);",
  "a fetch of an absolute plain address": 'void fetch("http://192.168.1.20:8787/x");',
  "a fetch of an absolute template": "void fetch(`http://${host}/x`);",
  "a fetch of an absolute ws address": "void fetch('ws://192.168.1.20:8787');",
};

for (const [form, source] of Object.entries(SOCKET_FORMS)) {
  test(`a planted ${form} fails the guard`, () => {
    assert.equal(plant(source).length > 0, true, source);
    assert.equal(
      plant(source).every((entry) => entry.startsWith("hooks/planted.ts")),
      true,
      "only the planted file is named",
    );
  });
}

const FINE_FORMS: Record<string, string> = {
  "a relative fetch": 'void fetch("/fonts/index.json");',
  "a fetch of a base path": "void fetch(`${base}fonts/index.json`);",
  "a loopback address in a string": 'const a = "ws://127.0.0.1:8787";',
  "a localhost address in a string": 'const a = "http://localhost:5173";',
  "a fetch of a loopback address": 'void fetch("http://127.0.0.1:8787/x");',
  "a prefix test of a stored address": 'const plain = shown.startsWith("ws://");',
  "the word in other words": "const web = 'web'; const socketCount = 1;",
};

for (const [form, source] of Object.entries(FINE_FORMS)) {
  test(`${form} does not fail the guard`, () => {
    assert.deepEqual(plant(source), []);
  });
}
