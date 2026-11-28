// The right button never places in the Generators tool (customer 2026-11-28, `specs/0151`), as
// in the shape tools and Measure; the primary button reaches the tool.

import assert from "node:assert/strict";
import { test } from "node:test";

import { secondaryPressIgnored } from "../src/lib/secondaryPress.ts";

test("a right press in the Generators tool is dropped, a left press is not", () => {
  assert.equal(secondaryPressIgnored("generators", 2), true);
  assert.equal(secondaryPressIgnored("generators", 0), false);
  for (const tool of ["rectangle", "ellipse", "polygon-star", "measure"]) {
    assert.equal(secondaryPressIgnored(tool, 2), true, tool);
  }
  assert.equal(secondaryPressIgnored("select", 2), false);
});
