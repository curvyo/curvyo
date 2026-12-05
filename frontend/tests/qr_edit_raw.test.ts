// Run with `npm test`. The Edit raw switch's state (`specs/0170-qr-studio` criterion 7, Frage 503 A):
// the draft is view state, dropped when the switch goes off or Escape is pressed.

import assert from "node:assert/strict";
import { test } from "node:test";

import * as raw from "../src/lib/qrEditRaw.ts";

test("turning Edit raw on writes nothing and starts the draft as the stored payload", () => {
  const state = raw.turnOn("mailto:a@b.de");
  assert.deepEqual(state, { on: true, draft: "mailto:a@b.de" });
  assert.equal(raw.commitText(state, "mailto:a@b.de"), null, "nothing to write");
});

test("typing changes the draft only and a commit sends the text", () => {
  const state = raw.type(raw.turnOn("old"), "new text");
  assert.deepEqual(state, { on: true, draft: "new text" });
  assert.equal(raw.commitText(state, "old"), "new text");
  assert.equal(raw.commitText(state, "new text"), null, "already stored");
});

test("turning it off drops an uncommitted draft", () => {
  const typed = raw.type(raw.turnOn("old"), "half a ch");
  assert.deepEqual(raw.turnOff("old"), { on: false, draft: "old" });
  assert.equal(raw.commitText(raw.turnOff("old"), "old"), null);
  assert.notEqual(typed.draft, raw.turnOff("old").draft);
});

test("Escape restores the stored payload and the switch stays on", () => {
  const typed = raw.type(raw.turnOn("old"), "half a ch");
  assert.deepEqual(raw.escape(typed, "old"), { on: true, draft: "old" });
});

test("the draft follows the document while nobody is typing and not otherwise", () => {
  const typed = raw.type(raw.turnOn("old"), "mid-word");
  assert.deepEqual(raw.follow(typed, "undone", false), { on: true, draft: "undone" });
  assert.deepEqual(raw.follow(typed, "undone", true), typed);
});

test("an off switch commits nothing whatever the draft", () => {
  assert.equal(raw.commitText({ on: false, draft: "x" }, "y"), null);
});
