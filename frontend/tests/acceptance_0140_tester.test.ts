// Independent acceptance tests for `specs/0140-laser-positioning` at the frontend (criteria 1, 5,
// 6, 7, 9 to 11, 13, 14), written from `specification.md` and `ux-notes.md` for the texts, the
// accessible names and the wiring. The suite runs under `node --test` without a DOM: what is a
// rule is tested through the pure modules, what is wiring is checked on the component sources,
// as `acceptance_0118_tester.test.ts` does. The rendered result is for the real desktop app.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import type { LinkEntry } from "../src/lib/connectorLink.ts";
import { canvasLeavesKey } from "../src/lib/fontPreviewKeys.ts";
import { loopCause, pageFrameRunning } from "../src/lib/frameControls.ts";
import { footerNotice } from "../src/lib/machineControls.ts";
import type { JobState, StatusMessage } from "../src/lib/connectorText.ts";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});
after(async () => {
  await server.close();
});

const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");

const status = (name: string): StatusMessage =>
  ({ type: "Status", state: { name } as JobState, job: null, position: null, alarm: null }) as StatusMessage;
const entry = (over: Partial<LinkEntry> = {}): LinkEntry =>
  ({ link: "paired", status: null, frameLoop: null, controller: null, lost: false, ...over }) as LinkEntry;

// ---- Criterion 1: the Loop toggle ----

