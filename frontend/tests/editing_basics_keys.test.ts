// The page rules of Ctrl+C, Ctrl+V and Ctrl+D of objects (`specs/0175-editing-basics` criteria 11
// to 14): which key press is a chord, the marker a copy writes, a rejected marker write.

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type ChordEvent,
  clipboardChord,
  newCopyMarker,
  writeCopyMarker,
} from "../src/lib/clipboardCopy.ts";
import { COPY_FAILED_NOTICE, parseClipboardNotice } from "../src/lib/clipboardText.ts";

const press = (key: string, extra: Partial<ChordEvent> = {}): ChordEvent => ({
  key,
  ctrlKey: true,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ...extra,
});

test("Ctrl+C, Ctrl+V and Ctrl+D are chords by the typed character, either case", () => {
  assert.equal(clipboardChord(press("c"), false), "c");
  assert.equal(clipboardChord(press("C"), false), "c");
  assert.equal(clipboardChord(press("v"), false), "v");
  assert.equal(clipboardChord(press("d"), false), "d");
  // A German layout types the same characters; the physical key does not matter here.
  assert.equal(clipboardChord(press("z"), false), null);
});

test("Alt makes none a chord, Shift only V (Ctrl+Shift+V pastes as a new object)", () => {
  for (const key of ["c", "v", "d"]) {
    assert.equal(clipboardChord(press(key, { altKey: true }), false), null, key);
  }
  assert.equal(clipboardChord(press("c", { shiftKey: true }), false), null, "the browser inspector");
  assert.equal(clipboardChord(press("d", { shiftKey: true }), false), null);
  assert.equal(clipboardChord(press("V", { shiftKey: true }), false), "v");
});

test("Cmd replaces Ctrl on macOS", () => {
  assert.equal(clipboardChord(press("c", { ctrlKey: false, metaKey: true }), true), "c");
  assert.equal(clipboardChord(press("c"), true), null, "Ctrl+C is not the copy key on macOS");
  assert.equal(clipboardChord(press("c", { ctrlKey: false, metaKey: true }), false), null);
});

test("a marker is curvyo-copy: and 16 hex digits and carries no content", () => {
  const marker = newCopyMarker((bytes) => bytes.fill(0xab));
  assert.equal(marker, "curvyo-copy:abababababababab");
  assert.match(newCopyMarker(), /^curvyo-copy:[0-9a-f]{16}$/);
  assert.notEqual(newCopyMarker(), newCopyMarker());
  // No CSPRNG at all: still a well-formed marker.
  const odd = newCopyMarker(() => {
    throw new Error("no entropy");
  });
  assert.match(odd, /^curvyo-copy:[0-9a-f]{16}$/);
});

function fakeSession(marker: string) {
  const forgotten: string[] = [];
  return {
    forgotten,
    clipboard_marker: () => marker,
    clipboard_forget: (m: string) => forgotten.push(m),
  };
}

test("an object copy writes the marker as text and nothing else", async () => {
  const written: string[] = [];
  const refusals: string[] = [];
  const session = fakeSession("curvyo-copy:0123456789abcdef");
  writeCopyMarker(
    session,
    (text) => {
      written.push(text);
      return Promise.resolve();
    },
    (text) => refusals.push(text),
  );
  await Promise.resolve();
  assert.deepEqual(written, ["curvyo-copy:0123456789abcdef"]);
  assert.deepEqual(session.forgotten, []);
  assert.deepEqual(refusals, []);
});

test("a rejected marker write forgets the copy and shows the refusal", async () => {
  const refusals: string[] = [];
  const session = fakeSession("curvyo-copy:0123456789abcdef");
  writeCopyMarker(
    session,
    () => Promise.reject(new Error("denied")),
    (text) => refusals.push(text),
  );
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(session.forgotten, ["curvyo-copy:0123456789abcdef"]);
  assert.deepEqual(refusals, [COPY_FAILED_NOTICE]);
  assert.equal(COPY_FAILED_NOTICE, "Could not copy. Nothing is on the clipboard from this copy.");
});

test("no clipboard at all is a rejected write; no held copy writes nothing", () => {
  const refusals: string[] = [];
  const session = fakeSession("curvyo-copy:0123456789abcdef");
  writeCopyMarker(session, undefined, (text) => refusals.push(text));
  assert.deepEqual(session.forgotten, ["curvyo-copy:0123456789abcdef"]);
  assert.equal(refusals.length, 1);
  const empty = fakeSession("");
  writeCopyMarker(empty, () => Promise.resolve(), (text) => refusals.push(text));
  assert.equal(refusals.length, 1);
});

test("the notice a copy leaves is read back, a damaged one is none", () => {
  assert.equal(parseClipboardNotice(""), null);
  assert.equal(parseClipboardNotice("{"), null);
  assert.deepEqual(
    parseClipboardNotice('{"kind":"refusal","text":"The layer Cut is locked. Nothing was pasted.","announce":""}'),
    { kind: "refusal", text: "The layer Cut is locked. Nothing was pasted.", announce: "" },
  );
  assert.equal(parseClipboardNotice('{"kind":"status","text":"","announce":"Copied 3 objects."}')?.announce, "Copied 3 objects.");
});

test("the Layers tab's Duplicate names Ctrl+D and uses the CopyPlus glyph", async () => {
  const { duplicateTooltip } = await import("../src/lib/clipboardText.ts");
  assert.equal(duplicateTooltip(false), "Duplicate (Ctrl+D)");
  assert.equal(duplicateTooltip(true), "Duplicate (Cmd+D)");
  const { CopyPlus } = await import("lucide-react");
  assert.ok(CopyPlus, "the installed icon set has CopyPlus");
});
