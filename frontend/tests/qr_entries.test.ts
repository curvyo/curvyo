// Run with `npm test`. The repeated parts of a QR code form (`specs/0170-qr-studio` slice 2, UX notes
// 6.2): which entries are drawn, what Add, Remove and an edit write, where focus goes, and how the
// session's entry rows decode.

import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeGeneratedView } from "../src/lib/generatedView.ts";
import {
  addName,
  afterAdd,
  canAdd,
  entryName,
  focusAfterRemove,
  isEmpty,
  isFilled,
  nextKind,
  patched,
  reconcile,
  shownEntries,
  toWrite,
  without,
} from "../src/lib/qrEntries.ts";
import { filledCount, notKeptLine } from "../src/lib/qrContentView.ts";

const PHONES = [
  { id: "mobile", label: "Mobile" },
  { id: "work", label: "Work" },
  { id: "home", label: "Home" },
  { id: "fax", label: "Fax" },
  { id: "other", label: "Other" },
];
const EMAILS = [
  { id: "work", label: "Work" },
  { id: "home", label: "Home" },
  { id: "other", label: "Other" },
];

test("an empty part draws one empty entry with the first kind; its Add adds the next unused kind", () => {
  assert.deepEqual(shownEntries([], [], PHONES), { entries: [{ type: "mobile" }], stored: 0 });
  assert.deepEqual(afterAdd([], [], PHONES, 8), [{ type: "mobile" }, { type: "work" }]);
});

test("the next kind skips the kinds in use and falls back to the last kind (Mobile, Work, Home, Other)", () => {
  assert.equal(nextKind(PHONES, ["mobile"]), "work");
  assert.equal(nextKind(PHONES, ["mobile", "work"]), "home");
  assert.equal(nextKind(PHONES, ["mobile", "work", "home", "fax"]), "other");
  assert.equal(nextKind(EMAILS, ["work", "home", "other"]), "other");
  assert.equal(nextKind([], []), undefined, "a list without kinds has none");
});

test("stored entries come first, then the blanks; Add stops at the cap and the button is hidden there", () => {
  const stored = [{ type: "mobile", number: "1" }];
  const shown = shownEntries(stored, [{ type: "work" }], PHONES);
  assert.equal(shown.entries.length, 2);
  assert.equal(shown.stored, 1);
  assert.equal(canAdd(7, 8), true);
  assert.equal(canAdd(8, 8), false);
  const full = Array.from({ length: 4 }, (_, n) => ({ type: "work", street: String(n) }));
  assert.deepEqual(afterAdd(full, [], PHONES, 4), [], "no blank beyond the cap");
});

test("an empty entry is never written: the first text in it writes the list", () => {
  const shown = shownEntries([{ type: "mobile", number: "1" }], [{ type: "work" }], PHONES).entries;
  assert.deepEqual(toWrite(shown), [{ type: "mobile", number: "1" }]);
  assert.deepEqual(toWrite(patched(shown, 1, { number: "2" })), [
    { type: "mobile", number: "1" },
    { type: "work", number: "2" },
  ]);
  assert.equal(isEmpty({ type: "work", number: "" }), true);
  assert.equal(isEmpty({ type: "work", number: " " }), false, "what was typed is kept, spaces too");
});

test("Remove writes the list without the entry and no list is reordered", () => {
  const list = [
    { type: "mobile", number: "1" },
    { type: "work", number: "2" },
    { type: "home", number: "3" },
  ];
  assert.deepEqual(without(list, 0).map((entry) => entry.number), ["2", "3"]);
  assert.deepEqual(without(list, 2).map((entry) => entry.number), ["1", "2"]);
});

test("focus after Remove goes to the next entry, else the previous one, else Add", () => {
  assert.equal(focusAfterRemove(0, 2), 0, "the next entry now has the removed one's index");
  assert.equal(focusAfterRemove(1, 2), 1);
  assert.equal(focusAfterRemove(2, 2), 1, "the last one removed: the previous");
  assert.equal(focusAfterRemove(0, 0), "add");
});

test("a stored entry that grew the list used up a blank", () => {
  const blanks = [{ type: "work" }, { type: "home" }];
  assert.deepEqual(reconcile(blanks, 1, 2), [{ type: "home" }]);
  assert.deepEqual(reconcile(blanks, 2, 2), blanks);
  assert.deepEqual(reconcile(blanks, 2, 1), blanks);
});

test("names: entries are numbered and Add is named for the part", () => {
  assert.equal(entryName("Phones", 1), "Phone 2");
  assert.equal(entryName("Emails", 1, "Address"), "Email 2, Address");
  assert.equal(addName("Phones"), "Add phone");
  assert.equal(addName("Social profiles"), "Add social profile");
});

test("the filled count of More fields counts text and entries with text", () => {
  const row = (key: string, value: unknown, kind: unknown) => ({
    group: "More fields",
    param: { key, label: key, kind, content: true },
    value: { value },
  });
  const view = decodeGeneratedView(
    JSON.stringify({
      label: "QR code",
      known: true,
      rows: [
        row("contact_note", "hello", { kind: "text", multiline: true }),
        row("contact_nickname", "", { kind: "text", multiline: false }),
        row("contact_addresses", [{ type: "work", street: "Weg 1" }], { kind: "entries", kinds: EMAILS, fields: [{ key: "street", label: "Street" }], max: 4 }),
        row("contact_websites", [{ url: "" }], { kind: "entries", kinds: [], fields: [{ key: "url", label: "Website" }], max: 4 }),
      ],
    }),
  );
  assert.ok(view);
  assert.equal(filledCount(view.rows), "2 filled");
  assert.equal(isFilled([{ type: "work", street: "" }]), false);
  assert.equal(notKeptLine(["X-ABC"]), "1 line not kept: X-ABC.");
  assert.equal(notKeptLine(["REV", "KEY", "X-FOO"]), "3 lines not kept: REV, KEY, X-FOO.");
});

test("an entries row decodes with its kinds, fields and cap, and a derived text with its used value", () => {
  const view = decodeGeneratedView(
    JSON.stringify({
      label: "QR code",
      known: true,
      rows: [
        {
          group: "Content",
          param: {
            key: "contact_phones",
            label: "Phones",
            kind: { kind: "entries", kinds: PHONES, fields: [{ key: "number", label: "Number", input: "phone" }], max: 8 },
            content: true,
          },
          value: { value: [{ type: "mobile", number: "+49 1" }] },
        },
        {
          group: "More fields",
          param: { key: "contact_formatted", label: "Formatted name", kind: { kind: "text", multiline: false }, content: true },
          value: { value: "" },
          used: { value: "Maria Muster" },
        },
      ],
    }),
  );
  assert.ok(view);
  assert.equal(view.rows[0].kind.kind, "entries");
  assert.deepEqual(view.rows[0].value, [{ type: "mobile", number: "+49 1" }]);
  assert.equal(view.rows[1].usedText, "Maria Muster");
  assert.equal(view.rows[1].used, null);
});