test("C1: Loop sits between Frame and the shape pick, symbol only, named Loop, with a pressed state", () => {
  const row = source("components/panel/FrameRow.tsx");
  const frame = row.indexOf("<Scan");
  const loop = row.indexOf('name="Loop"');
  const pick = row.indexOf('aria-label="Frame shape"');
  assert.ok(frame > 0 && loop > frame && pick > loop, "order Frame, Loop, pick");
  const button = row.slice(loop, row.indexOf("</SymbolButton>", loop));
  assert.match(button, /pressed=\{/, "a pressed state");
  assert.match(button, /<Repeat \{\.\.\.GLYPH\} \/>/, "a glyph and no visible text");
  assert.doesNotMatch(button.replace(/<Repeat[^>]*>/, ""), />\s*[A-Za-z]{3,}\s*</, "no text child");
  assert.match(source("components/workbench/SymbolButton.tsx"), /"aria-pressed": pressed/);
});

test("C1: Loop is greyed with a cause on a connector that does not announce the frame capability", () => {
  assert.equal(loopCause(entry({ status: status("Idle"), frameLoop: null })), "Needs a newer connector");
  assert.equal(loopCause(entry({ status: status("Idle"), frameLoop: true })), null);
  const cause = loopCause(entry({ status: status("Idle"), frameLoop: false }));
  assert.ok(cause !== null && cause.length > 0, "another controller says why");
});

// ---- Criterion 7: the browser build ----

test("C7: in the browser build there is no Loop: the footer says it needs the desktop app and renders no controls", () => {
  assert.equal(footerNotice(entry(), false)?.text, "Needs the desktop app");
  const controls = source("components/panel/MachineControls.tsx");
  const pairedBranch = controls.indexOf(") : paired ? (");
  assert.ok(pairedBranch > 0, "the controls render only while paired");
  assert.ok(controls.indexOf("<ControlsBody") > pairedBranch, "the body, and with it the Frame row, is in that branch");
  assert.match(controls, /linkUsable\(isTauri, room\)/);
});

// ---- Criterion 5, 6: the keys ----

test("C6: a key the session ignores is not consumed, a nudge is", () => {
  assert.equal(canvasLeavesKey("ignored"), true, "no preventDefault for an ignored Alt+Arrow");
  assert.equal(canvasLeavesKey("nudge"), false);
  assert.equal(canvasLeavesKey("nudge-new"), false);
  const handler = source("hooks/useEditorSession.ts");
  assert.match(handler, /event\.altKey,\n\s*event\.repeat,/, "Alt and the repeat flag are forwarded to the session");
  assert.match(handler, /if \(!canvasLeavesKey\(outcome\)\) \{\s*event\.preventDefault\(\);/);
  assert.match(handler, /if \(isFormControl\(event\.target\)\) \{\s*return;/, "a field keeps its own keys");
});

test("C5: the session is told the frame runs only for this app's frame while Framing", () => {
  assert.equal(pageFrameRunning(status("Framing"), true), true);
  assert.equal(pageFrameRunning(status("Framing"), false), false);
  assert.equal(pageFrameRunning(status("Idle"), true), false);
  assert.match(source("hooks/useFramePage.ts"), /set_frame_running\(running\)/);
  assert.match(source("components/panel/FrameRow.tsx"), /return \(\) => setRunning\(false\)/, "cleared on unmount");
});

// ---- Criteria 9, 10: Page points ----

test("C9: the Output group has a Page points block with its texts and the 100 limit", () => {
  const block = source("components/panel/PagePointsBlock.tsx");
  assert.match(block, /aria-label="Page points"/);
  assert.match(block, /label="Store position"/);
  assert.match(block, /label="Add point"/);
  assert.match(block, /100 points at most/);
  assert.match(block, /aria-label=\{`Rename \$\{point\.name\}`\}/);
  assert.match(source("components/panel/OutputGroup.tsx"), /<PagePointsBlock/);
});

test("C10: Store position is absent without a connector and greyed under the causes of Set origin here", () => {
  const block = source("components/panel/PagePointsBlock.tsx");
  assert.match(block, /head\.present \? \(\s*<Cell label="Store position"/, "absent unless a paired connector");
  assert.match(block, /const storeCause = view\.full \? "100 points at most" : head\.cause/);
  const group = source("components/panel/OutputGroup.tsx");
  assert.match(group, /present: usable && send !== null && entry\.link === "paired"/);
  assert.match(group, /cause: setOriginCause\(entry\)/);
  assert.match(block, /`Point \$\{count \+ 1\}`/, "named Point <n>");
});

// ---- Criterion 11: Start pick, anchor ----

test("C11: the anchor row is nine buttons in a 3 x 3 grid and the words are the ux notes'", async () => {
  const view = await server.ssrLoadModule("/src/lib/outputView.ts");
  const keys = view.ANCHOR_KEYS as string[];
  const names = view.ANCHOR_NAMES as Record<string, string>;
  assert.equal(keys.length, 9);
  assert.deepEqual(
    keys.map((k) => names[k]),
    ["Top left", "Top centre", "Top right", "Left middle", "Centre", "Right middle", "Bottom left", "Bottom centre", "Bottom right"],
  );
  const grid = source("components/panel/AnchorGrid.tsx");
  assert.match(grid, /grid-cols-3/);
  assert.match(grid, /aria-label="Anchor"/);
  assert.match(grid, /aria-pressed/);
  assert.match(source("components/panel/OutputGroup.tsx"), /start\.anchor === null \? null : \(\s*<AnchorGrid/, "hidden when the session gives none");
});

test("C11: a deleted point reads Point missing", () => {
  assert.match(source("components/panel/StartPointPick.tsx"), /export const POINT_MISSING = "Point missing"/);
});

// ---- Criterion 13: crosses and eye ----

test("C13: the canvas draws the crosses with their names and the list has an eye", () => {
  const marks = source("components/PagePointMarks.tsx");
  assert.match(marks, /page_point_marks_json/);
  assert.match(source("components/panel/PagePointsBlock.tsx"), /<EyeCell name=\{point\.name\} shown=\{point\.shown\}/);
});

// ---- Criterion 14: fixtures ----

test("C14: the fixture button is named Use as reference point and ends a pin and a grid body", () => {
  const button = source("components/workbench/UseAsPointButton.tsx");
  assert.match(button, /Use as reference point/);
  assert.match(button, /offer === undefined\) return null/);
  assert.match(source("components/workbench/PinScrewBody.tsx"), /<UseAsPointButton/);
  assert.match(source("components/workbench/FixtureBody.tsx"), /<UseAsPointButton/);
});
