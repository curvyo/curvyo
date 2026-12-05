// Run with `npm test`. The pure rules of the QR code's Content group (`specs/0170-qr-studio` slice 1,
// UX notes sections 2, 3, 8 and 9): rows, groups, details, readouts, control pictures.

import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeGeneratedView } from "../src/lib/generatedView.ts";
import {
  BLOCK_LINES,
  blockLines,
  byteReadout,
  controlPicture,
  filledCount,
  formRows,
  inputTraits,
  isOver,
  isQrContent,
  moreRows,
  payloadRuns,
  suggestionWords,
  typeButtonLabel,
  typeButtonSymbol,
  typeRows,
  versionLine,
} from "../src/lib/qrContentView.ts";

const OPTIONS = [
  { id: "text", label: "Text", detail: "plain text", group: "Basics" },
  { id: "url", label: "URL", detail: "https://", group: "Basics" },
  { id: "phone", label: "Phone", detail: "tel:", group: "Contact" },
  { id: "email", label: "Email", detail: "mailto:", group: "Contact" },
  { id: "sms", label: "SMS", detail: "sms:", group: "Contact" },
];

function row(key: string, value: unknown, extra: Record<string, unknown> = {}, kind: unknown = { kind: "text", multiline: false }) {
  return {
    group: key.startsWith("email_c") || key === "email_bcc" ? "More fields" : "Content",
    param: { key, label: key, kind, content: true },
    value: { value },
    editable: true,
    ...extra,
  };
}

function panel(rows: unknown[], content: unknown = null): string {
  return JSON.stringify({ label: "QR code", known: true, rows, parts: [], content });
}

const READOUT = { bytes: 47, capacity: 2331, level: "M", version: 3 };

test("the type rows carry the details, the groups and a symbol each, in the schema's order", () => {
  const rows = typeRows(OPTIONS);
  assert.deepEqual(
    rows.map((r) => [r.id, r.name, r.detail, r.group, r.symbol]),
    [
      ["text", "Text", "plain text", "Basics", "Type"],
      ["url", "URL", "https://", "Basics", "Link"],
      ["phone", "Phone", "tel:", "Contact", "Phone"],
      ["email", "Email", "mailto:", "Contact", "Mail"],
      ["sms", "SMS", "sms:", "Contact", "MessageSquare"],
    ],
  );
});

test("the Type button reads the type, Raw text, or Mixed", () => {
  assert.equal(typeButtonLabel(OPTIONS, "email", false), "Email");
  assert.equal(typeButtonLabel(OPTIONS, "email", true), "Raw text");
  assert.equal(typeButtonLabel(OPTIONS, "email", false, true), "Mixed");
  assert.equal(typeButtonSymbol("email", false), "Mail");
  assert.equal(typeButtonSymbol("email", true), "FileCode");
});

test("the readout is the bytes against the capacity at the level, in the unit the encoder uses", () => {
  assert.equal(byteReadout(READOUT), "47 / 2331 bytes at M");
  assert.equal(isOver(READOUT), false);
  assert.equal(isOver({ ...READOUT, bytes: 2332 }), true);
  assert.equal(versionLine(READOUT), "Version 3, byte mode");
  assert.equal(versionLine({ ...READOUT, version: null }), "");
});

test("a control character shows as its control picture and a line feed keeps its line", () => {
  assert.equal(controlPicture("\r"), "␍");
  assert.equal(controlPicture("\n"), "␊");
  assert.equal(controlPicture("\t"), "␉");
  assert.equal(controlPicture("a"), "a");
  assert.deepEqual(payloadRuns("a\r\nb", false), [{ text: "a\r\nb", control: false }]);
  assert.deepEqual(payloadRuns("a\r\nb", true), [
    { text: "a", control: false },
    { text: "␍", control: true },
    { text: "␊\n", control: true },
    { text: "b", control: false },
  ]);
});

test("the block is at most 12 lines high and then scrolls inside", () => {
  assert.equal(blockLines("one"), 1);
  assert.equal(blockLines("a\nb\nc"), 3);
  assert.equal(blockLines("x\n".repeat(40)), BLOCK_LINES);
});

test("the suggestion offers its button only when the URL type writes the same bytes", () => {
  assert.deepEqual(suggestionWords("use_url"), { line: "Looks like a URL.", button: "Use the URL type" });
  assert.deepEqual(suggestionWords("url_changes"), {
    line: "Looks like a URL. The URL type would change its bytes.",
    button: null,
  });
  assert.equal(suggestionWords(null), null);
});

test("an input hint sets the keyboard and the alignment", () => {
  assert.deepEqual(inputTraits("url"), { inputMode: "url", rightAligned: false });
  assert.deepEqual(inputTraits("phone"), { inputMode: "tel", rightAligned: false });
  assert.deepEqual(inputTraits("email"), { inputMode: "email", rightAligned: false });
  assert.deepEqual(inputTraits("decimal"), { inputMode: "decimal", rightAligned: true });
  assert.deepEqual(inputTraits(undefined), { inputMode: "text", rightAligned: false });
});

test("the session's rows split into the form, More fields and the three rows the group draws itself", () => {
  const view = decodeGeneratedView(
    panel([
      row("content_type", "email", {}, { kind: "choice", options: OPTIONS }),
      row("content_raw", false, {}, { kind: "switch" }),
      row("email_to", "a@b.de"),
      row("email_subject", ""),
      row("email_body", "", {}, { kind: "text", multiline: true }),
      row("email_cc", "c@d.de"),
      row("email_bcc", ""),
      row("content", "mailto:a@b.de", { editable: false }, { kind: "text", multiline: true }),
    ]),
  );
  assert.ok(view);
  assert.equal(isQrContent(view.rows), true);
  assert.deepEqual(formRows(view.rows).map((r) => r.key), ["email_to", "email_subject", "email_body"]);
  assert.deepEqual(moreRows(view.rows).map((r) => r.key), ["email_cc", "email_bcc"]);
  assert.equal(filledCount(moreRows(view.rows)), "1 filled");
  assert.equal(filledCount([]), "");
});

test("the decoder keeps the tier, the fix, the option groups and the content block of the view", () => {
  const view = decodeGeneratedView(
    panel(
      [
        row("content_type", "url", {}, { kind: "choice", options: OPTIONS }),
        row("url_address", "example.com", {
          problem: "The link needs a scheme such as https://.",
          problem_tier: "error",
          problem_fix: { label: "Use https://", value: "https://example.com" },
        }),
        row("content", "https://example.com", { editable: false }),
      ],
      { readout: READOUT, suggestion: null },
    ),
  );
  assert.ok(view);
  const url = view.rows[1];
  assert.equal(url.problemTier, "error");
  assert.deepEqual(url.problemFix, { label: "Use https://", value: "https://example.com" });
  assert.equal(view.rows[2].editable, false);
  assert.equal(view.rows[0].kind.kind === "choice" && view.rows[0].kind.options[2].group, "Contact");
  assert.equal(view.content?.readout.bytes, 47);
  assert.equal(view.rows[0].problemTier, null);
});

test("another kind has no content block and its rows are editable", () => {
  const view = decodeGeneratedView(panel([row("teeth", 12, {}, { kind: "count", min: 6, max: 200 })]));
  assert.ok(view);
  assert.equal(view.content, null);
  assert.equal(isQrContent(view.rows), false);
  assert.equal(view.rows[0].editable, true);
});
