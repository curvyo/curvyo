import assert from "node:assert/strict";
import { test } from "node:test";

import { openerFromClick } from "../src/lib/barOpener.ts";

test("a keyboard press on a named button outside a bar is the opener", () => {
  assert.equal(openerFromClick(0, "Round corners", false), "Round corners");
});

test("a pointer press, an unnamed button and a press inside a bar are not", () => {
  assert.equal(openerFromClick(1, "Round corners", false), null);
  assert.equal(openerFromClick(0, null, false), null);
  assert.equal(openerFromClick(0, "", false), null);
  assert.equal(openerFromClick(0, "Apply", true), null);
});
