// Acceptance tests of the yccg epic's PR a0, written from specification criteria 125, 128 and 131
// and ADR 7xv5 decisions 3 and 4 (tester, before reading the implementation).
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const root = join(import.meta.dirname, "..", "..");

function cspOf(file: string, key: "csp" | "devCsp"): string {
  const conf = JSON.parse(readFileSync(join(root, "curvyo-app", "tauri.conf.json"), "utf8"));
  const policy: unknown = conf.app?.security?.[key];
  assert.equal(typeof policy, "string", `${file}: ${key} missing`);
  return policy as string;
}

function wsTokens(policy: string): string[] {
  const connect = policy.split(";").map((d) => d.trim()).find((d) => d.startsWith("connect-src"));
  assert.ok(connect, "connect-src present");
  return connect.split(/\s+/).slice(1).filter((t) => /^wss?:/i.test(t) || /^wss?:\/\//i.test(t));
}

// Criterion 131: plain ws: only to localhost, 127.0.0.1 and [::1]. A wildcard port is allowed.
for (const key of ["csp", "devCsp"] as const) {
  test(`c131 ${key}: plain ws sources are loopback only, no bare ws:`, () => {
    const tokens = wsTokens(cspOf("tauri.conf.json", key));
    const plain = tokens.filter((t) => t.toLowerCase().startsWith("ws:"));
    assert.ok(plain.length > 0, "the loopback fence exists");
    for (const t of plain) {
      assert.match(
        t,
        /^ws:\/\/(localhost|127\.0\.0\.1|\[::1\])(:(\*|\d+))?$/i,
        `criterion 131: ${t} is not a loopback plain source`,
      );
    }
  });
}

// Criterion 125 and 128: the fixed texts appear verbatim in the frontend source (ADR 7xv5 decision 3/4).
function allSourceText(dir: string): string {
  let out = "";
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out += allSourceText(p);
    else if (/\.(ts|tsx|rs|json)$/.test(name)) out += readFileSync(p, "utf8");
  }
  return out;
}

test("c125 refusal text T1 is verbatim in the sources", () => {
  const src = allSourceText(join(root, "frontend", "src")) + allSourceText(join(root, "curvyo-sync-core", "src"));
  assert.ok(
    src.includes(
      "Not encrypted: Curvyo uses ws:// and http:// only on this computer (localhost). Use the server's wss:// address.",
    ),
    "T1 verbatim",
  );
});

test("c128 notice T2 is verbatim in the frontend", () => {
  // The text is a constant of curvyo-ui-core (address_text.rs) that the frontend reads through wasm.
  const src = allSourceText(join(root, "frontend", "src")) + allSourceText(join(root, "curvyo-ui-core", "src"));
  assert.ok(src.includes("Not encrypted: this server's address must change"), "T2 verbatim");
  assert.ok(src.includes("Change address"), "the action label");
});
