// Run with `npm test`. The paste of a position into a coordinate field (`specs/0170-qr-studio` slice 2,
// criterion 29): the shell asks the core and writes the pair in one call; it never parses a second time.

import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeCoordinates } from "../src/lib/generatedView.ts";
import { COORDINATE_KEYS, isCoordinateKey, pastePairs } from "../src/lib/qrPaste.ts";

test("only the two coordinate fields take a pasted position", () => {
  assert.deepEqual([...COORDINATE_KEYS], ["location_lat", "location_lon"]);
  assert.equal(isCoordinateKey("location_lat"), true);
  assert.equal(isCoordinateKey("location_lon"), true);
  assert.equal(isCoordinateKey("location_label"), false);
});

test("a pair the core finds is written as latitude then longitude, one set_generated_values call", () => {
  const asked: string[] = [];
  const pairs = pastePairs("52.5200, 13.4050", (text) => {
    asked.push(text);
    return { latitude: "52.52", longitude: "13.405" };
  });
  assert.deepEqual(pairs, [
    ["location_lat", "52.52"],
    ["location_lon", "13.405"],
  ]);
  assert.deepEqual(asked, ["52.5200, 13.4050"], "the text goes to the core as pasted");
});

test("text the core does not read as a pair is left to paste as text", () => {
  assert.equal(pastePairs("52,5200", () => null), null);
});

test("the answer of the session decodes to two texts or null", () => {
  assert.deepEqual(decodeCoordinates('{"latitude":"52.52","longitude":"13.405"}'), { latitude: "52.52", longitude: "13.405" });
  assert.equal(decodeCoordinates("null"), null);
  assert.equal(decodeCoordinates("not json"), null);
  assert.equal(decodeCoordinates('{"latitude":1}'), null);
});
