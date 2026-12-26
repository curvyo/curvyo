// The Send greying "This machine needs a newer connector" (`specs/bkdk-canonical-machine-interface`
// S1b-C36) starts here: what the link entry holds of `Welcome.formats.canonical` is the string the
// session is told. The greying itself is decided in curvyo-editor-wasm (`canonical_send_tests`).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { canonicalOf } from "../src/lib/sendCanonical.ts";

test("S1b-C36 a connector that reads canonical 1 only tells the session \"1\", which greys a version-2 job", () => {
  assert.equal(canonicalOf({ canonical: [1] }), "1");
});

test("S1b-C36 a connector that reads 1 and 2 tells \"1,2\"; an unknown or silent connector tells \"\"", () => {
  assert.equal(canonicalOf({ canonical: [1, 2] }), "1,2");
  assert.equal(canonicalOf({ canonical: null }), "");
  assert.equal(canonicalOf({ canonical: [] }), "");
});

test("S1b-C36 the send hook tells the session what canonicalOf says of the link entry", () => {
  const hook = readFileSync(fileURLToPath(new URL("../src/hooks/useSendJob.ts", import.meta.url)), "utf8");
  assert.equal(hook.split("canonicalOf(entry)").length - 1, 2, "applyMachine and willStart");
  assert.ok(hook.includes("session.set_send_canonical(canonical)"));
});
