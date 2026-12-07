// Alt reaches the page in the Node tool and the Node tool's tooltip lines
// (`specs/0175-editing-basics` criteria 26, 27).

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  LASSO_LINUX_LINE,
  NODE_KEYS_TOOLTIP,
  SELECT_KEYS_TOOLTIP,
  nodeToolMutedLines,
  selectToolMutedLines,
} from "../src/lib/nudgeText.ts";
import { LONE_ALT_TOOLS, preventsLoneAlt } from "../src/lib/loneAlt.ts";

const alt = { key: "Alt", ctrlKey: false, metaKey: false, altGraph: false };
const on = (tool: string) => ({ pointerOnCanvas: true, tool, sketchFormControl: false });

test("a lone Alt in the Node tool with the pointer on the canvas is default-prevented", () => {
  assert.equal(preventsLoneAlt(alt, on("node")), true);
  assert.equal(preventsLoneAlt(alt, on("select")), true);
});

test("a tool outside the list, a pointer off the canvas, AltGr, Ctrl and other keys are not", () => {
  assert.equal(preventsLoneAlt(alt, on("text")), false);
  assert.equal(preventsLoneAlt(alt, { ...on("node"), pointerOnCanvas: false }), false);
  assert.equal(preventsLoneAlt({ ...alt, altGraph: true }, on("node")), false);
  assert.equal(preventsLoneAlt({ ...alt, ctrlKey: true }, on("node")), false);
  assert.equal(preventsLoneAlt({ ...alt, key: "a" }, on("node")), false);
  assert.equal(preventsLoneAlt(alt, { ...on("node"), sketchFormControl: true }), false);
  assert.ok(LONE_ALT_TOOLS.includes("node"));
});

test("the Node tool's tooltip names the lasso everywhere and the window manager on Linux only", () => {
  assert.match(NODE_KEYS_TOOLTIP, /Alt\+drag: lasso\.$/);
  assert.deepEqual(nodeToolMutedLines("Linux x86_64"), [NODE_KEYS_TOOLTIP, LASSO_LINUX_LINE]);
  assert.deepEqual(nodeToolMutedLines("Win32"), [NODE_KEYS_TOOLTIP]);
  assert.deepEqual(nodeToolMutedLines("MacIntel"), [NODE_KEYS_TOOLTIP]);
  // s4h2: the Select tool shares the sentence and the platform rule.
  assert.deepEqual(selectToolMutedLines("Linux x86_64"), [SELECT_KEYS_TOOLTIP, LASSO_LINUX_LINE]);
  assert.deepEqual(selectToolMutedLines("Win32"), [SELECT_KEYS_TOOLTIP]);
  assert.equal(
    LASSO_LINUX_LINE,
    "Your window manager may take Alt+drag; change it in its settings.",
  );
});
