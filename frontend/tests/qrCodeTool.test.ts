// The QR code tool's UI (`specs/nnm2-qr-code-tool` criteria 1, 3, 5, 8, 9): the rail button, the
// bar's one "Code" group and the Generators bar without the code family. Read from the sources
// like the other component contracts (no DOM here); the session rules are in
// `curvyo-editor-wasm/tests/qr_code_tool_session.rs`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { decodeQrCodeKinds } from "../src/hooks/useQrCodeTool.ts";

function source(file: string): string {
  return readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
}

test("1, 9: the rail's last More-tools button is the QR code tool with the QrCode glyph and Q", () => {
  const rail = source("components/ToolRail.tsx");
  const at = rail.indexOf('tool="qr-code"');
  assert.ok(at > 0);
  const button = rail.slice(at, rail.indexOf("/>", at));
  assert.match(button, /label="QR code tool"/);
  assert.match(button, /shortcut="Q"/);
  assert.match(button, /<QrCode \{\.\.\.RAIL_GLYPH\} /);
  assert.doesNotMatch(button, /hint=/);
  // After Generators, drawn only while the code kinds are on.
  assert.ok(at > rail.indexOf('tool="generators"'));
  assert.ok(rail.lastIndexOf("{qrCodeAvailable ? (", at) > rail.indexOf('tool="generators"'));
});

test("3, 8, 9: the bar is one radiogroup 'Code', one pressed, no field, Escape to the canvas", () => {
  const bar = source("components/QrCodeBar.tsx");
  assert.match(bar, /label="Code"/);
  assert.match(bar, /value=\{api\.kind === "" \? null : api\.kind\}/);
  assert.match(bar, /bar\s+wrap/);
  assert.match(bar, /event\.key === "Escape"/);
  assert.doesNotMatch(bar, /EntryField|NumberField|hintLine/);
  const app = source("App.tsx");
  assert.match(app, /editor\.tool === "qr-code" \? \(\s*<QrCodeBar/);
});

test("3: the symbologies come from the session in its order; a damaged answer is none", () => {
  const kinds = decodeQrCodeKinds(
    JSON.stringify([
      { id: "curvyo.codes/qr", label: "QR code", loading: false },
      { id: "curvyo.codes/ean-13", label: "EAN-13", loading: true },
      { id: 3 },
    ]),
  );
  assert.deepEqual(kinds, [
    { id: "curvyo.codes/qr", label: "QR code", loading: false },
    { id: "curvyo.codes/ean-13", label: "EAN-13", loading: true },
  ]);
  assert.deepEqual(decodeQrCodeKinds("not json"), []);
  assert.deepEqual(decodeQrCodeKinds("{}"), []);
});

test("5: the Generators bar has no Code segment, glyphs or words left", () => {
  const bar = source("components/GeneratorsBar.tsx");
  assert.doesNotMatch(bar, /QrCode|Barcode|Grid3x3/);
  const words = source("lib/generatorsBarWords.ts");
  assert.doesNotMatch(words, /FAMILY_MAKES|QR code, barcode/);
  assert.doesNotMatch(source("lib/generatedView.ts"), /family\?: string \| null;\s*\n\s*\/\*\* The kind it places waits/);
});

test("the tool is a Tool of the session, handled like the Generators tool by the canvas and panel", () => {
  assert.match(source("hooks/useEditorSession.ts"), /\| "qr-code"/);
  assert.match(source("lib/secondaryPress.ts"), /"qr-code"/);
  assert.match(source("components/Canvas.tsx"), /editor\.tool === "qr-code"/);
  assert.match(source("components/panel/PropertiesPanel.tsx"), /editor\.tool === "qr-code"/);
});
