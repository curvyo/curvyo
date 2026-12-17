// b4b UX third pass, M2: a deleted or removed group offers neither Make a recovery code nor the passkey.

import assert from "node:assert/strict";
import { test } from "node:test";

import { groupActsOffered } from "../src/lib/recoveryCode.ts";

test("the group's own acts are offered only for a live group", () => {
  assert.equal(groupActsOffered({}), true);
  assert.equal(groupActsOffered({ removed: false, deleted: false }), true);
  assert.equal(groupActsOffered({ deleted: true }), false);
  assert.equal(groupActsOffered({ removed: true }), false);
  assert.equal(groupActsOffered(null), false);
  assert.equal(groupActsOffered(undefined), false);
});
