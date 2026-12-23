// Independent acceptance tests for `specs/x0k2-continue-job` slice 7 in the app (criteria 35 to 38;
// `ux-notes.md` 18.2 to 18.4 and the undo names of section 18.2), written from `specification.md`
// and `ux-notes.md` before reading the implementation. The suite runs under `node --test` without a
// DOM: the texts the operator reads and the undo names are checked in the product sources, as the
// other acceptance suites do for layout-shaped rules. The rendered switch and the press counts are
// checked in the real desktop app, not here.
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
]);

function files_with(text: string): string[] {
  return [...SOURCES].filter(([, src]) => src.includes(text)).map(([path]) => path);
}

// Criterion 35 and `ux-notes.md` 18.2: the row is named "Reference marks" in the laser Output group.
test("the Output group names the row Reference marks", () => {
  const hits = files_with("Reference marks");
  assert.ok(
    hits.some((path) => path.includes("OutputGroup")),
    `the row label lives in the Output group: ${hits.join(", ")}`,
  );
});

// Criterion 38 and `ux-notes.md` 18.2: a page whose Start is Head position says why it makes no marks.
test("a Head position start says why it makes no marks", () => {
  assert.ok(
    files_with("No marks: Start is Head position").length > 0,
    "the reason line of 18.2 is in the product sources",
  );
});

// `ux-notes.md` 18.2: the switch's press is one undo step, "Reference marks on" or "off".
test("the switch is one undo step named Reference marks on or off", () => {
  assert.ok(files_with("Reference marks on").length > 0, "undo name on");
  assert.ok(files_with("Reference marks off").length > 0, "undo name off");
});

// `ux-notes.md` 18.4 and criterion 36: a dragged mark is one undo step "Move reference mark".
test("a dragged mark is one undo step named Move reference mark", () => {
  assert.ok(files_with("Move reference mark").length > 0, "undo name for the drag");
});

// Criterion 35: the switch is never greyed (`ux-notes.md` 18.2): no disabled state names it.
test("the Reference marks switch is never disabled in the Output group", () => {
  const src = [...SOURCES].filter(([p]) => p.includes("OutputGroup")).map(([, s]) => s).join("\n");
  const at = src.indexOf("Reference marks");
  if (at < 0) {
    assert.fail("the Output group has no Reference marks row");
  }
  const window = src.slice(at, at + 600);
  assert.ok(!/disabled=\{[^}]*(marks|Marks)/.test(window), "no disabled binding on the marks row");
});
