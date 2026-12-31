// Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no fallback"
// (Frage r4q1, 2026-12-26), the wiring of the canonical versions from Welcome to the greying of
// Send (S1b-C36): the connector's answer carries `formats.canonical`, the link entry keeps it, the
// send hook hands it to the session, and the session greys a version-2 job with "This machine
// needs a newer connector" when the connector lacks version 2. Source-level, like the step-5
// file: the greying itself is decided in curvyo-editor-wasm and is tested there, not here.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const read = (relative: string): string => readFileSync(fileURLToPath(new URL(relative, import.meta.url)), "utf8");

const HOOK = read("../src/hooks/useSendJob.ts");
const TRANSPORT = read("../src/lib/connectorTransport.ts");
const LINK = read("../src/lib/connectorLink.ts");
const SEND = read("../../curvyo-editor-wasm/src/session/output/send/canonical.rs");
const CANONICAL_OF = read("../src/lib/sendCanonical.ts");

test("S1b-C36 the link entry keeps the versions the connector announced in Welcome", () => {
  assert.match(TRANSPORT, /canonical: opened\.formats\?\.canonical \?\? null/, "the answer carries formats.canonical");
  assert.match(LINK, /canonical: answer\.canonical \?\? null/, "the link patch stores the answer's versions");
  assert.match(read("../src/lib/connectorEntry.ts"), /canonical: number\[\] \| null;/, "LinkEntry.canonical is typed as the version list");
});

test("S1b-C36 canonicalOf joins the versions as the session reads them: [1, 2] is \"1,2\"", () => {
  assert.match(CANONICAL_OF, /\(entry\.canonical \?\? \[\]\)\.join\(","\)/, "versions joined with a comma");
});

test("S1b-C36 the send hook hands the versions to the session before the job is decided", () => {
  const told = HOOK.indexOf("session.set_send_canonical(canonical)");
  assert.ok(told > 0, "set_send_canonical is called with the joined versions");
  assert.ok(
    HOOK.includes("|${canonical}`"),
    "a change of the versions is part of the told key, so the session hears a changed connector",
  );
});

test("S1b-C36 the session's greying words are the spec's, and version 2 is what it checks", () => {
  assert.ok(
    SEND.includes('const NEEDS_NEWER_CONNECTOR: &str = "This machine needs a newer connector";'),
    "the greying words are the spec's",
  );
  assert.ok(
    SEND.includes("machine_formats_core::gcode::canonical::VERSION"),
    "the check is against the crate's canonical version, which is 2 after this slice",
  );
});
