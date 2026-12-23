// Acceptance tests of `specs/yccg-cloud` c2/c3 for what the documents must say: criterion 50 e
// (the earlier values of a removed Recent entry remain), 48 c (the relay does not learn which
// thumbnails were fetched together) and 59 e (the cloud's own origin is the better place, said in
// `docs/deploy-demo.md` and nowhere on the demo's surface). Written from the specification before
// the production code was read. Runs against: the repository's documents and the shipped words.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path: string): string => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("50 e: the security document states that earlier values of a removed entry remain", () => {
  const doc = read("docs/security/cloud-cryptography-and-data.md");
  assert.match(doc, /earlier values of a removed entry/i);
  assert.match(doc, /(history|snapshot)/i);
});

test("48 c: no learned item names which thumbnails were fetched", () => {
  const doc = read("docs/security/cloud-cryptography-and-data.md").toLowerCase();
  assert.ok(!doc.includes("which thumbnails were fetched"), "the doc lists a thumbnail-fetch leak");
});

test("59 e: the demo guide names the cloud's own origin as the better place", () => {
  const doc = read("docs/deploy-demo.md");
  assert.match(doc, /The cloud's own origin is the better place/);
});
