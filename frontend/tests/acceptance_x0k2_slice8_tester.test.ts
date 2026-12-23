// Independent acceptance tests for `specs/x0k2-continue-job` slice 8 in the app (criteria 39 and 40;
// `ux-notes.md` 18.2 and 18.3 (no-stock line, X50), section 11 (mill with two points: X38) and
// section 13 (Frage d3et B: no "Same tool?"), written from `specification.md` and `ux-notes.md`
// before reading the implementation. The suite runs under `node --test` without a DOM: the texts
// the operator reads are checked in the product sources, as the other acceptance suites do. The
// press counts (criterion 40: 5 presses) and the Z write that clears no confirm are checked on the
// connector and in the desktop app, not here.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { test } from "node:test";

const ROOT = new URL("../..", import.meta.url).pathname;

/** The text of every source file under `dir` (recursive), keyed by path relative to the repo. */
function sourcesUnder(dir: string): Map<string, string> {
  const out = new Map<string, string>();
  const walk = (path: string) => {
    for (const name of readdirSync(path)) {
      const full = join(path, name);
      if (statSync(full).isDirectory()) {
        if (name === "node_modules" || name === "target" || name === "dist") continue;
        walk(full);
      } else if (/\.(rs|ts|tsx)$/.test(name)) {
        out.set(relative(ROOT, full), readFileSync(full, "utf8"));
      }
    }
  };
  walk(join(ROOT, dir));
  return out;
}

const SOURCES = new Map<string, string>([
  ...sourcesUnder("frontend/src"),
  ...sourcesUnder("curvyo-ui-core/src"),
  ...sourcesUnder("curvyo-editor-wasm/src"),
  ...sourcesUnder("curvyo-cnc-core/src"),
]);

/** Product files only: the unit tests of the Rust sources repeat the texts and are not the app. */
function filesWith(text: string): string[] {
  return [...SOURCES]
    .filter(([path, src]) => !/_tests?\.rs$|\/tests?\//.test(path) && src.includes(text))
    .map(([path]) => path);
}

/** The one source file that holds `text`, or `undefined` when none or several do. */
function singleFileWith(text: string): string | undefined {
  const hits = filesWith(text);
  return hits.length === 1 ? hits[0] : undefined;
}

// Criterion 39 and `ux-notes.md` 18.2 (X50): a CNC page without stock says why it makes no marks.
test("a CNC page without stock says No marks: no stock on the page", () => {
  assert.ok(
    filesWith("No marks: no stock on the page").length > 0,
    "the reason line of 18.2 is in the product sources",
  );
});

// `ux-notes.md` 18.2 and X50: the reason lines of a CNC page come in one order, the first that
// applies wins: ball nose, then no stock, then no room beside the work.
test("the CNC reason lines come in the order ball nose, no stock, no room", () => {
  const file = singleFileWith("No marks: no stock on the page");
  assert.ok(file, "the no-stock line lives in one source file");
  const src = SOURCES.get(file)!;
  const ball = src.indexOf("No marks: the first tool is a ball nose");
  const stock = src.indexOf("No marks: no stock on the page");
  const room = src.indexOf("No marks: no room beside the work");
  assert.ok(ball >= 0 && room >= 0, "the ball nose and no room lines are in the same file");
  assert.ok(ball < stock && stock < room, `order ball ${ball}, stock ${stock}, room ${room}`);
});

// Criterion 39 and `ux-notes.md` 18.2: the switch is one row, named Reference marks, on every
// CNC page too, and its press is one undo step named Reference marks on or off.
test("the Reference marks switch has its undo names", () => {
  assert.ok(filesWith("Reference marks").length > 0, "the switch row is named");
  assert.ok(filesWith("Reference marks on").length > 0, "undo name on");
  assert.ok(filesWith("Reference marks off").length > 0, "undo name off");
});

// Criterion 40 and `ux-notes.md` section 11: a mill entry with two points shows Workpiece in place
// as done, with Workpiece moved beside it.
test("a mill with two points shows Workpiece in place with Workpiece moved", () => {
  assert.ok(filesWith("Workpiece in place").length > 0, "the done form is named");
  assert.ok(filesWith("Workpiece moved").length > 0, "the button is named");
});

// Criterion 40 and `ux-notes.md` section 11 (X38): the two-point step's confirms read Head is on 1
// and Head is on 2, and the done form reads Reference set with the shift and the turn.
test("the two-point step reads Head is on 1, Head is on 2 and Reference set", () => {
  const steps = [...SOURCES].filter(([, src]) => src.includes("Head is on ${index}")).map(([path]) => path);
  assert.ok(steps.length > 0, "confirm N reads Head is on N (template in the step component)");
  assert.ok(filesWith("Reference set").length > 0, "the done form is named");
  assert.ok(filesWith("counter-clockwise").length > 0, "the turn is read in words");
});

// Criterion 40 and `ux-notes.md` section 11: a Z change in the step is shown in the changed-axes
// form "Z old → new" (X34), and a Z write in the Jog tab is never Work offset changed on a mill
// with two points.
test("the done form shows a Z change as Z old arrow new", () => {
  const hits = [...SOURCES].filter(([, src]) => src.includes("Reference set") && src.includes("→"));
  assert.ok(hits.length > 0, "the done form and the arrow of the changed axes share a file");
});

// Criterion 40 and Frage d3et B (`ux-notes.md` section 13): a mill asks no "Same tool?" question;
// "Same tool" is shown as done with New tool beside it.
test("a mill asks no Same tool question in the product", () => {
  assert.equal(filesWith("Same tool?").length, 0, "no question text remains in the sources");
  assert.ok(filesWith("Same tool").length > 0, "the done form reads Same tool");
  assert.ok(filesWith("New tool").length > 0, "the button reads New tool");
});

