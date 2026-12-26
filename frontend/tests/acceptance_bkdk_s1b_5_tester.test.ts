// Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b, steps 5 and 6, in
// the browser build's transport: Send job... classifies the picked file with the wasm check
// (S1b-C30, S1b-C31), sends an E1 file as `rs274ngc`, refuses a file the connector cannot read before
// anything is sent, and the production wiring passes the check. Written by the tester from the
// specification before the implementation was read; source-level, as the step-6 file is.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const read = (relative: string): string => readFileSync(fileURLToPath(new URL(relative, import.meta.url)), "utf8");

const TRANSPORT = read("../src/lib/connectorTransport.ts");
const CLOUD = read("../src/lib/cloudConnectors.ts");
const TEXT = read("../src/lib/connectorText.ts");
const WASM_JOB = read("../../curvyo-editor-wasm/src/machine_job.rs");
const CORE_JOB = read("../../curvyo-connector-core/src/job_send.rs");

/** The body of `sendFile` in the cloud transport, from its declaration to the next `listCommand`. */
const sendFile = (() => {
  const start = TRANSPORT.indexOf("const sendFile = async");
  const end = TRANSPORT.indexOf("const listCommand", start);
  assert.ok(start > 0 && end > start, "sendFile is found in connectorTransport.ts");
  return TRANSPORT.slice(start, end);
})();

test("S1b-C30 the cloud Send job... asks the wasm check before anything is sent", () => {
  const check = sendFile.indexOf("deps.fileCheck");
  const send = sendFile.indexOf("channel.send(");
  assert.ok(check > 0, "sendFile calls fileCheck");
  assert.ok(check < send, "the check comes before the first channel.send");
});

test("S1b-C30 a refused canonical file returns rejected before any channel.send", () => {
  const refused = sendFile.indexOf('check.kind === "refused"');
  const send = sendFile.indexOf("channel.send(");
  assert.ok(refused > 0 && refused < send, "a refusal returns before the send loop");
});

test("S1b-C30 an E1 file is sent as rs274ngc with no mode of the page", () => {
  assert.match(sendFile, /check\.kind === "canonical"[\s\S]{0,80}dialect = "rs274ngc"/);
  assert.match(sendFile, /dialect = "rs274ngc";\s*mode = "";/);
});

test("S1b-C30 the production wiring passes the wasm check to the cloud transport", () => {
  assert.match(CLOUD, /fileCheck:\s*\(text, canonical\)/, "cloudConnectors.ts wires fileCheck");
  assert.ok(WASM_JOB.includes("pub fn file_check"), "the check is the wasm export of machine_job.rs");
});

test("S1b-C30 the refusal words of ux-notes 1.4 are the app's words, in the shared core", () => {
  assert.ok(
    CORE_JOB.includes("This connector takes no canonical jobs; it needs a newer connector"),
    "the no-capability words are in curvyo-connector-core job_send.rs (NO_CANONICAL)",
  );
  assert.ok(CORE_JOB.includes("needs a newer connector"), "the version words are in job_send.rs");
  assert.ok(WASM_JOB.includes("canonical_refusal"), "the wasm check uses the shared refusal");
});

test("S1b-C30 a connector refusal of a canonical job shows the connector's words (ux 1.4, G20 line)", () => {
  // ux-notes 1.4: a refused E1 file shows "Not received: Line 14: G20 is not taken in a canonical job"
  // from JobRejected.detail. The cloud sendFile must carry those words, not only the table's words.
  assert.ok(sendFile.includes("detail"), "sendFile reads JobRejected.detail and passes its words on");
});

// Closing round 4 (the lead's decision): there is no default. A transport without a check is a
// type error, so an E1 file can never go as G-code because nothing was wired.
test("S1b-C31 the check is required: no default plain, the file goes as the check says", () => {
  assert.match(sendFile, /deps\.fileCheck\(text, canonicalVersions\)/);
  assert.doesNotMatch(sendFile, /fileCheck\?\./, "no optional call");
  assert.doesNotMatch(sendFile, /\?\? \{ kind: "plain"/, "no default plain");
  assert.match(TRANSPORT, /\n  fileCheck: \(text: string/, "the dependency is not optional");
});
