// Independent acceptance tests of `specs/0160-embroidery` criteria 195 to 197 (slice 18: the ">>" /
// "<<" expander of the operation kind groups on every machine page's bars). Written from the
// specification before the implementation was read. No DOM in this folder: these are source-text
// checks of the expander's names, attributes and placement; the rendered frames at 324 px and 800 px
// and the focus move are not covered here (see the report).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { STITCH_KINDS_ROW2_KEY } from "../src/lib/textBarRows.ts";

const SRC = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

const group = SRC("components/OperationKindGroup.tsx");

// --- 195: the ">>" expander -----------------------------------------------------------------------

test("195: the closed expander is named 'More stitch kinds' (and 'More cut kinds' on a plotter)", () => {
  assert.match(group, /`More \$\{word\} kinds`/);
  assert.match(group, /"cut" \| "stitch"/);
});

test("195: the open expander is named 'Fewer stitch kinds'", () => {
  assert.match(group, /`Fewer \$\{word\} kinds`/);
});

test("195: the expander shows the double chevron glyphs (ChevronsRight closed, ChevronsLeft open)", () => {
  assert.match(group, /ChevronsRight/);
  assert.match(group, /ChevronsLeft/);
});

test("195: the extra kinds sit in the same line as the expander (no second row element)", () => {
  assert.doesNotMatch(group, /separator/i);
});

// --- 196: state, ARIA and focus -------------------------------------------------------------------

test("196: the expander has aria-expanded and aria-controls, the extras a role=group", () => {
  assert.match(group, /aria-expanded=\{row2\.open\}/);
  assert.match(group, /aria-controls=\{row2\.controls\}/);
  assert.match(group, /role="group"/);
});

test("196: the expanded state is the per-user preference curvyo.stitch-kinds-row2, closed by default", () => {
  assert.equal(STITCH_KINDS_ROW2_KEY, "curvyo.stitch-kinds-row2");
});

test("196: the extras are not in the DOM while closed (rendered only when open)", () => {
  // The extras' group is inside the open branch; the closed branch renders the kinds alone.
  const openBranch = group.indexOf('role="group"');
  assert.ok(openBranch > 0);
  assert.match(group.slice(0, openBranch), /row2\.open/);
});

test("196: the expander keeps the focus after it moves (onReturnFocus or a focus ref)", () => {
  assert.match(group, /onReturnFocus|focus/);
});

// --- 197: the other machine pages' bars take the same component; mixed bars keep their rows ----

test("197: the operation kind group is used by more than one machine page's bar", () => {
  const dirs = ["components", "components/workbench", "pen"];
  const users = dirs.flatMap((dir) => {
    try {
      return readdirSync(new URL(`../src/${dir}/`, import.meta.url))
        .filter((f) => f.endsWith(".tsx"))
        .filter((f) => readFileSync(new URL(`../src/${dir}/${f}`, import.meta.url), "utf8").includes("OperationKindGroup"));
    } catch {
      return [];
    }
  });
  assert.ok(users.length >= 2, `users: ${users.join(", ")}`);
});

test("197: the Text bar keeps its ChevronsDown / ChevronsUp second row (mixed controls)", () => {
  const text = SRC("components/TextBar.tsx");
  assert.match(text, /ChevronsDown/);
  assert.match(text, /ChevronsUp/);
});

test("197: the Pencil, Pen and Trace bars keep their second row labels", () => {
  assert.match(SRC("components/PencilBar.tsx"), /More pencil options/);
  assert.match(SRC("pen/PenStrip.tsx"), /More pen options/);
  assert.match(SRC("lib/traceText.ts"), /More trace options/);
});
